//! Which icon a file gets, from the chosen icon pack, and whether it holds tests, which any
//! language's icon can show.
//!
//! Packs: Material Icon Theme (the default), Catppuccin and vscode-icons come with Coiman (all
//! MIT; see `data/file_icons_LICENSE.txt` and `data/icon_packs/LICENSES.md`). Others come from
//! VS Code icon-theme extensions whose icons are SVG or PNG files: those added from Open VSX
//! are converted by [`pack_from_vscode`] into `<config>/icon_packs/<id>.txt`, and those
//! installed in VS Code are read from its extensions folder when chosen.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};

use serde_json::Value;

/// The packs that come with Coiman: (id, label, packed text).
const BUNDLED: &[(&str, &str, &str)] = &[
    ("material", "Material Icon Theme", include_str!("../../data/file_icons.txt")),
    ("catppuccin", "Catppuccin", include_str!("../../data/icon_packs/catppuccin.txt")),
    ("vscode-icons", "vscode-icons", include_str!("../../data/icon_packs/vscode-icons.txt")),
];
/// The pack used when none is chosen.
pub const DEFAULT_PACK: &str = "material";
const DEFAULT_ICON: &str = "file";

#[derive(Default)]
struct Icons {
    /// The icon for a file nothing names, in dark and light themes.
    default: &'static str,
    light_default: Option<&'static str>,
    names: HashMap<&'static str, &'static str>,
    extensions: HashMap<&'static str, &'static str>,
    light_names: HashMap<&'static str, &'static str>,
    light_extensions: HashMap<&'static str, &'static str>,
    /// Folders: the plain ones (`folder`, `folderOpen`, `rootFolder`, `rootFolderOpen`) and
    /// those a name gives, closed and open, in dark and light themes. Empty in a pack with no
    /// folder icons.
    folders: HashMap<&'static str, &'static str>,
    light_folders: HashMap<&'static str, &'static str>,
    folder_names: HashMap<&'static str, &'static str>,
    open_folder_names: HashMap<&'static str, &'static str>,
    light_folder_names: HashMap<&'static str, &'static str>,
    light_open_folder_names: HashMap<&'static str, &'static str>,
    svgs: HashMap<&'static str, &'static str>,
    /// Colors swapped in every icon while a color theme is in use: the words of the theme's
    /// name (as `catppuccin frappe`), then each color of the icons and the one put in its
    /// place, in lowercase `#rrggbb`. Catppuccin's flavors are the same icons in other colors.
    recolors: Vec<(&'static str, HashMap<String, &'static str>)>,
}

/// Reads a packed pack: one line each, tab-separated. `N`/`E` name or extension to icon,
/// `n`/`e` the same in light themes, `D`/`d` the default icon (key `file`) and the plain
/// folders (keys `folder`, `folderOpen`, `rootFolder`, `rootFolderOpen`), `F`/`O` a folder's
/// name to its icon closed and open (`f`/`o` in light themes), `I` an icon's SVG (or a picture
/// as a `data:` URL), `C` a color theme's color swaps (`#from=#to`, space-separated), `L` the
/// pack's label.
fn parse(text: &'static str) -> Icons {
    let mut all = Icons { default: DEFAULT_ICON, ..Default::default() };
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(tag), Some(key), Some(value)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let table = match tag {
            "N" => &mut all.names,
            "E" => &mut all.extensions,
            "n" => &mut all.light_names,
            "e" => &mut all.light_extensions,
            "I" => &mut all.svgs,
            "F" => &mut all.folder_names,
            "O" => &mut all.open_folder_names,
            "f" => &mut all.light_folder_names,
            "o" => &mut all.light_open_folder_names,
            "D" if key == "file" => {
                all.default = value;
                continue;
            }
            "d" if key == "file" => {
                all.light_default = Some(value);
                continue;
            }
            "D" => &mut all.folders,
            "d" => &mut all.light_folders,
            "C" => {
                let swaps = value
                    .split_whitespace()
                    .filter_map(|pair| pair.split_once('='))
                    .map(|(from, to)| (from.to_lowercase(), to))
                    .collect();
                all.recolors.push((key, swaps));
                continue;
            }
            _ => continue,
        };
        table.insert(key, value);
    }
    all
}

fn loaded() -> &'static Mutex<HashMap<String, &'static Icons>> {
    static LOADED: OnceLock<Mutex<HashMap<String, &'static Icons>>> = OnceLock::new();
    LOADED.get_or_init(Default::default)
}

fn current_cell() -> &'static RwLock<(&'static str, &'static Icons)> {
    static CURRENT: OnceLock<RwLock<(&'static str, &'static Icons)>> = OnceLock::new();
    CURRENT.get_or_init(|| RwLock::new((DEFAULT_PACK, load(DEFAULT_PACK).expect("the default pack is built in"))))
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The color theme's name, in lowercase with its accents taken off, for [`Icons::recolors`].
fn color_theme_cell() -> &'static RwLock<String> {
    static THEME: OnceLock<RwLock<String>> = OnceLock::new();
    THEME.get_or_init(Default::default)
}

