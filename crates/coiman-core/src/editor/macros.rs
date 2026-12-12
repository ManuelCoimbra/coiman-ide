//! Macros of the plain editor: what was typed, deleted, moved and run, recorded and replayed.
//! Vim and Helix modes record into registers of their own (see [`crate::editor::vim`]).
//!
//! A macro only edits text. Replaying takes the steps one at a time, so the app can run the
//! commands among them, stay responsive and be told to stop.

use ropey::Rope;

use crate::editor::buffer::{Buffer, Change, Group, Selection};
use crate::editor::commands::{Command, command_id};

/// Steps one macro may hold, each key and typed character counting as one.
pub const MAX_STEPS: usize = 20_000;
/// Times one replay may be asked for.
pub const MAX_TIMES: usize = 10_000;
/// Steps one replay takes at most, whatever it was asked for.
const MAX_PLAYED: usize = 1_000_000;
/// Characters one replay may add.
const MAX_GROWTH: usize = 10_000_000;
/// How far from the cursor a change made for it (a completion, a snippet) may be.
const NEAR: usize = 2_000;

/// A key that edits or moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Left,
    Right,
    Up,
    Down,
    /// Page Up and Page Down, by this many lines.
    PageUp(usize),
    PageDown(usize),
    Home,
    End,
    Top,
    Bottom,
    Backspace,
    Delete,
    Enter,
    /// Ctrl+Enter: a new line below, without splitting this one.
    LineBelow,
    Tab,
    SelectAll,
    SelectLine,
    /// Escape: one cursor, then no selection.
    OneCursor,
    Undo,
    Redo,
}

/// One step of a macro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Typed, so brackets pair and lines indent as they do.
    Type(String),
    /// Put in as it is: a paste from outside, or an input method's text.
    Insert {
        text: String,
        /// Whole lines, put above the cursor's.
        lines: bool,
    },
    /// A key, `times` in a row.
    Key {
        press: Press,
        word: bool,
        select: bool,
        times: usize,
    },
    Copy,
    Cut,
    /// What the macro last copied or cut.
    Paste,
    /// What a completion, a snippet or an abbreviation did: the text between two places counted
    /// from the cursor is replaced, and what's selected then is counted from its start.
    Replace {
        from: isize,
        to: isize,
        text: String,
        anchor: isize,
        head: isize,
    },
    Command(Command),
}

impl Step {
    pub fn key(press: Press, word: bool, select: bool) -> Self {
        Step::Key { press, word, select, times: 1 }
    }

    /// Text as it arrived: one character is typed, more than one put in.
    pub fn typed(text: &str) -> Self {
        if text.chars().count() == 1 {
            Step::Type(text.to_owned())
        } else {
            Step::Insert { text: text.to_owned(), lines: false }
        }
    }

    /// Whether replaying ends when this does nothing. Home at the start of a line is fine;
    /// Down on the last line means there's no more to do.
    fn must_act(&self) -> bool {
        match self {
            Step::Key { press, .. } => !matches!(
                press,
                Press::Home
                    | Press::End
                    | Press::Top
                    | Press::Bottom
                    | Press::SelectAll
                    | Press::SelectLine
                    | Press::OneCursor
            ),
            Step::Copy => false,
            Step::Command(c) => !may_do_nothing(*c),
            _ => true,
        }
    }

    /// How many single steps this is.
    fn len(&self) -> usize {
        match self {
            Step::Type(text) => text.chars().count(),
            Step::Key { times, .. } => *times,
            _ => 1,
        }
    }
}

/// Commands a macro records: they edit or select in the active document, at once.
pub fn recordable(cmd: Command) -> bool {
    use Command::*;
    may_do_nothing(cmd)
        || matches!(
            cmd,
            MoveLinesUp
                | MoveLinesDown
                | CopyLinesUp
                | CopyLinesDown
                | DeleteLines
                | SelectNextOccurrence
                | SelectAllOccurrences
                | AddCursorAbove
                | AddCursorBelow
                | JumpToBracket
                | JoinLines
                | DuplicateSelection
                | ExpandSelection
                | ShrinkSelection
                | SelectFunction
                | SelectFunctionBody
                | SelectType
                | SelectArgument
                | SelectComment
                | NextFunction
                | PreviousFunction
                | EmmetExpand
                | TreeSlurp
                | TreeSlurpBack
                | TreeBarf
                | TreeBarfBack
                | TreeRaise
                | TreeSplice
                | TreeWrapParens
                | TreeWrapBrackets
                | TreeWrapBraces
        )
}

/// Commands that leave text as it is when it already is what they make it.
fn may_do_nothing(cmd: Command) -> bool {
    use Command::*;
    matches!(
        cmd,
        ToggleLineComment
            | IndentLines
            | OutdentLines
            | SortLinesAscending
            | SortLinesDescending
            | RemoveDuplicateLines
            | ReverseLines
            | TransformToUppercase
            | TransformToLowercase
            | TransformToTitlecase
    )
}

/// The macro commands themselves, never part of a macro.
pub fn is_macro_command(cmd: Command) -> bool {
    use Command::*;
    matches!(cmd, MacroStart | MacroStop | MacroReplay | MacroReplayMany | MacroSave | MacroRunSaved | MacroEditSaved)
}

// ----- clipboard ---------------------------------------------------------------------

/// Copied text, and whether it's whole lines (copied with nothing selected).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    pub lines: bool,
}

/// What copying takes: the selections, or with nothing selected the cursors' lines.
pub fn copied(b: &Buffer) -> Clip {
    let nl = b.line_ending;
    let lines = b.selections().iter().all(Selection::is_empty);
    let text = if lines {
        cursor_lines(b).iter().map(|&l| format!("{}{nl}", b.line_text(l))).collect::<String>()
    } else {
        b.selected_texts().join(nl)
    };
    Clip { text, lines }
}

