//! What git says about the repository: `git status --porcelain=v2 --branch` and the last
//! commit from `git log -1`.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The branch checked out; None when the HEAD is detached.
    pub branch: Option<String>,
    /// The commit checked out (short), when known.
    pub commit: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// Changed files, staged or not.
    pub changed: usize,
    pub untracked: usize,
    /// Files with merge conflicts.
    pub conflicts: usize,
}

pub fn parse_status(out: &str) -> Status {
    let mut s = Status::default();
    for line in out.lines() {
        if let Some(h) = line.strip_prefix("# branch.head ") {
            s.branch = (h != "(detached)").then(|| h.to_owned());
        } else if let Some(o) = line.strip_prefix("# branch.oid ") {
            s.commit = if o == "(initial)" { String::new() } else { o.chars().take(8).collect() };
        } else if let Some(u) = line.strip_prefix("# branch.upstream ") {
            s.upstream = Some(u.to_owned());
        } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
            for part in ab.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    s.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    s.behind = n.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            s.changed += 1;
        } else if line.starts_with("u ") {
            s.conflicts += 1;
        } else if line.starts_with("? ") {
            s.untracked += 1;
        }
    }
    s
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub subject: String,
    pub author: String,
    /// Seconds since 1970.
    pub time: i64,
}

/// The arguments of the `git log` this reads.
pub const LOG_ARGS: [&str; 3] = ["log", "-1", "--format=%h%x00%s%x00%an%x00%ct"];

pub fn parse_log(out: &str) -> Option<Commit> {
    let mut p = out.trim_end_matches(['\n', '\r']).split('\0');
    let hash = p.next()?.trim().to_owned();
    if hash.is_empty() {
        return None;
    }
    Some(Commit {
        hash,
        subject: p.next()?.to_owned(),
        author: p.next()?.to_owned(),
        time: p.next()?.trim().parse().ok()?,
    })
}

/// A date (YYYY-MM-DD) from seconds since 1970, moved by `offset` minutes.
pub fn date(t: i64, offset_minutes: i32) -> String {
    let t = t + i64::from(offset_minutes) * 60;
    // Civil from days (Howard Hinnant's algorithm).
    let z = t.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// How long ago, in words: "3 days ago".
pub fn ago(then: i64, now: i64) -> String {
    let s = (now - then).max(0);
    let (n, unit) = match s {
        0..60 => return "just now".into(),
        60..3600 => (s / 60, "minute"),
        3600..86_400 => (s / 3600, "hour"),
        86_400..2_592_000 => (s / 86_400, "day"),
        2_592_000..31_536_000 => (s / 2_592_000, "month"),
        _ => (s / 31_536_000, "year"),
    };
    if n == 1 { format!("1 {unit} ago") } else { format!("{n} {unit}s ago") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_on_a_branch() {
        let out = "# branch.oid 1234567890abcdef\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b src/a.rs\n2 R. N... 100644 100644 100644 a b R100 new.rs\told.rs\nu UU N... 1 2 3 4 a b c conflict.rs\n? notes.txt\n? tmp/\n";
        let s = parse_status(out);
        assert_eq!(
            s,
            Status {
                branch: Some("main".into()),
                commit: "12345678".into(),
                upstream: Some("origin/main".into()),
                ahead: 2,
                behind: 1,
                changed: 2,
                untracked: 2,
                conflicts: 1,
            }
        );
    }

    #[test]
    fn status_detached_and_new() {
        let s = parse_status("# branch.oid (initial)\n# branch.head (detached)\n");
        assert_eq!(s.branch, None);
        assert_eq!(s.commit, "");
        assert_eq!(s.upstream, None);
    }

    #[test]
    fn last_commit() {
        let c = parse_log("abc1234\0Fix the thing\0Test\x001700000000\n").unwrap();
        assert_eq!(
            c,
            Commit {
                hash: "abc1234".into(),
                subject: "Fix the thing".into(),
                author: "Test".into(),
                time: 1_700_000_000
            }
        );
        assert_eq!(parse_log(""), None);
    }

    #[test]
    fn dates() {
        assert_eq!(date(0, 0), "1970-01-01");
        assert_eq!(date(1_700_000_000, 0), "2023-11-14");
        assert_eq!(date(1_700_000_000, 12 * 60), "2023-11-15");
        assert_eq!(ago(100, 110), "just now");
        assert_eq!(ago(0, 7200), "2 hours ago");
        assert_eq!(ago(0, 86_400), "1 day ago");
        assert_eq!(ago(0, 400 * 86_400), "1 year ago");
    }
}
