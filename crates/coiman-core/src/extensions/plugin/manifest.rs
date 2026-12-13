//! `plugin.toml`: who a plugin is, what it may do (permissions) and what it
//! adds to the editor (contribution points). The editor draws every
//! contribution itself; a plugin only fills them with data.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// A capability the user grants a plugin. Host calls that need one fail
/// with `permission denied: <name>` without it.
/// In `programs`: those the plugin builds in its own folder, started as `./name`.
pub const OWN_PROGRAMS: &str = "./";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    WorkspaceRead,
    WorkspaceWrite,
    EditorRead,
    EditorWrite,
    LanguageServer,
    Terminal,
    Environment,
    Serial,
}

impl Permission {
    pub const ALL: [Permission; 8] = [
        Permission::WorkspaceRead,
        Permission::WorkspaceWrite,
        Permission::EditorRead,
        Permission::EditorWrite,
        Permission::LanguageServer,
        Permission::Terminal,
        Permission::Environment,
        Permission::Serial,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Permission::WorkspaceRead => "workspace-read",
            Permission::WorkspaceWrite => "workspace-write",
            Permission::EditorRead => "editor-read",
            Permission::EditorWrite => "editor-write",
            Permission::LanguageServer => "language-server",
            Permission::Terminal => "terminal",
            Permission::Environment => "environment",
            Permission::Serial => "serial",
        }
    }

    /// What granting it allows, for the consent prompt.
    pub fn describe(self) -> &'static str {
        match self {
            Permission::WorkspaceRead => "Read files in the open folder",
            Permission::WorkspaceWrite => "Create and change files in the open folder",
            Permission::EditorRead => "Read the text of the active editor, including unsaved changes",
            Permission::EditorWrite => "Type text into the active editor",
            Permission::LanguageServer => "Send requests to the language server of the active file",
            Permission::Terminal => {
                "See and type the command lines of your terminals, read your shells' history files and ssh \
                 config, and list folders outside the open folder"
            }
            Permission::Environment => "Read your environment variables, which may hold passwords and keys",
            Permission::Serial => "List, open and talk to the serial ports of this computer (boards on USB)",
        }
    }
}

/// Editor events a plugin can subscribe to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventKind {
    Opened,
    Saved,
    ActiveChanged,
    Edited,
    /// A command sent with Enter in a shell.
    TerminalCommand,
    /// Ctrl+Space in a shell.
    TerminalSuggest,
    /// Files deleted in the editor.
    Deleted,
    /// A file renamed in the editor.
    Renamed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Alignment {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandDecl {
    pub id: String,
    /// Shown in the Command Palette, e.g. "Word Count: Show Report".
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusItemDecl {
    pub id: String,
    #[serde(default)]
    pub alignment: Alignment,
    /// Command run when the item is clicked.
    #[serde(default)]
    pub command: Option<String>,
}

/// A bottom panel tab or a tree view section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewDecl {
    pub id: String,
    pub title: String,
    /// The command that fills it: a panel shown with nothing in it yet runs this once, for
    /// the folder open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// A system an extension works on, as `platforms` names it in `plugin.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Linux,
    Macos,
    Android,
}

impl Platform {
    /// The system Coiman runs on, if it's one of the four.
    pub fn here() -> Option<Self> {
        match std::env::consts::OS {
            "windows" => Some(Self::Windows),
            "linux" => Some(Self::Linux),
            "macos" => Some(Self::Macos),
            "android" => Some(Self::Android),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Linux => "Linux",
            Self::Macos => "macOS",
            Self::Android => "Android",
        }
    }
}

/// This Coiman's version, for an extension's `coiman` field.
pub const COIMAN_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// `<publisher>.<name>`, lowercase letters, digits and `-`.
    pub id: String,
    pub name: String,
    /// `major.minor.patch`.
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub permissions: BTreeSet<Permission>,
    /// Programs it wants to start, by name, each approved by the user. They run
    /// outside the sandbox. `"./"` is the programs it builds in its own folder.
    #[serde(default)]
    pub programs: BTreeSet<String>,
    #[serde(default)]
    pub events: BTreeSet<EventKind>,
    #[serde(default)]
    pub commands: Vec<CommandDecl>,
    #[serde(default)]
    pub status_items: Vec<StatusItemDecl>,
    #[serde(default)]
    pub panels: Vec<ViewDecl>,
    #[serde(default)]
    pub tree_views: Vec<ViewDecl>,
    #[serde(default)]
    pub languages: Vec<LanguageDecl>,
    /// Files this plugin opens in place of the editor: by extension, and by how they start.
    #[serde(default)]
    pub openers: Vec<OpenerDecl>,
    /// Memory it may use, in MB (64 when not said, at most 1024): for one that reads large
    /// files, like programs to measure.
    #[serde(default)]
    pub memory: Option<u32>,
    /// The oldest Coiman it works with, `major.minor.patch`. Not said: any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coiman: Option<String>,
    /// The systems it works on. Not said: all of them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub platforms: BTreeSet<Platform>,
}

