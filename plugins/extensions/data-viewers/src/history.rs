//! The pictures plotting code saved, as the extension keeps them: where, when, how large; and
//! reading a picture's own size. No host calls: tested on its own.

/// Pictures kept in one project's list, and projects kept.
pub const MAX_PLOTS: usize = 400;
const MAX_PROJECTS: usize = 40;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Plot {
    pub id: u64,
    /// Relative to the open folder.
    pub path: String,
    pub size: u64,
    /// Milliseconds since 1970.
    pub modified: u64,
    /// In pixels or points; 0 when not known.
    pub width: u32,
    pub height: u32,
    /// Its text is kept too (an SVG), so it can still be shown once another takes its place.
    pub kept: bool,
    /// Not listed: shown again only if saved again.
    pub forgotten: bool,
    /// The file still holds this one.
    pub current: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Project {
    pub root: String,
    /// Only this folder ("" for the whole project).
    pub folder: String,
    pub next: u64,
    pub plots: Vec<Plot>,
}

/// A picture found in the project.
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub path: String,
    pub size: u64,
    pub modified: u64,
}

impl Project {
    /// Takes in what was found: the new ones' ids. `all` when every place a picture could be in
    /// was looked at, so one that wasn't found is gone.
    pub fn merge(&mut self, found: &[Found], all: bool) -> Vec<u64> {
        let inside = |p: &str, f: &str| f.is_empty() || p.strip_prefix(f).is_some_and(|r| r.starts_with('/'));
        for p in &mut self.plots {
            if all && inside(&p.path, &self.folder) {
                p.current = false;
            }
        }
        let mut fresh = Vec::new();
        for f in found {
            // The file holds this one now, and no other.
            self.plots.iter_mut().filter(|p| p.path == f.path).for_each(|p| p.current = false);
            let same = |p: &&mut Plot| p.path == f.path && p.modified == f.modified && p.size == f.size;
            if let Some(p) = self.plots.iter_mut().find(same) {
                p.current = true;
                continue;
            }
            self.next += 1;
            fresh.push(self.next);
            self.plots.push(Plot {
                id: self.next,
                path: f.path.clone(),
                size: f.size,
                modified: f.modified,
                current: true,
                ..Plot::default()
            });
        }
        self.plots.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
        // One that is gone and wasn't kept has nothing left to forget.
        self.plots.retain(|p| p.current || !p.forgotten);
        self.plots.truncate(MAX_PLOTS);
        fresh.retain(|id| self.plots.iter().any(|p| p.id == *id));
        fresh
    }

    pub fn plot(&self, id: u64) -> Option<&Plot> {
        self.plots.iter().find(|p| p.id == id)
    }

