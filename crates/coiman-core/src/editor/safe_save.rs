//! Saving a file so that a crash, a full disk or a lost drive half way doesn't lose its text.
//!
//! The file is written in place, so its permissions, links, alternate streams and watchers stay
//! as they are and network drives work as they do. Before that, the whole new text is put in a
//! recovery folder and flushed to the disk; it goes away once the file itself is whole. What a
//! crash leaves there is offered back on the next start. The file isn't emptied first: what it
//! grows by is written before anything it holds is replaced, so a disk that fills up leaves the
//! old text whole.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Where texts are kept while they're saved; none keeps none.
static RECOVERY: Mutex<Option<PathBuf>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Chooses the recovery folder (`None`: files are saved without one).
pub fn set_recovery_dir(dir: Option<PathBuf>) {
    *RECOVERY.lock().unwrap_or_else(|e| e.into_inner()) = dir;
}

fn recovery_dir() -> Option<PathBuf> {
    RECOVERY.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What is saved: written out the same each time it's asked.
pub type Content<'a> = &'a dyn Fn(&mut dyn Write) -> io::Result<()>;

/// Saves `bytes` to `path`.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let bytes = bytes.as_ref();
    save(path, bytes.len() as u64, &|out| out.write_all(bytes))
}

/// Saves `content`, `len` bytes of it, to `path`.
pub fn save(path: &Path, len: u64, content: Content) -> io::Result<()> {
    save_with(recovery_dir().as_deref(), path, len, content)
}

fn save_with(recovery: Option<&Path>, path: &Path, len: u64, content: Content) -> io::Result<()> {
    // A pipe or a device takes bytes; there is nothing in it to lose.
    if std::fs::metadata(path).is_ok_and(|m| !m.is_file()) {
        if path.is_dir() {
            return Err(io::Error::other("it's a folder"));
        }
        let mut out = std::fs::OpenOptions::new().write(true).open(path)?;
        return content(&mut out);
    }
    let kept = recovery.and_then(|dir| match Kept::new(dir, path, len, content) {
        Ok(kept) => Some(kept),
        Err(e) => {
            crate::applog::warn(&format!("saving without a recovery copy: {e}"));
            None
        }
    });
    let flush = recovery.is_some();
    match in_place(path, len, content, flush) {
        Ok(()) => {
            if let Some(kept) = kept {
                kept.done();
            }
            Ok(())
        }
        // Not touched: nothing to recover.
        Err(Stopped { error, half: false }) => {
            if let Some(kept) = kept {
                kept.done();
            }
            Err(error)
        }
        Err(Stopped { error, half: true }) => Err(match kept {
            Some(kept) => {
                let at = kept.text.display().to_string();
                drop(kept);
                io::Error::new(error.kind(), format!("{error}. The file is half written; its whole text is in {at}"))
            }
            None => io::Error::new(error.kind(), format!("{error}. The file is half written: save it again")),
        }),
    }
}

struct Stopped {
    error: io::Error,
    /// Some of what the file held was replaced already.
    half: bool,
}

impl From<io::Error> for Stopped {
    fn from(error: io::Error) -> Self {
        Stopped { error, half: false }
    }
}

/// Passes on the bytes from `skip` on, `take` of them.
struct Part<W> {
    out: W,
    skip: u64,
    take: u64,
}

impl<W: Write> Write for Part<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let skipped = self.skip.min(bytes.len() as u64);
        self.skip -= skipped;
        let rest = &bytes[skipped as usize..];
        let taken = self.take.min(rest.len() as u64);
        self.out.write_all(&rest[..taken as usize])?;
        self.take -= taken;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

fn write_part(file: &mut std::fs::File, at: u64, take: u64, content: Content) -> io::Result<()> {
    file.seek(SeekFrom::Start(at))?;
    let mut out = Part { out: io::BufWriter::with_capacity(64 * 1024, &mut *file), skip: at, take };
    content(&mut out)?;
    let left = out.take;
    out.flush()?;
    if left > 0 {
        return Err(io::Error::other("the text ended early"));
    }
    Ok(())
}