/// Files a plugin opens: a file with one of `extensions` (without the dot, any case) that starts
/// with `starts_with` (if given) runs the plugin's `command` with its absolute path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenerDecl {
    pub extensions: Vec<String>,
    #[serde(default)]
    pub starts_with: String,
    pub command: String,
}

/// A language for file extensions the editor doesn't know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageDecl {
    pub name: String,
    pub extensions: Vec<String>,
    #[serde(default)]
    pub line_comment: Option<String>,
}

/// The most memory a plugin may ask for, in MB.
pub const MAX_MEMORY_MB: u32 = 1024;

/// Parses and checks a `plugin.toml`.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let m: Manifest = toml::from_str(text).map_err(|e| format!("plugin.toml: {}", e.message()))?;
    m.validate()?;
    Ok(m)
}

fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn valid_local_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

impl Manifest {
    /// Why it can't run in this Coiman, on this system: `None` when it can.
    pub fn misfit(&self) -> Option<String> {
        self.misfit_for(COIMAN_VERSION, Platform::here())
    }

    pub fn misfit_for(&self, coiman: &str, here: Option<Platform>) -> Option<String> {
        if let Some(needs) = &self.coiman
            && let (Some(a), Some(b)) = (parse_version(needs), parse_version(coiman))
            && a > b
        {
            return Some(format!("it needs Coiman {needs} or later; this is {coiman}"));
        }
        if !self.platforms.is_empty() && !here.is_some_and(|p| self.platforms.contains(&p)) {
            let on: Vec<&str> = self.platforms.iter().map(|p| p.title()).collect();
            let here = here.map_or(std::env::consts::OS, Platform::title);
            return Some(format!("it works on {}, not {here}", on.join(", ")));
        }
        None
    }

    pub fn publisher(&self) -> &str {
        self.id.split('.').next().unwrap_or("")
    }

    pub fn validate(&self) -> Result<(), String> {
        match self.id.split_once('.') {
            Some((publisher, name)) if valid_name(publisher) && valid_name(name) => {}
            _ => return Err(format!("plugin id \"{}\" must look like publisher.name (a-z, 0-9, -)", self.id)),
        }
        if self.name.trim().is_empty() {
            return Err("plugin.toml: name is empty".to_owned());
        }
        if parse_version(&self.version).is_none() {
            return Err(format!("version \"{}\" must look like 1.2.3", self.version));
        }
        if let Some(coiman) = &self.coiman
            && parse_version(coiman).is_none()
        {
            return Err(format!("coiman = \"{coiman}\" must look like 0.11.0"));
        }
        // A bare name, found on PATH: approving `git` can't mean some other file.
        for program in &self.programs {
            if program == OWN_PROGRAMS {
                continue;
            }
            let plain = !program.is_empty() && program.chars().all(|c| c.is_alphanumeric() || "-_.+".contains(c));
            if !plain || program.starts_with('.') {
                return Err(format!("program \"{program}\" must be a bare name, not a path or a command line"));
            }
        }
        let groups: [(&str, Vec<&str>); 4] = [
            ("command", self.commands.iter().map(|c| c.id.as_str()).collect()),
            ("status item", self.status_items.iter().map(|c| c.id.as_str()).collect()),
            ("panel", self.panels.iter().map(|c| c.id.as_str()).collect()),
            ("tree view", self.tree_views.iter().map(|c| c.id.as_str()).collect()),
        ];
        for (kind, ids) in &groups {
            let mut seen = BTreeSet::new();
            for id in ids {
                if !valid_local_id(id) {
                    return Err(format!("{kind} id \"{id}\" is not valid (letters, digits, - _ .)"));
                }
                if !seen.insert(*id) {
                    return Err(format!("{kind} id \"{id}\" is declared twice"));
                }
            }
        }
        if let Some(mb) = self.memory
            && !(16..=MAX_MEMORY_MB).contains(&mb)
        {
            return Err(format!("memory = {mb}: from 16 to {MAX_MEMORY_MB} (MB)"));
        }
        for view in self.panels.iter().chain(&self.tree_views) {
            if let Some(c) = &view.command
                && !self.commands.iter().any(|d| &d.id == c)
            {
                return Err(format!("\"{}\" is filled by undeclared command \"{c}\"", view.id));
            }
        }
        for item in &self.status_items {
            if let Some(c) = &item.command
                && !self.commands.iter().any(|d| &d.id == c)
            {
                return Err(format!("status item \"{}\" runs undeclared command \"{c}\"", item.id));
            }
        }
        Ok(())
    }
}

