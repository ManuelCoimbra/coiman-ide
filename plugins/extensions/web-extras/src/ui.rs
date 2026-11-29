//! What the three views share: the state, what's saved, and pieces of a panel.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::coiman::plugin::host;
use crate::coiman::plugin::types::{Block, Button, FieldKind, Form, FormField, FormValues, Row, Span};
use crate::{graphql, load_view, request, ws};

pub const RED: u32 = 0xE5484D;
pub const AMBER: u32 = 0xE2A33D;
pub const GREEN: u32 = 0x3FB950;
pub const DIM: u32 = 0x8B949E;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Graphql,
    WebSocket,
    Load,
}

#[derive(Default)]
pub struct State {
    pub tab: Tab,
    pub graphql: graphql::State,
    pub ws: ws::State,
    pub load: load_view::State,
    /// A redraw is asked for already.
    pub redraw: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    graphql: graphql::Kept,
    ws: ws::Kept,
    load: load_view::Kept,
}

pub fn load() {
    let kept: Kept = serde_json::from_str(&host::storage_read()).unwrap_or_default();
    with(|s| {
        s.graphql.kept = kept.graphql;
        s.ws.kept = kept.ws;
        s.load.kept = kept.load;
    });
}

/// Keeps what's to be kept: addresses, headers (secrets only named), history, results.
pub fn save() {
    let kept = with(|s| Kept { graphql: s.graphql.kept.to_save(), ws: s.ws.kept.to_save(), load: s.load.kept.clone() });
    if let Err(e) = host::storage_write(&serde_json::to_string(&kept).unwrap_or_default()) {
        host::show_message(&format!("Couldn't keep it: {e}"));
    }
}

/// Draws the panel once for many messages.
pub fn redraw_soon() {
    if !with(|s| std::mem::replace(&mut s.redraw, true)) {
        host::continue_later("redraw");
    }
}

pub fn environment(name: &str) -> Result<Option<String>, String> {
    host::environment_variable(name)
}

/// The local time of day of a moment.
pub fn time_of_day(millis: i64) -> String {
    let offset = i64::from(host::now().utc_offset_minutes) * 60;
    let (_, _, _, h, m, s, _) = request::civil(millis.div_euclid(1000) + offset);
    format!("{h:02}:{m:02}:{s:02}")
}

pub fn span(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: false }
}

pub fn mono(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: true }
}

pub fn bold(text: &str) -> Span {
    Span { text: text.to_owned(), color: None, bold: true, monospace: false }
}

pub fn button(label: &str, command: &str, argument: &str) -> Button {
    Button { label: label.to_owned(), command: command.to_owned(), argument: argument.to_owned() }
}

pub fn bar(buttons: Vec<Button>) -> Block {
    Block::Rows(vec![Row { cells: vec![], buttons }])
}

pub fn field(id: &str, label: &str, kind: FieldKind, value: &str, hint: &str) -> FormField {
    FormField {
        id: id.to_owned(),
        label: label.to_owned(),
        kind,
        value: value.to_owned(),
        options: vec![],
        hint: hint.to_owned(),
    }
}

pub fn choice(id: &str, label: &str, value: &str, options: &[&str]) -> FormField {
    FormField {
        options: options.iter().map(|o| (*o).to_owned()).collect(),
        ..field(id, label, FieldKind::Choice, value, "")
    }
}

pub fn form(id: &str, fields: Vec<FormField>, buttons: &[&str]) -> Block {
    Block::Form(Form { id: id.to_owned(), fields, buttons: buttons.iter().map(|b| (*b).to_owned()).collect() })
}

/// What a form's field held.
pub fn value(f: &FormValues, id: &str) -> String {
    f.values.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone()).unwrap_or_default()
}