fn cursor_lines(b: &Buffer) -> Vec<usize> {
    let mut lines: Vec<usize> = b.selections().iter().map(|s| b.char_to_line(s.head)).collect();
    lines.dedup();
    lines
}

/// Takes out what [`copied`] would copy.
pub fn cut(b: &mut Buffer) {
    if !b.selections().iter().all(Selection::is_empty) {
        b.delete_backward(false);
        return;
    }
    let changes = cursor_lines(b)
        .into_iter()
        .map(|l| {
            let start = b.line_start(l);
            let end = if l + 1 < b.len_lines() { b.line_start(l + 1) } else { b.len_chars() };
            Change { start, end, text: String::new(), cursor_offset: None }
        })
        .collect();
    b.apply_changes(changes, false);
}

/// Puts `text` in at every cursor, or one of its lines at each when there are as many.
/// Whole lines go above the cursor's.
pub fn paste(b: &mut Buffer, text: &str, lines: bool) {
    let nl = b.line_ending;
    let normalized = text.replace("\r\n", "\n").replace('\n', nl);
    if lines && b.selections().iter().all(Selection::is_empty) {
        // The cursor keeps its column.
        let inserted = normalized.chars().count();
        let changes = b
            .selections()
            .iter()
            .map(|s| {
                let start = b.line_start(b.char_to_line(s.head));
                Change { start, end: start, text: normalized.clone(), cursor_offset: Some(inserted + s.head - start) }
            })
            .collect();
        b.apply_changes(changes, false);
        return;
    }
    let pieces: Vec<String> = normalized.split(nl).map(str::to_owned).collect();
    if b.selections().len() > 1 && pieces.len() == b.selections().len() {
        b.insert_each(&pieces);
    } else {
        b.insert(&normalized);
    }
}

// ----- doing a step --------------------------------------------------------------------

/// What a document looked like, to tell whether something changed it. Cheap: text is shared.
#[derive(Clone)]
pub struct Mark {
    rope: Rope,
    version: u64,
    selections: Vec<Selection>,
    primary: Selection,
}

impl Mark {
    pub fn new(b: &Buffer) -> Self {
        Self { rope: b.rope().clone(), version: b.version(), selections: b.selections().to_vec(), primary: b.primary() }
    }

    pub fn text_changed(&self, b: &Buffer) -> bool {
        self.version != b.version()
    }

    /// Whether the text or a selection is another now. The column Up and Down keep doesn't count.
    pub fn changed(&self, b: &Buffer) -> bool {
        self.text_changed(b)
            || self.selections.len() != b.selections().len()
            || self.selections.iter().zip(b.selections()).any(|(x, y)| (x.anchor, x.head) != (y.anchor, y.head))
    }
}

/// Does one step that isn't a command. Says whether it did anything.
fn apply(b: &mut Buffer, step: &Step, clip: &mut Option<Clip>) -> bool {
    let before = Mark::new(b);
    match step {
        Step::Type(text) => text.chars().for_each(|c| b.type_text(c.encode_utf8(&mut [0; 4]))),
        Step::Insert { text, lines } => paste(b, text, *lines),
        Step::Key { press, word, select, times } => {
            (0..*times).for_each(|_| apply_key(b, *press, *word, *select));
        }
        Step::Copy => *clip = Some(copied(b)),
        Step::Cut => {
            *clip = Some(copied(b));
            cut(b);
        }
        Step::Paste => {
            if let Some(clip) = clip.as_ref() {
                paste(b, &clip.text, clip.lines);
            }
        }
        Step::Replace { from, to, text, anchor, head } => replace(b, (*from, *to), text, (*anchor, *head)),
        Step::Command(_) => {}
    }
    before.changed(b)
}

fn apply_key(b: &mut Buffer, press: Press, word: bool, select: bool) {
    // Up and Down with nowhere to go would move along the line: they do nothing instead.
    let vertical = |b: &mut Buffer, by: isize| {
        let last = b.len_lines() - 1;
        let edge = if by > 0 { last } else { 0 };
        if b.selections().iter().any(|s| b.char_to_line(s.head) != edge) {
            b.move_vertical(by, select);
        }
    };
    match press {
        Press::Left | Press::Right => b.move_horizontal(press == Press::Right, word, select),
        Press::Up => vertical(b, -1),
        Press::Down => vertical(b, 1),
        Press::PageUp(n) => vertical(b, -(n as isize)),
        Press::PageDown(n) => vertical(b, n as isize),
        Press::Home => b.move_home(select),
        Press::End => b.move_end(select),
        Press::Top => b.move_doc_edge(false, select),
        Press::Bottom => b.move_doc_edge(true, select),
        Press::Backspace => b.delete_backward(word),
        Press::Delete => b.delete_forward(word),
        Press::Enter => b.insert_newline(),
        Press::LineBelow => {
            b.move_end(false);
            b.insert_newline();
        }
        Press::Tab => b.insert_tab(),
        Press::SelectAll => b.select_all(),
        Press::SelectLine => b.select_lines(),
        Press::OneCursor => {
            if b.selections().len() > 1 {
                b.collapse_to_primary();
            } else {
                let head = b.primary().head;
                b.set_single(Selection::cursor(head));
            }
        }
        Press::Undo => {
            b.undo();
        }
        Press::Redo => {
            b.redo();
        }
    }
}

