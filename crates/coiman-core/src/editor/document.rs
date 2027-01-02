//! An open file (or untitled buffer) shown in an editor tab.

use std::path::{Path, PathBuf};

use encoding_rs::{Encoding, UTF_8};

use crate::editor::auto_tags::TagMode;
use crate::editor::buffer::{Buffer, Change, Indent, Selection};
use crate::editor::editorconfig;
use crate::editor::encoding;
use crate::editor::safe_save;
use crate::editor::structure::{self, FoldRange, Symbol};
use crate::language::highlight::Highlighter;
use crate::language::syntax::{Lang, TsState};
use crate::settings::EditorSettings;

/// Files above either limit open in large-file mode: no syntax highlighting.
const LARGE_FILE_BYTES: usize = 16 * 1024 * 1024;
const LARGE_FILE_LINES: usize = 100_000;

/// How the file on disk relates to the buffer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiskState {
    InSync,
    /// Changed by another program while the buffer had unsaved edits.
    Changed,
    Deleted,
}

/// Folds and outline of a document, for one buffer and tree version.
#[derive(Default)]
pub struct Structure {
    key: Option<(u64, Option<u64>)>,
    pub folds: Vec<FoldRange>,
    pub symbols: Vec<Symbol>,
}

pub struct Document {
    /// Remove spaces at line ends when saving.
    pub trim_trailing_whitespace: bool,
    /// End the file with a newline when saving.
    pub insert_final_newline: bool,
    /// Unique id for the editor widget state; assigned by the app.
    pub uid: u64,
    /// The tab group it is in, by id (see `tab_groups`).
    pub tab_group: Option<u32>,
    pub path: Option<PathBuf>,
    pub buffer: Buffer,
    /// Buffer version at the last save/load, used to compute the dirty flag.
    saved_version: u64,
    /// Index used to name untitled buffers ("Untitled-1", …).
    untitled_index: usize,
    /// syntect highlighting, used for languages without a tree-sitter grammar.
    pub highlighter: Highlighter,
    /// Tree-sitter highlighting for supported languages.
    pub ts: Option<TsState>,
    /// Large-file mode: highlighting off to keep huge files responsive.
    pub large: bool,
    /// Give the editor keyboard focus the next time it is shown.
    pub request_focus: bool,
    /// Scroll the primary cursor into view the next time it is shown.
    pub reveal: bool,
    pub disk: DiskState,
    /// A hash of what the file held when last read or saved. A change on disk counts only
    /// when the file no longer matches it: the app's own rename or move of a file with
    /// unsaved edits, or a save that wrote the same text, isn't someone else's change.
    disk_hash: Option<u64>,
    /// When the file was changed and how long it was, as last read or saved: looked at again
    /// when saving, so another program's change isn't written over unseen.
    disk_stamp: Option<(std::time::SystemTime, u64)>,
    /// Encoding the file is read and saved with.
    pub encoding: &'static Encoding,
    /// Whether the file starts with a byte order mark.
    pub bom: bool,
    /// Folds and outline, recomputed when the text or syntax tree changes.
    structure: Structure,
}

/// Whether char `pos` is code, by the syntax tree where there is one, else by the
/// grammar's scopes. Without either, everything counts.
fn is_code(buffer: &Buffer, ts: Option<&TsState>, highlighter: &mut Highlighter, pos: usize) -> bool {
    let literal = match ts {
        Some(ts) => ts.is_literal_at(buffer, pos),
        None => {
            let line = buffer.char_to_line(pos);
            highlighter.is_literal_at(buffer, line, pos - buffer.line_start(line))
        }
    };
    !literal.unwrap_or(false)
}

impl Document {
    /// The bracket next to `pos` and its partner, passing over brackets in strings and
    /// comments.
    pub fn matching_bracket(&mut self, pos: usize, limit: usize) -> Option<(usize, usize)> {
        let Document { buffer, ts, highlighter, .. } = self;
        buffer.matching_bracket_where(pos, limit, &mut |p| is_code(buffer, ts.as_ref(), highlighter, p))
    }

    /// The innermost bracket pair around `pos`, passing over brackets in strings and
    /// comments.
    pub fn enclosing_brackets(&mut self, pos: usize, limit: usize) -> Option<(usize, usize)> {
        let Document { buffer, ts, highlighter, .. } = self;
        buffer.enclosing_brackets_where(pos, limit, &mut |p| is_code(buffer, ts.as_ref(), highlighter, p))
    }

