//! What runs in the terminals now, known without drawing them: on Android the app may be out of
//! sight, and must tell the system that it still has work to do.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

/// The programs the open terminals started with: shells, and what Run starts.
static STARTED: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());

pub(super) fn started(pid: u32) {
    STARTED.lock().unwrap_or_else(|e| e.into_inner()).insert(pid);
}

pub(super) fn ended(pid: u32) {
    STARTED.lock().unwrap_or_else(|e| e.into_inner()).remove(&pid);
}

/// A program in front in a terminal: not a shell that waits for a command.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Job {
    pub name: String,
    /// Its process group, for [`stop`].
    group: i32,
}

/// What runs in the terminals now. Empty where there is no `/proc` (Windows, macOS).
pub fn running() -> Vec<Job> {
    let pids: Vec<u32> = STARTED.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect();
    pids.into_iter().filter_map(|pid| job(Path::new("/proc"), pid)).collect()
}

fn job(proc: &Path, pid: u32) -> Option<Job> {
    let group = front(&std::fs::read_to_string(proc.join(pid.to_string()).join("stat")).ok()?)?;
    let line = std::fs::read(proc.join(group.to_string()).join("cmdline")).ok()?;
    let words: Vec<String> =
        line.split(|b| *b == 0).filter(|w| !w.is_empty()).map(|w| String::from_utf8_lossy(w).into_owned()).collect();
    Some(Job { name: name(&words)?, group })
}

/// The process group in front in the terminal of the process with this `/proc/…/stat` line.
fn front(stat: &str) -> Option<i32> {
    // The name, in parentheses, may have spaces and parentheses of its own.
    let after = stat.rsplit_once(')')?.1;
    // State, parent, group, session, terminal, the group in front.
    after.split_whitespace().nth(5)?.parse().ok().filter(|g| *g > 0)
}

/// What a command line runs, or None for a shell that waits for a command.
fn name(words: &[String]) -> Option<String> {
    let file = |w: &str| w.rsplit('/').next().unwrap_or(w).to_owned();
    let program = file(words.first()?);
    let program = program.trim_start_matches('-');
    if !["bash", "sh", "zsh", "fish", "dash", "ksh", "mksh", "login"].contains(&program) {
        return Some(program.to_owned());
    }
    let mut rest = words[1..].iter();
    while let Some(word) = rest.next() {
        if word == "-c" {
            let command = rest.next()?;
            return command.split_whitespace().next().map(file);
        }
        // Options that take a file: `bash --rcfile …`, as Coiman starts its shells.
        if matches!(word.as_str(), "--rcfile" | "--init-file") {
            rest.next();
        } else if !word.starts_with('-') {
            return Some(file(word));
        }
    }
    None
}

/// Interrupts what runs in the terminals, as Ctrl+C does, and ends what goes on regardless.
#[cfg(unix)]
pub fn stop() {
    let jobs = running();
    let tell = |job: &Job, signal| {
        // SAFETY: only sends a signal, to a group that was in front in one of Coiman's terminals.
        unsafe { libc::kill(-job.group, signal) };
    };
    jobs.iter().for_each(|job| tell(job, libc::SIGINT));
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let left = running();
        jobs.iter().filter(|job| left.contains(job)).for_each(|job| tell(job, libc::SIGTERM));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn a_waiting_shell_is_no_job() {
        for shell in ["bash", "-bash", "/usr/bin/bash -l", "bash --rcfile /tmp/rc -i", "sh", "/bin/zsh -i"] {
            assert_eq!(name(&words(shell)), None, "{shell}");
        }
    }

    #[test]
    fn programs_have_their_names() {
        assert_eq!(name(&words("/usr/bin/java -jar x.jar")).as_deref(), Some("java"));
        assert_eq!(name(&words("bash /p/build.sh fast")).as_deref(), Some("build.sh"));
        let run = ["bash".to_owned(), "-c".to_owned(), "gradle run".to_owned()];
        assert_eq!(name(&run).as_deref(), Some("gradle"));
    }

    #[test]
    fn the_group_in_front_is_found() {
        assert_eq!(front("412 (a (b) c) S 400 412 412 34816 530 4194560 1 2"), Some(530));
        assert_eq!(front("412 (bash) S 400 412 412 0 -1 4194560 1 2"), None, "no terminal");
    }
}
