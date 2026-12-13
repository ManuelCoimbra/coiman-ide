//! Whether the system is set to move less: Windows' Animation effects, the Mac's Reduce
//! motion, GNOME's Reduced animation.

use std::sync::atomic::{AtomicBool, Ordering};

static LESS: AtomicBool = AtomicBool::new(false);

/// As last read by [`read_again`]; false until then.
pub fn system_reduces() -> bool {
    LESS.load(Ordering::Relaxed)
}

/// Reads the system's setting on a thread, since some systems answer through a program.
/// Calls `changed` if it isn't what it was.
pub fn read_again(changed: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        if let Some(less) = forced().or_else(read)
            && LESS.swap(less, Ordering::Relaxed) != less
        {
            changed();
        }
    });
}

/// `COIMAN_SYSTEM_MOTION=less` or `full` stands in for the system's setting, to try it without
/// changing the computer's.
fn forced() -> Option<bool> {
    match std::env::var("COIMAN_SYSTEM_MOTION").ok()?.trim() {
        "less" => Some(true),
        "full" => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
fn read() -> Option<bool> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut i32, flags: u32) -> i32;
    }
    const GET_CLIENT_AREA_ANIMATION: u32 = 0x1042;
    let mut on = 1i32;
    // SAFETY: this action writes one BOOL, which `on` has room for.
    let ok = unsafe { SystemParametersInfoW(GET_CLIENT_AREA_ANIMATION, 0, &mut on, 0) };
    (ok != 0).then_some(on == 0)
}

#[cfg(target_os = "macos")]
fn read() -> Option<bool> {
    // Never set means off, and is told as an error.
    Some(asked("defaults", &["read", "com.apple.universalaccess", "reduceMotion"]).is_some_and(|t| t == "1"))
}

#[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
fn read() -> Option<bool> {
    asked("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"]).map(|t| t == "false")
}

#[cfg(target_os = "android")]
fn read() -> Option<bool> {
    None
}

/// What a program of the system prints, if it's there.
#[cfg(all(unix, not(target_os = "android")))]
fn asked(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    /// Whatever the answer is, asking gives one on Windows and the Mac, and fails quietly where
    /// there is nobody to ask.
    #[test]
    fn the_system_answers() {
        let answer = super::read();
        assert!(answer.is_some() || !cfg!(any(windows, target_os = "macos")));
    }
}
