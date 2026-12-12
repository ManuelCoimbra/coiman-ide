//! Saved macros: yours in `<config dir>/macros.toml`, and a trusted project's in
//! `.coiman/macros.toml`. Each is a name and its steps, one readable line per step.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::editor::macros::{MAX_STEPS, Step, parse_step, step_text};

/// A larger file isn't read.
const MAX_FILE: u64 = 4 * 1024 * 1024;

/// What a new file starts with.
pub const HEADER: &str = "\
# Macros of Coiman IDE. Macro: Save... adds to this file; change or remove them here.
# Steps: type \"text\", insert \"text\", left, right, up, down, home, end, top, bottom,
# page down 30, backspace, delete, enter, line below, tab, select all, select line,
# one cursor, undo, redo, copy, cut, paste, command editor.action.deleteLines.
# After a key: word (by words), select (selecting), x3 (three times).
#
# To run one with a key, in the keybindings file:
#   [[bindings]]
#   key = \"ctrl+alt+1\"
#   command = \"macros.runSaved\"
#   name = \"The macro's name\"
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub steps: Vec<Step>,
    /// From the project's file, not yours.
    pub project: bool,
}

impl Saved {
    /// What the list of saved macros calls it.
    pub fn label(&self) -> String {
        if self.project { format!("{} (project)", self.name) } else { self.name.clone() }
    }
}

#[derive(Deserialize)]
struct File {
    #[serde(default, rename = "macro")]
    macros: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    steps: Vec<String>,
}

pub fn file_path() -> Option<PathBuf> {
    crate::settings::config_dir().map(|d| d.join("macros.toml"))
}

pub fn project_path(root: &Path) -> PathBuf {
    root.join(".coiman").join("macros.toml")
}

/// The macros in a file's text, and what's wrong with those that can't be used.
pub fn parse(text: &str, project: bool) -> Result<(Vec<Saved>, Vec<String>), String> {
    let file: File = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    let (mut found, mut problems) = (Vec::<Saved>::new(), Vec::new());
    for entry in file.macros {
        let name = entry.name.trim().to_owned();
        if name.is_empty() {
            problems.push("a macro has no name".to_owned());
            continue;
        }
        if found.iter().any(|m| m.name == name) {
            problems.push(format!("`{name}` is there twice; the first is used"));
            continue;
        }
        let steps: Result<Vec<Step>, String> = entry
            .steps
            .iter()
            .enumerate()
            .map(|(i, line)| {
                parse_step(line).map_err(|e| crate::t!("`{name}`, step {i}: {e}", name = name, i = i + 1, e = e))
            })
            .collect();
        match steps {
            Ok(steps) if steps.is_empty() => problems.push(format!("`{name}` has no steps")),
            Ok(steps) if steps.len() > MAX_STEPS => problems.push(format!("`{name}` has too many steps")),
            Ok(steps) => found.push(Saved { name, steps, project }),
            Err(e) => problems.push(e),
        }
    }
    Ok((found, problems))
}

fn read(path: &Path) -> Result<String, String> {
    let size = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?.len();
    if size > MAX_FILE {
        return Err(crate::t!("{path}: the file is too large", path = path.display()));
    }
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Yours, then the project's whose name isn't taken. `project` is the project's file, only
/// when its folder is trusted. Problems are said, not fatal.
pub fn load(yours: Option<&Path>, project: Option<&Path>) -> (Vec<Saved>, Vec<String>) {
    let (mut all, mut problems) = (Vec::<Saved>::new(), Vec::new());
    for (path, of_project) in [(yours, false), (project, true)] {
        let Some(path) = path.filter(|p| p.exists()) else { continue };
        let shown = if of_project { ".coiman/macros.toml" } else { "macros.toml" };
        match read(path).and_then(|text| parse(&text, of_project).map_err(|e| format!("{shown}: {e}"))) {
            Ok((found, wrong)) => {
                all.extend(found);
                problems.extend(wrong.into_iter().map(|w| format!("{shown}: {w}")));
            }
            Err(e) => problems.push(e),
        }
    }
    (all, problems)
}

/// One macro as it's written in a file.
fn entry_text(name: &str, steps: &[Step]) -> String {
    let quoted = |text: &str| toml::Value::from(text).to_string();
    let lines: String = steps.iter().map(|s| format!("    {},\n", quoted(&step_text(s)))).collect();
    format!("[[macro]]\nname = {}\nsteps = [\n{lines}]\n", quoted(name))
}

/// `text` with the macro added, or put in place of the one of that name. The rest of the file,
/// comments too, stays as it is. A broken file is an error, so it never gets overwritten.
pub fn with_macro(text: &str, name: &str, steps: &[Step]) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err(crate::t!("A macro needs a name").to_owned());
    }
    let file: File = toml::from_str(text).map_err(|e| format!("macros.toml: {}", e.message()))?;
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let entry = entry_text(name, steps).replace('\n', nl);
    let Some(at) = file.macros.iter().position(|m| m.name.trim() == name) else {
        let mut out = if text.trim().is_empty() { HEADER.replace('\n', nl) } else { text.trim_end().to_owned() };
        if !out.ends_with('\n') {
            out.push_str(nl);
        }
        out.push_str(nl);
        out.push_str(&entry);
        return Ok(out);
    };
    // From its `[[macro]]` to the end of its last array or value; what follows is the next one's.
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].trim_start().starts_with("[[macro]]")).collect();
    let next = starts.get(at + 1).copied().unwrap_or(lines.len());
    let replaced = starts.get(at).map(|&start| {
        let comment = |l: &&&str| l.trim().is_empty() || l.trim_start().starts_with('#');
        let end = next - lines[start..next].iter().rev().take_while(comment).count();
        format!("{}{entry}{}", lines[..start].concat(), lines[end..].concat())
    });
    // Written another way (inline tables, text that looks like a header): leave it alone.
    replaced
        .filter(|out| {
            let Ok((before, _)) = parse(text, false) else { return false };
            let Ok((after, _)) = parse(out, false) else { return false };
            let others = |list: &[Saved]| list.iter().filter(|m| m.name != name).cloned().collect::<Vec<_>>();
            others(&before) == others(&after) && after.iter().any(|m| m.name == name && m.steps == steps)
        })
        .ok_or_else(|| {
            crate::t!("`{name}` can't be replaced in macros.toml as it's written: change it there", name = name)
        })
}