/// Says which color theme is in use (its name, as `Catppuccin Frappé`), so a pack with icons
/// for it can use them.
pub fn set_color_theme(name: &str) {
    let plain: String = name
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect();
    let mut theme = color_theme_cell().write().unwrap_or_else(|e| e.into_inner());
    if *theme != plain {
        *theme = plain;
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

/// The color swaps of `all` for the color theme in use: those whose every word is in its name.
fn recolors_now(all: &'static Icons) -> Option<(&'static str, &'static HashMap<String, &'static str>)> {
    if all.recolors.is_empty() {
        return None;
    }
    recolors_for(all, &color_theme_cell().read().unwrap_or_else(|e| e.into_inner()))
}

/// The color swaps of `all` for a color theme, by its name as [`set_color_theme`] keeps it.
fn recolors_for(all: &'static Icons, theme: &str) -> Option<(&'static str, &'static HashMap<String, &'static str>)> {
    let words: Vec<&str> = theme.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    all.recolors
        .iter()
        .find(|(key, _)| key.split_whitespace().all(|w| words.contains(&w)))
        .map(|(key, swaps)| (*key, swaps))
}

/// `svg` with each `#rrggbb` in `swaps` replaced, all at once (one swap's result is never
/// swapped again).
fn recolor(svg: &str, swaps: &HashMap<String, &str>) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..at]);
        let color = rest.get(at..at + 7).filter(|c| c[1..].bytes().all(|b| b.is_ascii_hexdigit()));
        match color.and_then(|c| swaps.get(&c.to_lowercase())) {
            Some(to) => {
                out.push_str(to);
                rest = &rest[at + 7..];
            }
            None => {
                out.push('#');
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Where packs converted from extensions are kept.
pub fn user_dir() -> Option<PathBuf> {
    crate::settings::config_dir().map(|d| d.join("icon_packs"))
}

/// A pack by id: a bundled one, or one in [`user_dir`]. Kept once loaded.
fn load(id: &str) -> Option<&'static Icons> {
    let mut cache = loaded().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(icons) = cache.get(id) {
        return Some(icons);
    }
    let text: &'static str = match BUNDLED.iter().find(|b| b.0 == id) {
        Some(b) => b.2,
        None if id.starts_with(VSCODE_ID) => {
            let (_, label, path) = vscode_icon_themes().into_iter().find(|t| t.0 == id)?;
            Box::leak(pack_from_vscode(&path, None, &label).ok()?.into_boxed_str())
        }
        None => {
            let path = user_dir()?.join(format!("{id}.txt"));
            Box::leak(std::fs::read_to_string(path).ok()?.into_boxed_str())
        }
    };
    let icons: &'static Icons = Box::leak(Box::new(parse(text)));
    cache.insert(id.to_owned(), icons);
    Some(icons)
}

fn icons() -> &'static Icons {
    current_cell().read().unwrap_or_else(|e| e.into_inner()).1
}

/// A packed pack's label, from its `L` line.
fn label_of(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.strip_prefix("L\tlabel\t"))
}

/// How the id of a pack read from VS Code's extensions folder starts.
const VSCODE_ID: &str = "vscode:";

/// The icon themes an unpacked VS Code extension declares: (id, label, theme file), the id
/// being the theme's own.
pub fn icon_themes(dir: &Path) -> Vec<(String, String, PathBuf)> {
    let read = |path: PathBuf| {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&crate::appearance::theme::strip_jsonc(&t)).ok())
    };
    let Some(package) = read(dir.join("package.json")) else { return Vec::new() };
    let Some(root) = dir.canonicalize().ok() else { return Vec::new() };
    let strings = read(dir.join("package.nls.json"));
    package
        .pointer("/contributes/iconThemes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let path = dir.join(t.get("path")?.as_str()?);
            let id = t.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
            let mut label = t.get("label").or_else(|| t.get("id")).and_then(Value::as_str)?.to_owned();
            // "%key%" labels are VS Code's, translated through package.nls.json.
            if let Some(key) = label.strip_prefix('%').and_then(|l| l.strip_suffix('%')) {
                let named = strings.as_ref().and_then(|n| n.get(key)).and_then(Value::as_str);
                label = named.map(str::to_owned).unwrap_or_else(|| id.clone());
            }
            // Within the extension only.
            path.canonicalize().ok().filter(|p| p.starts_with(&root)).map(|p| (id, label, p))
        })
        .collect()
}

/// A label's letters and digits in lowercase, so `vscode-icons` and `VSCode Icons` match.
fn plain_label(label: &str) -> String {
    label.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The icon themes of the extensions installed in VS Code: (id, label, theme file), the
/// newest version of each extension, leaving out those Coiman comes with.
fn vscode_icon_themes() -> Vec<(String, String, PathBuf)> {
    let mut newest: BTreeMap<String, (Vec<u64>, PathBuf)> = BTreeMap::new();
    for root in crate::appearance::theme::vscode_extension_dirs() {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for dir in rd.filter_map(Result::ok).map(|e| e.path()) {
            let Some(name) = dir.file_name().map(|n| n.to_string_lossy().to_lowercase()) else { continue };
            // `publisher.name-1.2.3`, sometimes with the platform after it.
            let (base, version) = match name
                .char_indices()
                .find(|(i, c)| *c == '-' && name[i + 1..].starts_with(|d: char| d.is_ascii_digit()))
            {
                Some((at, _)) => (name[..at].to_owned(), &name[at + 1..]),
                None => (name.clone(), ""),
            };
            let version: Vec<u64> = version.split(['.', '-']).map_while(|p| p.parse().ok()).collect();
            if newest.get(&base).is_none_or(|(v, _)| *v < version) {
                newest.insert(base, (version, dir));
            }
        }
    }
    let bundled: Vec<String> = BUNDLED.iter().flat_map(|b| [plain_label(b.0), plain_label(b.1)]).collect();
    newest
        .into_iter()
        .flat_map(|(base, (_, dir))| {
            icon_themes(&dir).into_iter().map(move |(id, label, path)| (format!("{VSCODE_ID}{base}:{id}"), label, path))
        })
        .filter(|(_, label, _)| !bundled.contains(&plain_label(label)))
        .filter(|(_, _, path)| has_pictures(path))
        .collect()
}

/// Whether an icon theme draws with SVG files or pictures, not a font (as Seti does).
pub fn has_pictures(theme: &Path) -> bool {
    let Some(json) = std::fs::read_to_string(theme)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&crate::appearance::theme::strip_jsonc(&t)).ok())
    else {
        return false;
    };
    json.get("iconDefinitions").and_then(Value::as_object).is_some_and(|all| {
        all.values().filter_map(|d| d.get("iconPath")?.as_str()).any(|p| {
            let p = p.to_lowercase();
            [".svg", ".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|e| p.ends_with(e))
        })
    })
}

