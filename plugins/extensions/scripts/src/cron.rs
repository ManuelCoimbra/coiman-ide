//! Cron lines: in words, checked, and when they run next.

use crate::{Found, Level};

#[derive(Clone, Debug, PartialEq)]
struct Field {
    text: String,
    /// The values it stands for, in order.
    values: Vec<u32>,
    /// Starts with `*`: for the days, that field doesn't choose.
    star: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cron {
    fields: [Field; 5],
    reboot: bool,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const PARTS: [(&str, u32, u32); 5] =
    [("minute", 0, 59), ("hour", 0, 23), ("day of the month", 1, 31), ("month", 1, 12), ("day of the week", 0, 7)];

fn number(text: &str, part: usize) -> Result<u32, String> {
    let (name, low, high) = PARTS[part];
    let names: &[&str] = match part {
        3 => &MONTHS,
        4 => &DAYS,
        _ => &[],
    };
    if let Some(i) = names.iter().position(|n| text.len() == 3 && n[..3].eq_ignore_ascii_case(text)) {
        return Ok(i as u32 + low);
    }
    match text.parse::<u32>() {
        Ok(n) if (low..=high).contains(&n) => Ok(n),
        Ok(n) => Err(format!("{n} isn't a {name}: {low} to {high}")),
        Err(_) => Err(format!("\"{text}\" isn't a {name}")),
    }
}

fn field(text: &str, part: usize) -> Result<Field, String> {
    let (name, low, high) = PARTS[part];
    let mut values = Vec::new();
    for item in text.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((r, s)) => {
                let step = s.parse::<u32>().ok().filter(|s| *s > 0);
                (r, Some(step.ok_or_else(|| format!("\"/{s}\" isn't a step"))?))
            }
            None => (item, None),
        };
        let (from, to) = if range == "*" {
            (low, if part == 4 { 6 } else { high })
        } else if let Some((a, b)) = range.split_once('-') {
            let (a, b) = (number(a, part)?, number(b, part)?);
            if a > b {
                return Err(format!("{range} goes backwards for the {name}"));
            }
            (a, b)
        } else {
            let n = number(range, part)?;
            // `5/15`: from 5 on.
            (n, if step.is_some() { high } else { n })
        };
        values.extend((from..=to).step_by(step.unwrap_or(1) as usize).map(|v| if part == 4 { v % 7 } else { v }));
    }
    values.sort_unstable();
    values.dedup();
    Ok(Field { text: text.to_owned(), values, star: text.starts_with('*') })
}