    /// The first code bracket from `pos` to the end of its line, as Vim's `%` looks for.
    pub fn bracket_ahead(&mut self, pos: usize) -> Option<usize> {
        let Document { buffer, ts, highlighter, .. } = self;
        let end = buffer.line_end(buffer.char_to_line(pos.min(buffer.len_chars())));
        (pos..end).find(|&q| "()[]{}".contains(buffer.rope().char(q)) && is_code(buffer, ts.as_ref(), highlighter, q))
    }

    fn from_text(path: Option<PathBuf>, untitled_index: usize, text: &str) -> Self {
        let buffer = Buffer::new(text);
        let large = text.len() > LARGE_FILE_BYTES || buffer.len_lines() > LARGE_FILE_LINES;
        let ext = extension_of(path.as_deref());
        let mut doc = Self {
            trim_trailing_whitespace: false,
            insert_final_newline: false,
            uid: 0,
            tab_group: None,
            saved_version: buffer.version(),
            buffer,
            highlighter: Highlighter::new(&ext, false),
            ts: None,
            path,
            untitled_index,
            large,
            request_focus: false,
            reveal: false,
            disk: DiskState::InSync,
            disk_hash: None,
            disk_stamp: None,
            encoding: UTF_8,
            bom: false,
            structure: Structure::default(),
        };
        doc.set_language(&ext);
        doc
    }

    /// Applies the rules for indentation and for saving: `.editorconfig` first, then how the
    /// file is already indented, then the settings.
    pub fn apply_rules(&mut self, editor: &EditorSettings) {
        let config = self.path.as_deref().map(editorconfig::lookup).unwrap_or_default();
        let detected =
            if editor.detect_indentation && !self.large { editorconfig::detect_indent(&self.text()) } else { None };
        let use_tabs = config.use_tabs.or(detected.map(|d| d.0)).unwrap_or(!editor.insert_spaces);
        let size = config.indent_size.or(detected.map(|d| d.1)).unwrap_or(editor.tab_size.max(1));
        self.buffer.indent = Indent { use_tabs, size };
        self.buffer.auto_close = editor.auto_close_brackets;
        self.buffer.indent_rules = crate::editor::indent_rules::IndentRules::for_extension(&self.extension());
        let tags = TagMode::for_extension(&self.extension());
        self.buffer.auto_tags = if editor.auto_close_tags { tags } else { TagMode::Off };
        self.buffer.auto_quotes = editor.auto_create_quotes;
        // Languages whose doc comments are `/** ... */` with `@param` and `@return`.
        let javadoc_like = matches!(
            self.extension().as_str(),
            "c" | "h"
                | "cpp"
                | "hpp"
                | "cc"
                | "cxx"
                | "hh"
                | "hxx"
                | "java"
                | "js"
                | "jsx"
                | "ts"
                | "tsx"
                | "mjs"
                | "cs"
                | "php"
                | "kt"
                | "swift"
                | "scala"
                | "groovy"
                | "dart"
        );
        self.buffer.doc_comments = editor.doc_comment_templates && javadoc_like;
        // `'` starts Rust lifetimes and is an apostrophe in prose.
        self.buffer.pair_single_quote = !matches!(self.extension().as_str(), "rs" | "md" | "markdown" | "txt");
        self.trim_trailing_whitespace = config.trim_trailing_whitespace.unwrap_or(editor.trim_trailing_whitespace);
        self.insert_final_newline = config.insert_final_newline.unwrap_or(editor.insert_final_newline);
    }

    /// Picks tree-sitter for supported languages, syntect otherwise; nothing in large-file mode.
    fn set_language(&mut self, ext: &str) {
        self.ts = Lang::from_extension(ext).filter(|_| !self.large).and_then(TsState::new);
        if self.ts.is_some() {
            self.buffer.track_syntax_edits();
        }
        self.highlighter = Highlighter::new(ext, !self.large && self.ts.is_none());
    }

    pub fn untitled(index: usize) -> Self {
        Self::from_text(None, index, "")
    }

    /// A new document, not yet on disk, that starts with `text` (a report or an export).
    pub fn untitled_with(index: usize, text: &str) -> Self {
        Self::from_text(None, index, text)
    }

    pub fn open(path: &Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let decoded = encoding::detect_and_decode(bytes);
        let mut doc = Self::from_text(Some(path.to_path_buf()), 0, &decoded.text);
        doc.disk_hash = Some(text_hash([decoded.text.as_str()]));
        doc.disk_stamp = stamp(path);
        doc.encoding = decoded.encoding;
        doc.bom = decoded.bom;
        Ok(doc)
    }

