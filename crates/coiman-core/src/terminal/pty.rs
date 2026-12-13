//! Terminal sessions: a shell in a pseudo-terminal (ConPTY on Windows) whose
//! output is interpreted by alacritty's terminal emulator. No UI here: the
//! app draws the grid and sends keys.
//!
//! A port can start a terminal's program its own way instead (see
//! [`crate::platform::set_terminal_starter`]): on Android, through the Termux bridge.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{Event as TermEvent, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

pub use alacritty_terminal;

use super::cooked::{self, Cooked};

/// This process's PATH, then what `other` adds to it.
fn merged_path(other: Option<&std::ffi::OsStr>) -> Option<std::ffi::OsString> {
    let own = std::env::var_os("PATH")?;
    let mut parts: Vec<std::path::PathBuf> = std::env::split_paths(&own).collect();
    // Then what Coiman IDE fetched: what's already on the system comes first.
    let fetched = crate::build::build_tools::dirs();
    let extra: Vec<std::path::PathBuf> = other.into_iter().flat_map(std::env::split_paths).chain(fetched).collect();
    for part in extra {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    std::env::join_paths(parts).ok()
}

/// Terminal size in character cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub columns: usize,
    pub lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

impl Size {
    fn pty(self) -> PtySize {
        PtySize { rows: self.lines as u16, cols: self.columns as u16, pixel_width: 0, pixel_height: 0 }
    }
}

/// Something the session tells the UI.
#[derive(Debug, PartialEq, Eq)]
pub enum Notice {
    Title(String),
    ResetTitle,
    Bell,
    /// The program asked to copy text to the clipboard (OSC 52).
    Clipboard(String),
    /// The shell exited, with its exit code if known.
    Exited(Option<u32>),
}

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

/// Receives events from the emulator (on the reader thread).
#[derive(Clone)]
pub struct Listener {
    tx: Sender<Notice>,
    writer: Writer,
    size: Arc<Mutex<Size>>,
}

impl EventListener for Listener {
    fn send_event(&self, event: TermEvent) {
        let notice = match event {
            // Replies to queries (cursor position, device attributes) go back to the program.
            TermEvent::PtyWrite(text) => {
                write_all(&self.writer, text.as_bytes());
                return;
            }
            TermEvent::TextAreaSizeRequest(format) => {
                let size = *self.size.lock().unwrap_or_else(|e| e.into_inner());
                let window = WindowSize {
                    num_lines: size.lines as u16,
                    num_cols: size.columns as u16,
                    cell_width: 8,
                    cell_height: 16,
                };
                write_all(&self.writer, format(window).as_bytes());
                return;
            }
            TermEvent::Title(title) => Notice::Title(title),
            TermEvent::ResetTitle => Notice::ResetTitle,
            TermEvent::Bell => Notice::Bell,
            TermEvent::ClipboardStore(_, text) => Notice::Clipboard(text),
            _ => return,
        };
        let _ = self.tx.send(notice);
    }
}

fn write_all(writer: &Writer, bytes: &[u8]) {
    let mut w = writer.lock().unwrap_or_else(|e| e.into_inner());
    let _ = w.write_all(bytes).and_then(|()| w.flush());
}

/// The shell to use when the setting is empty: PowerShell on Windows,
/// `$SHELL` (or `/bin/sh`) elsewhere.
pub fn default_shell() -> String {
    if cfg!(windows) {
        "powershell.exe".to_owned()
    } else {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned())
    }
}

/// Splits a command line into words, honoring double quotes.
fn split_command(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in command.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// What a port's terminal starter is asked to start.
#[derive(Debug)]
pub struct TerminalRequest<'a> {
    /// The program, as the setting or the caller names it.
    pub program: &'a str,
    pub args: &'a [String],
    /// Whether it's the terminal's shell (else a program run in a terminal: a build, a test).
    pub shell: bool,
    pub cwd: &'a Path,
    /// The variables to set, `TERM` and the like among them.
    pub env: &'a [(String, String)],
    pub size: Size,
}

/// A program a port started for a terminal, with its input and output.
pub struct Started {
    /// What it prints (standard output, and standard error when apart).
    pub output: Vec<Box<dyn Read + Send>>,
    /// Where typed keys go.
    pub input: Box<dyn Write + Send>,
    pub process: Box<dyn TerminalProcess>,
    /// The tab's name, when not the program's.
    pub name: Option<String>,
    /// No terminal behind it (pipes): Coiman shows what is typed and sends it a line at a time
    /// on Enter, and starts each line it prints at the left edge, as a terminal would.
    pub piped: bool,
}