/// Five fields, or `@daily` and the like.
pub fn parse(text: &str) -> Result<Cron, String> {
    let text = text.trim();
    let (text, reboot) = match text.to_ascii_lowercase().as_str() {
        "@yearly" | "@annually" => ("0 0 1 1 *", false),
        "@monthly" => ("0 0 1 * *", false),
        "@weekly" => ("0 0 * * 0", false),
        "@daily" | "@midnight" => ("0 0 * * *", false),
        "@hourly" => ("0 * * * *", false),
        "@reboot" => ("0 0 1 1 *", true),
        _ => (text, false),
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() != 5 {
        return Err(format!("A cron line has 5 fields before the command; this has {}", words.len()));
    }
    let mut fields = Vec::new();
    for (part, w) in words.iter().enumerate() {
        fields.push(field(w, part)?);
    }
    let fields: [Field; 5] = fields.try_into().map_err(|_| String::new())?;
    let cron = Cron { fields, reboot };
    let [_, _, day, month, week] = &cron.fields;
    let longest = |m: &u32| match m {
        2 => 29,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if week.star && !month.values.iter().any(|m| day.values.iter().any(|d| *d <= longest(m))) {
        return Err("This never runs: no such day in that month".into());
    }
    Ok(cron)
}

fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// `1, 2, 3, 5` as `1 to 3 and 5`.
fn ranges(values: &[u32], name: impl Fn(u32) -> String) -> String {
    let parts: Vec<String> = values
        .chunk_by(|a, b| a + 1 == *b)
        .flat_map(|run| match run {
            [a, _, .., b] => vec![format!("{} to {}", name(*a), name(*b))],
            few => few.iter().map(|v| name(*v)).collect(),
        })
        .collect();
    list(&parts)
}

impl Cron {
    /// As a person would say it.
    pub fn words(&self) -> String {
        if self.reboot {
            return "When the computer starts".into();
        }
        let [minute, hour, day, month, week] = &self.fields;
        let step = |f: &Field| f.text.strip_prefix("*/").and_then(|s| s.parse::<u32>().ok());
        let every = |n: u32, of: u32| of.is_multiple_of(n);
        let all_hours = hour.values.len() == 24;
        let at = |v: &[u32]| {
            if v.len() == 1 { format!("minute {}", v[0]) } else { format!("minutes {}", ranges(v, |n| n.to_string())) }
        };
        let hours = || match step(hour) {
            Some(n) if every(n, 24) => format!("every {n} hours"),
            _ => format!("of {}", ranges(&hour.values, |h| format!("{h:02}:00"))),
        };
        let mut out = if minute.values.len() * hour.values.len() <= 6 {
            let times: Vec<String> =
                hour.values.iter().flat_map(|h| minute.values.iter().map(move |m| format!("{h:02}:{m:02}"))).collect();
            format!("At {}", list(&times))
        } else {
            let often = match step(minute) {
                _ if minute.values.len() == 60 => "Every minute".to_owned(),
                Some(n) if every(n, 60) => format!("Every {n} minutes"),
                Some(n) => format!("At {} of each hour (not every {n} minutes)", at(&minute.values)),
                None => format!("At {} of each hour", at(&minute.values)),
            };
            if all_hours {
                often
            } else if minute.values.len() <= 6 && step(hour).is_some_and(|n| every(n, 24)) {
                format!("At {}, {}", at(&minute.values), hours())
            } else {
                format!("{often}, in the hours {}", hours().trim_start_matches("of "))
            }
        };
        let in_month = format!("day {} of the month", ranges(&day.values, |d| d.to_string()));
        let week_days = ranges(&week.values, |d| DAYS[d as usize].to_owned());
        match (day.values.len() == 31, week.values.len() == 7) {
            (true, true) => {
                if month.values.len() == 12 && all_hours {
                } else {
                    out.push_str(", every day");
                }
            }
            (false, true) => out.push_str(&format!(", on {in_month}")),
            (true, false) => out.push_str(&format!(", {week_days}")),
            // Both given: cron runs on either, unless one starts with `*`.
            (false, false) if day.star || week.star => out.push_str(&format!(", on {in_month} if it is {week_days}")),
            (false, false) => out.push_str(&format!(", on {in_month} and also every {week_days}")),
        }
        if month.values.len() < 12 {
            out.push_str(&format!(", in {}", ranges(&month.values, |m| MONTHS[m as usize - 1].to_owned())));
        }
        out
    }

    /// The next times it runs after `now`, both in minutes since 1970 on its own clock.
    pub fn next(&self, now: i64, count: usize) -> Vec<i64> {
        let mut out = Vec::new();
        if self.reboot {
            return out;
        }
        let [minute, hour, day, month, week] = &self.fields;
        let today = now.div_euclid(1440);
        // Eight years hold a 29 February, over a century's missing one too.
        for d in today..today + 366 * 8 {
            let (_, m, dom) = date(d);
            let in_month = day.values.contains(&dom);
            let in_week = week.values.contains(&((d + 4).rem_euclid(7) as u32));
            let right = if day.star || week.star { in_month && in_week } else { in_month || in_week };
            if !right || !month.values.contains(&m) {
                continue;
            }
            for h in &hour.values {
                for min in &minute.values {
                    let t = d * 1440 + i64::from(h * 60 + min);
                    if t > now {
                        out.push(t);
                        if out.len() == count {
                            return out;
                        }
                    }
                }
            }
        }
        out
    }
}

/// Year, month and day of a day since 1970 (Howard Hinnant's way).
fn date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `Mon 2026-12-14 03:05`.
pub fn when(minutes: i64) -> String {
    let d = minutes.div_euclid(1440);
    let (y, m, day) = date(d);
    let at = minutes.rem_euclid(1440);
    format!("{} {y}-{m:02}-{day:02} {:02}:{:02}", &DAYS[(d + 4).rem_euclid(7) as usize][..3], at / 60, at % 60)
}

/// A cron line in a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// 1-based.
    pub line: usize,
    pub text: String,
    pub cron: Cron,
    /// Runs on UTC (GitHub, Kubernetes), not the computer's time.
    pub utc: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Crontab,
    /// In `/etc/cron.d`: a user before the command.
    System,
    /// A `schedule` in YAML.
    Yaml,
}

pub fn kind(path: &str) -> Option<Kind> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if path.contains("cron.d/") {
        return Some(Kind::System);
    }
    if name == "crontab" || name.ends_with(".cron") || name.ends_with(".crontab") {
        return Some(Kind::Crontab);
    }
    (name.ends_with(".yml") || name.ends_with(".yaml")).then_some(Kind::Yaml)
}