    /// Newest first, without those forgotten, in the folder chosen.
    pub fn listed(&self) -> Vec<&Plot> {
        let inside =
            |p: &str| self.folder.is_empty() || p.strip_prefix(&self.folder).is_some_and(|r| r.starts_with('/'));
        self.plots.iter().filter(|p| !p.forgotten && inside(&p.path)).collect()
    }
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

/// Every project's list as text, the one at the end last used.
pub fn write(all: &[Project]) -> String {
    let mut out = String::new();
    for p in &all[all.len().saturating_sub(MAX_PROJECTS)..] {
        out.push_str(&format!("project\t{}\t{}\t{}\n", clean(&p.root), clean(&p.folder), p.next));
        for x in &p.plots {
            out.push_str(&format!(
                "plot\t{}\t{}\t{}\t{}\t{}\t{}\t{}{}{}\n",
                x.id,
                clean(&x.path),
                x.size,
                x.modified,
                x.width,
                x.height,
                if x.kept { "k" } else { "" },
                if x.forgotten { "f" } else { "" },
                if x.current { "c" } else { "" },
            ));
        }
    }
    out
}

pub fn read(text: &str) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.as_slice() {
            ["project", root, folder, next] if out.len() < MAX_PROJECTS => out.push(Project {
                root: (*root).to_owned(),
                folder: (*folder).to_owned(),
                next: next.parse().unwrap_or(0),
                plots: vec![],
            }),
            ["plot", id, path, size, modified, width, height, flags] => {
                if let Some(p) = out.last_mut().filter(|p| p.plots.len() < MAX_PLOTS)
                    && let (Ok(id), Ok(size), Ok(modified)) = (id.parse(), size.parse(), modified.parse())
                {
                    p.next = p.next.max(id);
                    p.plots.push(Plot {
                        id,
                        path: (*path).to_owned(),
                        size,
                        modified,
                        width: width.parse().unwrap_or(0),
                        height: height.parse().unwrap_or(0),
                        kept: flags.contains('k'),
                        forgotten: flags.contains('f'),
                        current: flags.contains('c'),
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// A PNG's size, from its first bytes.
pub fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") || b.get(12..16) != Some(b"IHDR") {
        return None;
    }
    let n = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?));
    Some((n(16)?, n(20)?))
}

/// An SVG's size in points, from its `width` and `height` (or its `viewBox`).
pub fn svg_size(text: &str) -> Option<(u32, u32)> {
    let at = text.find("<svg")?;
    let tag = &text[at..at + text[at..].find('>')?];
    let attribute = |name: &str| {
        let at = tag.find(&format!(" {name}=")).or_else(|| tag.find(&format!("\n{name}=")))? + name.len() + 2;
        let rest = tag.get(at..)?;
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        rest[1..].split(quote).next()
    };
    let length = |s: &str| {
        let digits = s.bytes().take_while(|c| c.is_ascii_digit() || *c == b'.').count();
        let x: f64 = s[..digits].parse().ok()?;
        // Matplotlib writes points; the picture is the same shape whatever the unit.
        (!s.ends_with('%') && (1.0..1e6).contains(&x)).then_some(x as u32)
    };
    if let (Some(w), Some(h)) = (attribute("width").and_then(length), attribute("height").and_then(length)) {
        return Some((w, h));
    }
    let parts: Vec<&str> = attribute("viewBox")?.split([' ', ',']).filter(|s| !s.is_empty()).collect();
    Some((length(parts.get(2)?)?, length(parts.get(3)?)?))
}

/// A path as a Markdown picture's address: every character that could mean something there is
/// written as its code.
pub fn address(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Where the Markdown preview finds a file outside the open folder: a drive's path as it is,
/// another as a way up from the open folder (it reads `/x` as starting there).
pub fn outside_address(root: &str, path: &str) -> String {
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("//?/").unwrap_or(&path);
    if path.as_bytes().get(1) == Some(&b':') {
        return address(path);
    }
    let up = root.split('/').filter(|s| !s.is_empty()).count();
    address(&format!("/{}{}", "../".repeat(up), path.trim_start_matches('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(path: &str, size: u64, modified: u64) -> Found {
        Found { path: path.into(), size, modified }
    }

    #[test]
    fn merging() {
        let mut p = Project::default();
        assert_eq!(p.merge(&[found("a.png", 1, 10), found("b.svg", 2, 20)], true), [1, 2]);
        assert_eq!(p.listed().iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), ["b.svg", "a.png"]);
        // Saved again: both are listed, one of them current.
        assert_eq!(p.merge(&[found("a.png", 1, 30), found("b.svg", 2, 20)], true), [3]);
        assert_eq!(
            p.listed().iter().map(|p| (p.id, p.current)).collect::<Vec<_>>(),
            [(3, true), (2, true), (1, false)]
        );
        // Forgotten: not listed, and not found anew.
        p.plots[1].forgotten = true;
        assert!(p.merge(&[found("a.png", 1, 30), found("b.svg", 2, 20)], true).is_empty());
        assert_eq!(p.listed().len(), 2);
        assert_eq!(p.merge(&[found("b.svg", 9, 40)], true), [4]);
        assert!(p.plot(2).is_none(), "forgotten and replaced");
        // Another folder: what is elsewhere stays as it was.
        p.folder = "out".into();
        assert_eq!(p.merge(&[found("out/c.png", 1, 50)], true), [5]);
        assert_eq!(p.listed().len(), 1);
        assert!(p.plot(4).is_some_and(|p| p.current));
        let many: Vec<Found> = (0..MAX_PLOTS as u64 + 50).map(|i| found(&format!("out/{i}.png"), 1, 100 + i)).collect();
        // A look cut short says nothing of what it didn't reach.
        assert!(p.merge(&[], false).is_empty());
        assert!(p.plot(5).is_some_and(|p| p.current));
        assert_eq!(p.merge(&many, true).len(), MAX_PLOTS);
        assert_eq!(p.plots.len(), MAX_PLOTS);
    }

    #[test]
    fn kept_as_text() {
        let mut p = Project { root: "C:/x y".into(), folder: "out".into(), ..Project::default() };
        p.merge(&[found("out/a\tb.png", 1, 10), found("out/ç.svg", 5, 9)], true);
        p.plots[0].kept = true;
        p.plots[1].forgotten = true;
        p.plots[1].width = 640;
        let back = read(&write(&[Project::default(), p.clone()]));
        p.plots[0].path = "out/a b.png".into();
        assert_eq!(back[1], p);
        assert!(read("plot\t1\nnonsense\nproject\tx").is_empty());
        assert_eq!(read("project\tx\t\tnot\nplot\tq\ta\t1\t1\t1\t1\t\n")[0].plots.len(), 0);
    }

    #[test]
    fn sizes() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&640u32.to_be_bytes());
        assert_eq!(png_size(&png), None);
        png.extend_from_slice(&480u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((640, 480)));
        assert_eq!(png_size(b"GIF89a"), None);
        assert_eq!(svg_size("<?xml?><svg width=\"460.8pt\" height='345pt' viewBox=\"0 0 1 1\">"), Some((460, 345)));
        assert_eq!(svg_size("<svg viewBox=\"0 0 20, 10\" stroke-width=\"3\">"), Some((20, 10)));
        assert_eq!(svg_size("<svg width=\"100%\" height=\"é\">"), None);
        assert_eq!(svg_size("<svg width="), None);
        assert_eq!(svg_size("<svg width=>"), None);
    }

    #[test]
    fn addresses() {
        assert_eq!(address("a b/é(1).png"), "a%20b/%C3%A9%281%29.png");
        assert_eq!(outside_address("C:\\p", "C:\\Users\\x\\a.svg"), "C%3A/Users/x/a.svg");
        assert_eq!(outside_address("C:\\p", "\\\\?\\C:\\a.svg"), "C%3A/a.svg");
        assert_eq!(outside_address("/home/u/p", "/home/u/.config/a.svg"), "/../../../home/u/.config/a.svg");
    }
}