    /// Rebuilds a document from a hot-exit backup. `saved_text` is what is on disk
    /// (empty for untitled buffers); `text` is the backed-up buffer content.
    pub fn restored(path: Option<PathBuf>, untitled_index: usize, saved_text: String, text: String) -> Self {
        let mut doc = Self::from_text(path, untitled_index, &text);
        doc.disk_hash = doc.path.is_some().then(|| text_hash([saved_text.as_str()]));
        doc.disk_stamp = doc.path.as_deref().and_then(stamp);
        if saved_text != text {
            // Mark dirty: no buffer version will ever equal this.
            doc.saved_version = u64::MAX;
        }
        doc
    }

    pub fn untitled_index(&self) -> usize {
        self.untitled_index
    }

    pub fn title(&self) -> String {
        match &self.path {
            Some(p) => {
                p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
            }
            None => format!("Untitled-{}", self.untitled_index),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.buffer.version() != self.saved_version
    }

    pub fn text(&self) -> String {
        self.buffer.text()
    }

    /// Saves to the current path. Returns `Ok(false)` if the document has no path yet.
    /// What `.editorconfig` or the settings ask of the text when saving.
    fn prepare_for_save(&mut self) {
        let mut changes = Vec::new();
        if self.trim_trailing_whitespace {
            for line in 0..self.buffer.len_lines() {
                let (start, end) = (self.buffer.line_start(line), self.buffer.line_end(line));
                let text = self.buffer.slice_string(start, end);
                let kept = text.trim_end_matches([' ', '\t']).chars().count();
                if start + kept < end {
                    changes.push(Change { start: start + kept, end, text: String::new(), cursor_offset: None });
                }
            }
        }
        let len = self.buffer.len_chars();
        if self.insert_final_newline && len > 0 && !self.buffer.rope().char(len - 1).eq(&'\n') {
            changes.push(Change {
                start: len,
                end: len,
                text: self.buffer.line_ending.to_owned(),
                cursor_offset: None,
            });
        }
        if !changes.is_empty() {
            let selections = self.buffer.selections().to_vec();
            self.buffer.apply_changes(changes, false);
            let len = self.buffer.len_chars();
            let kept = selections.iter().map(|s| Selection::new(s.anchor.min(len), s.head.min(len))).collect();
            self.buffer.set_selections(kept, 0);
        }
    }

    /// Replaces every match; returns how many (one undo step).
    pub fn replace_all(&mut self, opts: &crate::editor::find::FindOptions, with: &str) -> Result<usize, String> {
        let found = crate::editor::find::replacements(&self.text(), opts, with)?;
        let count = found.len();
        let changes = found
            .into_iter()
            .map(|r| Change { start: r.start, end: r.end, text: r.text, cursor_offset: None })
            .collect();
        self.buffer.apply_changes(changes, false);
        Ok(count)
    }

    pub fn save(&mut self) -> std::io::Result<bool> {
        if self.path.is_none() {
            return Ok(false);
        }
        if self.changed_by_another() {
            return Err(std::io::Error::other(
                "another program changed the file meanwhile, so nothing was written: choose above the text",
            ));
        }
        self.prepare_for_save();
        let Some(path) = &self.path else {
            return Ok(false);
        };
        if self.encoding == UTF_8 && !self.bom {
            // Common case: stream the rope straight to disk without a copy.
            let rope = self.buffer.rope();
            safe_save::save(path, rope.len_bytes() as u64, &|out| rope.write_to(out))?;
        } else {
            let bytes = encoding::encode(&self.text(), self.encoding, self.bom)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            safe_save::write(path, bytes)?;
        }
        self.disk_stamp = stamp(path);
        self.saved_version = self.buffer.version();
        self.disk = DiskState::InSync;
        self.disk_hash = Some(text_hash(self.buffer.rope().chunks()));
        Ok(true)
    }

    /// Whether the file holds something other than what was last read or saved, which watching
    /// hasn't said yet. Flags it, so the user can choose.
    fn changed_by_another(&mut self) -> bool {
        let (Some(path), Some(known)) = (&self.path, self.disk_hash) else { return false };
        if self.disk != DiskState::InSync {
            return false;
        }
        let now = stamp(path);
        if now.is_none() || now == self.disk_stamp {
            return false;
        }
        let Ok(bytes) = std::fs::read(path) else { return false };
        let text = encoding::decode_with(&bytes, self.encoding).text;
        if text_hash([text.as_str()]) == known || *self.buffer.rope() == *text {
            self.disk_stamp = now;
            return false;
        }
        self.disk = DiskState::Changed;
        true
    }

    /// The user's text is the one to keep: saving writes over what is on disk now.
    pub fn keep_mine(&mut self) {
        self.disk = DiskState::InSync;
        if let Some(path) = &self.path
            && let Ok(bytes) = std::fs::read(path)
        {
            self.disk_hash = Some(text_hash([encoding::decode_with(&bytes, self.encoding).text.as_str()]));
            self.disk_stamp = stamp(path);
        }
    }

    /// Reacts to the file changing on disk: an unmodified buffer reloads
    /// (keeping the cursor and undo history); a modified one is flagged so
    /// the user can choose. Our own saves read back identical and are ignored.
    pub fn check_disk(&mut self) {
        let Some(path) = &self.path else { return };
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = encoding::decode_with(&bytes, self.encoding).text;
                let hash = text_hash([text.as_str()]);
                if self.disk_hash == Some(hash) {
                    // What it held when last read or saved: nobody else changed it.
                    self.disk_stamp = stamp(path);
                    if self.disk == DiskState::Deleted {
                        self.disk = DiskState::InSync;
                    }
                } else if *self.buffer.rope() == *text {
                    self.disk = DiskState::InSync;
                    self.disk_hash = Some(hash);
                    self.disk_stamp = stamp(path);
                } else if self.is_dirty() {
                    self.disk = DiskState::Changed;
                } else {
                    self.load_text(&text);
                }
            }
            Err(_) if !path.exists() => self.disk = DiskState::Deleted,
            Err(_) => {}
        }
    }

    /// Replaces the buffer with the file's current contents (as one undo step).
    pub fn reload_from_disk(&mut self) -> std::io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        let bytes = std::fs::read(path)?;
        self.load_text(&encoding::decode_with(&bytes, self.encoding).text);
        Ok(())
    }

    /// Re-reads the file as `enc` ("Reopen with Encoding"). Refuses when there
    /// are unsaved changes, since they would be lost.
    pub fn reopen_with_encoding(&mut self, enc: &'static Encoding) -> Result<(), String> {
        let Some(path) = &self.path else { return Err(crate::t!("The file has not been saved yet").to_owned()) };
        if self.is_dirty() {
            return Err(crate::t!("Save or revert your changes before reopening with another encoding").to_owned());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let decoded = encoding::decode_with(&bytes, enc);
        self.load_text(&decoded.text);
        self.encoding = enc;
        self.bom = decoded.bom;
        Ok(())
    }

    /// Display name of the current encoding, e.g. "UTF-8 with BOM".
    pub fn encoding_name(&self) -> String {
        encoding::display_name(self.encoding, self.bom)
    }

    /// Converts every line ending to `nl` ("\n" or "\r\n") as one undo step;
    /// new lines typed afterwards use it too.
    pub fn set_line_ending(&mut self, nl: &'static str) {
        self.buffer.convert_line_endings(nl);
        self.reveal = true;
    }

    /// Fold ranges and outline symbols for the current text.
    pub fn structure(&mut self) -> &Structure {
        let key = (self.buffer.version(), self.ts.as_ref().and_then(TsState::tree_version));
        if self.structure.key != Some(key) {
            let (folds, symbols) = match &self.ts {
                Some(ts) => match ts.current_tree(&self.buffer) {
                    Some(tree) => {
                        (structure::folds_from_tree(&tree, ts.lang), structure::symbols(&tree, &self.text(), ts.lang))
                    }
                    None => (Vec::new(), Vec::new()),
                },
                None if !self.large => (structure::indent_folds(self.buffer.rope()), Vec::new()),
                None => (Vec::new(), Vec::new()),
            };
            self.structure = Structure { key: Some(key), folds, symbols };
        }
        &self.structure
    }

    /// A syntax tree exactly matching the text (for selection commands).
    pub fn fresh_tree(&self) -> Option<tree_sitter::Tree> {
        self.ts.as_ref()?.fresh_tree(&self.buffer)
    }

    fn load_text(&mut self, text: &str) {
        let (anchor, head) = self.selection();
        let len = text.chars().count();
        self.buffer.replace_all(text, Selection::new(anchor.min(len), head.min(len)));
        self.saved_version = self.buffer.version();
        self.disk = DiskState::InSync;
        self.disk_hash = Some(text_hash([text]));
        self.disk_stamp = self.path.as_deref().and_then(stamp);
    }

    pub fn save_as(&mut self, path: PathBuf) -> std::io::Result<()> {
        let before = (self.path.take(), self.disk, self.disk_hash.take(), self.disk_stamp.take());
        self.path = Some(path);
        // Another file, which the user chose to write over.
        self.disk = DiskState::InSync;
        match self.save() {
            Ok(_) => {
                self.set_language(&extension_of(self.path.as_deref()));
                Ok(())
            }
            Err(e) => {
                (self.path, self.disk, self.disk_hash, self.disk_stamp) = before;
                Err(e)
            }
        }
    }

    /// File extension, used as the syntax-highlighting language token.
    pub fn extension(&self) -> String {
        extension_of(self.path.as_deref())
    }

    pub fn language_name(&self) -> &'static str {
        language_name(&self.extension())
    }

    pub fn line_ending(&self) -> &'static str {
        if self.buffer.line_ending == "\r\n" { "CRLF" } else { "LF" }
    }

    /// 1-based line and column of the primary cursor.
    pub fn cursor(&self) -> (usize, usize) {
        self.buffer.line_col(self.buffer.primary().head)
    }

    /// Total selected characters across all selections.
    pub fn selection_len(&self) -> usize {
        self.buffer.selections().iter().map(|s| s.end() - s.start()).sum()
    }

    /// Primary selection as `(anchor, cursor)`.
    pub fn selection(&self) -> (usize, usize) {
        let p = self.buffer.primary();
        (p.anchor, p.head)
    }

    /// Selects `[anchor, head)`, focuses the editor and scrolls there.
    pub fn select(&mut self, anchor: usize, head: usize) {
        self.buffer.set_single(Selection::new(anchor, head));
        self.request_focus = true;
        self.reveal = true;
    }

    /// Selects the given 1-based line and scrolls to it.
    pub fn goto_line(&mut self, line: usize) {
        let line = line.saturating_sub(1).min(self.buffer.len_lines() - 1);
        let (start, end) = (self.buffer.line_start(line), self.buffer.line_end(line));
        self.select(start, end);
    }
}