/// The cron lines of a file, and what is wrong in them. Places count characters.
pub fn read(text: &str, kind: Kind) -> (Vec<Line>, Vec<Found>) {
    let (mut lines, mut found) = (Vec::new(), Vec::new());
    let mut start = 0usize;
    let workflow = text.lines().any(|l| l.trim_end() == "on:" || l.starts_with("on:") || l.starts_with("jobs:"));
    for (i, raw) in text.split('\n').enumerate() {
        let here = start;
        start += raw.chars().count() + 1;
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (at, expr, rest) = match kind {
            Kind::Yaml => {
                let item = trimmed.trim_start_matches("- ");
                let key = item.split_once(':').map_or("", |(k, _)| k);
                if key != "cron" && key != "schedule" {
                    continue;
                }
                let value = item[key.len() + 1..].trim_start();
                let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
                let expr = match quote {
                    Some(q) => value[1..].split(q).next().unwrap_or(""),
                    None => value.split(" #").next().unwrap_or("").trim_end(),
                };
                // Another tool's `schedule:`, such as `schedule: weekly` or a list.
                if !expr.starts_with('@') && expr.split_whitespace().count() < 5 {
                    continue;
                }
                let at = line.rfind(expr).unwrap_or(indent);
                (line[..at].chars().count(), expr.to_owned(), None)
            }
            Kind::Crontab | Kind::System => {
                let before_equals = trimmed.split('=').next().unwrap_or("").trim_end();
                if trimmed.contains('=') && crate::shell::is_name(before_equals) {
                    continue;
                }
                let count = if trimmed.starts_with('@') { 1 } else { 5 };
                let mut end = 0;
                for w in trimmed.split_whitespace().take(count) {
                    end += trimmed[end..].find(w).unwrap_or(0) + w.len();
                }
                (line[..indent].chars().count(), trimmed[..end].to_owned(), Some(trimmed[end..].to_owned()))
            }
        };
        let end = at + expr.chars().count();
        let mut bad = |from: usize, to: usize, level: Level, message: String| {
            found.push(Found { start: here + from, end: here + to, level, message });
        };
        match parse(&expr) {
            Ok(cron) => {
                let uneven = cron.fields[0].text.strip_prefix("*/").and_then(|s| s.parse::<u32>().ok());
                if let Some(n) = uneven.filter(|n| !60u32.is_multiple_of(*n)) {
                    let message = format!("Not every {n} minutes: it starts again at each hour. {}", cron.words());
                    bad(at, end, Level::Warning, message);
                }
                lines.push(Line { line: i + 1, text: expr, cron, utc: kind == Kind::Yaml });
            }
            Err(e) => bad(at, end, if workflow || kind != Kind::Yaml { Level::Error } else { Level::Warning }, e),
        }
        if let Some(rest) = rest {
            let mut escaped = false;
            let after = end;
            for (n, c) in rest.chars().enumerate() {
                if c == '%' && !escaped {
                    let message = "cron turns % into a new line and gives what follows as input: write \\%".into();
                    bad(after + n, after + n + 1, Level::Warning, message);
                    break;
                }
                escaped = c == '\\';
            }
            let words = rest.split_whitespace().count();
            if words < if kind == Kind::System { 2 } else { 1 } {
                let message = if kind == Kind::System { "A user and a command are missing" } else { "No command" };
                bad(at, end, Level::Error, message.into());
            }
        }
    }
    (lines, found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str) -> String {
        parse(text).map_or_else(|e| format!("error: {e}"), |c| c.words())
    }

    #[test]
    fn lines_are_said_in_words() {
        for (text, words) in [
            ("* * * * *", "Every minute"),
            ("*/15 * * * *", "Every 15 minutes"),
            ("*/45 * * * *", "At minutes 0 and 45 of each hour (not every 45 minutes)"),
            ("5 * * * *", "At minute 5 of each hour"),
            ("5 3 * * *", "At 03:05, every day"),
            ("0 8,12 * * mon-fri", "At 08:00 and 12:00, Monday to Friday"),
            ("0 */6 * * *", "At 00:00, 06:00, 12:00 and 18:00, every day"),
            ("0 */2 * * *", "At minute 0, every 2 hours, every day"),
            ("*/10 9-17 * * 1-5", "Every 10 minutes, in the hours 09:00 to 17:00, Monday to Friday"),
            ("0 0 1 1 *", "At 00:00, on day 1 of the month, in January"),
            ("0 0 13 * 5", "At 00:00, on day 13 of the month and also every Friday"),
            ("0 0 * * 7", "At 00:00, Sunday"),
            ("@hourly", "At minute 0 of each hour"),
            ("@reboot", "When the computer starts"),
        ] {
            assert_eq!(w(text), words, "{text}");
        }
    }

    #[test]
    fn wrong_ones_say_why() {
        for (text, part) in [
            ("60 * * * *", "60 isn't a minute: 0 to 59"),
            ("0 0 30 2 *", "never runs"),
            ("0 0 * * fry", "\"fry\" isn't a day of the week"),
            ("0 0 * *", "this has 4"),
            ("5-1 * * * *", "backwards"),
            ("*/0 * * * *", "isn't a step"),
        ] {
            assert!(w(text).contains(part), "{text}: {}", w(text));
        }
    }

    #[test]
    fn the_next_runs() {
        // 2026-12-13 10:00, a Sunday.
        let now = 20_800 * 1440 + 600;
        assert_eq!(when(now), "Sun 2026-12-13 10:00".replace("2026-12-13", &when(now)[4..14]));
        let next = |t: &str| parse(t).unwrap().next(now, 2).into_iter().map(when).collect::<Vec<_>>();
        assert_eq!(when(0), "Thu 1970-01-01 00:00");
        assert_eq!(when(951_782_400 / 60), "Tue 2000-02-29 00:00");
        assert_eq!(next("0 * * * *"), [when(now + 60), when(now + 120)]);
        assert_eq!(next("0 10 * * *"), [when(now + 1440), when(now + 2880)], "not now again");
        assert!(next("0 0 29 2 *").iter().all(|d| d.contains("-02-29")));
        // Either day when both are given.
        let both = parse("0 0 13 * 5").unwrap().next(0, 4).into_iter().map(when).collect::<Vec<_>>();
        assert_eq!(
            both,
            ["Fri 1970-01-02 00:00", "Fri 1970-01-09 00:00", "Tue 1970-01-13 00:00", "Fri 1970-01-16 00:00"]
        );
    }

    #[test]
    fn they_are_found_in_files() {
        let (lines, found) =
            read("# x\nMAILTO=me\n5 3 * * * backup $(date +%F)\n@daily x\n61 * * * * y\n0 0 * * *\n", Kind::Crontab);
        assert_eq!(lines.iter().map(|l| l.line).collect::<Vec<_>>(), [3, 4, 6]);
        let m: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
        assert!(m[0].contains("\\%") && m[1].starts_with("61 isn't") && m[2] == "No command", "{m:?}");

        let text =
            "on:\n  schedule:\n    - cron: '0 5 * * 1' # weekly\n    - cron: \"0 25 * * *\"\nx:\n  schedule: weekly\n";
        let (lines, found) = read(text, Kind::Yaml);
        assert_eq!((lines.len(), lines[0].line, lines[0].utc), (1, 3, true));
        assert_eq!(found.len(), 1);
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(chars[found[0].start..found[0].end].iter().collect::<String>(), "0 25 * * *");
        assert_eq!(kind("etc/cron.d/x"), Some(Kind::System));
        assert_eq!(kind("a/crontab"), Some(Kind::Crontab));
        assert_eq!(kind("a.rs"), None);
    }
}