fn in_place(path: &Path, len: u64, content: Content, flush: bool) -> Result<(), Stopped> {
    let fresh = !path.exists();
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(path)?;
    let old = file.metadata()?.len();
    let grown = len > old;
    if grown && let Err(error) = write_part(&mut file, old, len - old, content) {
        // As it was before.
        let _ = file.set_len(old);
        drop(file);
        if fresh {
            let _ = std::fs::remove_file(path);
        }
        return Err(Stopped { error, half: false });
    }
    let head = old.min(len);
    let rest = (|| {
        if head > 0 {
            write_part(&mut file, 0, head, content)?;
        }
        if len < old {
            file.set_len(len)?;
        }
        if flush { file.sync_all() } else { Ok(()) }
    })();
    rest.map_err(|error| Stopped { error, half: head > 0 })
}

/// A text kept while its file is written.
struct Kept {
    text: PathBuf,
    about: PathBuf,
    /// Locked while this runs, so another Coiman starting doesn't take it for a lost one.
    file: std::fs::File,
}

/// What a kept text's `.json` says. Written after the text, so one that is there is whole.
#[derive(serde::Serialize, serde::Deserialize)]
struct About {
    path: PathBuf,
    len: u64,
    /// Milliseconds since 1970.
    when: u64,
}

impl Kept {
    fn new(dir: &Path, path: &Path, len: u64, content: Content) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let when =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("{when}-{}-{n}", std::process::id());
        let (text, about) = (dir.join(format!("{name}.text")), dir.join(format!("{name}.json")));
        let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&text)?;
        let made = (|| {
            file.try_lock().map_err(io::Error::from)?;
            let mut out = io::BufWriter::with_capacity(64 * 1024, &file);
            content(&mut out)?;
            out.flush()?;
            drop(out);
            file.sync_all()?;
            let path = std::path::absolute(path)?;
            let json = serde_json::to_vec(&About { path, len, when }).map_err(io::Error::other)?;
            let mut a = std::fs::OpenOptions::new().write(true).create_new(true).open(&about)?;
            a.write_all(&json)?;
            a.sync_all()
        })();
        let kept = Kept { text, about, file };
        match made {
            Ok(()) => Ok(kept),
            Err(e) => {
                kept.done();
                Err(e)
            }
        }
    }

    fn done(self) {
        let Kept { text, about, file } = self;
        let _ = std::fs::remove_file(about);
        drop(file);
        let _ = std::fs::remove_file(text);
    }
}

/// A save that was stopped half way, its whole text kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Interrupted {
    pub path: PathBuf,
    /// Milliseconds since 1970.
    pub when: u64,
    /// The file that holds the text.
    pub text: PathBuf,
    about: PathBuf,
    /// The file was changed after the save was stopped.
    pub changed_since: bool,
}

/// The saves that were stopped half way. Those whose files turn out whole are cleared.
pub fn interrupted() -> Vec<Interrupted> {
    recovery_dir().map(|dir| interrupted_in(&dir)).unwrap_or_default()
}

fn interrupted_in(dir: &Path) -> Vec<Interrupted> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let names: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    let mut found = Vec::new();
    for text in names.iter().filter(|p| p.extension().is_some_and(|e| e == "text")) {
        // Locked: being saved now.
        let free = std::fs::OpenOptions::new().write(true).open(text).is_ok_and(|f| f.try_lock().is_ok());
        if !free {
            continue;
        }
        let about_path = text.with_extension("json");
        let about: Option<About> = std::fs::read(&about_path).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let whole = about.filter(|a| std::fs::metadata(text).is_ok_and(|m| m.len() == a.len));
        let clear = || {
            let _ = std::fs::remove_file(&about_path);
            let _ = std::fs::remove_file(text);
        };
        // Stopped before the file itself was touched.
        let Some(a) = whole else {
            clear();
            continue;
        };
        if same(text, &a.path) {
            clear();
            continue;
        }
        let modified = std::fs::metadata(&a.path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as u64);
        found.push(Interrupted {
            path: a.path,
            when: a.when,
            text: text.clone(),
            about: about_path,
            // A save takes a moment; a later change is someone's.
            changed_since: modified > a.when + 60_000,
        });
    }
    found.sort_by_key(|i| i.when);
    found
}

