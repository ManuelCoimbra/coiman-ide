//! Copying and moving files and folders, as the Explorer's Paste does.

use std::io;
use std::path::{Path, PathBuf};

/// Where a pasted copy of `name` goes in `dir`: the name itself when it's free, else
/// "name copy.ext", then "name copy 2.ext" and on, as VS Code names them.
pub fn free_copy_name(dir: &Path, name: &str) -> PathBuf {
    let plain = dir.join(name);
    if !plain.exists() {
        return plain;
    }
    // ".env" has no extension; "a.tar.gz" keeps only ".gz" apart.
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|n| if n == 1 { format!("{stem} copy{ext}") } else { format!("{stem} copy {n}{ext}") })
        .map(|candidate| dir.join(candidate))
        .find(|path| !path.exists())
        .expect("some name is free")
}

/// Whether `path` is `folder` or inside it: a folder can't go into itself.
pub fn is_within(path: &Path, folder: &Path) -> bool {
    path.starts_with(folder)
}

/// Where `path` is after `from` moved to `to`: `to` itself, or the same place inside it.
/// `None` when `path` wasn't `from` or inside it. (Joining an empty rest would leave a
/// trailing separator, which Windows refuses as a file name.)
pub fn moved_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    Some(if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) })
}

/// Copies a file, or a folder with everything in it, to `to`.
pub fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Copies into `to` what of `from` isn't there yet: what is there already stays as it is.
pub fn copy_missing(from: &Path, to: &Path) -> io::Result<()> {
    if to.symlink_metadata().is_err() {
        return copy_all(from, to);
    }
    if from.is_dir() && to.is_dir() {
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_missing(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Moves a file or folder to `to`; across drives, copies it and removes the original. Any other
/// failure (a file in use) leaves everything where it was.
pub fn move_to(from: &Path, to: &Path) -> io::Result<()> {
    move_noting(from, to, |_| ())
}

/// [`move_to`], telling `copying` across drives: `false` as the copy starts, `true` once it is
/// whole, before the original is removed.
pub fn move_noting(from: &Path, to: &Path, mut copying: impl FnMut(bool)) -> io::Result<()> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copying(false);
            copy_then_remove(from, to, || copying(true))
        }
        done => done,
    }
}

/// A move across drives: the original goes only once the whole copy is there.
fn copy_then_remove(from: &Path, to: &Path, copied: impl FnOnce()) -> io::Result<()> {
    let free = to.symlink_metadata().is_err();
    if let Err(e) = copy_all(from, to) {
        // Half a copy is of no use, and nothing of it was here before.
        if free {
            let _ = remove_all(to);
        }
        return Err(e);
    }
    copied();
    remove_all(from).map_err(|e| {
        let said = format!("copied to {}, but the original couldn't be removed whole: {e}", to.display());
        io::Error::new(e.kind(), said)
    })
}

/// Deletes for good: a file, or a folder with everything in it.
pub fn remove_all(path: &Path) -> io::Result<()> {
    if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_files_follow_a_move() {
        let (from, to) = (Path::new("root").join("notes.txt"), Path::new("root").join("docs").join("notes.txt"));
        assert_eq!(moved_path(&from, &from, &to), Some(to.clone()));
        assert!(!moved_path(&from, &from, &to).unwrap().to_string_lossy().ends_with(std::path::MAIN_SEPARATOR));
        let (dir, new_dir) = (Path::new("root").join("src"), Path::new("root").join("lib"));
        assert_eq!(moved_path(&dir.join("a").join("b.rs"), &dir, &new_dir), Some(new_dir.join("a").join("b.rs")));
        assert_eq!(moved_path(Path::new("elsewhere"), &dir, &new_dir), None);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("coiman_file_ops_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_get_free_names() {
        let dir = scratch("names");
        assert_eq!(free_copy_name(&dir, "a.rs"), dir.join("a.rs"));
        std::fs::write(dir.join("a.rs"), "").unwrap();
        assert_eq!(free_copy_name(&dir, "a.rs"), dir.join("a copy.rs"));
        std::fs::write(dir.join("a copy.rs"), "").unwrap();
        assert_eq!(free_copy_name(&dir, "a.rs"), dir.join("a copy 2.rs"));
        std::fs::write(dir.join(".env"), "").unwrap();
        assert_eq!(free_copy_name(&dir, ".env"), dir.join(".env copy"));
        std::fs::create_dir(dir.join("src")).unwrap();
        assert_eq!(free_copy_name(&dir, "src"), dir.join("src copy"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_move_across_drives_keeps_the_original_until_the_copy_is_whole() {
        let dir = scratch("across");
        std::fs::create_dir_all(dir.join("src/inner")).unwrap();
        std::fs::write(dir.join("src/inner/x.txt"), "x").unwrap();
        // The copy can't be made: a file stands where its folder would go.
        std::fs::write(dir.join("file"), "").unwrap();
        assert!(copy_then_remove(&dir.join("src"), &dir.join("file/to"), || panic!("not copied")).is_err());
        assert!(dir.join("src/inner/x.txt").exists());
        let mut noted = false;
        copy_then_remove(&dir.join("src"), &dir.join("to"), || noted = true).unwrap();
        assert!(noted);
        assert!(dir.join("to/inner/x.txt").exists() && !dir.join("src").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file in use stops a folder's move with all of it still in place.
    #[cfg(windows)]
    #[test]
    fn a_folder_in_use_stays_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = scratch("in_use");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/a.txt"), "a").unwrap();
        std::fs::write(dir.join("src/b.txt"), "b").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join("src/b.txt")).unwrap();
        assert!(move_to(&dir.join("src"), &dir.join("to")).is_err());
        assert!(dir.join("src/a.txt").exists() && !dir.join("to").exists());
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn folders_copy_and_move_whole() {
        let dir = scratch("copy");
        std::fs::create_dir_all(dir.join("src/inner")).unwrap();
        std::fs::write(dir.join("src/inner/x.txt"), "x").unwrap();
        std::fs::write(dir.join("src/y.txt"), "y").unwrap();
        copy_all(&dir.join("src"), &dir.join("copy")).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("copy/inner/x.txt")).unwrap(), "x");
        assert_eq!(std::fs::read_to_string(dir.join("copy/y.txt")).unwrap(), "y");
        move_to(&dir.join("copy"), &dir.join("moved")).unwrap();
        assert!(!dir.join("copy").exists());
        assert!(dir.join("moved/inner/x.txt").exists());
        assert!(is_within(&dir.join("src/inner"), &dir.join("src")));
        assert!(!is_within(&dir.join("srcx"), &dir.join("src")));
        // Only what is missing is copied.
        std::fs::write(dir.join("moved/y.txt"), "kept").unwrap();
        std::fs::remove_file(dir.join("moved/inner/x.txt")).unwrap();
        copy_missing(&dir.join("src"), &dir.join("moved")).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("moved/y.txt")).unwrap(), "kept");
        assert_eq!(std::fs::read_to_string(dir.join("moved/inner/x.txt")).unwrap(), "x");
        remove_all(&dir.join("moved")).unwrap();
        assert!(!dir.join("moved").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
