//! What the preview may show, and the commands the editor sends. No window calls: tested alone.

/// What the editor asks for, one line on stdin.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Where the window goes: x, y, width and height in screen pixels.
    Rect(i32, i32, u32, u32),
    Url(String),
    Show,
    Hide,
    Reload,
    DevTools,
    Quit,
}

pub fn parse(line: &str) -> Option<Command> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    Some(match word {
        "rect" => {
            let mut n = rest.split_whitespace();
            let x = n.next()?.parse().ok()?;
            let y = n.next()?.parse().ok()?;
            let w = n.next()?.parse().ok()?;
            let h = n.next()?.parse().ok()?;
            Command::Rect(x, y, w, h)
        }
        "url" if !rest.trim().is_empty() => Command::Url(rest.trim().to_owned()),
        "show" => Command::Show,
        "hide" => Command::Hide,
        "reload" => Command::Reload,
        "devtools" => Command::DevTools,
        "quit" => Command::Quit,
        _ => return None,
    })
}

/// Whether a page may be shown: only this computer's (`http://127.0.0.1`, `localhost`, `[::1]`),
/// any port, and blank pages. Everything else (the web, `file:`, `data:`) isn't.
pub fn allowed(url: &str) -> bool {
    if url == "about:blank" || url.starts_with("about:blank#") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    // A name before an @ is a login: never asked for here.
    if host_port.contains('@') {
        return false;
    }
    let host = match host_port.strip_prefix('[') {
        Some(v6) => match v6.split_once(']') {
            Some((h, after)) => {
                if !after.is_empty() && !after.strip_prefix(':').is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()))
                {
                    return false;
                }
                format!("[{h}]")
            }
            None => return false,
        },
        None => {
            let (h, port) = host_port.split_once(':').unwrap_or((host_port, ""));
            if !port.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            h.to_owned()
        }
    };
    matches!(host.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "[::1]")
}

/// Chromium's arguments for a page that reaches nothing but this computer: every other host
/// name and address resolves to nothing, for the page and for the engine's own background work.
pub const BROWSER_ARGS: &str = "--host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE 127.0.0.1 , EXCLUDE localhost , EXCLUDE [::1]\" \
--no-proxy-server --force-webrtc-ip-handling-policy=disable_non_proxied_udp --disable-background-networking --disable-component-update --disable-sync --no-pings \
--disable-default-apps --disable-domain-reliability --no-first-run \
--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,OptimizationHints,Translate";

/// Run before anything of the page's, in every frame: WebRTC can send to any address without
/// going through the host rules, so a preview page doesn't have it.
pub const NO_WEBRTC: &str = "for (const n of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel']) { try { Object.defineProperty(window, n, { value: undefined, writable: false, configurable: false }); } catch {} }";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer() {
        for ok in [
            "http://127.0.0.1:4100/index.html?rc=1",
            "http://localhost/",
            "http://LOCALHOST:5173/#x",
            "http://[::1]:8080/a",
            "about:blank",
        ] {
            assert!(allowed(ok), "{ok}");
        }
        for no in [
            "https://127.0.0.1/",
            "http://example.com/",
            "http://127.0.0.1.example.com/",
            "http://localhost@evil.com/",
            "http://user@127.0.0.1/",
            "http://[::1]evil.com/",
            "file:///C:/Windows/win.ini",
            "data:text/html,<p>x</p>",
            "javascript:alert(1)",
            "about:config",
            "http://127.0.0.1:99a/",
            "http:///x",
            "",
        ] {
            assert!(!allowed(no), "{no}");
        }
    }

    #[test]
    fn commands() {
        assert_eq!(parse("rect -10 20 300 400\r\n"), Some(Command::Rect(-10, 20, 300, 400)));
        assert_eq!(parse("rect 1 2 3"), None);
        assert_eq!(parse("url http://127.0.0.1:1/a b"), Some(Command::Url("http://127.0.0.1:1/a b".into())));
        assert_eq!(parse("url  "), None);
        assert_eq!(parse("show"), Some(Command::Show));
        assert_eq!(parse("quit"), Some(Command::Quit));
        assert_eq!(parse("explode"), None);
    }

    #[test]
    fn args_map_everything_else_to_nothing() {
        assert!(BROWSER_ARGS.contains("MAP * ~NOTFOUND"));
        assert!(BROWSER_ARGS.contains("--no-proxy-server"));
        assert!(BROWSER_ARGS.contains("disable_non_proxied_udp"), "WebRTC can't send UDP out either");
    }
}