impl Started {
    /// A child process started with piped standard input, output and error.
    pub fn from_child(mut child: std::process::Child, name: Option<String>) -> Result<Self, String> {
        let input = child.stdin.take().ok_or("the program's input isn't piped")?;
        let stdout = child.stdout.take().ok_or("the program's output isn't piped")?;
        let mut output: Vec<Box<dyn Read + Send>> = vec![Box::new(stdout)];
        if let Some(stderr) = child.stderr.take() {
            output.push(Box::new(stderr));
        }
        Ok(Self {
            output,
            input: Box::new(input),
            process: Box::new(ChildProcess(Mutex::new(child))),
            name,
            piped: true,
        })
    }
}

/// The program behind a port's terminal.
pub trait TerminalProcess: Send + Sync {
    /// `None` while it runs; once it has ended, its exit code if known.
    fn try_wait(&self) -> Option<Option<u32>>;
    /// Stops it.
    fn kill(&self);
    /// The terminal changed size.
    fn resize(&self, _size: Size) {}
}

/// A child process as a terminal's program.
struct ChildProcess(Mutex<std::process::Child>);

impl TerminalProcess for ChildProcess {
    fn try_wait(&self) -> Option<Option<u32>> {
        match self.0.lock().unwrap_or_else(|e| e.into_inner()).try_wait() {
            Ok(Some(status)) => Some(status.code().map(|c| c as u32)),
            Ok(None) => None,
            Err(_) => Some(None),
        }
    }