fn same(a: &Path, b: &Path) -> bool {
    let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    if x.len() != y.len() {
        return false;
    }
    let (Ok(x), Ok(y)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let (mut x, mut y) = (io::BufReader::new(x), io::BufReader::new(y));
    let (mut p, mut q) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let Ok(n) = x.read(&mut p) else { return false };
        if n == 0 {
            return true;
        }
        if y.read_exact(&mut q[..n]).is_err() || p[..n] != q[..n] {
            return false;
        }
    }
}

impl Interrupted {
    /// Puts the kept text in its file.
    pub fn restore(&self) -> io::Result<()> {
        let bytes = std::fs::read(&self.text)?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        in_place(&self.path, bytes.len() as u64, &|out| out.write_all(&bytes), true).map_err(|s| s.error)?;
        self.forget();
        Ok(())
    }

    /// Lets the kept text go.
    pub fn forget(&self) {
        let _ = std::fs::remove_file(&self.about);
        let _ = std::fs::remove_file(&self.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("coiman-safe-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("rec")).unwrap();
            Dir(dir)
        }
        fn rec(&self) -> PathBuf {
            self.0.join("rec")
        }
        fn file(&self) -> PathBuf {
            self.0.join("a.txt")
        }
        fn left(&self) -> usize {
            std::fs::read_dir(self.rec()).unwrap().count()
        }
        fn save(&self, text: &str) -> io::Result<()> {
            save_with(Some(&self.rec()), &self.file(), text.len() as u64, &|out| out.write_all(text.as_bytes()))
        }
        /// A save whose writing of the file itself fails after `allowed` bytes.
        fn fail(&self, text: &str, allowed: usize) -> io::Error {
            let calls = std::cell::Cell::new(0);
            let content = |out: &mut dyn Write| {
                calls.set(calls.get() + 1);
                // The first call keeps the text; it's the file that fails.
                if calls.get() == 1 {
                    return out.write_all(text.as_bytes());
                }
                out.write_all(&text.as_bytes()[..allowed.min(text.len())])?;
                Err(io::Error::new(io::ErrorKind::StorageFull, "no space"))
            };
            save_with(Some(&self.rec()), &self.file(), text.len() as u64, &content).unwrap_err()
        }
        fn text(&self) -> String {
            std::fs::read_to_string(self.file()).unwrap()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn longer_shorter_empty_and_new() {
        let d = Dir::new("plain");
        for text in ["new file\n", "longer than before, by quite a bit\n", "short", "", "again"] {
            d.save(text).unwrap();
            assert_eq!(d.text(), text);
            assert_eq!(d.left(), 0, "nothing is kept once saved");
        }
        let big = "0123456789".repeat(50_000);
        d.save(&big).unwrap();
        assert_eq!(d.text(), big);
        assert!(interrupted_in(&d.rec()).is_empty());
    }

    #[test]
    fn a_disk_that_fills_up_leaves_the_old_text() {
        let d = Dir::new("full");
        d.save("old text").unwrap();
        let e = d.fail("old text and much more after it", 12);
        assert_eq!(e.kind(), io::ErrorKind::StorageFull);
        assert_eq!(d.text(), "old text");
        assert_eq!(d.left(), 0);
        // A new file isn't left empty.
        std::fs::remove_file(d.file()).unwrap();
        d.fail("something", 3);
        assert!(!d.file().exists());
    }

    #[test]
    fn stopped_half_way_the_text_is_kept_and_comes_back() {
        let d = Dir::new("half");
        d.save("AAAAAAAAAA").unwrap();
        let e = d.fail("BBBBBBBBBB", 4);
        assert!(e.to_string().contains("whole text is in"), "{e}");
        assert_ne!(d.text(), "BBBBBBBBBB");
        let found = interrupted_in(&d.rec());
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].path.as_path(), found[0].changed_since), (d.file().as_path(), false));
        found[0].restore().unwrap();
        assert_eq!(d.text(), "BBBBBBBBBB");
        assert_eq!((d.left(), interrupted_in(&d.rec()).len()), (0, 0));
        // Or it's let go, or turns out not to be needed.
        d.fail("CCCCCCCCCC", 4);
        interrupted_in(&d.rec())[0].forget();
        assert_eq!(d.left(), 0);
        d.fail("DDDDDDDDDD", 4);
        std::fs::write(d.file(), "DDDDDDDDDD").unwrap();
        assert!(interrupted_in(&d.rec()).is_empty());
        assert_eq!(d.left(), 0);
    }

