//! Coiman IDE's in-app page preview: one borderless window over the editor's preview area,
//! showing a page of this computer (the live preview's) in the system's web engine, in a process
//! of its own so a page can't take the editor down. The editor starts it with the window to
//! stay above (`--owner <HWND>`) and talks to it in lines: commands on stdin (see `rules`),
//! and here on stdout `ready`, `title <t>`, `loaded <url>`, `blocked <url>`, `error <text>`.
//! It ends when stdin does.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod rules;

#[cfg(windows)]
fn main() {
    windows_main::run();
}

#[cfg(not(windows))]
fn main() {
    println!("error the page preview is for Windows for now");
}

#[cfg(windows)]
mod windows_main {
    use std::io::{BufRead, Write};

    use winit::application::ApplicationHandler;
    use winit::dpi::{PhysicalPosition, PhysicalSize};
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::platform::windows::WindowAttributesExtWindows;
    use winit::window::{Window, WindowAttributes, WindowId};
    use wry::dpi::{LogicalPosition, LogicalSize};
    use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

    use crate::rules::{self, Command};

    const OFF_SCREEN: PhysicalPosition<i32> = PhysicalPosition { x: -32_000, y: -32_000 };

    fn say(line: &str) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{}", line.replace(['\r', '\n'], " "));
        let _ = out.flush();
    }

    struct App {
        owner: isize,
        data: std::path::PathBuf,
        context: Option<WebContext>,
        window: Option<Window>,
        webview: Option<WebView>,
        first_url: Option<String>,
        visible: bool,
        place: (i32, i32),
    }

    impl App {
        fn start(&mut self, loop_: &ActiveEventLoop) -> Result<(), String> {
            let mut attributes = WindowAttributes::default()
                .with_title("Page preview")
                .with_decorations(false)
                .with_resizable(false)
                // Never hidden and shown again (showing would take the focus from the editor):
                // it waits off the screen instead.
                .with_visible(true)
                .with_active(false)
                .with_position(OFF_SCREEN)
                .with_inner_size(PhysicalSize::new(800, 600))
                .with_skip_taskbar(true);
            if self.owner != 0 {
                attributes = attributes.with_owner_window(self.owner);
            }
            let window = loop_.create_window(attributes).map_err(|e| e.to_string())?;
            let mut context = WebContext::new(Some(self.data.clone()));
            let webview = WebViewBuilder::new_with_web_context(&mut context)
                .with_additional_browser_args(rules::BROWSER_ARGS)
                // The page's own tools (DOM, CSS, network, console): F12 or the editor's button.
                .with_initialization_script_for_main_only(rules::NO_WEBRTC, false)
                .with_devtools(true)
                .with_clipboard(false)
                .with_url(self.first_url.as_deref().unwrap_or("about:blank"))
                .with_navigation_handler(|url| {
                    let ok = rules::allowed(&url);
                    if !ok {
                        say(&format!("blocked {url}"));
                    }
                    ok
                })
                .with_new_window_req_handler(|url, _| {
                    say(&format!("blocked {url}"));
                    NewWindowResponse::Deny
                })
                .with_download_started_handler(|url, _| {
                    say(&format!("blocked {url}"));
                    false
                })
                .with_document_title_changed_handler(|title| say(&format!("title {title}")))
                .with_on_page_load_handler(|event, url| {
                    if matches!(event, wry::PageLoadEvent::Finished) {
                        say(&format!("loaded {url}"));
                    }
                })
                .build(&window)
                .map_err(|e| e.to_string())?;
            self.window = Some(window);
            self.webview = Some(webview);
            self.context = Some(context);
            Ok(())
        }

        fn fit(&self) {
            if let (Some(window), Some(webview)) = (&self.window, &self.webview) {
                let size = window.inner_size().to_logical::<f64>(window.scale_factor());
                let _ = webview.set_bounds(Rect {
                    position: LogicalPosition::new(0.0, 0.0).into(),
                    size: LogicalSize::new(size.width, size.height).into(),
                });
            }
        }

        fn apply(&mut self, command: Command, loop_: &ActiveEventLoop) {
            let Some(window) = &self.window else { return };
            match command {
                Command::Rect(x, y, w, h) => {
                    self.place = (x, y);
                    if self.visible {
                        window.set_outer_position(PhysicalPosition::new(x, y));
                    }
                    let _ = window.request_inner_size(PhysicalSize::new(w.max(1), h.max(1)));
                    self.fit();
                }
                Command::Url(url) => {
                    if rules::allowed(&url) {
                        if let Some(w) = &self.webview
                            && let Err(e) = w.load_url(&url)
                        {
                            say(&format!("error {e}"));
                        }
                    } else {
                        say(&format!("blocked {url}"));
                    }
                }
                Command::Show => {
                    self.visible = true;
                    window.set_outer_position(PhysicalPosition::new(self.place.0, self.place.1));
                }
                Command::Hide => {
                    self.visible = false;
                    window.set_outer_position(OFF_SCREEN);
                }
                Command::Reload => {
                    if let Some(w) = &self.webview {
                        let _ = w.reload();
                    }
                }
                Command::DevTools => {
                    if let Some(w) = &self.webview {
                        w.open_devtools();
                    }
                }
                Command::Quit => loop_.exit(),
            }
        }
    }

    impl ApplicationHandler<Command> for App {
        fn resumed(&mut self, loop_: &ActiveEventLoop) {
            if self.window.is_some() {
                return;
            }
            match self.start(loop_) {
                Ok(()) => say("ready"),
                Err(e) => {
                    say(&format!("error the web engine couldn't start: {e}"));
                    loop_.exit();
                }
            }
        }

        fn user_event(&mut self, loop_: &ActiveEventLoop, command: Command) {
            self.apply(command, loop_);
        }

        fn window_event(&mut self, loop_: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            match event {
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.fit(),
                WindowEvent::CloseRequested => loop_.exit(),
                _ => {}
            }
        }
    }

    /// A profile folder of this run's own (cookies, storage and cache last no longer than it).
    fn profile() -> std::path::PathBuf {
        let root = std::env::temp_dir().join("coiman-preview");
        // Old ones. Renamed first: that fails for a folder of a run still going, which holds files
        // of its own open, so nothing of it is taken away.
        if let Ok(entries) = std::fs::read_dir(&root) {
            for e in entries.flatten() {
                let gone = root.join(format!("old-{}-{}", std::process::id(), e.file_name().to_string_lossy()));
                if std::fs::rename(e.path(), &gone).is_ok() {
                    let _ = std::fs::remove_dir_all(gone);
                }
            }
        }
        root.join(std::process::id().to_string())
    }

    pub fn run() {
        let mut owner = 0isize;
        let mut url = None;
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--owner" => owner = args.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                "--url" => url = args.next(),
                _ => {}
            }
        }
        if url.as_deref().is_some_and(|u| !rules::allowed(u)) {
            say("error only pages of this computer are shown");
            return;
        }
        let event_loop = match EventLoop::<Command>::with_user_event().build() {
            Ok(l) => l,
            Err(e) => {
                say(&format!("error {e}"));
                return;
            }
        };
        event_loop.set_control_flow(ControlFlow::Wait);
        {
            let proxy = event_loop.create_proxy();
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines() {
                    let Ok(line) = line else { break };
                    if let Some(c) = rules::parse(&line)
                        && proxy.send_event(c).is_err()
                    {
                        break;
                    }
                }
                // The editor has gone: so does this.
                let _ = proxy.send_event(Command::Quit);
            });
        }
        let data = profile();
        let mut app = App {
            owner,
            data: data.clone(),
            context: None,
            window: None,
            webview: None,
            first_url: url,
            visible: false,
            place: (0, 0),
        };
        let _ = event_loop.run_app(&mut app);
        drop(app);
        // The engine's own processes let go of its files a moment after the window.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&data).is_ok() || !data.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
}
