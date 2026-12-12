//! Pictures a Markdown document names on the web. One is fetched only when the user asks for
//! it, by the system's `curl`, and kept in the config folder, so it's fetched once.

use std::path::{Path, PathBuf};

use crate::extensions::plugin::registry::sha256_hex;
use crate::language::lsp::{discovery, servers};

/// Larger pictures aren't fetched.
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// Pictures kept; the oldest go first.
const MAX_KEPT: usize = 200;

/// The host an `http(s)` address contacts, or `None` when the address can't be trusted to
/// mean what it seems to (or isn't of the web).
pub fn host(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let start = ["https://", "http://"].iter().find(|s| lower.starts_with(**s))?.len();
    // Programs disagree on what these mean.
    if url.chars().any(|c| c == '\\' || c.is_whitespace() || c.is_control()) {
        return None;
    }
    let authority = url[start..].split(['/', '?', '#']).next().unwrap_or("");
    // `https://good.example@other.example/` goes to other.example.
    let host = authority.rsplit('@').next().unwrap_or("");
    (!host.is_empty() && !host.starts_with(':')).then(|| host.to_ascii_lowercase())
}

fn folder() -> Option<PathBuf> {
    crate::settings::config_dir().map(|d| d.join("pictures"))
}

const KINDS: &[&str] = &["png", "jpg", "gif", "webp", "bmp", "ico", "tiff", "svg"];

/// What kind of picture a file's bytes are.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n") {
        Some("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if bytes.starts_with(b"BM") {
        Some("bmp")
    } else if bytes.starts_with(b"\0\0\x01\0") {
        Some("ico")
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some("tiff")
    } else {
        let start = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
        let page = start.contains("<!doctype html") || start.contains("<html");
        (start.contains("<svg") && !page).then_some("svg")
    }
}

fn kept_in(folder: &Path, url: &str) -> Option<PathBuf> {
    let name = sha256_hex(url.as_bytes());
    KINDS.iter().map(|k| folder.join(format!("{name}.{k}"))).find(|p| p.is_file())
}

/// The picture at `url`, if it was fetched before. Contacts nothing.
pub fn kept(url: &str) -> Option<PathBuf> {
    kept_in(&folder()?, url)
}

/// What `curl` is asked to do.
fn arguments(url: &str) -> Vec<String> {
    let secure = url.to_ascii_lowercase().starts_with("https://");
    let protocols = if secure { "=https" } else { "=http,https" };
    let max = MAX_BYTES.to_string();
    // `-q` first: no settings of the user's that could send more than the request.
    ["-q", "--silent", "--show-error", "--fail", "--location", "--max-redirs", "5", "--globoff", "--proto", protocols]
        .iter()
        .chain(&["--proto-redir", protocols, "--max-time", "60", "--max-filesize", max.as_str()])
        .map(|s| (*s).to_owned())
        .collect()
}

/// Fetches the picture at `url`. Only call this when the user asked for it.
pub fn fetch(url: &str) -> Result<PathBuf, String> {
    host(url).ok_or(crate::t!("not a web address this can fetch"))?;
    let folder = folder().ok_or(crate::t!("no config folder"))?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let name = sha256_hex(url.as_bytes());
    let part = folder.join(format!("{name}.part"));
    let mut curl = discovery::quiet_command(&servers::system_tool("curl"));
    curl.args(arguments(url)).arg("--output").arg(&part).arg(url);
    let done = curl.output().map_err(|e| crate::t!("Couldn't start curl: {e}", e = e))?;
    let result = if done.status.success() {
        keep(&folder, &part, &name)
    } else {
        let why = String::from_utf8_lossy(&done.stderr).trim().to_owned();
        Err(if why.is_empty() { format!("curl stopped ({})", done.status) } else { why })
    };
    let _ = std::fs::remove_file(&part);
    result
}

/// Keeps what was fetched, if it's a picture.
fn keep(folder: &Path, part: &Path, name: &str) -> Result<PathBuf, String> {
    let size = std::fs::metadata(part).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err(crate::t!("too large to show").to_owned());
    }
    let bytes = std::fs::read(part).map_err(|e| e.to_string())?;
    let kind = kind(&bytes).ok_or(crate::t!("what's at that address isn't a picture"))?;
    let path = folder.join(format!("{name}.{kind}"));
    std::fs::rename(part, &path).map_err(|e| e.to_string())?;
    prune(folder, &path, MAX_KEPT);
    Ok(path)
}

/// Removes the oldest pictures past `most`, never `new`.
fn prune(folder: &Path, new: &Path, most: usize) {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path() != new)
        .filter(|e| e.path().extension().is_some_and(|x| KINDS.iter().any(|k| x == *k)))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort();
    let extra = (files.len() + 1).saturating_sub(most);
    for (_, path) in files.into_iter().take(extra) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_the_one_contacted() {
        assert_eq!(host("https://Example.com/a.png?x=1").as_deref(), Some("example.com"));
        assert_eq!(host("http://example.com:8080#x").as_deref(), Some("example.com:8080"));
        assert_eq!(host("https://good.example@evil.example/a").as_deref(), Some("evil.example"));
        for odd in [
            "https://good.example\\@evil.example/",
            "https://a b/",
            "https://a\n/",
            "https:///x",
            "file:///C:/a.png",
            "ftp://a/b.png",
            "-o/x",
            "https://",
            "https://:80/",
        ] {
            assert_eq!(host(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_secure_address_is_never_followed_to_an_insecure_one() {
        let joined = |url| arguments(url).join(" ");
        assert!(joined("HTTPS://x/").contains("--proto-redir =https --"), "{}", joined("HTTPS://x/"));
        assert!(joined("http://x/").contains("--proto =http,https"));
        assert!(joined("https://x/").starts_with("-q "));
    }

    #[test]
    fn only_pictures_are_kept_and_the_oldest_go() {
        let dir = std::env::temp_dir().join(format!("coiman-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let url = "https://example.com/a";
        let name = sha256_hex(url.as_bytes());
        let part = dir.join("x.part");
        std::fs::write(&part, "<!DOCTYPE html><html><svg></svg></html>").unwrap();
        assert!(keep(&dir, &part, &name).is_err());
        assert_eq!(kept_in(&dir, url), None);
        std::fs::write(&part, "<?xml version='1.0'?><svg></svg>").unwrap();
        let path = keep(&dir, &part, &name).unwrap();
        assert_eq!(kept_in(&dir, url), Some(path.clone()));
        assert!(path.extension().is_some_and(|e| e == "svg"));
        for i in 0..4 {
            std::fs::write(dir.join(format!("{i}.png")), "x").unwrap();
        }
        std::fs::write(dir.join("mine.txt"), "x").unwrap();
        prune(&dir, &path, 3);
        let left = std::fs::read_dir(&dir).unwrap().count();
        assert!(path.exists() && dir.join("mine.txt").exists());
        assert_eq!(left, 4);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(kind(b"\x89PNG\r\n\x1a\n"), Some("png"));
        assert_eq!(kind(b"MZ"), None);
    }
}