/// Saves a macro to your file.
pub fn save(path: &Path, name: &str, steps: &[Step]) -> Result<(), String> {
    let text = if path.exists() { read(path)? } else { String::new() };
    let text = with_macro(&text, name, steps)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::macros::Press;

    fn steps() -> Vec<Step> {
        vec![
            Step::key(Press::Home, false, false),
            Step::Type("'\"# \\".into()),
            Step::Insert { text: "a\nb".into(), lines: false },
        ]
    }

    #[test]
    fn saving_adds_and_replaces_and_keeps_the_rest() {
        let first = with_macro("", "Quote line", &steps()).unwrap();
        assert!(first.starts_with("# Macros of Coiman IDE"));
        let commented = format!("{first}\n# about the next\n[[macro]]\nname = \"B\"\nsteps = [\"tab x2\"] # two\n");
        let more = with_macro(&commented, "C", &[Step::Copy]).unwrap();
        let (found, problems) = parse(&more, false).unwrap();
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(found.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Quote line", "B", "C"]);
        assert_eq!(found[0].steps, steps());
        // The same name again: that one changes, the others and the comments stay.
        let again = with_macro(&more, "Quote line", &[Step::Cut]).unwrap();
        assert!(again.contains("# about the next") && again.contains("# two"), "{again}");
        let (found, _) = parse(&again, false).unwrap();
        assert_eq!(found[0].steps, [Step::Cut]);
        assert_eq!(found.len(), 3);
        // CRLF stays CRLF.
        let crlf = with_macro(&first.replace('\n', "\r\n"), "D", &[Step::Cut]).unwrap();
        assert_eq!(crlf.matches('\n').count(), crlf.matches("\r\n").count());
        assert!(with_macro("", "  ", &steps()).is_err());
        // Written as inline tables it isn't cut up.
        assert!(with_macro("macro = [{ name = \"A\", steps = [\"copy\"] }]", "A", &[Step::Cut]).is_err());
    }

    #[test]
    fn broken_files_are_said_and_never_overwritten() {
        assert!(parse("[[macro", false).is_err());
        assert!(with_macro("[[macro", "A", &steps()).is_err());
        let text = "[[macro]]\nname = \"Good\"\nsteps = [\"copy\"]\n\
                    [[macro]]\nname = \"Bad\"\nsteps = [\"copy\", \"command workbench.action.files.save\"]\n\
                    [[macro]]\nname = \"Good\"\nsteps = [\"cut\"]\n\
                    [[macro]]\nname = \"Empty\"\n\
                    [[macro]]\nsteps = [\"cut\"]\n";
        let (found, problems) = parse(text, true).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].label(), "Good (project)");
        assert_eq!(problems.len(), 4);
        assert!(problems[0].starts_with("`Bad`, step 2: "), "{problems:?}");
    }

    #[test]
    fn yours_come_first_and_a_missing_file_is_no_problem() {
        let dir = std::env::temp_dir().join(format!("coiman-macros-test-{}", std::process::id()));
        let root = dir.join("project");
        let (yours, project) = (dir.join("macros.toml"), project_path(&root));
        assert_eq!(load(Some(&yours), Some(&project)), (Vec::new(), Vec::new()));
        save(&yours, "A", &[Step::Cut]).unwrap();
        save(&yours, "B", &[Step::Copy]).unwrap();
        save(&project, "A", &[Step::Paste]).unwrap();
        let (found, problems) = load(Some(&yours), Some(&project));
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(found.iter().map(Saved::label).collect::<Vec<_>>(), ["A", "B", "A (project)"]);
        // A folder that isn't trusted: its file isn't given.
        assert_eq!(load(Some(&yours), None).0.len(), 2);
        std::fs::write(&project, "nonsense").unwrap();
        let (found, problems) = load(Some(&yours), Some(&project));
        assert_eq!((found.len(), problems.len()), (2, 1));
        assert!(problems[0].starts_with(".coiman/macros.toml: "), "{problems:?}");
        std::fs::write(&yours, "nonsense").unwrap();
        assert!(save(&yours, "C", &[Step::Cut]).is_err());
        assert_eq!(std::fs::read_to_string(&yours).unwrap(), "nonsense");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
