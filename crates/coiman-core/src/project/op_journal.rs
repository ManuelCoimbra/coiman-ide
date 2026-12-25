//! Work on many files that can stop half way: a copy, a move, a delete, a Replace All across
//! files. While it runs it keeps a note of what it is and how far it got, written to the disk
//! before each step and after it. A crash, a full disk or a lost drive leaves the note behind,
//! and on the next start it is offered back: what was done, what wasn't, and the choice to
//! finish it or put back what was done. Nothing is written over, and nothing happens unasked.
//!
//! A note is locked while its work runs, so another window of Coiman doesn't take it for one
//! that stopped.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use super::{file_ops, file_undo};
use crate::editor::{find, safe_save};

/// Where notes are kept; none keeps none.
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Chooses the folder notes are kept in (`None`: work runs without them).
pub fn set_dir(dir: Option<PathBuf>) {
    *DIR.lock().unwrap_or_else(|e| e.into_inner()) = dir;
}

fn dir() -> Option<PathBuf> {
    DIR.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What the work is.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Plan {
    /// Each file or folder copied into `into`, under a free name.
    Copy { files: Vec<PathBuf>, into: PathBuf },
    /// Each file or folder moved into `into`.
    Move { files: Vec<PathBuf>, into: PathBuf },
    /// To the Recycle Bin, or for good.
    Delete { paths: Vec<PathBuf>, permanent: bool },
    /// Replace All in files on the disk.
    Replace { files: Vec<PathBuf>, query: String, match_case: bool, whole_word: bool, regex: bool, with: String },
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

fn items(n: usize) -> String {
    if n == 1 { "1 item".to_owned() } else { format!("{n} items") }
}

impl Plan {
    /// What each step works on.
    pub fn paths(&self) -> &[PathBuf] {
        match self {
            Plan::Copy { files, .. } | Plan::Move { files, .. } | Plan::Replace { files, .. } => files,
            Plan::Delete { paths, .. } => paths,
        }
    }

    /// "Copying 3 items to src".
    pub fn title(&self) -> String {
        let n = self.paths().len();
        match self {
            Plan::Copy { into, .. } => format!("Copying {} to {}", items(n), name(into)),
            Plan::Move { into, .. } => format!("Moving {} to {}", items(n), name(into)),
            Plan::Delete { permanent: true, .. } => format!("Deleting {} for good", items(n)),
            Plan::Delete { .. } => format!("Moving {} to the Recycle Bin", items(n)),
            Plan::Replace { query, with, .. } => {
                let files = if n == 1 { "1 file".to_owned() } else { format!("{n} files") };
                format!("Replacing \u{201c}{query}\u{201d} with \u{201c}{with}\u{201d} in {files}")
            }
        }
    }

    fn find(&self) -> Option<(find::FindOptions, &str)> {
        match self {
            Plan::Replace { query, match_case, whole_word, regex, with, .. } => Some((
                find::FindOptions {
                    query: query.clone(),
                    match_case: *match_case,
                    whole_word: *whole_word,
                    regex: *regex,
                },
                with,
            )),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Head {
    /// Milliseconds since 1970.
    when: u64,
    plan: Plan,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "e", rename_all = "snake_case")]
enum Event {
    /// A step started; a copy or move says where to.
    Begin {
        i: usize,
        #[serde(default)]
        to: Option<PathBuf>,
    },
    /// A move across drives: the copy starts.
    Across {
        i: usize,
    },
    /// A move across drives: the whole copy is there, the original not yet removed.
    Copied {
        i: usize,
    },
    Done {
        i: usize,
    },
}

/// The note of work being done. Dropped without [`Journal::end`], it stays: the work stopped.
pub struct Journal {
    log: Option<(std::fs::File, PathBuf)>,
    /// Where a Replace keeps each file's text before changing it.
    kept: PathBuf,
}

impl Journal {
    /// Starts a note of `plan`. When it can't be written, the work goes on without one.
    pub fn start(plan: &Plan) -> Journal {
        Self::start_in(dir().as_deref(), plan)
    }

    fn start_in(dir: Option<&Path>, plan: &Plan) -> Journal {
        let none = Journal { log: None, kept: PathBuf::new() };
        let Some(dir) = dir else { return none };
        match Self::make(dir, plan) {
            Ok(journal) => journal,
            Err(e) => {
                crate::applog::warn(&format!("working without a note of how far it got: {e}"));
                none
            }
        }
    }

    fn make(dir: &Path, plan: &Plan) -> io::Result<Journal> {
        std::fs::create_dir_all(dir)?;
        let when = now_ms();
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let base = format!("{when}-{}-{n}", std::process::id());
        let path = dir.join(format!("{base}.log"));
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
        let made = (|| {
            file.try_lock().map_err(io::Error::from)?;
            let mut line = serde_json::to_vec(&Head { when, plan: plan.clone() }).map_err(io::Error::other)?;
            line.push(b'\n');
            file.write_all(&line)?;
            file.sync_data()
        })();
        if let Err(e) = made {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok(Journal { log: Some((file, path)), kept: dir.join(base) })
    }

    fn note(&mut self, event: Event) {
        let Some((file, _)) = &mut self.log else { return };
        let mut line = serde_json::to_vec(&event).unwrap_or_default();
        line.push(b'\n');
        if let Err(e) = file.write_all(&line).and_then(|()| file.sync_data()) {
            crate::applog::warn(&format!("the note of how far the work got couldn't be written: {e}"));
        }
    }

    /// Step `i` starts; a copy or move says where it goes.
    pub fn begin(&mut self, i: usize, to: Option<&Path>) {
        self.note(Event::Begin { i, to: to.map(Path::to_path_buf) });
    }

    /// Step `i` is a move across drives: its copy starts (`false`), or is whole (`true`).
    pub fn across(&mut self, i: usize, whole: bool) {
        self.note(if whole { Event::Copied { i } } else { Event::Across { i } });
    }

    pub fn done(&mut self, i: usize) {
        self.note(Event::Done { i });
    }

    /// Keeps what step `i`'s file holds before a Replace changes it, so it can be put back.
    pub fn keep(&mut self, i: usize, bytes: &[u8]) {
        if self.log.is_none() {
            return;
        }
        let kept = (|| {
            std::fs::create_dir_all(&self.kept)?;
            let mut file = std::fs::File::create(self.kept.join(format!("{i}.text")))?;
            file.write_all(bytes)?;
            file.sync_all()
        })();
        if let Err(e) = kept {
            crate::applog::warn(&format!("a file's text couldn't be kept before replacing in it: {e}"));
        }
    }

    /// The work is over, done or not: the note goes.
    pub fn end(self) {
        let Journal { log, kept } = self;
        if let Some((file, path)) = log {
            drop(file);
            let _ = std::fs::remove_file(path);
            let _ = std::fs::remove_dir_all(kept);
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// What the note says of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Logged {
    No,
    Begun,
    Across,
    Copied,
    Done,
}

/// Where a step is, judged from the note and the disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Done,
    /// Started, not finished: part of it may be there.
    Half,
    NotDone,
    /// A Replace's file was changed after it, by someone else.
    Changed,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Done => "done",
            State::Half => "stopped half way",
            State::NotDone => "not done",
            State::Changed => "changed since",
        }
    }
}

/// A step of work that stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub path: PathBuf,
    /// Where a copy or move went.
    pub to: Option<PathBuf>,
    logged: Logged,
    pub state: State,
}

/// Work that stopped half way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    /// Milliseconds since 1970.
    pub when: u64,
    pub plan: Plan,
    pub steps: Vec<Step>,
    log: PathBuf,
    kept: PathBuf,
    /// When the note was last written, seconds since 1970.
    last: i64,
}

/// What finishing or putting back did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// What couldn't be done, with why.
    pub failed: Vec<String>,
    /// From, to: open files follow these.
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// What is to come back from the Recycle Bin, deleted between these moments (seconds).
    pub unbin: Option<(Vec<PathBuf>, i64, i64)>,
}

/// The work that stopped, oldest first. Notes of work that did nothing are cleared.
pub fn stopped() -> Vec<Stopped> {
    dir().map(|d| stopped_in(&d)).unwrap_or_default()
}

fn stopped_in(dir: &Path) -> Vec<Stopped> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let logs: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "log")).collect();
    let mut found = Vec::new();
    for log in logs {
        // Locked: the work is going on now.
        let free = std::fs::OpenOptions::new().write(true).open(&log).is_ok_and(|f| f.try_lock().is_ok());
        if !free {
            continue;
        }
        let kept = log.with_extension("");
        let clear = || {
            let _ = std::fs::remove_file(&log);
            let _ = std::fs::remove_dir_all(&kept);
        };
        let Some(stopped) = read(&log, &kept) else {
            clear();
            continue;
        };
        if stopped.steps.iter().all(|s| s.logged == Logged::No) {
            clear();
            continue;
        }
        found.push(stopped);
    }
    found.sort_by_key(|s| s.when);
    found
}