/// `n` characters on from `pos`, a CRLF counting as one; none past either end.
fn offset(rope: &Rope, pos: usize, n: isize) -> Option<usize> {
    let mut at = pos;
    let crlf = |at: usize| at > 0 && at < rope.len_chars() && rope.char(at) == '\n' && rope.char(at - 1) == '\r';
    for _ in 0..n.unsigned_abs() {
        if n > 0 {
            if at >= rope.len_chars() {
                return None;
            }
            at += 1;
            at += usize::from(crlf(at));
        } else {
            at = at.checked_sub(1)?;
            at -= usize::from(crlf(at));
        }
    }
    Some(at)
}

/// How many characters from `a` to `b`, a CRLF counting as one. None when it's far.
fn distance(rope: &Rope, a: usize, b: usize) -> Option<isize> {
    let (from, to) = (a.min(b), a.max(b));
    if to > rope.len_chars() || to - from > NEAR {
        return None;
    }
    let mut before = ' ';
    let mut n = 0isize;
    for c in rope.slice(from..to).chars() {
        n += isize::from(!(before == '\r' && c == '\n'));
        before = c;
    }
    Some(if b < a { -n } else { n })
}

/// [`Step::Replace`] at every cursor, or at the first when the places would run into each other.
fn replace(b: &mut Buffer, (from, to): (isize, isize), text: &str, (anchor, head): (isize, isize)) {
    let text = text.replace('\n', b.line_ending);
    let range = |b: &Buffer, s: &Selection| {
        let (start, end) = (offset(b.rope(), s.head, from)?, offset(b.rope(), s.head, to)?);
        (start <= end).then_some((start, end))
    };
    let all: Option<Vec<(usize, usize)>> = b.selections().iter().map(|s| range(b, s)).collect();
    let mut ranges = match all {
        Some(ranges) if ranges.windows(2).all(|w| w[0].1 <= w[1].0 && w[0] != w[1]) => ranges,
        _ => match range(b, &b.primary()) {
            Some(range) => {
                b.collapse_to_primary();
                vec![range]
            }
            None => return,
        },
    };
    if ranges.iter().any(|(start, end)| start < end) || !text.is_empty() {
        let change = |(start, end): (usize, usize)| Change { start, end, text: text.clone(), cursor_offset: Some(0) };
        let len = text.chars().count() as isize;
        let before = b.version();
        b.apply_changes(ranges.iter().copied().map(change).collect(), false);
        if b.version() == before {
            return;
        }
        // Where each begins now, after those before it.
        let mut delta = 0;
        for (start, end) in &mut ranges {
            let grown = len - (*end - *start) as isize;
            *start = start.saturating_add_signed(delta);
            delta += grown;
        }
    }
    let landed: Vec<Selection> = ranges
        .iter()
        .filter_map(|&(start, _)| {
            Some(Selection::new(offset(b.rope(), start, anchor)?, offset(b.rope(), start, head)?))
        })
        .collect();
    if landed.len() == ranges.len() {
        let primary = b.selections().iter().position(|s| *s == b.primary()).unwrap_or(0);
        b.set_selections(landed, primary);
    }
}

// ----- recording -----------------------------------------------------------------------

/// What the app did to the document outside the editor's own keys.
#[derive(Debug, PartialEq, Eq)]
pub enum Seen {
    Nothing,
    Steps(Vec<Step>),
    /// Something a macro can't repeat: far from the cursor, or at several cursors.
    Other,
}

/// What changed since `before`, as steps counted from the cursor.
pub fn seen(before: &Mark, b: &Buffer) -> Seen {
    if !before.changed(b) {
        return Seen::Nothing;
    }
    if b.selections().len() > 1 {
        return Seen::Other;
    }
    let old = &before.rope;
    let new = b.rope();
    let cursor = before.primary.head;
    let (mut start, mut old_end, mut new_end) = (cursor, cursor, cursor);
    if before.text_changed(b) {
        start = old.chars().zip(new.chars()).take_while(|(x, y)| x == y).count();
        let room = old.len_chars().min(new.len_chars()) - start;
        let mut tail = 0;
        let (mut x, mut y) = (old.chars_at(old.len_chars()), new.chars_at(new.len_chars()));
        while tail < room && x.prev() == y.prev() {
            tail += 1;
        }
        (old_end, new_end) = (old.len_chars() - tail, new.len_chars() - tail);
        // A CRLF isn't cut in two.
        let halves = |rope: &Rope, at: usize| {
            at > 0 && at < rope.len_chars() && rope.char(at - 1) == '\r' && rope.char(at) == '\n'
        };
        if halves(old, start) || halves(new, start) {
            start -= 1;
        }
        if halves(old, old_end) || halves(new, new_end) {
            (old_end, new_end) = (old_end + 1, new_end + 1);
        }
    }
    if new_end.saturating_sub(start) > NEAR || new_end < start {
        return Seen::Other;
    }
    let p = b.primary();
    let places = (
        distance(old, cursor, start),
        distance(old, cursor, old_end),
        distance(new, start, p.anchor),
        distance(new, start, p.head),
    );
    let (Some(from), Some(to), Some(anchor), Some(head)) = places else { return Seen::Other };
    let text = new.slice(start..new_end).to_string().replace("\r\n", "\n");
    let mut steps = Vec::new();
    if before.selections.len() > 1 {
        steps.push(Step::key(Press::OneCursor, false, false));
    }
    steps.push(Step::Replace { from, to, text, anchor, head });
    Seen::Steps(steps)
}

/// A macro being recorded.
#[derive(Default)]
pub struct Recorder {
    steps: Vec<Step>,
    len: usize,
    clip: Option<Clip>,
    left_out: Vec<String>,
}

impl Recorder {
    /// Starts recording on `b`: what's undone while recording is undone the same on replay.
    pub fn start(b: &mut Buffer) -> Self {
        b.end_undo_run();
        Self::default()
    }

