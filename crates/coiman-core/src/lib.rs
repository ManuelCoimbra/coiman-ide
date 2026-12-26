//! Coiman IDE's editor core: text buffer, documents, syntax highlighting,
//! settings, themes, sessions and workspace services. No UI dependencies, so
//! everything here can be tested and benchmarked headlessly.

pub mod analysis;
pub mod appearance;
pub mod applog;
pub mod build;
pub mod data;
pub mod desktop_entry;
pub mod editor;
pub mod extensions;
pub mod i18n;
#[cfg(feature = "cm")]
mod in_cm;
pub mod language;
pub mod launch;
pub mod mobile;
pub mod packs;
pub mod platform;
pub mod project;
pub mod screen;
pub mod selection;
pub mod settings;
pub mod terminal;