/// The packs to choose from: (id, label), the bundled ones first, then those added, then
/// those installed in VS Code.
pub fn packs() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = BUNDLED.iter().map(|b| (b.0.to_owned(), b.1.to_owned())).collect();
    if let Some(Ok(rd)) = user_dir().map(std::fs::read_dir) {
        let mut mine: Vec<(String, String)> = rd
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "txt"))
            .filter_map(|p| {
                let id = p.file_stem()?.to_string_lossy().into_owned();
                let text = std::fs::read_to_string(&p).ok()?;
                let label = label_of(&text).unwrap_or(&id).to_owned();
                Some((id, label))
            })
            .filter(|(id, _)| !BUNDLED.iter().any(|b| b.0 == id))
            .collect();
        mine.sort_by_key(|(_, label)| label.to_lowercase());
        out.extend(mine);
    }
    let taken: Vec<String> = out.iter().map(|(_, label)| plain_label(label)).collect();
    let mut vscode: Vec<(String, String)> = vscode_icon_themes()
        .into_iter()
        .filter(|(_, label, _)| !taken.contains(&plain_label(label)))
        .map(|(id, label, _)| {
            let named = ["vscode", "vs code", "visual studio code"].iter().any(|n| label.to_lowercase().contains(n));
            let label = if named { label } else { format!("{label} (VS Code)") };
            (id, label)
        })
        .collect();
    vscode.sort_by_key(|(_, label)| label.to_lowercase());
    out.extend(vscode);
    out
}

/// Uses a pack from now on (an empty id is the default). An unknown id leaves the current one.
pub fn set_pack(id: &str) -> Result<(), String> {
    let id = if id.is_empty() { DEFAULT_PACK } else { id };
    let icons = load(id).ok_or_else(|| crate::t!("No icon pack `{id}`", id = id))?;
    let mut current = current_cell().write().unwrap_or_else(|e| e.into_inner());
    if current.0 != id {
        *current = (Box::leak(id.to_owned().into_boxed_str()), icons);
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    Ok(())
}

/// The pack in use.
pub fn current_pack() -> &'static str {
    current_cell().read().unwrap_or_else(|e| e.into_inner()).0
}

/// Changes each time the pack does, so icons drawn before can be thrown away.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// A path's last part, for either kind of slash.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The icon for a file, by its whole name, then its longest known extension:
/// `a.test.ts` tries `test.ts` before `ts`.
pub fn icon_for(path: &str, light: bool) -> &'static str {
    icon_in(icons(), path, light)
}

fn icon_in(all: &'static Icons, path: &str, light: bool) -> &'static str {
    let lower = file_name(path).to_lowercase();
    let look = |plain: &HashMap<&'static str, &'static str>, lit: &HashMap<&'static str, &'static str>, key: &str| {
        lit.get(key).filter(|_| light).or_else(|| plain.get(key)).copied()
    };
    if let Some(icon) = look(&all.names, &all.light_names, &lower) {
        return icon;
    }
    for (at, _) in lower.match_indices('.') {
        if let Some(icon) = look(&all.extensions, &all.light_extensions, &lower[at + 1..]) {
            return icon;
        }
    }
    all.light_default.filter(|_| light).unwrap_or(all.default)
}

/// The icon for a folder by its name, open or closed, or the project's root folder.
/// `None` when the pack has no folder icons: the caller draws its own.
pub fn folder_icon_for(name: &str, open: bool, root: bool, light: bool) -> Option<&'static str> {
    folder_in(icons(), name, open, root, light)
}