    /// Does a step that isn't a command and keeps it, unless it did nothing.
    pub fn perform(&mut self, b: &mut Buffer, step: Step) -> bool {
        let acted = apply(b, &step, &mut self.clip);
        if acted || !step.must_act() {
            self.push(step);
        }
        acted
    }

    /// Pastes: what the macro copied itself is copied again on replay, other text is kept.
    pub fn paste(&mut self, b: &mut Buffer, text: &str, lines: bool) -> bool {
        let same = |clip: &Clip| clip.text.replace("\r\n", "\n") == text.replace("\r\n", "\n");
        if self.clip.as_ref().is_some_and(same) {
            return self.perform(b, Step::Paste);
        }
        self.perform(b, Step::Insert { text: text.replace("\r\n", "\n"), lines })
    }

    /// A command that ran, and whether it changed anything.
    pub fn command(&mut self, cmd: Command, acted: bool) {
        if acted || may_do_nothing(cmd) {
            self.push(Step::Command(cmd));
        }
    }

    /// What the app did by itself for the cursor, such as a snippet put in.
    pub fn watch(&mut self, before: &Mark, b: &Buffer) {
        match seen(before, b) {
            Seen::Nothing => {}
            Seen::Steps(steps) => steps.into_iter().for_each(|s| self.push(s)),
            Seen::Other => self.leave_out("changes away from the cursor"),
        }
    }

    /// Notes something that isn't part of the macro, once.
    pub fn leave_out(&mut self, what: &str) {
        if !self.left_out.iter().any(|x| x == what) {
            self.left_out.push(what.to_owned());
        }
    }

    /// There's no room for more.
    pub fn full(&self) -> bool {
        self.len >= MAX_STEPS
    }

    fn push(&mut self, step: Step) {
        if self.full() {
            return;
        }
        self.len += step.len();
        match (self.steps.last_mut(), step) {
            (Some(Step::Type(before)), Step::Type(more)) => before.push_str(&more),
            (
                Some(Step::Key { press, word, select, times }),
                Step::Key { press: p, word: w, select: s, times: more },
            ) if (*press, *word, *select) == (p, w, s) => *times += more,
            (_, step) => self.steps.push(step),
        }
    }

    /// The steps, and what to say about the recording.
    pub fn finish(self) -> (Vec<Step>, String) {
        let mut said = match self.len {
            0 => "Nothing was recorded".to_owned(),
            1 => "Macro recorded: 1 step".to_owned(),
            n => format!("Macro recorded: {n} steps"),
        };
        if self.len >= MAX_STEPS {
            said.push_str(" (no more fit)");
        }
        if !self.left_out.is_empty() {
            said.push_str(&format!(". Left out: {}", self.left_out.join(", ")));
        }
        (self.steps, said)
    }
}

// ----- replaying -----------------------------------------------------------------------

/// How often to replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Times {
    Count(usize),
    /// Until a step does nothing, as long as each time ends closer to the end of the file.
    ToEnd,
}

impl Times {
    /// A count, or `end`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.eq_ignore_ascii_case("end") {
            return Ok(Times::ToEnd);
        }
        match text.parse::<usize>() {
            Ok(n) if (1..=MAX_TIMES).contains(&n) => Ok(Times::Count(n)),
            _ => Err(crate::t!("Type a count from 1 to {max_times}, or end", max_times = MAX_TIMES)),
        }
    }
}

/// Why a replay ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Done,
    /// This step did nothing.
    Stuck(Step),
    /// Going on would change nothing, or never reach the end.
    NoProgress,
    Limit,
    Cancelled,
}

/// What [`Player::turn`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    Went,
    /// The caller runs this, then calls [`Player::ran`].
    Run(Command),
    Ended(Why),
}

/// A macro being replayed on one document, all of it one undo step.
pub struct Player {
    steps: Vec<Step>,
    times: Times,
    at: usize,
    /// Whole times through.
    done: usize,
    played: usize,
    clip: Option<Clip>,
    start_len: usize,
    /// How the document was before this time through, and before the command that runs.
    round: Mark,
    running: Option<Mark>,
    /// What's undone in the macro never goes back past where this time through began.
    outer: Option<Group>,
    inner: Option<Group>,
}

impl Player {
    pub fn new(steps: &[Step], times: Times, b: &mut Buffer) -> Self {
        let mut single = Vec::new();
        for step in steps {
            match step {
                Step::Type(text) => single.extend(text.chars().map(|c| Step::Type(c.to_string()))),
                Step::Key { press, word, select, times } => {
                    single.extend((0..*times).map(|_| Step::key(*press, *word, *select)));
                }
                other => single.push(other.clone()),
            }
        }
        single.truncate(MAX_STEPS);
        let outer = Some(b.begin_group());
        let inner = Some(b.begin_group());
        Self {
            steps: single,
            times,
            at: 0,
            done: 0,
            played: 0,
            clip: None,
            start_len: b.len_chars(),
            round: Mark::new(b),
            running: None,
            outer,
            inner,
        }
    }

    /// Takes the next step.
    pub fn turn(&mut self, b: &mut Buffer) -> Turn {
        if self.played >= MAX_PLAYED || b.len_chars() > self.start_len.saturating_add(MAX_GROWTH) {
            return Turn::Ended(Why::Limit);
        }
        let Some(step) = self.steps.get(self.at) else { return self.next_round(b) };
        self.played += 1;
        if let Step::Command(cmd) = step {
            // A file can't slip in another kind of command: reading it checks, and so does this.
            if !recordable(*cmd) {
                return Turn::Ended(Why::Stuck(step.clone()));
            }
            self.running = Some(Mark::new(b));
            return Turn::Run(*cmd);
        }
        let acted = apply(b, step, &mut self.clip);
        self.after(acted)
    }

