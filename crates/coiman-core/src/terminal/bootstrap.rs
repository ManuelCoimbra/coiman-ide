//! The Android app's own Linux system: a "bootstrap" zip built from termux-packages for Coiman's
//! folder (`.github/workflows/android-bootstrap.yml`), carried in the APK and unpacked into
//! `files/usr` on the first start. Its shell and programs then run in Coiman's terminal, and Run
//! starts programs from it, without Termux.
//!
//! The zip holds the files, plus `SYMLINKS.txt`: one `target←link` per line, as Termux's own
//! app reads it. It is unpacked beside `usr` first and moved into place only when complete, so
//! a start that is cut short leaves no half system.

use std::io::{Read, Seek};
use std::path::{Component, Path, PathBuf};

/// The list of links inside the zip.
const SYMLINKS: &str = "SYMLINKS.txt";

/// What an install did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Installed {
    pub files: usize,
    pub links: usize,
}

/// Whether `prefix` holds an unpacked system, with a shell in it.
pub fn installed(prefix: &Path) -> bool {
    prefix.join("bin").join("sh").exists() || prefix.join("bin").join("bash").exists()
}

/// Unpacks `zip` into `prefix` (`…/files/usr`). `link(target, link)` makes one symbolic link: the
/// system's on Android, something else in tests.
pub fn install(
    zip: impl Read + Seek,
    prefix: &Path,
    link: &mut dyn FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<Installed, String> {
    let staging = prefix.with_file_name("usr-staging");
    let done = unpack(zip, &staging, link)?;
    let _ = std::fs::remove_dir_all(prefix);
    std::fs::rename(&staging, prefix).map_err(|e| format!("{}: {e}", prefix.display()))?;
    Ok(done)
}

/// Adds to the system in `prefix` what `zip`, a newer one, has and it lacks. What is there stays:
/// it may have been updated or changed since. Says how many files and folders came.
pub fn add_missing(
    zip: impl Read + Seek,
    prefix: &Path,
    link: &mut dyn FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<usize, String> {
    let staging = prefix.with_file_name("usr-staging");
    unpack(zip, &staging, link)?;
    let added = merge(&staging, prefix);
    let _ = std::fs::remove_dir_all(&staging);
    added.map_err(|e| format!("{}: {e}", prefix.display()))
}

/// Moves what `to` lacks there from `from`.
fn merge(from: &Path, to: &Path) -> std::io::Result<usize> {
    let mut added = 0;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let there = to.join(entry.file_name());
        if there.symlink_metadata().is_err() {
            std::fs::rename(entry.path(), there)?;
            added += 1;
        } else if entry.file_type()?.is_dir() && there.is_dir() {
            added += merge(&entry.path(), &there)?;
        }
    }
    Ok(added)
}

/// Where the mark of the zip a system came from is kept.
fn mark(prefix: &Path) -> PathBuf {
    prefix.join("etc/coiman-bootstrap")
}

/// Whether the system in `prefix` came from, or was brought up to, the zip with this mark.
pub fn is_from(prefix: &Path, zip: &str) -> bool {
    std::fs::read_to_string(mark(prefix)).is_ok_and(|now| now == zip)
}

/// Remembers the zip a system came from.
pub fn set_from(prefix: &Path, zip: &str) {
    if let Err(e) = std::fs::create_dir_all(prefix.join("etc")).and_then(|()| std::fs::write(mark(prefix), zip)) {
        crate::applog::warn(&format!("{}: {e}", mark(prefix).display()));
    }
}

/// Unpacks `zip` into `staging`, made anew.
fn unpack(
    zip: impl Read + Seek,
    staging: &Path,
    link: &mut dyn FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<Installed, String> {
    let _ = std::fs::remove_dir_all(staging);
    std::fs::create_dir_all(staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    let mut archive = zip::ZipArchive::new(zip).map_err(|e| format!("the bootstrap isn't a zip: {e}"))?;
    let mut done = Installed::default();
    let mut links = String::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?.into_owned();
        if name == SYMLINKS {
            entry.read_to_string(&mut links).map_err(|e| format!("{SYMLINKS}: {e}"))?;
            continue;
        }
        let to = staging.join(inside(&name)?);
        if entry.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let mut file = std::fs::File::create(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        std::io::copy(&mut entry, &mut file).map_err(|e| format!("{name}: {e}"))?;
        executable(&to);
        done.files += 1;
    }
    for line in links.lines().filter(|l| !l.trim().is_empty()) {
        let (target, at) = line.split_once('←').ok_or_else(|| format!("{SYMLINKS}: \"{line}\" has no ←"))?;
        let at = staging.join(inside(at)?);
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        link(Path::new(target), &at).map_err(|e| format!("{} → {target}: {e}", at.display()))?;
        done.links += 1;
    }
    Ok(done)
}

/// The packages' own set-up scripts, run once after unpacking: they make the links that choose
/// between programs (`pager`, `editor`) and the lists some programs read. True when they ran now.
pub fn set_up(prefix: &Path) -> Result<bool, String> {
    let folder = prefix.join("etc/termux/termux-bootstrap/second-stage");
    let script = folder.join("termux-bootstrap-second-stage.sh");
    // The script leaves this link, so that it is never run twice.
    let lock = folder.join("termux-bootstrap-second-stage.sh.lock");
    let Ok(text) = std::fs::read_to_string(&script) else { return Ok(false) };
    if let Some(named) = with_package_manager(&text) {
        // As built, it doesn't know its package manager: it would do nothing, and leave the link.
        std::fs::write(&script, named).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&lock);
    }
    if lock.symlink_metadata().is_ok() {
        return Ok(false);
    }
    let out = crate::language::lsp::discovery::quiet_command(&prefix.join("bin/bash"))
        .arg(&script)
        .current_dir(prefix)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(true);
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let last = said.lines().rev().take(5).collect::<Vec<_>>();
    Err(format!("{}: {}", out.status, last.into_iter().rev().collect::<Vec<_>>().join(" / ")))
}

/// The set-up script with the package manager named, when it isn't.
fn with_package_manager(script: &str) -> Option<String> {
    let (manager, arch) = ("export TERMUX_PACKAGE_MANAGER=\"", "export TERMUX_PACKAGE_ARCH=\"");
    script.contains(&format!("{manager}\"")).then(|| {
        let script = script.replace(&format!("{manager}\""), &format!("{manager}apt\""));
        script.replace(&format!("{arch}\""), &format!("{arch}aarch64\""))
    })
}

/// A path from the zip, made relative and kept inside the folder: `./bin/sh` is `bin/sh`; `..`
/// or an absolute path is refused.
fn inside(name: &str) -> Result<PathBuf, String> {
    let mut path = PathBuf::new();
    for part in Path::new(name.trim_start_matches("./")).components() {
        match part {
            Component::Normal(p) => path.push(p),
            Component::CurDir => {}
            _ => return Err(format!("\"{name}\" leads out of the bootstrap's folder")),
        }
    }
    if path.as_os_str().is_empty() {
        return Err(format!("\"{name}\" is an empty path"));
    }
    Ok(path)
}

/// Programs, libraries and scripts all run from the system's folder: each file can be run by the
/// app and read by nobody else, as Termux sets them.
fn executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Puts a script of Coiman's own among the system's programs, as this version has it.
pub fn program(prefix: &Path, name: &str, script: &str) {
    let at = prefix.join("bin").join(name);
    if std::fs::read_to_string(&at).is_ok_and(|now| now == script) {
        return;
    }
    // Beside it, then in its place: one that is running reads its file as it goes.
    let new = at.with_extension("new");
    let written = std::fs::write(&new, script);
    executable(&new);
    if let Err(e) = written.and_then(|()| std::fs::rename(&new, &at)) {
        crate::applog::warn(&format!("{}: {e}", at.display()));
    }
}

/// The variables a shell of the system needs: where it is, its programs first, its own place
/// for temporary files.
pub fn environment(prefix: &Path, home: &Path) -> Vec<(String, String)> {
    let p = |s: &Path| s.to_string_lossy().into_owned();
    let system_path = std::env::var("PATH").unwrap_or_else(|_| "/system/bin".to_owned());
    let shell = if prefix.join("bin/bash").exists() { prefix.join("bin/bash") } else { prefix.join("bin/sh") };
    let path = [p(&home.join("linux/first")), p(&prefix.join("bin")), p(&home.join("linux/bin")), system_path];
    vec![
        ("PREFIX".to_owned(), p(prefix)),
        ("HOME".to_owned(), p(home)),
        ("SHELL".to_owned(), p(&shell)),
        // What this system lacks may be in the Ubuntu beside it (`linux install`, android/linux/linux).
        ("PATH".to_owned(), path.join(":")),
        ("TMPDIR".to_owned(), p(&prefix.join("tmp"))),
        ("LANG".to_owned(), "en_US.UTF-8".to_owned()),
        ("TERM".to_owned(), "xterm-256color".to_owned()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    #[test]
    fn the_set_up_script_learns_its_package_manager() {
        let built = "export TERMUX_PACKAGE_MANAGER=\"\"\nexport TERMUX_PACKAGE_ARCH=\"\"\nrun\n";
        let named = with_package_manager(built).unwrap();
        assert_eq!(named, "export TERMUX_PACKAGE_MANAGER=\"apt\"\nexport TERMUX_PACKAGE_ARCH=\"aarch64\"\nrun\n");
        assert_eq!(with_package_manager(&named), None, "once");
    }

    fn zip_of(entries: &[(&str, &str)]) -> Cursor<Vec<u8>> {
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, text) in entries {
            if name.ends_with('/') {
                out.add_directory(*name, options).unwrap();
            } else {
                out.start_file(*name, options).unwrap();
                out.write_all(text.as_bytes()).unwrap();
            }
        }
        let mut done = out.finish().unwrap();
        done.set_position(0);
        done
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("coiman-bootstrap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("usr")
    }

    #[test]
    fn unpacks_files_and_links_then_moves_it_in_place() {
        let prefix = folder("ok");
        let zip = zip_of(&[
            ("bin/", ""),
            ("bin/dash", "#!dash"),
            ("lib/libc++_shared.so", "elf"),
            ("etc/profile", "export X=1"),
            (SYMLINKS, "dash←./bin/sh\nlibc++_shared.so←./lib/libc++.so\n\n"),
        ]);
        let mut made = Vec::new();
        let mut link = |target: &Path, at: &Path| {
            made.push((target.to_path_buf(), at.strip_prefix(at.ancestors().nth(2).unwrap()).unwrap().to_path_buf()));
            std::fs::write(at, "link")
        };
        let done = install(zip, &prefix, &mut link).unwrap();
        assert_eq!(done, Installed { files: 3, links: 2 });
        assert_eq!(std::fs::read_to_string(prefix.join("etc/profile")).unwrap(), "export X=1");
        assert_eq!(made[0], (PathBuf::from("dash"), PathBuf::from("bin").join("sh")));
        assert!(installed(&prefix), "bin/sh is there");
        assert!(!prefix.with_file_name("usr-staging").exists(), "moved, not copied");

        let env = environment(&prefix, Path::new("/home"));
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap();
        let own = prefix.join("bin").to_string_lossy().into_owned();
        assert!(get("PATH").contains(&format!(":{own}:")), "its programs, after the few that go first");
        assert_eq!(get("SHELL"), prefix.join("bin/sh").to_string_lossy(), "no bash: sh");
        let _ = std::fs::remove_dir_all(prefix.parent().unwrap());
    }

    #[test]
    fn a_newer_system_adds_what_was_missing_and_changes_nothing() {
        let prefix = folder("newer");
        let mut link = |_: &Path, at: &Path| std::fs::write(at, "link");
        install(zip_of(&[("bin/sh", "1"), ("etc/profile", "mine")]), &prefix, &mut link).unwrap();
        assert!(!is_from(&prefix, "2"));
        let newer =
            [("bin/sh", "2"), ("bin/proot", "p"), ("etc/profile", "new"), ("lib/a/b", "x"), (SYMLINKS, "sh←bin/ash")];
        assert_eq!(add_missing(zip_of(&newer), &prefix, &mut link).unwrap(), 3, "proot, ash and lib");
        set_from(&prefix, "2");
        assert!(is_from(&prefix, "2"));
        let read = |p: &str| std::fs::read_to_string(prefix.join(p)).unwrap();
        assert_eq!([read("bin/sh"), read("etc/profile"), read("lib/a/b"), read("bin/ash")], ["1", "mine", "x", "link"]);
        assert!(!prefix.with_file_name("usr-staging").exists());
        let _ = std::fs::remove_dir_all(prefix.parent().unwrap());
    }

    #[test]
    fn a_path_out_of_the_folder_is_refused_and_nothing_is_left() {
        let prefix = folder("bad");
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::write(prefix.join("bin/sh"), "old").unwrap();
        for bad in
            [vec![("../evil", "x")], vec![("bin/sh", "x"), (SYMLINKS, "x←../../evil")], vec![(SYMLINKS, "no arrow")]]
        {
            let err = install(zip_of(&bad), &prefix, &mut |_, _| Ok(())).unwrap_err();
            assert!(err.contains("leads out") || err.contains("has no ←"), "{err}");
            assert_eq!(std::fs::read_to_string(prefix.join("bin/sh")).unwrap(), "old", "the system before stays");
        }
        assert!(install(Cursor::new(b"not a zip".to_vec()), &prefix, &mut |_, _| Ok(())).is_err());
        let _ = std::fs::remove_dir_all(prefix.parent().unwrap());
    }
}