    fn kill(&self) {
        let mut child = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// What the program runs in.
enum Backend {
    Pty {
        master: Box<dyn MasterPty + Send>,
        killer: Box<dyn ChildKiller + Send + Sync>,
        /// The shell's process id, for stopping what it started too.
        pid: Option<u32>,
    },
    Port(Arc<dyn TerminalProcess>),
}

pub struct Session {
    term: Arc<FairMutex<Term<Listener>>>,
    writer: Writer,
    backend: Backend,
    notices: Receiver<Notice>,
    size: Size,
    shared_size: Arc<Mutex<Size>>,
    /// Program name, e.g. "powershell".
    pub name: String,
    exited: bool,
    /// For a program on pipes: the line being typed, and what shows it.
    cooked: Option<Mutex<(Cooked, Processor)>>,
}

impl Session {
    /// Starts `command` (a shell, possibly with arguments) in `cwd`.
    /// `wake` is called from background threads when there is new output.
    pub fn spawn(
        command: &str,
        cwd: &Path,
        env: &[(String, String)],
        size: Size,
        scrollback: usize,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let words = split_command(command);
        let (program, args) = words.split_first().ok_or(crate::t!("no shell configured"))?;
        Self::start(program, args, true, cwd, env, size, scrollback, wake)
    }

    /// Like [`Session::spawn`] with the program and arguments given
    /// separately, plus extra environment variables.
    pub fn spawn_args(
        program: &str,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
        size: Size,
        scrollback: usize,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        Self::start(program, args, false, cwd, env, size, scrollback, wake)
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        program: &str,
        args: &[String],
        shell: bool,
        cwd: &Path,
        env: &[(String, String)],
        size: Size,
        scrollback: usize,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let mut full_env = env.to_vec();
        full_env.extend(
            [("TERM", "xterm-256color"), ("COLORTERM", "truecolor"), ("TERM_PROGRAM", "coiman-ide")]
                .map(|(k, v)| (k.to_owned(), v.to_owned())),
        );
        let request = TerminalRequest { program, args, shell, cwd, env: &full_env, size };
        if let Some(started) = crate::platform::terminal_started(&request) {
            return Self::from_port(program, started?, size, scrollback, wake);
        }
        let program = program.to_owned();
        let pair =
            native_pty_system().openpty(size.pty()).map_err(|e| crate::t!("could not open a terminal: {e}", e = e))?;
        let mut cmd = CommandBuilder::new(&program);
        cmd.args(args);
        cmd.cwd(cwd);
        // On Windows the builder starts from the registry's PATH. What this program was
        // started with counts too: it's what found the tools being run.
        if let Some(path) = merged_path(cmd.get_env("PATH")) {
            cmd.env("PATH", path);
        }
        for (k, v) in &full_env {
            cmd.env(k, v);
        }
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| crate::t!("could not start {program}: {e}", program = program, e = e))?;
        drop(pair.slave);
        let killer = child.clone_killer();
        let pid = child.process_id();
        if let Some(pid) = pid {
            super::jobs::started(pid);
        }
        let reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer: Writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| e.to_string())?));
        let (term, tx, notices, shared_size, wake) = emulator(&writer, size, scrollback, wake);
        spawn_reader(&term, &wake, reader, false)?;
        // On Windows the output pipe stays open after the shell exits, so
        // exits are detected by waiting on the process itself.
        std::thread::Builder::new()
            .name("pty-wait".into())
            .spawn(move || {
                let code = child.wait().ok().map(|s| s.exit_code());
                if let Some(pid) = pid {
                    super::jobs::ended(pid);
                }
                let _ = tx.send(Notice::Exited(code));
                wake();
            })
            .map_err(|e| e.to_string())?;

        let name =
            Path::new(&program).file_stem().map_or_else(|| program.clone(), |s| s.to_string_lossy().into_owned());
        let backend = Backend::Pty { master: pair.master, killer, pid };
        Ok(Self { term, writer, backend, notices, size, shared_size, name, exited: false, cooked: None })
    }

    /// A session over a program a port started.
    fn from_port(
        program: &str,
        started: Started,
        size: Size,
        scrollback: usize,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let writer: Writer = Arc::new(Mutex::new(started.input));
        let (term, tx, notices, shared_size, wake) = emulator(&writer, size, scrollback, wake);
        for reader in started.output {
            spawn_reader(&term, &wake, reader, started.piped)?;
        }
        let process: Arc<dyn TerminalProcess> = Arc::from(started.process);
        let waited = Arc::clone(&process);
        std::thread::Builder::new()
            .name("terminal-wait".into())
            .spawn(move || {
                loop {
                    if let Some(code) = waited.try_wait() {
                        let _ = tx.send(Notice::Exited(code));
                        wake();
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            })
            .map_err(|e| e.to_string())?;
        let name = started.name.unwrap_or_else(|| {
            Path::new(program).file_stem().map_or_else(|| program.to_owned(), |s| s.to_string_lossy().into_owned())
        });
        let cooked = started.piped.then(|| Mutex::new((Cooked::default(), Processor::new())));
        Ok(Self {
            term,
            writer,
            backend: Backend::Port(process),
            notices,
            size,
            shared_size,
            name,
            exited: false,
            cooked,
        })
    }

    /// The emulator state (grid, cursor, modes); hold the lock briefly.
    pub fn term(&self) -> impl std::ops::DerefMut<Target = Term<Listener>> + '_ {
        self.term.lock()
    }

    /// Sends input (typed text or escape sequences) to the program.
    pub fn write(&self, bytes: &[u8]) {
        if self.exited {
            return;
        }
        let Some(cooked) = &self.cooked else {
            write_all(&self.writer, bytes);
            return;
        };
        let mut cooked = cooked.lock().unwrap_or_else(|e| e.into_inner());
        let (line, shown) = &mut *cooked;
        let typed = line.typed(bytes);
        if !typed.echo.is_empty() {
            shown.advance(&mut *self.term.lock(), &typed.echo);
        }
        if !typed.send.is_empty() {
            write_all(&self.writer, &typed.send);
        }
        if typed.end {
            // Its input closes: what reads it sees the end.
            *self.writer.lock().unwrap_or_else(|e| e.into_inner()) = Box::new(std::io::sink());
        }
        if typed.interrupt
            && let Backend::Port(process) = &self.backend
        {
            process.kill();
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn resize(&mut self, size: Size) {
        if size == self.size || size.columns == 0 || size.lines == 0 {
            return;
        }
        self.size = size;
        *self.shared_size.lock().unwrap_or_else(|e| e.into_inner()) = size;
        self.term.lock().resize(size);
        match &self.backend {
            Backend::Pty { master, .. } => {
                let _ = master.resize(size.pty());
            }
            Backend::Port(process) => process.resize(size),
        }
    }

    /// Everything reported since the last call.
    pub fn poll(&mut self) -> Vec<Notice> {
        let notices: Vec<Notice> = self.notices.try_iter().collect();
        if notices.iter().any(|n| matches!(n, Notice::Exited(_))) {
            self.exited = true;
        }
        notices
    }

    pub fn has_exited(&self) -> bool {
        self.exited
    }

    /// The visible screen as text, one line per row (trailing spaces trimmed).
    pub fn screen_text(&self) -> String {
        let term = self.term.lock();
        let grid = term.grid();
        let mut out = String::new();
        for line in 0..grid.screen_lines() {
            let row = &grid[Line(line as i32)];
            let text: String = (0..grid.columns()).map(|c| row[Column(c)].c).collect();
            out.push_str(text.trim_end());
            out.push('\n');
        }
        out
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.exited {
            match &mut self.backend {
                Backend::Pty { killer, pid, .. } => {
                    // What the shell started goes too: a program a build tool runs (a JavaFX
                    // window from `mvn javafx:run`) would outlive the shell otherwise.
                    if let Some(pid) = *pid {
                        kill_tree(pid);
                    }
                    let _ = killer.kill();
                }
                Backend::Port(process) => process.kill(),
            }
        }
    }
}

/// The emulator for a session writing to `writer`, and what goes with it.
#[allow(clippy::type_complexity)]
fn emulator(
    writer: &Writer,
    size: Size,
    scrollback: usize,
    wake: impl Fn() + Send + Sync + 'static,
) -> (Arc<FairMutex<Term<Listener>>>, Sender<Notice>, Receiver<Notice>, Arc<Mutex<Size>>, Arc<dyn Fn() + Send + Sync>) {
    let (tx, notices) = mpsc::channel();
    let shared_size = Arc::new(Mutex::new(size));
    let listener = Listener { tx: tx.clone(), writer: Arc::clone(writer), size: Arc::clone(&shared_size) };
    let config = Config { scrolling_history: scrollback, ..Config::default() };
    let term = Arc::new(FairMutex::new(Term::new(config, &size, listener)));
    (term, tx, notices, shared_size, Arc::new(wake))
}

/// Feeds what `reader` gives to the emulator, on a thread of its own.
fn spawn_reader(
    term: &Arc<FairMutex<Term<Listener>>>,
    wake: &Arc<dyn Fn() + Send + Sync>,
    mut reader: Box<dyn Read + Send>,
    piped: bool,
) -> Result<(), String> {
    let (term, wake) = (Arc::clone(term), Arc::clone(wake));
    std::thread::Builder::new()
        .name("pty-reader".into())
        .spawn(move || {
            let mut processor: Processor = Processor::new();
            let mut buf = vec![0u8; 64 * 1024];
            let mut after_cr = false;
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) if piped => {
                        processor.advance(&mut *term.lock(), &cooked::new_lines(&buf[..n], &mut after_cr));
                        wake();
                    }
                    Ok(n) => {
                        processor.advance(&mut *term.lock(), &buf[..n]);
                        wake();
                    }
                }
            }
        })
        .map(drop)
        .map_err(|e| e.to_string())
}