    #[test]
    fn a_process_killed_while_saving() {
        let d = Dir::new("killed");
        d.save("AAAAAAAAAA").unwrap();
        // As a kill leaves it: the text kept, the file half written, the lock gone.
        let kept = Kept::new(&d.rec(), &d.file(), 10, &|out| out.write_all(b"BBBBBBBBBB")).unwrap();
        assert!(interrupted_in(&d.rec()).is_empty(), "locked: still being saved");
        std::fs::write(d.file(), "BBBBAAAAAA").unwrap();
        drop(kept);
        let found = interrupted_in(&d.rec());
        assert_eq!(found.len(), 1);
        // One killed while the text itself was being kept says nothing: the file is whole.
        std::fs::write(d.rec().join("1-1-1.text"), "par").unwrap();
        assert_eq!(interrupted_in(&d.rec()).len(), 1);
        assert!(!d.rec().join("1-1-1.text").exists());
        // Broken files there do no harm.
        std::fs::write(d.rec().join("2-2-2.text"), "x").unwrap();
        std::fs::write(d.rec().join("2-2-2.json"), "not json").unwrap();
        std::fs::write(d.rec().join("other.bin"), "x").unwrap();
        assert_eq!(interrupted_in(&d.rec()).len(), 1);
    }

    /// The program `really_killed` starts and kills: it saves without end.
    #[test]
    #[ignore]
    fn save_until_killed() {
        let Some(dir) = std::env::var_os("COIMAN_SAVE_UNTIL_KILLED").map(PathBuf::from) else { return };
        for i in (0u8..26).cycle() {
            let text = vec![b'a' + i; 6_000_000];
            save_with(Some(&dir.join("rec")), &dir.join("a.txt"), text.len() as u64, &|out| out.write_all(&text))
                .unwrap();
        }
    }

    #[test]
    fn really_killed() {
        let d = Dir::new("really");
        let whole = |bytes: &[u8]| bytes.len() == 6_000_000 && bytes.iter().all(|b| *b == bytes[0]);
        for round in 0..6u64 {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "editor::safe_save::tests::save_until_killed"])
                .env("COIMAN_SAVE_UNTIL_KILLED", &d.0)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(500 + round * 37));
            child.kill().unwrap();
            child.wait().unwrap();
            // Whole as it is, or whole once restored.
            for found in interrupted_in(&d.rec()) {
                found.restore().unwrap();
            }
            if let Ok(bytes) = std::fs::read(d.file()) {
                assert!(whole(&bytes), "round {round}: {} bytes", bytes.len());
            }
            assert_eq!(d.left(), 0, "round {round}");
        }
        assert!(d.file().exists(), "the program saved something");
    }

    #[test]
    fn links_and_read_only_stay() {
        let d = Dir::new("links");
        d.save("one").unwrap();
        let link = d.0.join("hard.txt");
        std::fs::hard_link(d.file(), &link).unwrap();
        d.save("two, longer").unwrap();
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "two, longer", "still the same file");
        let mut p = std::fs::metadata(d.file()).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(d.file(), p.clone()).unwrap();
        assert!(d.save("three").is_err());
        assert_eq!((d.text().as_str(), d.left()), ("two, longer", 0));
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        std::fs::set_permissions(d.file(), p).unwrap();
        // No recovery folder to be had: saved all the same.
        std::fs::write(d.0.join("notadir"), "").unwrap();
        save_with(Some(&d.0.join("notadir")), &d.file(), 4, &|out| out.write_all(b"four")).unwrap();
        assert_eq!(d.text(), "four");
        assert!(save_with(None, &d.0, 1, &|out| out.write_all(b"x")).is_err(), "a folder");
    }
}