fn folder_in(all: &'static Icons, name: &str, open: bool, root: bool, light: bool) -> Option<&'static str> {
    let pick = |plain: &HashMap<&'static str, &'static str>, lit: &HashMap<&'static str, &'static str>, key: &str| {
        lit.get(key).filter(|_| light).or_else(|| plain.get(key)).copied()
    };
    if !root {
        let lower = file_name(name).to_lowercase();
        let named = if open {
            pick(&all.open_folder_names, &all.light_open_folder_names, &lower)
        } else {
            pick(&all.folder_names, &all.light_folder_names, &lower)
        };
        if named.is_some() {
            return named;
        }
    }
    // A pack without the root's or the open folder's own icon uses the plainer one.
    let order: &[&str] = match (root, open) {
        (true, true) => &["rootFolderOpen", "folderOpen", "folder"],
        (true, false) => &["rootFolder", "folder"],
        (false, true) => &["folderOpen", "folder"],
        (false, false) => &["folder"],
    };
    order.iter().find_map(|key| pick(&all.folders, &all.light_folders, key))
}

/// The SVG of an icon from [`icon_for`] or [`folder_icon_for`], in the colors of the color
/// theme in use where the pack has them, or a picture as a `data:` URL (see [`picture`]).
pub fn svg(icon: &str) -> Option<&'static str> {
    let all = icons();
    let svg = all.svgs.get(icon).copied()?;
    let Some((theme, swaps)) = recolors_now(all) else { return Some(svg) };
    type Recolored = Mutex<HashMap<(usize, &'static str), &'static str>>;
    static RECOLORED: OnceLock<Recolored> = OnceLock::new();
    let mut done = RECOLORED.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    // An icon's text is kept for good, so where it is names it.
    let key = (svg.as_ptr() as usize, theme);
    Some(*done.entry(key).or_insert_with(|| Box::leak(recolor(svg, swaps).into_boxed_str())))
}

/// A picture icon's bytes (PNG, JPEG, GIF or WebP), from what [`svg`] gives for it.
pub fn picture(icon: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let (_, data) = icon.strip_prefix("data:image/")?.split_once(";base64,")?;
    base64::engine::general_purpose::STANDARD.decode(data).ok()
}

/// Every icon of the pack in use, by name.
pub fn all_svgs() -> impl Iterator<Item = (&'static str, &'static str)> {
    icons().svgs.iter().map(|(name, svg)| (*name, *svg))
}

/// VS Code's ids of common languages and their extensions (the language list beside them
/// only holds the languages Coiman adds servers for).
const VSCODE_LANGUAGES: &[(&str, &[&str])] = &[
    ("rust", &["rs"]),
    ("python", &["py", "pyw", "pyi"]),
    ("javascript", &["js", "mjs", "cjs"]),
    ("javascriptreact", &["jsx"]),
    ("typescript", &["ts", "mts", "cts"]),
    ("typescriptreact", &["tsx"]),
    ("java", &["java"]),
    ("c", &["c", "h"]),
    ("cpp", &["cpp", "cc", "cxx", "hpp", "hh", "hxx"]),
    ("csharp", &["cs"]),
    ("go", &["go"]),
    ("ruby", &["rb"]),
    ("php", &["php"]),
    ("lua", &["lua"]),
    ("shellscript", &["sh", "bash", "zsh"]),
    ("powershell", &["ps1", "psm1", "psd1"]),
    ("bat", &["bat", "cmd"]),
    ("json", &["json"]),
    ("jsonc", &["jsonc"]),
    ("yaml", &["yml", "yaml"]),
    ("toml", &["toml"]),
    ("markdown", &["md", "markdown"]),
    ("html", &["html", "htm"]),
    ("css", &["css"]),
    ("scss", &["scss"]),
    ("less", &["less"]),
    ("xml", &["xml"]),
    ("sql", &["sql"]),
    ("kotlin", &["kt", "kts"]),
    ("swift", &["swift"]),
    ("dart", &["dart"]),
    ("scala", &["scala", "sc"]),
    ("haskell", &["hs", "lhs"]),
    ("elixir", &["ex", "exs"]),
    ("erlang", &["erl", "hrl"]),
    ("clojure", &["clj", "cljs", "cljc", "edn"]),
    ("r", &["r"]),
    ("julia", &["jl"]),
    ("perl", &["pl", "pm"]),
    ("fsharp", &["fs", "fsx", "fsi"]),
    ("vb", &["vb"]),
    ("zig", &["zig"]),
    ("nim", &["nim"]),
    ("ocaml", &["ml", "mli"]),
    ("groovy", &["groovy", "gradle"]),
    ("latex", &["tex"]),
    ("vue", &["vue"]),
    ("svelte", &["svelte"]),
    ("plaintext", &["txt"]),
];

/// The extensions of each language Coiman knows, by the id VS Code gives it, for icon themes
/// that name languages rather than extensions.
fn language_extensions() -> HashMap<&'static str, Vec<&'static str>> {
    let mut out: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
    for (id, extensions) in VSCODE_LANGUAGES {
        out.entry(id).or_default().extend(extensions.iter().copied());
    }
    let mut index = 0;
    while let Some(language) = crate::language::lsp::registry::get(index) {
        out.entry(language.language_id).or_default().extend(language.extensions.iter().copied());
        index += 1;
    }
    out
}

/// One side (dark or light) of a VS Code icon theme: its tables, read from the JSON.
struct Side<'a> {
    file: Option<&'a str>,
    names: Vec<(String, &'a str)>,
    extensions: Vec<(String, &'a str)>,
    /// The plain folders, by Coiman's key.
    folders: Vec<(String, &'a str)>,
    folder_names: Vec<(String, &'a str)>,
    open_folder_names: Vec<(String, &'a str)>,
}

/// VS Code's keys for the plain folders, and Coiman's.
const FOLDER_KEYS: [(&str, &str); 4] = [
    ("folder", "folder"),
    ("folderExpanded", "folderOpen"),
    ("rootFolder", "rootFolder"),
    ("rootFolderExpanded", "rootFolderOpen"),
];

fn side<'a>(json: &'a Value, languages: &HashMap<&'static str, Vec<&'static str>>) -> Side<'a> {
    let table = |key: &str| -> Vec<(String, &'a str)> {
        json.get(key)
            .and_then(Value::as_object)
            .map(|m| m.iter().filter_map(|(k, v)| Some((k.to_lowercase(), v.as_str()?))).collect())
            .unwrap_or_default()
    };
    let mut extensions = table("fileExtensions");
    let known: HashSet<String> = extensions.iter().map(|e| e.0.clone()).collect();
    for (language, icon) in table("languageIds") {
        for ext in languages.get(language.as_str()).into_iter().flatten() {
            if !known.contains(*ext) {
                extensions.push(((*ext).to_owned(), icon));
            }
        }
    }
    let folders = FOLDER_KEYS
        .iter()
        .filter_map(|(theirs, ours)| Some(((*ours).to_owned(), json.get(*theirs)?.as_str()?)))
        .collect();
    Side {
        file: json.get("file").and_then(Value::as_str),
        names: table("fileNames"),
        extensions,
        folders,
        folder_names: table("folderNames"),
        open_folder_names: table("folderNamesExpanded"),
    }
}

/// Collects the SVGs a packed pack uses, by name.
struct Svgs(BTreeMap<String, String>);

impl Svgs {
    /// The packed name of `icon` from the theme `json` (whose icon paths are relative to
    /// `dir`), reading its SVG the first time; `None` when it isn't an SVG file.
    fn add(&mut self, json: &Value, dir: &Path, prefix: &str, icon: &str) -> Option<String> {
        let name = format!("{prefix}{icon}");
        if self.0.contains_key(&name) {
            return Some(name);
        }
        let path = json.get("iconDefinitions")?.get(icon)?.get("iconPath")?.as_str()?;
        let kind = path.rsplit_once('.').map(|(_, e)| e.to_lowercase())?;
        let packed = match kind.as_str() {
            "svg" => std::fs::read_to_string(dir.join(path)).ok()?.split_whitespace().collect::<Vec<_>>().join(" "),
            "png" | "jpg" | "jpeg" | "gif" | "webp" => {
                use base64::Engine;
                let bytes = std::fs::read(dir.join(path)).ok()?;
                let kind = if kind == "jpg" { "jpeg" } else { &kind };
                format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
            }
            _ => return None,
        };
        self.0.insert(name.clone(), packed);
        Some(name)
    }

    /// Lines for one table: `tag`, then each key and the icon's packed name.
    fn rows(&mut self, tag: char, table: &[(String, &str)], json: &Value, dir: &Path, prefix: &str) -> Vec<String> {
        let mut rows: Vec<String> = table
            .iter()
            .filter(|(key, _)| !key.contains(['\t', '\n']))
            .filter_map(|(key, icon)| Some(format!("{tag}\t{key}\t{}", self.add(json, dir, prefix, icon)?)))
            .collect();
        rows.sort();
        rows
    }
}

/// Packs a VS Code icon theme (its JSON file, with icons as SVG files beside it) into
/// Coiman's format. `light_theme` is a second theme for light color themes, as Catppuccin's
/// Latte; otherwise the theme's own `light` section is used. Icons may be SVG files or
/// pictures; font-based themes (such as Seti) can't be packed.
pub fn pack_from_vscode(theme: &Path, light_theme: Option<&Path>, label: &str) -> Result<String, String> {
    let read = |path: &Path| -> Result<Value, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&crate::appearance::theme::strip_jsonc(&text))
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let languages = language_extensions();
    let dark = read(theme)?;
    let dir = theme.parent().unwrap_or(Path::new("."));
    let main = side(&dark, &languages);
    let mut svgs = Svgs(BTreeMap::new());
    let mut lines = vec![format!("L\tlabel\t{}", label.replace(['\t', '\n'], " "))];
    lines.extend(svgs.rows('N', &main.names, &dark, dir, ""));
    lines.extend(svgs.rows('E', &main.extensions, &dark, dir, ""));
    if let Some(file) = main.file.and_then(|f| svgs.add(&dark, dir, "", f)) {
        lines.push(format!("D\tfile\t{file}"));
    }
    lines.extend(svgs.rows('D', &main.folders, &dark, dir, ""));
    lines.extend(svgs.rows('F', &main.folder_names, &dark, dir, ""));
    lines.extend(svgs.rows('O', &main.open_folder_names, &dark, dir, ""));
    match light_theme {
        Some(path) => {
            let json = read(path)?;
            let light = side(&json, &languages);
            let dir = path.parent().unwrap_or(Path::new("."));
            lines.extend(svgs.rows('n', &light.names, &json, dir, "light-"));
            lines.extend(svgs.rows('e', &light.extensions, &json, dir, "light-"));
            if let Some(file) = light.file.and_then(|f| svgs.add(&json, dir, "light-", f)) {
                lines.push(format!("d\tfile\t{file}"));
            }
            lines.extend(svgs.rows('d', &light.folders, &json, dir, "light-"));
            lines.extend(svgs.rows('f', &light.folder_names, &json, dir, "light-"));
            lines.extend(svgs.rows('o', &light.open_folder_names, &json, dir, "light-"));
        }
        None => {
            if let Some(section) = dark.get("light") {
                let light = side(section, &languages);
                lines.extend(svgs.rows('n', &light.names, &dark, dir, ""));
                lines.extend(svgs.rows('e', &light.extensions, &dark, dir, ""));
                if let Some(file) = light.file.and_then(|f| svgs.add(&dark, dir, "", f)) {
                    lines.push(format!("d\tfile\t{file}"));
                }
                lines.extend(svgs.rows('d', &light.folders, &dark, dir, ""));
                lines.extend(svgs.rows('f', &light.folder_names, &dark, dir, ""));
                lines.extend(svgs.rows('o', &light.open_folder_names, &dark, dir, ""));
            }
        }
    }
    if svgs.0.is_empty() {
        return Err(if dark.get("fonts").is_some() {
            "This icon theme draws its icons with a font, which Coiman can't use".to_owned()
        } else {
            "No SVG or picture icons found in this icon theme".to_owned()
        });
    }
    lines.extend(svgs.0.into_iter().map(|(name, svg)| format!("I\t{name}\t{svg}")));
    Ok(lines.join("\n") + "\n")
}

/// Keeps a packed pack among the user's; returns its id.
pub fn install_pack(label: &str, text: &str) -> Result<String, String> {
    let dir = user_dir().ok_or(crate::t!("No config directory available"))?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let id = label
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let id = if id.is_empty() || BUNDLED.iter().any(|b| b.0 == id) { format!("{id}-installed") } else { id };
    std::fs::write(dir.join(format!("{id}.txt")), text).map_err(|e| e.to_string())?;
    // A pack loaded before under this id is read again.
    loaded().lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
    Ok(id)
}

/// File types that hold code, so a folder of tests says something about them.
const CODE: &[&str] = &[
    "rs", "py", "pyw", "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "java", "kt", "kts", "scala", "groovy",
    "go", "c", "h", "cc", "cpp", "cxx", "hpp", "cs", "fs", "vb", "rb", "php", "lua", "pl", "pm", "r", "jl", "ex",
    "exs", "erl", "hs", "ml", "clj", "cljs", "cljc", "lisp", "swift", "dart", "zig", "nim", "sh", "ps1", "lean",
    "agda", "d", "pas", "f90", "f95", "f03", "f", "for", "cob", "cbl", "m", "mm", "hpp", "rkt", "cl", "nims", "pyx",
    "bash", "zsh", "fsx",
];
/// Whose class names say so: `AppTest`, `AppTests`, `TestApp`.
const CLASS_NAMED: &[&str] = &["java", "kt", "kts", "scala", "groovy", "cs", "fs", "vb", "swift", "php", "dart"];

/// Whether a file extension, in any case, is one of code.
pub fn is_code(extension: &str) -> bool {
    CODE.contains(&extension.to_lowercase().as_str())
}

/// Whether a file holds tests, going by what test tools themselves look for. `path` is
/// best relative to the project: a folder above it called `test` says nothing.
pub fn is_test_file(path: &str) -> bool {
    let in_rust = || is_test_file_in_rust(path);
    #[cfg(feature = "cm")]
    {
        crate::in_cm::or_in_rust("The project tree", coiman_cm::tree_is_test_file(path), in_rust)
    }
    #[cfg(not(feature = "cm"))]
    in_rust()
}

/// `is_test_file`, without CM.
pub fn is_test_file_in_rust(path: &str) -> bool {
    let name = file_name(path);
    let Some((stem, extension)) = name.rsplit_once('.') else { return false };
    let extension = extension.to_lowercase();
    if !CODE.contains(&extension.as_str()) {
        return false;
    }
    let lower = stem.to_lowercase();
    let by_name = lower.starts_with("test_")
        || lower.ends_with("_test")
        || lower.ends_with("_tests")
        || lower.ends_with("_spec")
        || lower.ends_with(".test")
        || lower.ends_with(".spec")
        || lower.ends_with("-test")
        || matches!(lower.as_str(), "test" | "tests" | "conftest");
    let by_class = CLASS_NAMED.contains(&extension.as_str()) && {
        let after_test = stem.strip_prefix("Test").and_then(|rest| rest.chars().next());
        stem.ends_with("Test") || stem.ends_with("Tests") || after_test.is_some_and(char::is_uppercase)
    };
    let folders = path[..path.len() - name.len()].split(['/', '\\']);
    by_name || by_class || folders.into_iter().any(crate::project::project_tree::is_test_folder_in_rust)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An icon theme naming languages instead of extensions reaches components too.
    #[test]
    fn components_by_their_language() {
        let languages = language_extensions();
        assert!(languages["vue"].contains(&"vue"));
        assert!(languages["svelte"].contains(&"svelte"));
    }

    #[test]
    fn every_language_here_has_its_icon() {
        for (file, icon) in [
            ("main.rs", "rust"),
            ("a.py", "python"),
            ("A.java", "java"),
            ("a.go", "go"),
            ("a.ts", "typescript"),
            ("a.js", "javascript"),
            ("a.c", "c"),
            ("a.cpp", "cpp"),
            ("a.cs", "csharp"),
            ("a.zig", "zig"),
            ("a.lean", "lean"),
            ("a.cbl", "cobol"),
            ("a.agda", "rc-agda"),
            ("a.apl", "rc-apl"),
            ("a.for", "fortran"),
            ("a.ex", "elixir"),
            ("Cargo.toml", "rust"),
            ("Cargo.lock", "lock"),
            ("pom.xml", "maven"),
            ("build.gradle", "gradle"),
            ("Dockerfile", "docker"),
            (".gitignore", "git"),
            ("src\\deep/a.RS", "rust"),
        ] {
            assert_eq!(icon_for(file, false), icon, "{file}");
            assert!(svg(icon_for(file, false)).is_some_and(|s| s.contains("<svg")), "{file}");
        }
    }

    #[test]
    fn the_longest_extension_wins_and_unknown_gets_the_plain_icon() {
        assert_eq!(icon_for("a.test.ts", false), "test-ts");
        assert_eq!(icon_for("no-such.thing", false), "file");
        assert_eq!(icon_for("noextension", false), "file");
        assert!(svg("file").is_some());
    }

    #[test]
    fn light_themes_get_their_own_where_there_is_one() {
        // Whichever the data says; only that a light one exists and is packed.
        let found = icons().light_extensions.iter().next().unwrap();
        assert_eq!(icon_for(&format!("a.{}", found.0), true), *found.1);
        assert!(svg(found.1).is_some());
    }

    #[test]
    fn every_icon_named_is_packed() {
        let all = icons();
        let named = [&all.names, &all.extensions, &all.light_names, &all.light_extensions];
        for table in named {
            for (key, icon) in table {
                assert!(all.svgs.contains_key(icon), "{key} -> {icon}");
            }
        }
    }

    #[test]
    fn the_other_packs_have_icons_for_the_usual_files() {
        for id in ["catppuccin", "vscode-icons"] {
            let pack = load(id).unwrap();
            for file in ["main.rs", "a.py", "A.java", "a.ts", "Cargo.toml", "package.json", "README.md", "x.unknown"] {
                for light in [false, true] {
                    let icon = icon_in(pack, file, light);
                    let svg = pack.svgs.get(icon).unwrap_or_else(|| panic!("{id}: {file} -> {icon} isn't packed"));
                    assert!(svg.contains("<svg"), "{id}: {icon}");
                }
            }
            assert_ne!(icon_in(pack, "main.rs", false), icon_in(pack, "x.unknown", false), "{id} knows Rust");
            for table in [&pack.names, &pack.extensions, &pack.light_names, &pack.light_extensions] {
                assert!(table.values().all(|icon| pack.svgs.contains_key(icon)), "{id}");
            }
        }
        // Catppuccin's light flavour is its own set.
        let cat = load("catppuccin").unwrap();
        assert!(icon_in(cat, "main.rs", true).starts_with("light-"));
        // Every bundled pack has folders, plain and by name, in dark and light themes.
        for id in ["material", "catppuccin", "vscode-icons"] {
            let pack = load(id).unwrap();
            for light in [false, true] {
                for (name, open, root) in [("lib", false, false), ("lib", true, false), ("app", false, true)] {
                    let icon = folder_in(pack, name, open, root, light).unwrap_or_else(|| panic!("{id}: {name}"));
                    assert!(pack.svgs.contains_key(icon), "{id}: {icon}");
                }
                let src = folder_in(pack, "src", false, false, light).unwrap();
                assert_ne!(Some(src), folder_in(pack, "lib", false, false, light), "{id} knows src");
            }
        }
        let ids: Vec<String> = packs().into_iter().map(|p| p.0).collect();
        assert_eq!(ids[..3], ["material", "catppuccin", "vscode-icons"]);
    }

    #[test]
    fn catppuccin_icons_follow_its_flavor() {
        let cat = load("catppuccin").unwrap();
        let rust = cat.svgs[icon_in(cat, "main.rs", false)];
        assert!(rust.contains("#fab387"), "Mocha's peach: {rust}");
        for (theme, peach) in [("catppuccin frappe", "#ef9f76"), ("catppuccin macchiato", "#f5a97f")] {
            let (key, swaps) = recolors_for(cat, theme).unwrap_or_else(|| panic!("{theme}"));
            assert_eq!(key, theme);
            let svg = recolor(rust, swaps);
            assert!(svg.contains(peach) && !svg.contains("#fab387"), "{svg}");
        }
        for theme in ["catppuccin mocha", "catppuccin latte", "github dark", "frappe"] {
            assert!(recolors_for(cat, theme).is_none(), "{theme}");
        }
        // The name as written, accents and all.
        set_color_theme("Catppuccin Frappé");
        assert_eq!(*color_theme_cell().read().unwrap(), "catppuccin frappe");
        assert!(recolors_now(cat).is_some());
    }

    #[test]
    fn colors_are_swapped_at_once() {
        let swaps: HashMap<String, &str> =
            [("#f9e2af".to_owned(), "#df8e1d"), ("#df8e1d".to_owned(), "#000000")].into_iter().collect();
        assert_eq!(
            recolor("<p fill=\"#F9E2AF\" stroke=\"#df8e1d\" x=\"#12\"/>#", &swaps),
            "<p fill=\"#df8e1d\" stroke=\"#000000\" x=\"#12\"/>#"
        );
    }

    #[test]
    fn labels_match_however_written() {
        assert_eq!(plain_label("VSCode Icons"), plain_label("vscode-icons"));
        assert_ne!(plain_label("VSCode Great Icons"), plain_label("vscode-icons"));
    }

    #[test]
    fn vscode_extensions_name_their_icon_themes() {
        let dir = std::env::temp_dir().join(format!("coiman-icon-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
        write(
            "package.json",
            r#"{"contributes":{"iconThemes":[
                {"id":"modern","label":"%themeLabel%","path":"./modern.json"},
                {"id":"seti","label":"%missing%","path":"./seti.json"}]}}"#,
        );
        write("package.nls.json", r#"{"themeLabel":"Modern Icons"}"#);
        write("modern.json", r#"{"iconDefinitions":{"_f":{"iconPath":"./f.svg"}}}"#);
        write("seti.json", r#"{"fonts":[{"id":"seti"}],"iconDefinitions":{"_f":{"fontCharacter":"x"}}}"#);
        let themes = icon_themes(&dir);
        let labels: Vec<&str> = themes.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(labels, ["Modern Icons", "seti"], "translated, else the id");
        assert!(has_pictures(&themes[0].2));
        assert!(!has_pictures(&themes[1].2), "a font isn't drawn");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_vscode_icon_theme_packs_from_its_files() {
        let dir = std::env::temp_dir().join(format!("coiman-icon-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("icons")).unwrap();
        let svg = |c: &str| {
            format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 4 4\">
  <rect width=\"4\" height=\"4\" fill=\"{c}\"/></svg>"
            )
        };
        std::fs::write(dir.join("icons/file.svg"), svg("#888")).unwrap();
        std::fs::write(dir.join("icons/rust.svg"), svg("#d84")).unwrap();
        std::fs::write(dir.join("icons/rust-light.svg"), svg("#a52")).unwrap();
        std::fs::write(dir.join("icons/lock.png"), "png bytes").unwrap();
        for (name, color) in
            [("folder", "#aaa"), ("folder-open", "#bbb"), ("folder-src", "#5af"), ("folder-src-open", "#6bf")]
        {
            std::fs::write(dir.join(format!("icons/{name}.svg")), svg(color)).unwrap();
        }
        std::fs::write(
            dir.join("theme.json"),
            r#"{ // comments are fine
                "iconDefinitions": {
                    "_file": { "iconPath": "./icons/file.svg" },
                    "_rust": { "iconPath": "./icons/rust.svg" },
                    "_rust_light": { "iconPath": "./icons/rust-light.svg" },
                    "_lock": { "iconPath": "./icons/lock.png" },
                    "_folder": { "iconPath": "./icons/folder.svg" },
                    "_folder_open": { "iconPath": "./icons/folder-open.svg" },
                    "_folder_src": { "iconPath": "./icons/folder-src.svg" },
                    "_folder_src_open": { "iconPath": "./icons/folder-src-open.svg" }
                },
                "file": "_file",
                "folder": "_folder",
                "folderExpanded": "_folder_open",
                "folderNames": { "Src": "_folder_src" },
                "folderNamesExpanded": { "src": "_folder_src_open" },
                "languageIds": { "rust": "_rust" },
                "fileNames": { "Cargo.lock": "_lock" },
                "light": { "languageIds": { "rust": "_rust_light" } },
            }"#,
        )
        .unwrap();
        let text = pack_from_vscode(&dir.join("theme.json"), None, "Test icons").unwrap();
        assert!(text.starts_with(
            "L	label	Test icons
"
        ));
        assert!(
            text.contains(
                "E	rs	_rust
"
            ) && text.contains(
                "e	rs	_rust_light
"
            ),
            "{text}"
        );
        assert!(text.contains(
            "D	file	_file
"
        ));
        assert!(
            text.contains(
                "N	cargo.lock	_lock
"
            ),
            "a PNG icon is kept"
        );
        let png = text.lines().find_map(|l| l.strip_prefix("I	_lock	")).unwrap();
        assert!(png.starts_with("data:image/png;base64,"), "{png}");
        assert_eq!(picture(png).as_deref(), Some(&b"png bytes"[..]));
        assert_eq!(picture("<svg/>"), None);
        assert!(
            text.contains("I	_rust	<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 4 4\"> <rect"),
            "one line each"
        );
        let pack: &'static Icons = Box::leak(Box::new(parse(Box::leak(text.into_boxed_str()))));
        assert_eq!((icon_in(pack, "lib.rs", false), icon_in(pack, "lib.rs", true)), ("_rust", "_rust_light"));
        assert_eq!(icon_in(pack, "notes.txt", true), "_file");
        // Folders: by name, open or closed; the root has no icon of its own here, so it's a plain one.
        assert_eq!(folder_in(pack, "src", false, false, false), Some("_folder_src"));
        assert_eq!(folder_in(pack, "C:/work/SRC", true, false, true), Some("_folder_src_open"));
        assert_eq!(folder_in(pack, "docs", true, false, false), Some("_folder_open"));
        assert_eq!(folder_in(pack, "src", false, true, false), Some("_folder"), "a root isn't named");
        assert_eq!(folder_in(pack, "app", true, true, false), Some("_folder_open"));
        let bare: &'static Icons = Box::leak(Box::new(parse(
            "D	file	x
",
        )));
        assert_eq!(folder_in(bare, "src", false, false, false), None, "no folder icons: the caller draws its own");

        std::fs::write(
            dir.join("font.json"),
            r#"{ "fonts": [{ "id": "seti" }], "iconDefinitions": { "_x": { "fontCharacter": "a" } }, "file": "_x" }"#,
        )
        .unwrap();
        assert!(pack_from_vscode(&dir.join("font.json"), None, "Font").unwrap_err().contains("font"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn knows_tests_from_other_files() {
        for yes in [
            "foo_test.go",
            "test_foo.py",
            "foo_test.py",
            "conftest.py",
            "foo.test.ts",
            "foo.spec.js",
            "foo_spec.rb",
            "AppTest.java",
            "AppTests.cs",
            "TestApp.java",
            "tests/thing.rs",
            "src\\test\\java\\demo\\Helper.java",
            "__tests__/a.jsx",
        ] {
            assert!(is_test_file(yes), "{yes}");
        }
        for no in [
            "main.rs",
            "latest.py",
            "contest.py",
            "App.java",
            "Testament.java",
            "attest.go",
            "tests/data.json",
            "test.txt",
            "Makefile",
            "testing",
        ] {
            assert!(!is_test_file(no), "{no}");
        }
    }
}