    /// The command [`Turn::Run`] asked for has run.
    pub fn ran(&mut self, b: &Buffer) -> Turn {
        let acted = self.running.take().is_some_and(|m| m.changed(b));
        self.after(acted)
    }

    fn after(&mut self, acted: bool) -> Turn {
        let step = &self.steps[self.at];
        if !acted && step.must_act() {
            return Turn::Ended(Why::Stuck(step.clone()));
        }
        self.at += 1;
        Turn::Went
    }

    fn next_round(&mut self, b: &mut Buffer) -> Turn {
        self.done += 1;
        if let Some(group) = self.inner.take() {
            b.end_group(group);
        }
        let last = |len: usize, sels: &[Selection]| len - sels.iter().map(|s| s.head).max().unwrap_or(0).min(len);
        let left = last(b.len_chars(), b.selections());
        let closer = left < last(self.round.rope.len_chars(), &self.round.selections);
        let on = match self.times {
            Times::Count(n) if self.done >= n => Some(Why::Done),
            Times::ToEnd if !closer => Some(if left == 0 { Why::Done } else { Why::NoProgress }),
            Times::Count(_) if !self.round.changed(b) => Some(Why::NoProgress),
            _ => None,
        };
        if let Some(why) = on {
            return Turn::Ended(why);
        }
        self.inner = Some(b.begin_group());
        self.round = Mark::new(b);
        self.at = 0;
        Turn::Went
    }

    /// Closes the undo step and says what happened.
    pub fn finish(mut self, b: &mut Buffer, why: &Why) -> String {
        for group in [self.inner.take(), self.outer.take()].into_iter().flatten() {
            b.end_group(group);
        }
        let times = match self.done {
            0 => String::new(),
            1 => " replayed once".to_owned(),
            n => format!(" replayed {n} times"),
        };
        let then = if times.is_empty() { " stopped" } else { ", then stopped" };
        match why {
            Why::Done if self.done == 1 => "Macro replayed".to_owned(),
            Why::Done => format!("Macro{times}"),
            Why::Stuck(step) => format!("Macro{times}{then}: \"{}\" did nothing here", step_text(step)),
            Why::NoProgress => format!("Macro{times}{then}: going on would get no further"),
            Why::Limit => format!("Macro{times}{then}: that is the most one replay does"),
            Why::Cancelled => format!("Macro{times}{then}: cancelled"),
        }
    }
}

// ----- text ----------------------------------------------------------------------------

/// A step as one readable line.
pub fn step_text(step: &Step) -> String {
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    match step {
        Step::Type(text) => format!("type {}", quoted(text)),
        Step::Insert { text, lines: false } => format!("insert {}", quoted(text)),
        Step::Insert { text, lines: true } => format!("insert lines {}", quoted(text)),
        Step::Copy => "copy".to_owned(),
        Step::Cut => "cut".to_owned(),
        Step::Paste => "paste".to_owned(),
        Step::Replace { from, to, text, anchor, head } => {
            format!("replace {from} {to} {} {anchor} {head}", quoted(text))
        }
        Step::Command(cmd) => format!("command {}", command_id(*cmd)),
        Step::Key { press, word, select, times } => {
            let name = match press {
                Press::PageUp(n) => format!("page up {n}"),
                Press::PageDown(n) => format!("page down {n}"),
                other => PRESSES.iter().find(|(_, p)| p == other).map_or("", |(name, _)| name).to_owned(),
            };
            let word = if *word { " word" } else { "" };
            let select = if *select { " select" } else { "" };
            let times = if *times == 1 { String::new() } else { format!(" x{times}") };
            format!("{name}{word}{select}{times}")
        }
    }
}

const PRESSES: &[(&str, Press)] = &[
    ("left", Press::Left),
    ("right", Press::Right),
    ("up", Press::Up),
    ("down", Press::Down),
    ("home", Press::Home),
    ("end", Press::End),
    ("top", Press::Top),
    ("bottom", Press::Bottom),
    ("backspace", Press::Backspace),
    ("delete", Press::Delete),
    ("enter", Press::Enter),
    ("line below", Press::LineBelow),
    ("tab", Press::Tab),
    ("select all", Press::SelectAll),
    ("select line", Press::SelectLine),
    ("one cursor", Press::OneCursor),
    ("undo", Press::Undo),
    ("redo", Press::Redo),
];

/// Reads a line [`step_text`] wrote, or one written by hand.
pub fn parse_step(line: &str) -> Result<Step, String> {
    let line = line.trim();
    let bad = || format!("`{line}` isn't a step");
    let unquote = |text: &str| serde_json::from_str::<String>(text.trim()).map_err(|_| bad());
    let (first, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(a, b)| (a, b.trim()));
    let step = match first {
        "type" => Step::Type(unquote(rest)?),
        "insert" => match rest.strip_prefix("lines") {
            Some(text) => Step::Insert { text: unquote(text)?, lines: true },
            None => Step::Insert { text: unquote(rest)?, lines: false },
        },
        "copy" if rest.is_empty() => Step::Copy,
        "cut" if rest.is_empty() => Step::Cut,
        "paste" if rest.is_empty() => Step::Paste,
        "command" => {
            let cmd = crate::editor::commands::command_from_id(rest)
                .ok_or(crate::t!("unknown command `{rest}`", rest = rest))?;
            if !recordable(cmd) {
                return Err(crate::t!("`{rest}` can't be part of a macro: macros only edit text", rest = rest));
            }
            Step::Command(cmd)
        }
        "replace" => {
            let (Some(open), Some(close)) = (rest.find('"'), rest.rfind('"')) else { return Err(bad()) };
            let numbers = |text: &str| -> Option<(isize, isize)> {
                let (a, b) = text.trim().split_once(char::is_whitespace)?;
                let (a, b): (isize, isize) = (a.parse().ok()?, b.trim().parse().ok()?);
                let near = |n: isize| n.unsigned_abs() <= NEAR;
                (near(a) && near(b)).then_some((a, b))
            };
            let (from, to) = numbers(&rest[..open]).ok_or_else(bad)?;
            let (anchor, head) = numbers(&rest[close + 1..]).ok_or_else(bad)?;
            Step::Replace { from, to, text: unquote(&rest[open..=close])?, anchor, head }
        }
        _ => parse_key(line).ok_or_else(bad)?,
    };
    let empty = matches!(&step, Step::Type(t) | Step::Insert { text: t, .. } if t.is_empty());
    if empty || step.len() > MAX_STEPS {
        return Err(bad());
    }
    Ok(step)
}