fn read(log: &Path, kept: &Path) -> Option<Stopped> {
    let text = std::fs::read_to_string(log).ok()?;
    let mut lines = text.lines();
    let head: Head = serde_json::from_str(lines.next()?).ok()?;
    let n = head.plan.paths().len();
    let (mut logged, mut tos) = (vec![Logged::No; n], vec![None; n]);
    // A line cut off by the stop says nothing.
    for event in lines.filter_map(|l| serde_json::from_str::<Event>(l).ok()) {
        match event {
            Event::Begin { i, to } if i < n => {
                logged[i] = Logged::Begun;
                tos[i] = to;
            }
            Event::Across { i } if i < n => logged[i] = Logged::Across,
            Event::Copied { i } if i < n => logged[i] = Logged::Copied,
            Event::Done { i } if i < n => logged[i] = Logged::Done,
            _ => {}
        }
    }
    let last = std::fs::metadata(log)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    let mut stopped =
        Stopped { when: head.when, plan: head.plan, steps: Vec::new(), log: log.into(), kept: kept.into(), last };
    stopped.steps = (0..n)
        .map(|i| Step {
            path: stopped.plan.paths()[i].clone(),
            to: tos[i].take(),
            logged: logged[i],
            state: State::NotDone,
        })
        .collect();
    stopped.judge();
    Some(stopped)
}