fn extension_of(path: Option<&Path>) -> String {
    path.and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "txt".to_owned())
}

pub fn language_name(ext: &str) -> &'static str {
    use crate::language::lsp::registry::by_extension;
    if let Some(language) = by_extension(ext, true) {
        return language.name;
    }
    let name = built_in_language_name(ext);
    if name == "Plain Text"
        && let Some(language) = by_extension(ext, false)
    {
        return language.name;
    }
    name
}

fn built_in_language_name(ext: &str) -> &'static str {
    match ext {
        "rs" => "Rust",
        "toml" => "TOML",
        "md" => "Markdown",
        "py" | "pyw" | "pyi" => "Python",
        "js" | "mjs" | "cjs" => "JavaScript",
        "ts" | "mts" | "cts" => "TypeScript",
        "tsx" => "TypeScript React",
        "jsx" => "JavaScript React",
        "json" => "JSON",
        "csv" => "CSV",
        "tsv" | "tab" => "TSV",
        "html" | "htm" | "xhtml" => "HTML",
        "css" => "CSS",
        "scss" => "SCSS",
        "c" | "h" => "C",
        "cpp" | "cc" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "inl" => "C++",
        "cs" => "C#",
        "java" => "Java",
        "go" => "Go",
        "sh" | "bash" | "zsh" => "Shell Script",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "rb" => "Ruby",
        "php" => "PHP",
        "dart" => "Dart",
        "scala" => "Scala",
        "r" => "R",
        "ps1" => "PowerShell",
        "yaml" | "yml" => "YAML",
        "xml" => "XML",
        "sql" => "SQL",
        "lua" => "Lua",
        "vue" => "Vue",
        "svelte" => "Svelte",
        "svg" => "SVG",
        "xaml" => "XAML",
        "csproj" | "fsproj" | "vbproj" | "props" | "targets" => "MSBuild",
        "jinja" | "jinja2" | "j2" => "Jinja",
        "njk" => "Nunjucks",
        "hbs" | "handlebars" => "Handlebars",
        "ejs" => "EJS",
        "twig" => "Twig",
        "liquid" => "Liquid",
        "http" | "rest" => "HTTP Request",
        _ if crate::language::shader::kind(ext).is_some() => match crate::language::shader::kind(ext) {
            Some(crate::language::shader::Kind::Wgsl) => "WGSL",
            Some(crate::language::shader::Kind::Hlsl) => "HLSL",
            _ => "GLSL",
        },
        _ => crate::language::languages::name(ext)
            .or_else(|| crate::language::lsp::registry::by_extension(ext, false).map(|l| l.name))
            .unwrap_or("Plain Text"),
    }
}

