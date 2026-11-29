//! Web Extras: a GraphQL explorer through curl, a WebSocket client through Node or Python, and
//! load and stress tests with k6, oha, hey, ab or wrk. It connects only on a click that names the
//! host, through a program the user approved, and installs nothing.

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

// The HTTP Client's reading of `.http` files: the same file, so both read them alike.
#[allow(dead_code)]
#[path = "../../http-client/src/assert.rs"]
mod assert;
pub mod graphql;
pub mod load;
pub mod load_view;
pub mod net;
#[allow(dead_code)]
#[path = "../../http-client/src/request.rs"]
mod request;
pub mod schema;
pub mod ui;
pub mod ws;

use coiman::plugin::host;
use coiman::plugin::types::{Block, CodeLens};
use ui::{Tab, bar, button, with};

const PANEL: &str = "web-extras";

fn render() {
    let tab = with(|s| s.tab);
    let tabs = [
        (Tab::Graphql, "GraphQL", "graphql"),
        (Tab::WebSocket, "WebSocket", "websocket"),
        (Tab::Load, "Load test", "load"),
    ];
    let mut b: Vec<Block> = vec![bar(tabs
        .iter()
        .map(|(t, label, id)| button(&if *t == tab { format!("▸ {label}") } else { (*label).to_owned() }, id, ""))
        .collect())];
    match tab {
        Tab::Graphql => graphql::panel(&mut b),
        Tab::WebSocket => ws::panel(&mut b),
        Tab::Load => load_view::panel(&mut b),
    }
    host::set_panel(PANEL, &b);
}

/// "Load test" above each request of the `.http` file in front.
fn lenses() {
    let Ok(Some(doc)) = host::active_document() else { return };
    if doc.path.is_empty() || !request::is_http_file(&doc.path) {
        return;
    }
    let lenses: Vec<CodeLens> = request::parse(&doc.text)
        .requests
        .iter()
        .map(|r| CodeLens {
            line: r.line as u32 + 1,
            title: "Load test".into(),
            command: "load-request".into(),
            argument: r.line.to_string(),
        })
        .collect();
    host::set_code_lenses(&doc.path, &lenses);
}

fn command(id: &str, arg: &str) -> Result<(), String> {
    match id {
        "graphql" => {
            with(|s| s.tab = Tab::Graphql);
            graphql::look();
        }
        "graphql-file" => {
            with(|s| s.tab = Tab::Graphql);
            graphql::read_active()?;
        }
        "websocket" => with(|s| s.tab = Tab::WebSocket),
        "load" => with(|s| s.tab = Tab::Load),
        "load-request" => {
            load_view::choose(arg)?;
            with(|s| s.tab = Tab::Load);
        }
        _ => graphql::command(id, arg)
            .or_else(|| ws::command(id, arg))
            .or_else(|| load_view::command(id, arg))
            .unwrap_or_else(|| Err(format!("unknown command {id}")))?,
    }
    render();
    Ok(())
}

struct Plugin;

impl Guest for Plugin {
    fn activate() -> Result<(), String> {
        ui::load();
        // What a run or a connection left when the editor was stopped in the middle.
        let _ = host::data_remove("ws");
        load_view::clean();
        lenses();
        Ok(())
    }

    fn run_command(id: String, argument: String) -> Result<(), String> {
        command(&id, &argument)
    }

    fn on_event(event: Event) {
        match event {
            Event::JobFinished(job) => {
                if graphql::finished(&job) || ws::finished(&job) || load_view::finished(&job) {
                    render();
                }
            }
            Event::JobLine(l) => {
                ws::line(l.id, &l.line);
            }
            Event::FormSubmitted(f) => {
                if graphql::submitted(&f) || ws::submitted(&f) || load_view::submitted(&f) {
                    render();
                }
            }
            Event::Resumed(_) => {
                with(|s| s.redraw = false);
                // A view that isn't shown is drawn when it is.
                if with(|s| s.tab == Tab::WebSocket) {
                    render();
                }
            }
            Event::Opened(_) | Event::ActiveChanged(_) | Event::Edited(_) => lenses(),
            _ => {}
        }
    }
}

export!(Plugin);
