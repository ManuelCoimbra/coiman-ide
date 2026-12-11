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
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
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
    let _ = std::fs::remove_dir_all(prefix);
    std::fs::rename(&staging, prefix).map_err(|e| format!("{}: {e}", prefix.display()))?;
    Ok(done)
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

/// The variables a shell of the system needs: where it is, its programs first, its own place
/// for temporary files.
pub fn environment(prefix: &Path, home: &Path) -> Vec<(String, String)> {
    let p = |s: &Path| s.to_string_lossy().into_owned();
    let system_path = std::env::var("PATH").unwrap_or_else(|_| "/system/bin".to_owned());
    let shell = if prefix.join("bin/bash").exists() { prefix.join("bin/bash") } else { prefix.join("bin/sh") };
    vec![
        ("PREFIX".to_owned(), p(prefix)),
        ("HOME".to_owned(), p(home)),
        ("SHELL".to_owned(), p(&shell)),
        ("PATH".to_owned(), format!("{}:{system_path}", p(&prefix.join("bin")))),
        ("TMPDIR".to_owned(), p(&prefix.join("tmp"))),
        ("LANG".to_owned(), "en_US.UTF-8".to_owned()),
        ("TERM".to_owned(), "xterm-256color".to_owned()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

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
        assert!(get("PATH").starts_with(&prefix.join("bin").to_string_lossy().into_owned()), "its programs first");
        assert_eq!(get("SHELL"), prefix.join("bin/sh").to_string_lossy(), "no bash: sh");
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