/// Stops a process and every process under it.
fn kill_tree(pid: u32) {
    let pid = pid.to_string();
    let (program, args): (&str, Vec<&str>) =
        if cfg!(windows) { ("taskkill", vec!["/T", "/F", "/PID", &pid]) } else { ("pkill", vec!["-TERM", "-P", &pid]) };
    let _ = crate::language::lsp::discovery::quiet_command(&crate::language::lsp::servers::system_tool(program))
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn splits_commands_with_quotes() {
        assert_eq!(split_command(r#"pwsh -NoLogo"#), vec!["pwsh", "-NoLogo"]);
        assert_eq!(
            split_command(r#""C:\Program Files\Git\bin\bash.exe" -l"#),
            vec![r"C:\Program Files\Git\bin\bash.exe", "-l"]
        );
    }

    #[test]
    fn runs_a_program_and_reports_its_exit() {
        let command = if cfg!(windows) { "cmd.exe /c echo coiman-pty-test" } else { "sh -c \"echo coiman-pty-test\"" };
        let size = Size { columns: 80, lines: 10 };
        let mut session = Session::spawn(command, &std::env::temp_dir(), &[], size, 100, || {}).expect("spawn");
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut exited = false;
        while Instant::now() < deadline && !(exited && session.screen_text().contains("coiman-pty-test")) {
            exited |= session.poll().iter().any(|n| matches!(n, Notice::Exited(_)));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(session.screen_text().contains("coiman-pty-test"), "screen: {:?}", session.screen_text());
        assert!(exited && session.has_exited());
    }
}