fn there(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

impl Stopped {
    /// Looks at the disk again for where each step is.
    pub fn judge(&mut self) {
        for i in 0..self.steps.len() {
            self.steps[i].state = self.state_of(i);
        }
    }

    fn state_of(&self, i: usize) -> State {
        let step = &self.steps[i];
        let to_there = step.to.as_deref().is_some_and(there);
        match (&self.plan, step.logged) {
            (Plan::Replace { .. }, _) => self.replaced(i).map_or(State::NotDone, |(state, _)| state),
            (Plan::Copy { .. }, Logged::Done) if to_there => State::Done,
            (Plan::Copy { .. }, Logged::Begun | Logged::Across | Logged::Copied) if to_there => State::Half,
            (Plan::Copy { .. }, _) => State::NotDone,
            // Across drives: the whole copy is there, the original perhaps partly removed.
            (Plan::Move { .. }, Logged::Copied) => match (there(&step.path), to_there) {
                (true, true) => State::Half,
                (true, false) => State::NotDone,
                (false, _) => State::Done,
            },
            // Across drives, the copy half made.
            (Plan::Move { .. }, Logged::Across) => match (there(&step.path), to_there) {
                (true, true) => State::Half,
                (true, false) => State::NotDone,
                (false, _) => State::Done,
            },
            // Moved back since.
            (Plan::Move { .. }, Logged::Done) if there(&step.path) && !to_there => State::NotDone,
            (Plan::Move { .. }, Logged::Done) => State::Done,
            // A rename is whole or not at all: something there again is new.
            (Plan::Move { .. }, Logged::Begun) => {
                if there(&step.path) && !to_there {
                    State::NotDone
                } else {
                    State::Done
                }
            }
            (Plan::Move { .. }, Logged::No) => State::NotDone,
            (Plan::Delete { .. }, Logged::No) => State::NotDone,
            (Plan::Delete { .. }, _) => {
                if there(&step.path) {
                    State::Half
                } else {
                    State::Done
                }
            }
        }
    }

    /// A Replace's step: where it is, and the text kept from before it.
    fn replaced(&self, i: usize) -> Option<(State, Vec<u8>)> {
        let before = std::fs::read(self.kept.join(format!("{i}.text"))).ok()?;
        let (opts, with) = self.plan.find()?;
        let Ok(now) = std::fs::read(&self.steps[i].path) else { return Some((State::Changed, before)) };
        if now == before {
            return Some((State::NotDone, before));
        }
        let after = std::str::from_utf8(&before).ok().and_then(|t| find::replace_in_text(t, &opts, with).ok());
        let state = if after.is_some_and(|(text, _)| text.as_bytes() == now) { State::Done } else { State::Changed };
        Some((state, before))
    }

    /// Does what was left: the half done step again from its start, after what of it was there
    /// goes to the Recycle Bin (`bin`).
    pub fn finish(&mut self, bin: &dyn Fn(&Path) -> Result<(), String>) -> Outcome {
        self.judge();
        let mut out = Outcome::default();
        for i in 0..self.steps.len() {
            let step = self.steps[i].clone();
            let done: Result<(), String> = match (&self.plan, step.state) {
                (_, State::Done) => Ok(()),
                (_, State::Changed) => Err(crate::t!("it was changed since, and is left as it is").to_owned()),
                (Plan::Copy { into, .. }, state) => (|| {
                    if state == State::Half
                        && let Some(to) = &step.to
                    {
                        bin(to).map_err(|e| {
                            crate::t!("what was copied of it couldn't go to the Recycle Bin: {e}", e = e)
                        })?;
                    }
                    if !there(&step.path) {
                        return Err(crate::t!("it isn't there any more").to_owned());
                    }
                    let to = file_ops::free_copy_name(into, &name(&step.path));
                    file_ops::copy_all(&step.path, &to).map_err(|e| e.to_string())
                })(),
                (Plan::Move { .. }, State::Half) if step.logged == Logged::Copied => {
                    // The whole copy is there: what is left of the original goes, as the move would.
                    file_ops::remove_all(&step.path).map_err(|e| e.to_string())
                }
                (Plan::Move { into, .. }, state) => (|| {
                    let to = step.to.clone().unwrap_or_else(|| into.join(name(&step.path)));
                    if state == State::Half {
                        bin(&to).map_err(|e| {
                            crate::t!("what was copied of it couldn't go to the Recycle Bin: {e}", e = e)
                        })?;
                    }
                    let (moved, failed) = file_undo::move_pairs(&[(step.path.clone(), to)]);
                    out.moved.extend(moved);
                    failed.into_iter().next().map_or(Ok(()), Err)
                })(),
                (Plan::Delete { permanent, .. }, _) => {
                    if !there(&step.path) {
                        Ok(())
                    } else if *permanent {
                        file_ops::remove_all(&step.path).map_err(|e| e.to_string())
                    } else {
                        bin(&step.path)
                    }
                }
                (Plan::Replace { .. }, _) => (|| {
                    let (opts, with) = self.plan.find().ok_or("no replacement")?;
                    let text = std::fs::read_to_string(&step.path).map_err(|e| e.to_string())?;
                    let (new, n) = find::replace_in_text(&text, &opts, with)?;
                    if n > 0 {
                        safe_save::write(&step.path, new).map_err(|e| e.to_string())?;
                    }
                    Ok(())
                })(),
            };
            if let Err(why) = done {
                out.failed.push(format!("{}: {why}", name(&step.path)));
            }
        }
        out
    }

    /// Undoes what was done: copies go to the Recycle Bin, moves go back, what was deleted is
    /// taken out of the Recycle Bin (by the caller, from [`Outcome::unbin`]), replaced files get
    /// their text from before. What was changed since stays as it is.
    pub fn put_back(&mut self, bin: &dyn Fn(&Path) -> Result<(), String>) -> Outcome {
        self.judge();
        let mut out = Outcome::default();
        let mut unbin = Vec::new();
        for i in 0..self.steps.len() {
            let step = self.steps[i].clone();
            let to = step.to.clone();
            let done: Result<(), String> = match (&self.plan, step.state) {
                (_, State::NotDone) => Ok(()),
                (_, State::Changed) => Err(crate::t!("it was changed since, and is left as it is").to_owned()),
                (Plan::Copy { .. }, _) => match to.filter(|t| there(t)) {
                    Some(to) => bin(&to).map_err(|e| crate::t!("its copy couldn't go to the Recycle Bin: {e}", e = e)),
                    None => Ok(()),
                },
                (Plan::Move { .. }, State::Done) => match to {
                    Some(to) => {
                        let (moved, failed) = file_undo::move_pairs(&[(to, step.path.clone())]);
                        out.moved.extend(moved);
                        failed.into_iter().next().map_or(Ok(()), Err)
                    }
                    None => Err(crate::t!("where it went wasn't noted").to_owned()),
                },
                (Plan::Move { .. }, _) => match to {
                    Some(to) => (|| {
                        // Across drives, what of the original was removed comes back from the copy.
                        if step.logged == Logged::Copied {
                            file_ops::copy_missing(&to, &step.path).map_err(|e| e.to_string())?;
                        }
                        bin(&to).map_err(|e| crate::t!("its copy couldn't go to the Recycle Bin: {e}", e = e))
                    })(),
                    None => Ok(()),
                },
                (Plan::Delete { permanent: true, .. }, _) => {
                    Err(crate::t!("it was deleted for good, and can't come back").to_owned())
                }
                (Plan::Delete { .. }, State::Done) => {
                    unbin.push(step.path.clone());
                    Ok(())
                }
                (Plan::Delete { .. }, _) => Ok(()),
                (Plan::Replace { .. }, _) => match self.replaced(i) {
                    Some((State::Done, before)) => safe_save::write(&step.path, before).map_err(|e| e.to_string()),
                    Some((State::Changed, _)) => {
                        Err(crate::t!("it was changed since, and is left as it is").to_owned())
                    }
                    _ => Ok(()),
                },
            };
            if let Err(why) = done {
                out.failed.push(format!("{}: {why}", name(&step.path)));
            }
        }
        if !unbin.is_empty() {
            out.unbin = Some((unbin, (self.when / 1000) as i64, self.last));
        }
        out
    }

    /// Lets the note go.
    pub fn forget(&self) {
        let _ = std::fs::remove_file(&self.log);
        let _ = std::fs::remove_dir_all(&self.kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("coiman_op_journal_{name}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("notes")).unwrap();
            Dir(dir)
        }
        fn notes(&self) -> PathBuf {
            self.0.join("notes")
        }
        fn p(&self, rel: &str) -> PathBuf {
            self.0.join(rel)
        }
        fn write(&self, rel: &str, text: &str) {
            let p = self.p(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        fn read(&self, rel: &str) -> String {
            std::fs::read_to_string(self.p(rel)).unwrap_or_else(|_| "<none>".into())
        }
        fn start(&self, plan: &Plan) -> Journal {
            Journal::start_in(Some(&self.notes()), plan)
        }
        fn stopped(&self) -> Vec<Stopped> {
            stopped_in(&self.notes())
        }
        /// The stopped notes, once there are some. Another test starting a program can hold a
        /// copy of a note's lock for a moment (between fork and exec), so wait up to 5 s.
        fn found(&self) -> Vec<Stopped> {
            for _ in 0..250 {
                let found = self.stopped();
                if !found.is_empty() {
                    return found;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            self.stopped()
        }
        /// A Recycle Bin of its own.
        fn bin(&self) -> impl Fn(&Path) -> Result<(), String> + '_ {
            move |p: &Path| {
                let to = file_ops::free_copy_name(&self.p("bin"), &name(p));
                std::fs::create_dir_all(self.p("bin")).map_err(|e| e.to_string())?;
                std::fs::rename(p, to).map_err(|e| e.to_string())
            }
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn states(s: &Stopped) -> Vec<State> {
        s.steps.iter().map(|x| x.state).collect()
    }

    #[test]
    fn work_that_ends_leaves_no_note_and_work_running_isnt_taken_for_stopped() {
        let d = Dir::new("ends");
        let plan = Plan::Delete { paths: vec![d.p("a")], permanent: true };
        let mut j = d.start(&plan);
        j.begin(0, None);
        assert!(d.stopped().is_empty(), "locked: still running");
        j.done(0);
        j.end();
        assert_eq!(std::fs::read_dir(d.notes()).unwrap().count(), 0);
        // Nothing begun: nothing to offer, and the note is cleared.
        drop(d.start(&plan));
        // Waits as `found` does: a program another test starts may hold the lock a moment longer.
        for _ in 0..250 {
            assert!(d.stopped().is_empty());
            if std::fs::read_dir(d.notes()).unwrap().count() == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(std::fs::read_dir(d.notes()).unwrap().count(), 0);
        // Broken notes do no harm.
        std::fs::write(d.notes().join("1-1-1.log"), "not json").unwrap();
        assert!(d.stopped().is_empty());
        // Without a folder, work goes on without a note.
        let mut none = Journal::start_in(None, &plan);
        none.begin(0, None);
        none.end();
    }

    #[test]
    fn a_stopped_copy_is_finished_or_put_back() {
        let d = Dir::new("copy");
        d.write("src/a.txt", "a");
        d.write("src/big/1.txt", "1");
        d.write("src/big/2.txt", "2");
        d.write("src/c.txt", "c");
        let plan = Plan::Copy { files: vec![d.p("src/a.txt"), d.p("src/big"), d.p("src/c.txt")], into: d.p("to") };
        let mut j = d.start(&plan);
        std::fs::create_dir_all(d.p("to")).unwrap();
        j.begin(0, Some(&d.p("to/a.txt")));
        std::fs::copy(d.p("src/a.txt"), d.p("to/a.txt")).unwrap();
        j.done(0);
        j.begin(1, Some(&d.p("to/big")));
        d.write("to/big/1.txt", "1");
        drop(j); // stopped here
        let mut found = d.found();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].plan.title(), "Copying 3 items to to");
        assert_eq!(states(&found[0]), [State::Done, State::Half, State::NotDone]);
        // Put back: every copy goes to the bin, the originals stay.
        let out = found[0].clone().put_back(&d.bin());
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        assert_eq!(std::fs::read_dir(d.p("to")).unwrap().count(), 0);
        assert_eq!((d.read("bin/a.txt"), d.read("bin/big/1.txt")), ("a".into(), "1".into()));
        assert_eq!(d.read("src/big/2.txt"), "2");
        // Finish, from the same note: all of it is copied, whole.
        let out = found[0].finish(&d.bin());
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        for (f, t) in [("to/a.txt", "a"), ("to/big/1.txt", "1"), ("to/big/2.txt", "2"), ("to/c.txt", "c")] {
            assert_eq!(d.read(f), t);
        }
        found[0].forget();
        assert!(d.stopped().is_empty());
    }

    #[test]
    fn a_stopped_move_is_finished_or_put_back() {
        let d = Dir::new("move");
        for f in ["a", "b", "c", "d"] {
            d.write(&format!("src/{f}/x.txt"), f);
        }
        std::fs::create_dir_all(d.p("to")).unwrap();
        let files: Vec<PathBuf> = ["a", "b", "c", "d"].iter().map(|f| d.p(&format!("src/{f}"))).collect();
        let plan = Plan::Move { files, into: d.p("to") };
        let mut j = d.start(&plan);
        // a: moved. b: renamed, the note of it done not written. c: across drives, copied whole,
        // the original partly removed. d: not begun.
        j.begin(0, Some(&d.p("to/a")));
        std::fs::rename(d.p("src/a"), d.p("to/a")).unwrap();
        j.done(0);
        j.begin(1, Some(&d.p("to/b")));
        std::fs::rename(d.p("src/b"), d.p("to/b")).unwrap();
        j.begin(2, Some(&d.p("to/c")));
        j.across(2, false);
        file_ops::copy_all(&d.p("src/c"), &d.p("to/c")).unwrap();
        d.write("src/c/y.txt", "only here");
        j.across(2, true);
        std::fs::remove_file(d.p("src/c/x.txt")).unwrap();
        drop(j);
        let mut found = d.found();
        assert_eq!(states(&found[0]), [State::Done, State::Done, State::Half, State::NotDone]);
        let mut back = found[0].clone();
        // Put back: everything where it was.
        let out = back.put_back(&d.bin());
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        assert_eq!(out.moved.len(), 2);
        for f in ["a", "b", "c", "d"] {
            assert_eq!(d.read(&format!("src/{f}/x.txt")), f);
        }
        assert_eq!(d.read("src/c/y.txt"), "only here");
        assert_eq!(std::fs::read_dir(d.p("to")).unwrap().count(), 0);
        // Finish, from the same note, now that everything is back: all of it moves.
        let out = found[0].finish(&d.bin());
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        for f in ["a", "b", "c", "d"] {
            assert_eq!(d.read(&format!("to/{f}/x.txt")), f);
        }
    }

    #[test]
    fn a_stopped_move_across_drives_finishes_by_removing_the_rest() {
        let d = Dir::new("move_rest");
        d.write("src/c/x.txt", "x");
        d.write("src/c/y.txt", "y");
        let plan = Plan::Move { files: vec![d.p("src/c")], into: d.p("to") };
        let mut j = d.start(&plan);
        j.begin(0, Some(&d.p("to/c")));
        j.across(0, false);
        file_ops::copy_all(&d.p("src/c"), &d.p("to/c")).unwrap();
        j.across(0, true);
        std::fs::remove_file(d.p("src/c/x.txt")).unwrap();
        drop(j);
        let out = d.found()[0].finish(&d.bin());
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        assert!(!d.p("src/c").exists());
        assert_eq!((d.read("to/c/x.txt"), d.read("to/c/y.txt")), ("x".into(), "y".into()));
    }

    /// The program `a_copy_really_killed` starts and kills: it copies, as Paste does.
    #[test]
    #[ignore]
    fn copy_until_killed() {
        let Some(dir) = std::env::var_os("COIMAN_COPY_UNTIL_KILLED").map(PathBuf::from) else { return };
        let files: Vec<PathBuf> = (0..400).map(|i| dir.join("src").join(format!("{i}.bin"))).collect();
        let plan = Plan::Copy { files: files.clone(), into: dir.join("to") };
        let mut j = Journal::start_in(Some(&dir.join("notes")), &plan);
        for (i, from) in files.iter().enumerate() {
            let to = file_ops::free_copy_name(&dir.join("to"), &name(from));
            j.begin(i, Some(&to));
            file_ops::copy_all(from, &to).unwrap();
            j.done(i);
        }
        j.end();
        // Done before it was killed: say so by waiting.
        std::thread::sleep(std::time::Duration::from_secs(60));
    }

    #[test]
    fn a_copy_really_killed() {
        let d = Dir::new("killed");
        std::fs::create_dir_all(d.p("to")).unwrap();
        for i in 0..400u32 {
            d.write(&format!("src/{i}.bin"), &format!("{i}").repeat(60_000));
        }
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "project::op_journal::tests::copy_until_killed"])
            .env("COIMAN_COPY_UNTIL_KILLED", &d.0)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // Until about half is copied.
        let started = std::time::Instant::now();
        while std::fs::read_dir(d.p("to")).unwrap().count() < 150 && started.elapsed().as_secs() < 60 {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        let mut found = d.found();
        assert_eq!(found.len(), 1, "the note stays");
        let s = &found[0];
        let count = |state| s.steps.iter().filter(|x| x.state == state).count();
        assert!(count(State::Done) >= 140 && count(State::NotDone) > 0, "{:?}", states(s));
        let out = found[0].finish(&d.bin());
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        found[0].forget();
        for i in 0..400u32 {
            assert_eq!(d.read(&format!("to/{i}.bin")), format!("{i}").repeat(60_000), "{i}");
        }
        assert_eq!(std::fs::read_dir(d.p("to")).unwrap().count(), 400, "no copies of copies");
    }

    #[test]
    fn a_move_across_drives_stopped_while_copying() {
        let d = Dir::new("move_half");
        d.write("src/c/x.txt", "x");
        d.write("src/c/y.txt", "y");
        let plan = Plan::Move { files: vec![d.p("src/c")], into: d.p("to") };
        let mut j = d.start(&plan);
        j.begin(0, Some(&d.p("to/c")));
        j.across(0, false);
        d.write("to/c/x.txt", "x");
        drop(j);
        let found = d.found();
        assert_eq!(states(&found[0]), [State::Half]);
        let out = found[0].clone().finish(&d.bin());
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        assert_eq!((d.read("to/c/x.txt"), d.read("to/c/y.txt")), ("x".into(), "y".into()));
        assert!(!d.p("src/c").exists());
        assert_eq!(d.read("bin/c/x.txt"), "x", "the half copy went to the bin");
    }

    #[test]
    fn nothing_is_written_over() {
        let d = Dir::new("over");
        d.write("src/a", "a");
        let plan = Plan::Move { files: vec![d.p("src/a")], into: d.p("to") };
        let mut j = d.start(&plan);
        j.begin(0, Some(&d.p("to/a")));
        std::fs::create_dir_all(d.p("to")).unwrap();
        std::fs::rename(d.p("src/a"), d.p("to/a")).unwrap();
        drop(j);
        d.write("src/a", "new");
        let out = d.found()[0].put_back(&d.bin());
        assert!(out.failed[0].contains("taken"), "{:?}", out.failed);
        assert_eq!((d.read("src/a"), d.read("to/a")), ("new".into(), "a".into()));
    }

    #[test]
    fn a_stopped_delete() {
        let d = Dir::new("delete");
        for f in ["a", "b", "c"] {
            d.write(f, f);
        }
        let paths = vec![d.p("a"), d.p("b"), d.p("c")];
        let mut j = d.start(&Plan::Delete { paths: paths.clone(), permanent: false });
        j.begin(0, None);
        (d.bin())(&d.p("a")).unwrap();
        j.done(0);
        j.begin(1, None);
        drop(j);
        let mut found = d.found();
        assert_eq!(found[0].plan.title(), "Moving 3 items to the Recycle Bin");
        assert_eq!(states(&found[0]), [State::Done, State::Half, State::NotDone]);
        let out = found[0].clone().put_back(&d.bin());
        let (back, since, until) = out.unbin.unwrap();
        assert_eq!(back, [d.p("a")]);
        assert!(since <= until);
        found[0].finish(&d.bin());
        assert!(!d.p("b").exists() && !d.p("c").exists());
        assert_eq!(d.read("bin/c"), "c");
        // For good: nothing comes back, and that is said.
        let mut j = d.start(&Plan::Delete { paths: vec![d.p("bin/b")], permanent: true });
        j.begin(0, None);
        std::fs::remove_file(d.p("bin/b")).unwrap();
        drop(j);
        // The first note may be there while another test's program still holds this one.
        let for_good = |s: &Stopped| matches!(s.plan, Plan::Delete { permanent: true, .. });
        let found = (0..250).find_map(|_| {
            let found = d.found().into_iter().find(for_good);
            if found.is_none() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            found
        });
        let out = found.unwrap().put_back(&d.bin());
        assert!(out.failed[0].contains("for good"), "{:?}", out.failed);
    }

    #[test]
    fn a_stopped_replace() {
        let d = Dir::new("replace");
        for f in ["a", "b", "c"] {
            d.write(f, "one two one");
        }
        let plan = Plan::Replace {
            files: vec![d.p("a"), d.p("b"), d.p("c")],
            query: "one".into(),
            match_case: true,
            whole_word: false,
            regex: false,
            with: "1".into(),
        };
        let mut j = d.start(&plan);
        for i in 0..2 {
            j.keep(i, b"one two one");
            j.begin(i, None);
            std::fs::write(&plan.paths()[i], "1 two 1").unwrap();
            j.done(i);
        }
        drop(j);
        // Someone changed b since.
        d.write("b", "mine");
        let mut found = d.found();
        assert_eq!(states(&found[0]), [State::Done, State::Changed, State::NotDone]);
        let mut back = found[0].clone();
        let out = found[0].finish(&d.bin());
        assert_eq!(out.failed.len(), 1, "b is left");
        assert_eq!((d.read("a"), d.read("b"), d.read("c")), ("1 two 1".into(), "mine".into(), "1 two 1".into()));
        let out = back.put_back(&d.bin());
        assert_eq!(out.failed.len(), 1, "b is left");
        assert_eq!(d.read("a"), "one two one");
        assert_eq!(d.read("b"), "mine");
        // c had no text kept: it wasn't begun, so it stays as finishing left it.
        assert_eq!(d.read("c"), "1 two 1");
    }
}
