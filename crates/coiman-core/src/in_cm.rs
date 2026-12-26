//! What all components in CM need (`crates/coiman-cm`).

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, PoisonError};

/// What was logged already: a component that fails does so for every key pressed.
static LOGGED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
const MOST_LOGGED: usize = 100;

/// What CM gave, or if it failed, what Rust gives.
pub(crate) fn or_in_rust<T>(what: &str, in_cm: Result<T, String>, in_rust: impl FnOnce() -> T) -> T {
    in_cm.unwrap_or_else(|why| {
        let message = format!("{what} in CM failed, so the code in Rust is used: {why}");
        let mut logged = LOGGED.lock().unwrap_or_else(PoisonError::into_inner);
        if logged.len() < MOST_LOGGED && !logged.contains(&message) {
            crate::applog::warn(&message);
            logged.insert(message);
        }
        drop(logged);
        in_rust()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_stands_in_when_cm_fails() {
        assert_eq!(or_in_rust("A test", Err("a panic".into()), || Some(1)), Some(1));
        assert_eq!(or_in_rust("A test", Err("a panic".into()), || Some(2)), Some(2));
        // "Nothing here" is an answer, not a failure.
        assert_eq!(or_in_rust("A test", Ok(None), || Some(1)), None);
        let logged = LOGGED.lock().unwrap();
        assert_eq!(logged.iter().filter(|m| m.starts_with("A test")).count(), 1);
    }
}
