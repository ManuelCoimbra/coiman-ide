//! The oldest versions still worth targeting, in one place. Update the numbers and `CHECKED`
//! together when a version reaches its end of life.

/// When the table below was last checked against the projects' own release pages.
pub const CHECKED: &str = "2026-11-28";

/// The oldest Rust edition not flagged.
pub const RUST_EDITION: u32 = 2021;
/// The oldest Python (major, minor) that still gets security fixes.
pub const PYTHON: (u32, u32) = (3, 11);
/// The oldest Node.js major line still maintained.
pub const NODE: u32 = 22;
/// The oldest Java release not flagged as a source or target.
pub const JAVA: u32 = 11;

/// The table as the panel shows it: what, the oldest not flagged, and why.
pub const TABLE: [(&str, &str, &str); 4] = [
    ("Rust edition", "2021", "2015 and 2018 miss the newer language rules; 2024 is the newest edition"),
    ("Python", "3.11", "3.10 and older get no more security fixes (3.10 ended in October 2026)"),
    ("Node.js", "22", "20 and older get no more fixes (20 ended in April 2026)"),
    ("Java", "11", "8 and older lack the module system, var and newer APIs many libraries now need"),
];

/// The first `major.minor` in a version text ("^3.8.1" gives (3, 8), "18" gives (18, 0)).
pub fn first_version(s: &str) -> Option<(u32, u32)> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let rest = &s[start..];
    let mut parts = rest.split(|c: char| !c.is_ascii_digit());
    let major = parts.next()?.parse().ok()?;
    // Only a dot (or an underscore, as in VERSION_1_8) joins a minor number.
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let minor = if after.starts_with('.') || after.starts_with('_') {
        after[1..].split(|c: char| !c.is_ascii_digit()).next().and_then(|m| m.parse().ok()).unwrap_or(0)
    } else {
        0
    };
    Some((major, minor))
}

/// The lowest version a requirement allows (`>=3.8`, `^16 || ^18`, `~=3.9`, `3.7.*`), if it
/// says one; requirements with only an upper bound say none.
pub fn lowest_allowed(spec: &str) -> Option<(u32, u32)> {
    let mut lowest: Option<(u32, u32)> = None;
    for alt in spec.split("||") {
        // In one alternative, every clause must hold: the highest lower bound counts.
        let mut floor: Option<(u32, u32)> = None;
        for clause in alt.split([',', ' ']).map(str::trim).filter(|c| !c.is_empty()) {
            if clause.starts_with('<') || clause.starts_with("!=") {
                continue;
            }
            if let Some(v) = first_version(clause) {
                floor = Some(floor.map_or(v, |f| f.max(v)));
            }
        }
        if let Some(f) = floor {
            lowest = Some(lowest.map_or(f, |l| l.min(f)));
        }
    }
    lowest
}

/// A Java version as build files write it: "1.8" and "8" are both 8.
pub fn java(s: &str) -> Option<u32> {
    let (major, minor) = first_version(s)?;
    let v = if major == 1 { minor } else { major };
    (1..=40).contains(&v).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(first_version("^3.8.1"), Some((3, 8)));
        assert_eq!(first_version(">= 18"), Some((18, 0)));
        assert_eq!(first_version("VERSION_1_8"), Some((1, 8)));
        assert_eq!(first_version("none"), None);
    }

    #[test]
    fn lowest() {
        assert_eq!(lowest_allowed(">=3.8"), Some((3, 8)));
        assert_eq!(lowest_allowed(">=3.8,<4"), Some((3, 8)));
        assert_eq!(lowest_allowed("<4"), None);
        assert_eq!(lowest_allowed("^16 || ^18"), Some((16, 0)));
        assert_eq!(lowest_allowed(">=14.0.0 <21"), Some((14, 0)));
        assert_eq!(lowest_allowed("~=3.9"), Some((3, 9)));
        assert_eq!(lowest_allowed("3.7.*"), Some((3, 7)));
        assert_eq!(lowest_allowed("!=3.9.1, >=3.11"), Some((3, 11)));
    }

    #[test]
    fn java_versions() {
        assert_eq!(java("1.8"), Some(8));
        assert_eq!(java("8"), Some(8));
        assert_eq!(java("17"), Some(17));
        assert_eq!(java("VERSION_1_7"), Some(7));
        assert_eq!(java("${java.version}"), None);
    }

    #[test]
    fn table_matches_numbers() {
        assert_eq!(TABLE[0].1, RUST_EDITION.to_string());
        assert_eq!(TABLE[1].1, format!("{}.{}", PYTHON.0, PYTHON.1));
        assert_eq!(TABLE[2].1, NODE.to_string());
        assert_eq!(TABLE[3].1, JAVA.to_string());
    }
}