/// A hash of text given in pieces; the same text hashes the same however it is cut.
fn stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn text_hash<'a>(pieces: impl IntoIterator<Item = &'a str>) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for piece in pieces {
        hasher.write(piece.as_bytes());
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_are_named_by_their_framework() {
        assert_eq!(language_name("vue"), "Vue");
        assert_eq!(language_name("svelte"), "Svelte");
    }

    #[test]
    fn another_programs_change_is_not_written_over_unseen() {
        let dir = std::env::temp_dir().join(format!("coiman-doc-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.txt");
        std::fs::write(&path, "one\n").unwrap();
        let mut doc = Document::open(&path).unwrap();
        let edit = |doc: &mut Document, text: &str| doc.buffer.replace_all(text, Selection::new(0, 0));
        edit(&mut doc, "mine\n");
        assert!(doc.save().unwrap());
        // Saved again at once: its own save isn't someone else's.
        edit(&mut doc, "mine again\n");
        assert!(doc.save().unwrap());
        std::fs::write(&path, "theirs, from elsewhere\n").unwrap();
        edit(&mut doc, "mine, later\n");
        assert!(doc.save().is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs, from elsewhere\n");
        assert!(doc.is_dirty() && doc.disk == DiskState::Changed);
        doc.keep_mine();
        assert!(doc.save().unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine, later\n");
        // The same text with a newer time isn't a change.
        std::fs::write(&path, "mine, later\n").unwrap();
        edit(&mut doc, "more\n");
        assert!(doc.save().unwrap());
        // Save As that fails leaves the document where it was.
        edit(&mut doc, "unsaved\n");
        assert!(doc.save_as(dir.join("no/such/folder.rs")).is_err());
        assert_eq!(doc.path.as_deref(), Some(path.as_path()));
        assert!(doc.save().unwrap());
        // Deleted meanwhile: saving makes it again.
        std::fs::remove_file(&path).unwrap();
        edit(&mut doc, "back\n");
        assert!(doc.save().unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "back\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Renaming or moving a file with unsaved edits, or a write of the same text, isn't a
    /// change by someone else; a real one still is.
    #[test]
    fn only_other_programs_changes_count_as_changed_on_disk() {
        let dir = std::env::temp_dir().join(format!("coiman_disk_hash_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (old, new) = (dir.join("notes.txt"), dir.join("renamed.txt"));
        std::fs::write(
            &old, "hello
",
        )
        .unwrap();
        let mut doc = Document::open(&old).unwrap();
        doc.buffer.insert("edit ");
        assert!(doc.is_dirty());
        // The app renames it; the watcher reports the new path.
        std::fs::rename(&old, &new).unwrap();
        doc.path = Some(new.clone());
        doc.check_disk();
        assert_eq!(doc.disk, DiskState::InSync, "the app's own rename");
        // Something rewrites the same text.
        std::fs::write(
            &new, "hello
",
        )
        .unwrap();
        doc.check_disk();
        assert_eq!(doc.disk, DiskState::InSync, "same text");
        // Another program really changes it.
        std::fs::write(
            &new,
            "changed elsewhere
",
        )
        .unwrap();
        doc.check_disk();
        assert_eq!(doc.disk, DiskState::Changed);
        assert!(doc.is_dirty(), "the edit is kept");
        // Saving takes the new text as the baseline.
        doc.save().unwrap();
        doc.check_disk();
        assert_eq!(doc.disk, DiskState::InSync);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn brackets_in_strings_neither_match_nor_count() {
        // Ruby is highlighted by syntect here: its scopes say where strings are.
        let mut doc = Document::from_text(Some(PathBuf::from("t.rb")), 0, "f(\")\", [1])");
        assert!(doc.ts.is_none());
        assert_eq!(doc.matching_bracket(1, 1000), Some((1, 10)));
        assert_eq!(doc.matching_bracket(3, 1000), None, "the ) in the string");
        assert_eq!(doc.enclosing_brackets(8, 1000), Some((7, 9)));
        assert_eq!(doc.enclosing_brackets(6, 1000), Some((1, 10)));
        assert_eq!(doc.bracket_ahead(2), Some(7));
    }
}