/// `"1.2.3"` → `(1, 2, 3)`.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut parts = v.trim().split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// Whether `candidate` is a later version than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// What changes between two versions of a plugin, shown before updating.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestDiff {
    pub added_permissions: Vec<Permission>,
    pub removed_permissions: Vec<Permission>,
    pub added_programs: Vec<String>,
    pub added_events: Vec<EventKind>,
    /// Contributions as "Command: Title", "Panel: Title"…
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl ManifestDiff {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

fn contributions(m: &Manifest) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    out.extend(m.commands.iter().map(|c| format!("Command: {}", c.title)));
    out.extend(m.status_items.iter().map(|c| format!("Status item: {}", c.id)));
    out.extend(m.panels.iter().map(|c| format!("Panel: {}", c.title)));
    out.extend(m.tree_views.iter().map(|c| format!("Tree view: {}", c.title)));
    out.extend(m.languages.iter().map(|l| format!("Language: {}", l.name)));
    out
}

pub fn diff(old: &Manifest, new: &Manifest) -> ManifestDiff {
    let (a, b) = (contributions(old), contributions(new));
    ManifestDiff {
        added_permissions: new.permissions.difference(&old.permissions).copied().collect(),
        removed_permissions: old.permissions.difference(&new.permissions).copied().collect(),
        added_programs: new.programs.difference(&old.programs).cloned().collect(),
        added_events: new.events.difference(&old.events).copied().collect(),
        added: b.difference(&a).cloned().collect(),
        removed: a.difference(&b).cloned().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
id = "example.word-count"
name = "Word Count"
version = "1.2.0"
permissions = ["editor-read"]
events = ["saved", "active-changed"]

[[commands]]
id = "report"
title = "Word Count: Show Report"

[[status_items]]
id = "count"
alignment = "right"
command = "report"

[[panels]]
id = "report"
title = "Words"
command = "report"
"#;

    #[test]
    fn programs_must_be_bare_names() {
        let with = |program: &str| {
            parse(&format!("id = \"a.b\"\nname = \"x\"\nversion = \"1.0.0\"\nprograms = [\"{program}\"]\n"))
        };
        assert!(with("./").is_ok(), "what it builds itself");
        assert!(
            with("git").is_ok() && with("rust-analyzer").is_ok() && with("python3.12").is_ok() && with("g++").is_ok()
        );
        for bad in ["/bin/sh", "C:/x.exe", "..", ".hidden", "git status", "a/b", "./a", ""] {
            assert!(with(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn says_where_it_fits() {
        let base = "id = \"a.b\"\nname = \"x\"\nversion = \"1.0.0\"\n";
        let any = parse(base).unwrap();
        assert_eq!(any.misfit_for("0.11.0", Some(Platform::Android)), None, "not said: anywhere");
        assert_eq!(any.misfit_for("0.11.0", None), None);

        let m = parse(&format!("{base}coiman = \"0.12.0\"\nplatforms = [\"windows\", \"linux\"]\n")).unwrap();
        assert_eq!(m.misfit_for("0.12.0", Some(Platform::Linux)), None);
        assert_eq!(m.misfit_for("1.0.0", Some(Platform::Windows)), None);
        assert_eq!(
            m.misfit_for("0.11.3", Some(Platform::Windows)).as_deref(),
            Some("it needs Coiman 0.12.0 or later; this is 0.11.3")
        );
        assert_eq!(
            m.misfit_for("0.12.0", Some(Platform::Macos)).as_deref(),
            Some("it works on Windows, Linux, not macOS")
        );

        assert!(parse(&format!("{base}coiman = \"0.12\"\n")).is_err(), "a whole version");
        assert!(parse(&format!("{base}platforms = [\"beos\"]\n")).is_err(), "a system it knows");
    }

    #[test]
    fn parses_validates_and_diffs() {
        let m = parse(SAMPLE).unwrap();
        assert_eq!(m.publisher(), "example");
        assert!(m.permissions.contains(&Permission::EditorRead));
        assert_eq!(m.status_items[0].alignment, Alignment::Right);

        assert_eq!(m.panels[0].command.as_deref(), Some("report"), "what fills it");
        let bad = SAMPLE.replace(
            "alignment = \"right\"
command = \"report\"",
            "alignment = \"right\"
command = \"missing\"",
        );
        assert!(parse(&bad).unwrap_err().contains("undeclared command"));
        let bad = SAMPLE.replace(
            "title = \"Words\"
command = \"report\"",
            "title = \"Words\"
command = \"missing\"",
        );
        assert!(parse(&bad).unwrap_err().contains("filled by undeclared command"));
        assert!(parse(&SAMPLE.replace("example.word-count", "WordCount")).is_err());
        assert!(parse(&SAMPLE.replace("1.2.0", "1.2")).is_err());

        let mut next = m.clone();
        next.version = "1.3.0".into();
        next.permissions.insert(Permission::WorkspaceRead);
        next.tree_views.push(ViewDecl { id: "todo".into(), title: "TODOs".into(), command: None });
        next.panels.clear();
        let d = diff(&m, &next);
        assert_eq!(d.added_permissions, vec![Permission::WorkspaceRead]);
        assert_eq!(d.added, vec!["Tree view: TODOs".to_owned()]);
        assert_eq!(d.removed, vec!["Panel: Words".to_owned()]);
        assert!(is_newer("1.10.0", "1.9.3") && !is_newer("1.2.0", "1.2.0"));
    }
}