fn parse_key(line: &str) -> Option<Step> {
    let (mut name, mut word, mut select, mut times) = (Vec::new(), false, false, 1);
    let words: Vec<&str> = line.split_whitespace().collect();
    for (i, part) in words.iter().enumerate() {
        match *part {
            "word" => word = true,
            // "select all" is a key of its own.
            "select" if i > 0 => select = true,
            part => match part.strip_prefix('x').and_then(|n| n.parse::<usize>().ok()) {
                Some(n) => times = n,
                None => name.push(part),
            },
        }
    }
    let press = match name.as_slice() {
        ["page", "up", n] => Press::PageUp(n.parse().ok().filter(|n| (1..=10_000).contains(n))?),
        ["page", "down", n] => Press::PageDown(n.parse().ok().filter(|n| (1..=10_000).contains(n))?),
        name => {
            let name = name.join(" ");
            PRESSES.iter().find(|(n, _)| *n == name)?.1
        }
    };
    (1..=MAX_STEPS).contains(&times).then_some(Step::Key { press, word, select, times })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(text: &str) -> Buffer {
        let mut b = Buffer::new(text);
        b.auto_close = true;
        b
    }

    fn key(press: Press) -> Step {
        Step::key(press, false, false)
    }

    /// Replays as the app does, with `run` for commands.
    fn replay_with(b: &mut Buffer, steps: &[Step], times: Times, run: impl Fn(&mut Buffer, Command)) -> (Why, String) {
        let mut player = Player::new(steps, times, b);
        let why = loop {
            let turn = match player.turn(b) {
                Turn::Run(cmd) => {
                    run(b, cmd);
                    player.ran(b)
                }
                turn => turn,
            };
            if let Turn::Ended(why) = turn {
                break why;
            }
        };
        let said = player.finish(b, &why);
        (why, said)
    }

    fn replay(b: &mut Buffer, steps: &[Step], times: Times) -> (Why, String) {
        replay_with(b, steps, times, |_, _| {})
    }

    /// Records `steps` being done on a buffer.
    fn record(b: &mut Buffer, steps: &[Step]) -> Vec<Step> {
        let mut r = Recorder::start(b);
        for s in steps {
            r.perform(b, s.clone());
        }
        r.finish().0
    }

    #[test]
    fn what_was_done_is_recorded_and_merged() {
        let mut b = buf("one\ntwo\n");
        let steps = record(
            &mut b,
            &[
                Step::typed("-"),
                Step::typed(" "),
                key(Press::Down),
                key(Press::Home),
                key(Press::Home),
                key(Press::Up),
                key(Press::Up),
            ],
        );
        assert_eq!(b.text(), "- one\ntwo\n");
        let lines: Vec<String> = steps.iter().map(step_text).collect();
        // The second Up, on the first line, did nothing.
        assert_eq!(lines, ["type \"- \"", "down", "home x2", "up"]);
    }

    #[test]
    fn replaying_is_one_undo_step_and_stops_at_the_end() {
        let mut b = buf("one\ntwo\nthree");
        let steps = [key(Press::Home), Step::Type("- ".into()), key(Press::Down)];
        let (why, said) = replay(&mut b, &steps, Times::ToEnd);
        assert_eq!(b.text(), "- one\n- two\n- three");
        assert_eq!(why, Why::Stuck(key(Press::Down)));
        assert_eq!(said, "Macro replayed 2 times, then stopped: \"down\" did nothing here");
        assert!(b.undo());
        assert_eq!(b.text(), "one\ntwo\nthree");
        assert!(!b.undo(), "one step");
        assert!(b.redo());
        assert_eq!(b.text(), "- one\n- two\n- three");
    }

    #[test]
    fn earlier_undo_steps_stay() {
        let mut b = buf("x");
        b.type_text("a");
        b.insert_newline();
        let depth = b.undo_depth();
        replay(&mut b, &[Step::Type("bc d".into())], Times::Count(3));
        assert_eq!(b.undo_depth(), depth + 1);
        // Nothing done keeps undo and redo as they were.
        b.undo();
        let (undo, redo) = (b.undo_depth(), b.redo_depth());
        replay(&mut b, &[key(Press::Home)], Times::Count(1));
        assert_eq!((b.undo_depth(), b.redo_depth()), (undo, redo));
    }

    #[test]
    fn several_cursors_all_type() {
        let mut b = buf("a\nb\nc");
        b.set_selections(vec![Selection::cursor(0), Selection::cursor(2), Selection::cursor(4)], 0);
        let steps = [Step::Type("(".into()), key(Press::End), Step::Type(";".into())];
        let (why, _) = replay(&mut b, &steps, Times::Count(1));
        assert_eq!(why, Why::Done);
        // The bracket pairs only where it would when typed: not before a letter.
        assert_eq!(b.text(), "(a;\n(b;\n(c;");
        assert_eq!(b.selections().len(), 3);
        b.undo();
        assert_eq!(b.text(), "a\nb\nc");
        assert_eq!(b.selections().len(), 3);
    }

    #[test]
    fn brackets_pair_on_replay_as_when_recorded() {
        let mut b = buf("\n");
        let typed = "f(x)".chars().map(|c| Step::typed(&c.to_string())).collect::<Vec<_>>();
        let steps = record(&mut b, &typed);
        assert_eq!(b.text(), "f(x)\n");
        let mut again = buf("\n");
        replay(&mut again, &steps, Times::Count(1));
        assert_eq!(again.text(), "f(x)\n");
        assert_eq!(again.primary().head, 4);
    }

    #[test]
    fn a_macro_keeps_its_own_clipboard() {
        let mut b = buf("a one\nb two\n");
        let select_word = Step::key(Press::Right, true, true);
        let steps =
            record(&mut b, &[select_word, Step::Cut, key(Press::End), Step::Paste, key(Press::Down), key(Press::Home)]);
        let after_first = b.text();
        assert_ne!(after_first, "a one\nb two\n");
        replay(&mut b, &steps, Times::Count(1));
        assert!(b.text().starts_with("one") || b.text().starts_with(" one"), "{}", b.text());
        assert!(b.text().lines().nth(1).unwrap().ends_with('b') || b.text().lines().nth(1).unwrap().ends_with("b "));
        // Nothing copied: pasting does nothing, and that ends it.
        assert_eq!(replay(&mut b, &[Step::Paste], Times::Count(5)).0, Why::Stuck(Step::Paste));
        // Pasted text that came from elsewhere is kept.
        let mut r = Recorder::start(&mut b);
        r.paste(&mut b, "out\r\nside", false);
        assert_eq!(r.finish().0, [Step::Insert { text: "out\nside".into(), lines: false }]);
    }

    #[test]
    fn whole_lines_paste_above() {
        let mut b = buf("one\r\ntwo\r\n");
        let steps = [Step::Copy, key(Press::Down), Step::Paste];
        replay(&mut b, &steps, Times::Count(1));
        assert_eq!(b.text(), "one\r\none\r\ntwo\r\n");
    }

    #[test]
    fn what_the_app_put_in_is_seen_from_the_cursor() {
        // A completion: "pri" becomes "println!()", the cursor between the brackets.
        let mut b = buf("fn f() {\n    pri\n}\n");
        let at = b.line_end(1);
        b.set_single(Selection::cursor(at));
        let mut r = Recorder::start(&mut b);
        let mark = Mark::new(&b);
        b.apply_edits(vec![(at - 3, at, "println!()".into())]);
        b.set_single(Selection::cursor(at - 3 + 9));
        r.watch(&mark, &b);
        r.perform(&mut b, Step::typed("x"));
        let (steps, said) = r.finish();
        assert_eq!(said, "Macro recorded: 2 steps");
        assert_eq!(steps.len(), 2);

        let mut other = buf("pri\r\npri\r\n");
        other.set_selections(vec![Selection::cursor(3), Selection::cursor(8)], 0);
        let (why, _) = replay(&mut other, &steps, Times::Count(1));
        assert_eq!(why, Why::Done);
        assert_eq!(other.text(), "println!(x)\r\nprintln!(x)\r\n");
        // Where there's no room for it, it does nothing.
        let mut empty = buf("");
        let far = [Step::Replace { from: -3, to: 0, text: "x".into(), anchor: 1, head: 1 }];
        assert!(matches!(replay(&mut empty, &far, Times::Count(1)).0, Why::Stuck(_)));
        assert_eq!(empty.text(), "");
    }

    #[test]
    fn a_snippets_lines_and_stops_replay_in_either_line_ending() {
        let mut b = buf("\r\n");
        let mut r = Recorder::start(&mut b);
        let mark = Mark::new(&b);
        b.apply_edits(vec![(0, 0, "if a {\r\n    b\r\n}".into())]);
        b.set_single(Selection::new(3, 4));
        r.watch(&mark, &b);
        r.perform(&mut b, Step::typed("x"));
        // Tab to the next place.
        let mark = Mark::new(&b);
        b.set_single(Selection::new(12, 13));
        r.watch(&mark, &b);
        r.perform(&mut b, Step::typed("y"));
        assert_eq!(b.text(), "if x {\r\n    y\r\n}\r\n");
        let steps = r.finish().0;
        let mut unix = buf("\n");
        replay(&mut unix, &steps, Times::Count(1));
        assert_eq!(unix.text(), "if x {\n    y\n}\n");
    }

    #[test]
    fn changes_elsewhere_are_left_out_and_said() {
        let mut b = buf(&"line\n".repeat(2000));
        let mut r = Recorder::start(&mut b);
        r.perform(&mut b, Step::typed("a"));
        let mark = Mark::new(&b);
        let end = b.len_chars();
        b.apply_edits(vec![(end, end, "x".into())]);
        r.watch(&mark, &b);
        r.leave_out("mouse clicks");
        r.leave_out("mouse clicks");
        let (steps, said) = r.finish();
        assert_eq!(steps, [Step::Type("a".into())]);
        assert_eq!(said, "Macro recorded: 1 step. Left out: changes away from the cursor, mouse clicks");
    }

    #[test]
    fn undo_in_a_macro_stays_inside_it() {
        let mut b = buf("");
        b.type_text("k");
        let steps = record(&mut b, &[Step::typed("a"), Step::typed("b"), key(Press::Undo), Step::typed("c")]);
        assert_eq!(b.text(), "kc");
        replay(&mut b, &steps, Times::Count(2));
        assert_eq!(b.text(), "kccc");
        b.undo();
        assert_eq!(b.text(), "kc");
        // One that only undoes can't undo what came before it.
        let (why, _) = replay(&mut b, &[key(Press::Undo)], Times::Count(1));
        assert_eq!(why, Why::Stuck(key(Press::Undo)));
        assert_eq!(b.text(), "kc");
    }

    #[test]
    fn commands_run_through_the_caller_and_stop_when_they_do_nothing() {
        let mut b = buf("ab ab");
        b.set_single(Selection::new(0, 2));
        let steps = [Step::Command(Command::SelectNextOccurrence), Step::Type("x".into())];
        let next = |b: &mut Buffer, _: Command| b.add_next_occurrence();
        let (why, _) = replay_with(&mut b, &steps, Times::Count(1), next);
        assert_eq!((why, b.text().as_str()), (Why::Done, "x x"));
        // No match: it ends there.
        let mut b = buf("ab");
        b.set_single(Selection::new(0, 2));
        let (why, _) = replay_with(&mut b, &steps, Times::Count(9), next);
        assert_eq!(why, Why::Stuck(steps[0].clone()));
        assert_eq!(b.text(), "ab");
        // Another kind of command never runs, and macros aren't in macros.
        let (why, _) = replay_with(&mut b, &[Step::Command(Command::Save)], Times::Count(1), |_, _| panic!());
        assert!(matches!(why, Why::Stuck(_)));
        assert!(!recordable(Command::MacroReplay) && !recordable(Command::MacroRunSaved));
        assert!(crate::editor::commands::COMMANDS.iter().all(|(c, _)| !(recordable(*c) && is_macro_command(*c))));
        for cmd in crate::editor::commands::COMMANDS.iter().map(|(c, _)| *c).filter(|c| recordable(*c)) {
            assert!(!command_id(cmd).is_empty(), "{cmd:?}");
        }
    }

    #[test]
    fn it_never_goes_on_without_end() {
        // Moves away from the end: once is all.
        let mut b = buf("one\ntwo\n");
        assert_eq!(replay(&mut b, &[Step::Type("x".into())], Times::ToEnd).0, Why::NoProgress);
        assert_eq!(b.text(), "xone\ntwo\n");
        // Changes nothing: asked for often, done once.
        let (why, said) = replay(&mut b, &[key(Press::Top)], Times::Count(5));
        assert_eq!(why, Why::NoProgress);
        assert_eq!(said, "Macro replayed 2 times, then stopped: going on would get no further");
        // One that doubles its text runs into the limit.
        let mut b = buf("0123456789");
        let double = [key(Press::SelectAll), Step::Copy, key(Press::Bottom), Step::Paste];
        let (why, _) = replay(&mut b, &double, Times::Count(MAX_TIMES));
        assert_eq!(why, Why::Limit);
        assert!(b.len_chars() < 3 * MAX_GROWTH);
        b.undo();
        assert_eq!(b.text(), "0123456789");
        // Cancelled half way is still one step.
        let mut b = buf("");
        let mut player = Player::new(&[Step::Type("abc".into())], Times::Count(4), &mut b);
        (0..5).for_each(|_| assert_eq!(player.turn(&mut b), Turn::Went));
        assert_eq!(player.finish(&mut b, &Why::Cancelled), "Macro replayed once, then stopped: cancelled");
        assert_eq!(b.text(), "abca");
        b.undo();
        assert_eq!(b.text(), "");
        // A read-only document stays.
        b.read_only = true;
        assert!(matches!(replay(&mut b, &[Step::Type("a".into())], Times::Count(3)).0, Why::Stuck(_)));
        assert_eq!(b.text(), "");
    }

    #[test]
    fn counts_are_checked() {
        assert_eq!(Times::parse(" 12 "), Ok(Times::Count(12)));
        assert_eq!(Times::parse("End"), Ok(Times::ToEnd));
        for bad in ["", "0", "-1", "10001", "two"] {
            assert!(Times::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn steps_read_back_as_written() {
        let mut all = vec![
            Step::Type("a \"b\"\\\t é".into()),
            Step::Insert { text: "x\ny".into(), lines: false },
            Step::Insert { text: "x\n".into(), lines: true },
            Step::Copy,
            Step::Cut,
            Step::Paste,
            Step::Replace { from: -3, to: 0, text: "p \"q\" 1".into(), anchor: 2, head: -5 },
            Step::Command(Command::DeleteLines),
            Step::Key { press: Press::PageDown(30), word: false, select: true, times: 2 },
            Step::Key { press: Press::Right, word: true, select: true, times: 4 },
        ];
        all.extend(PRESSES.iter().map(|(_, p)| key(*p)));
        for step in all {
            let text = step_text(&step);
            assert!(!text.is_empty() && !text.contains('\n'), "{text}");
            assert_eq!(parse_step(&text), Ok(step), "{text}");
        }
        for bad in [
            "",
            "fly",
            "type hello",
            "type \"\"",
            "down x0",
            "down x99999999",
            "page down",
            "replace 1 \"a\" 0 0",
            "replace 0 999999999 \"\" 0 0",
            "command workbench.action.files.save",
            "command macros.replay",
            "command no.such",
            "copy that",
        ] {
            assert!(parse_step(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_full_recording_takes_no_more() {
        let mut b = buf("");
        let mut r = Recorder::start(&mut b);
        for _ in 0..MAX_STEPS + 10 {
            r.command(Command::ToggleLineComment, true);
        }
        assert!(r.full());
        let (steps, said) = r.finish();
        assert_eq!(steps.len(), MAX_STEPS);
        assert!(said.ends_with("(no more fit)"));
        assert_eq!(Recorder::default().finish().1, "Nothing was recorded");
    }
}
