//! Diagrams of a function, read with tree-sitter: what it calls of the project and in which
//! order (a UML sequence diagram), and how its values get from the parameters to what it
//! returns, keeps or passes on (a data flow diagram). Both are Mermaid text.
//!
//! Calls are followed by name: to the same type's functions for `self` and `this`, to the type
//! a call names, to the same file, or to the only function of that name in the project. What
//! can't be told apart that way isn't drawn rather than guessed.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tree_sitter::{Node, Parser, Tree};

use super::complexity::{function_kinds, name_of_function};
use crate::language::syntax::{Lang, too_deep};

/// Files read for the calls, and bytes a file may have.
const MAX_FILES: usize = 3000;
const MAX_BYTES: u64 = 512 * 1024;
/// Calls followed into calls, messages drawn, and what a data flow holds.
const MAX_DEPTH: usize = 4;
const MAX_MESSAGES: usize = 120;
const MAX_FLOWS: usize = 120;
const MAX_LABEL: usize = 48;
/// How deep code is walked: what's nested further (made by a program) is left out.
const MAX_NESTING: usize = 200;

fn text<'a>(node: Node, src: &'a str) -> &'a str {
    node.utf8_text(src.as_bytes()).unwrap_or_default()
}

/// The first line of some text, short, safe in a Mermaid label.
fn short(s: &str) -> String {
    let first = s.lines().next().unwrap_or_default().trim().trim_end_matches(['{', ':']).trim();
    let mut out: String = first.chars().take(MAX_LABEL).collect();
    if first.chars().count() > MAX_LABEL {
        out.push('…');
    }
    out
}

/// Mermaid's sequence diagrams end a statement at `;`, read `#` as an entity, and `end` alone
/// as the end of a block.
fn in_sequence(s: &str) -> String {
    let s = short(s).replace(';', ",").replace('#', "").replace(['"', '%'], "'");
    if s.eq_ignore_ascii_case("end") { format!("({s})") } else { s }
}

fn in_flow(s: &str) -> String {
    short(s).replace('"', "#quot;")
}

fn parse(lang: Lang, src: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&lang.language()).ok()?;
    parser.parse(src, None).filter(|t| !too_deep(t))
}

/// Languages that call one another's functions.
fn family(lang: Lang) -> u8 {
    match lang {
        Lang::JavaScript | Lang::Jsx | Lang::TypeScript | Lang::Tsx => 1,
        Lang::C | Lang::Cpp => 2,
        Lang::Rust => 3,
        Lang::Python => 4,
        Lang::Java => 5,
        Lang::CSharp => 6,
        Lang::Go => 7,
        _ => 0,
    }
}

/// The function holding byte `offset`, the innermost with a name.
fn function_at(tree: &Tree, lang: Lang, src: &str, offset: usize) -> Option<(usize, usize)> {
    let kinds = function_kinds(lang)?;
    let mut node = tree.root_node().descendant_for_byte_range(offset, offset)?;
    loop {
        if kinds.contains(&node.kind()) && named(node, src).is_some() {
            return Some((node.start_byte(), node.end_byte()));
        }
        node = node.parent()?;
    }
}

/// The name a function is called by, without the type it's of.
fn named(node: Node, src: &str) -> Option<String> {
    let name = name_of_function(node, src.as_bytes());
    let name = match name.strip_suffix(" (anonymous)") {
        // `const f = () => …` is called `f`.
        Some(given) => given.to_owned(),
        None if name.starts_with('(') => return None,
        None => name,
    };
    let last = name.rsplit("::").next().unwrap_or(&name).trim().trim_start_matches(['*', '&']);
    (!last.is_empty()).then(|| last.to_owned())
}

/// The type a function belongs to.
fn owner_of(node: Node, src: &str) -> Option<String> {
    // Go's receiver: `func (s *Server) …`.
    if let Some(r) = node.child_by_field_name("receiver") {
        let t = text(r, src).trim_matches(['(', ')']).split_whitespace().last()?.trim_start_matches('*');
        return Some(t.split('[').next().unwrap_or(t).to_owned());
    }
    // C++ outside the class: `void Shape::draw()`.
    let name = name_of_function(node, src.as_bytes());
    if let Some((owner, _)) = name.rsplit_once("::") {
        return owner.rsplit("::").next().map(str::to_owned);
    }
    let mut up = node.parent();
    while let Some(n) = up {
        let field = match n.kind() {
            "impl_item" => "type",
            "class_declaration"
            | "class_definition"
            | "class_specifier"
            | "struct_specifier"
            | "interface_declaration"
            | "trait_item"
            | "record_declaration"
            | "struct_declaration"
            | "enum_declaration"
            | "class"
            | "abstract_class_declaration"
            | "object_declaration" => "name",
            _ => {
                up = n.parent();
                continue;
            }
        };
        let t = text(n.child_by_field_name(field)?, src);
        return Some(t.split('<').next().unwrap_or(t).to_owned());
    }
    None
}

/// A function of the project.
#[derive(Clone, Debug, PartialEq)]
struct Func {
    file: usize,
    name: String,
    owner: Option<String>,
    /// What Go's receiver is called, its `self`.
    me: Option<String>,
    start: usize,
}

struct Source {
    path: String,
    lang: Lang,
    text: String,
    tree: Tree,
}

/// The project's functions by name.
pub struct Project {
    files: Vec<Source>,
    funcs: Vec<Func>,
    by_name: HashMap<String, Vec<usize>>,
    /// More files were there than are read.
    pub truncated: bool,
}

impl Project {
    /// Reads the files of `lang`'s family under `root`; `open` is the file in front, as it is
    /// in the editor.
    pub fn read(root: &Path, lang: Lang, open: (&Path, &str)) -> Project {
        let mut p = Project { files: Vec::new(), funcs: Vec::new(), by_name: HashMap::new(), truncated: false };
        let rel = |path: &Path| path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/");
        // The file in front comes first: the one the diagram starts in.
        p.add(rel(open.0), lang, open.1.to_owned());
        for entry in super::project_files(root, false) {
            let path = entry.path();
            if path == open.0 {
                continue;
            }
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let Some(l) = Lang::from_extension(&ext).filter(|&l| family(l) == family(lang)) else { continue };
            if entry.metadata().map_or(true, |m| m.len() > MAX_BYTES) {
                continue;
            }
            if p.files.len() >= MAX_FILES {
                p.truncated = true;
                break;
            }
            if let Ok(text) = std::fs::read_to_string(path) {
                p.add(rel(path), l, text);
            }
        }
        p
    }

    fn add(&mut self, path: String, lang: Lang, text: String) {
        let (Some(tree), Some(kinds)) = (parse(lang, &text), function_kinds(lang)) else { return };
        let file = self.files.len();
        let mut found = Vec::new();
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            if kinds.contains(&n.kind())
                && let Some(name) = named(n, &text)
            {
                let me = n.child_by_field_name("receiver").and_then(|r| first_identifier(r, &text));
                found.push(Func { file, name, owner: owner_of(n, &text), me, start: n.start_byte() });
            }
            let mut c = n.walk();
            stack.extend(n.children(&mut c));
        }
        found.sort_by_key(|f| f.start);
        for f in found {
            self.by_name.entry(f.name.clone()).or_default().push(self.funcs.len());
            self.funcs.push(f);
        }
        self.files.push(Source { path, lang, text, tree });
    }

    fn node(&self, func: usize) -> Option<Node<'_>> {
        let f = &self.funcs[func];
        let source = &self.files[f.file];
        let kinds = function_kinds(source.lang)?;
        let mut n = source.tree.root_node().descendant_for_byte_range(f.start, f.start)?;
        while n.start_byte() != f.start || !kinds.contains(&n.kind()) {
            n = n.parent()?;
        }
        Some(n)
    }

    /// The function of the project that a call in `from` reaches, when it can be told.
    fn resolve(&self, from: usize, call: &Call) -> Option<usize> {
        let all = self.by_name.get(&call.name)?;
        let caller = &self.funcs[from];
        let of = |owner: &str| {
            let found: Vec<usize> =
                all.iter().copied().filter(|&i| self.funcs[i].owner.as_deref() == Some(owner)).collect();
            // The same type in several files: the caller's file first.
            found.iter().copied().find(|&i| self.funcs[i].file == caller.file).or(found.first().copied())
        };
        let on = match call.on.as_deref() {
            on if on.is_some() && on == caller.me.as_deref() => Some("self"),
            on => on,
        };
        match on {
            Some("self" | "this" | "cls" | "Self" | "super" | "super()" | "base") => {
                of(caller.owner.as_deref()?).or_else(|| self.only(all))
            }
            Some(on) => {
                // `Shape::new().draw()`, `new Shape().draw()`: the type made there.
                let last = on.strip_prefix("new ").unwrap_or(on);
                let last = last.split('(').next().unwrap_or(last).trim_end_matches("::new");
                let last = last.rsplit(['.', ':', '>']).next().unwrap_or(last);
                of(last)
                    .or_else(|| {
                        // A module's function: `parse::read()`, `utils.read()`.
                        let in_file: Vec<usize> = all
                            .iter()
                            .copied()
                            .filter(|&i| {
                                self.funcs[i].owner.is_none() && stem(&self.files[self.funcs[i].file].path) == last
                            })
                            .collect();
                        if in_file.len() == 1 { in_file.first().copied() } else { None }
                    })
                    .or_else(|| self.only(all).filter(|_| call.name.len() > 3))
            }
            None => all
                .iter()
                .copied()
                .find(|&i| {
                    let f = &self.funcs[i];
                    f.file == caller.file && (f.owner.is_none() || f.owner == caller.owner)
                })
                // A constructor by its type's name.
                .or_else(|| of(&call.name))
                .or_else(|| self.only(all)),
        }
    }

    fn only(&self, all: &[usize]) -> Option<usize> {
        match all {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// Who a function's lifeline is: its type, else its file.
    fn participant(&self, func: usize) -> String {
        let f = &self.funcs[func];
        f.owner.clone().unwrap_or_else(|| stem(&self.files[f.file].path).to_owned())
    }
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.split('.').next().unwrap_or(name);
    // `mod.rs`, `index.ts` and the like say their folder's name.
    if matches!(stem, "mod" | "lib" | "index" | "__init__")
        && let Some(dir) = path.rsplit('/').nth(1)
    {
        return dir;
    }
    stem
}

/// A call as it's written.
struct Call {
    name: String,
    /// What it's called on: `self`, a variable, a type, a module.
    on: Option<String>,
}

/// The call `node` is, if it is one.
fn call_of(node: Node, src: &str) -> Option<Call> {
    let split = |object: Option<Node>, name: Option<Node>| {
        let name = text(name?, src);
        let name = name.split(['<', '[']).next().unwrap_or(name);
        Some(Call { name: name.to_owned(), on: object.map(|o| text(o, src).to_owned()) })
    };
    match node.kind() {
        "method_invocation" => split(node.child_by_field_name("object"), node.child_by_field_name("name")),
        "object_creation_expression" | "new_expression" => {
            let t = node.child_by_field_name("type").or_else(|| node.child_by_field_name("constructor"))?;
            split(None, Some(t))
        }
        "call_expression" | "call" | "invocation_expression" => {
            let mut f = node.child_by_field_name("function")?;
            // `parse::<T>()`.
            if f.kind() == "generic_function" {
                f = f.child_by_field_name("function")?;
            }
            let field = |names: &[&str]| names.iter().find_map(|n| f.child_by_field_name(n));
            match f.kind() {
                "field_expression" => split(field(&["value", "argument"]), field(&["field"])),
                "scoped_identifier" => split(field(&["path"]), field(&["name"])),
                "attribute" => split(field(&["object"]), field(&["attribute"])),
                "member_expression" => split(field(&["object"]), field(&["property"])),
                "qualified_identifier" => split(field(&["scope"]), field(&["name"])),
                "selector_expression" => split(field(&["operand"]), field(&["field"])),
                "member_access_expression" => split(field(&["expression"]), field(&["name"])),
                k if k.contains("identifier") || k == "generic_name" => split(None, Some(f)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// What a sequence diagram is made of, in order.
enum Item {
    Call {
        from: String,
        to: String,
        name: String,
        inner: Vec<Item>,
    },
    /// `alt`, `opt` or `loop`, with each part's title.
    Block {
        kind: &'static str,
        parts: Vec<(String, Vec<Item>)>,
    },
}

struct Walk<'a> {
    project: &'a Project,
    /// The functions being followed, so one that calls itself isn't followed again.
    stack: Vec<usize>,
    messages: usize,
    cut: bool,
}

fn is_if(kind: &str) -> bool {
    matches!(kind, "if_expression" | "if_statement")
}

pub(super) fn is_choice(kind: &str) -> bool {
    matches!(
        kind,
        "match_expression"
            | "match_statement"
            | "switch_statement"
            | "switch_expression"
            | "expression_switch_statement"
            | "type_switch_statement"
    )
}

fn is_arm(kind: &str) -> bool {
    matches!(
        kind,
        "match_arm"
            | "case_clause"
            | "switch_case"
            | "switch_default"
            | "case_statement"
            | "switch_section"
            | "switch_block_statement_group"
            | "switch_rule"
            | "expression_case"
            | "type_case"
            | "default_case"
    )
}

fn is_loop(kind: &str) -> bool {
    matches!(
        kind,
        "for_expression"
            | "while_expression"
            | "loop_expression"
            | "for_statement"
            | "for_in_statement"
            | "for_range_loop"
            | "enhanced_for_statement"
            | "foreach_statement"
            | "while_statement"
            | "do_statement"
    )
}

/// The arms of a match or switch: its body's, whatever the grammar wraps them in.
pub(super) fn arms<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut c = node.walk();
    let mut out: Vec<Node> = node.named_children(&mut c).filter(|n| is_arm(n.kind())).collect();
    if out.is_empty()
        && let Some(body) = node.child_by_field_name("body")
    {
        let mut c = body.walk();
        out = body.named_children(&mut c).filter(|n| is_arm(n.kind())).collect();
    }
    out
}

/// An arm's label: what comes before its `:`, `=>` or `->`.
pub(super) fn arm_label(arm: Node, src: &str) -> String {
    let t = text(arm, src);
    let mut c = arm.walk();
    let mark = arm.children(&mut c).find(|n| matches!(n.kind(), ":" | "=>" | "->"));
    let label = mark.map_or(t, |m| src.get(arm.start_byte()..m.start_byte()).unwrap_or(t));
    short(label.trim().strip_prefix("case ").unwrap_or(label))
}

impl Walk<'_> {
    fn function(&mut self, func: usize) -> Vec<Item> {
        let Some(node) = self.project.node(func) else { return Vec::new() };
        let Some(body) = node.child_by_field_name("body") else { return Vec::new() };
        self.stack.push(func);
        let mut out = Vec::new();
        self.walk(body, func, 0, &mut out);
        self.stack.pop();
        out
    }

    fn part(&mut self, node: Node, func: usize, deep: usize) -> Vec<Item> {
        let mut out = Vec::new();
        self.walk(node, func, deep, &mut out);
        out
    }

    fn walk(&mut self, node: Node, func: usize, deep: usize, out: &mut Vec<Item>) {
        if deep > MAX_NESTING || self.cut {
            return;
        }
        let source = &self.project.files[self.project.funcs[func].file];
        let src = source.text.as_str();
        let kind = node.kind();
        // A named function inside runs when it's called, not here.
        if function_kinds(source.lang).is_some_and(|k| k.contains(&kind)) && named(node, src).is_some() {
            return;
        }
        if is_if(kind) {
            let condition = node.child_by_field_name("condition");
            let then = node.child_by_field_name("consequence");
            if let Some(c) = condition {
                self.walk(c, func, deep + 1, out);
            }
            let title = condition.map_or_else(|| text(node, src), |c| text(c, src));
            let mut parts = vec![(short(title), then.map(|n| self.part(n, func, deep + 1)).unwrap_or_default())];
            let mut c = node.walk();
            let alternatives: Vec<Node> = node.children_by_field_name("alternative", &mut c).collect();
            for a in alternatives {
                let title = match a.child_by_field_name("condition") {
                    Some(c) => short(text(c, src)),
                    None => "else".to_owned(),
                };
                parts.push((title, self.part(a, func, deep + 1)));
            }
            add_block(if parts.len() == 1 { "opt" } else { "alt" }, parts, out);
        } else if is_choice(kind) && !arms(node).is_empty() {
            let value = ["value", "condition", "subject"].iter().find_map(|f| node.child_by_field_name(f));
            if let Some(v) = value {
                self.walk(v, func, deep + 1, out);
            }
            let parts = arms(node).into_iter().map(|a| (arm_label(a, src), self.part(a, func, deep + 1))).collect();
            add_block("alt", parts, out);
        } else if is_loop(kind) {
            let before_body = node.child_by_field_name("body").map_or(node.end_byte(), |b| b.start_byte());
            let title = short(src.get(node.start_byte()..before_body).unwrap_or_default());
            let mut inner = Vec::new();
            let mut c = node.walk();
            let children: Vec<Node> = node.named_children(&mut c).collect();
            for child in children {
                self.walk(child, func, deep + 1, &mut inner);
            }
            add_block("loop", vec![(title, inner)], out);
        } else {
            // Arguments, and what it's called on, run before the call itself.
            let mut c = node.walk();
            let children: Vec<Node> = node.named_children(&mut c).collect();
            for child in children {
                self.walk(child, func, deep + 1, out);
            }
            if let Some(call) = call_of(node, src)
                && let Some(to) = self.project.resolve(func, &call)
            {
                if self.messages >= MAX_MESSAGES {
                    self.cut = true;
                    return;
                }
                self.messages += 1;
                let follow = self.stack.len() < MAX_DEPTH && !self.stack.contains(&to);
                let inner = if follow { self.function(to) } else { Vec::new() };
                out.push(Item::Call {
                    from: self.project.participant(func),
                    to: self.project.participant(to),
                    name: call.name,
                    inner,
                });
            }
        }
    }
}

/// A block is drawn when something happens in it.
fn add_block(kind: &'static str, parts: Vec<(String, Vec<Item>)>, out: &mut Vec<Item>) {
    if parts.iter().all(|(_, items)| items.is_empty()) {
        return;
    }
    // Branches in which nothing is called say nothing: one left is an `opt`.
    let mut parts: Vec<(String, Vec<Item>)> = parts.into_iter().filter(|(_, items)| !items.is_empty()).collect();
    let kind = if kind == "alt" && parts.len() == 1 { "opt" } else { kind };
    for (title, _) in &mut parts {
        if title.is_empty() {
            *title = kind.to_owned();
        }
    }
    out.push(Item::Block { kind, parts });
}

/// A sequence diagram, and how much is in it.
#[derive(Debug, PartialEq)]
pub struct Sequence {
    pub name: String,
    pub path: String,
    /// 1-based.
    pub line: usize,
    pub mermaid: String,
    pub messages: usize,
    /// There was more than is drawn.
    pub cut: bool,
}

/// The function at byte `offset` of the file in front: the project's functions it calls, in
/// order.
pub fn sequence(project: &Project, offset: usize) -> Option<Sequence> {
    let source = project.files.first()?;
    let (start, _) = function_at(&source.tree, source.lang, &source.text, offset)?;
    let func = project.funcs.iter().position(|f| f.file == 0 && f.start == start)?;
    let mut walk = Walk { project, stack: Vec::new(), messages: 0, cut: false };
    let items = walk.function(func);
    let mut people = vec![project.participant(func)];
    list_people(&items, &mut people);
    let mut out = String::from("sequenceDiagram\n");
    for (i, name) in people.iter().enumerate() {
        out.push_str(&format!("    participant p{i} as {}\n", in_sequence(name)));
    }
    write_items(&items, &people, 1, &mut out);
    Some(Sequence {
        name: project.funcs[func].name.clone(),
        path: source.path.clone(),
        line: source.text[..start].matches('\n').count() + 1,
        mermaid: out,
        messages: walk.messages,
        cut: walk.cut,
    })
}

fn list_people(items: &[Item], people: &mut Vec<String>) {
    for item in items {
        match item {
            Item::Call { from, to, inner, .. } => {
                for p in [from, to] {
                    if !people.contains(p) {
                        people.push(p.clone());
                    }
                }
                list_people(inner, people);
            }
            Item::Block { parts, .. } => parts.iter().for_each(|(_, items)| list_people(items, people)),
        }
    }
}

fn write_items(items: &[Item], people: &[String], deep: usize, out: &mut String) {
    let pad = "    ".repeat(deep);
    let id = |name: &str| people.iter().position(|p| p == name).unwrap_or(0);
    for item in items {
        match item {
            Item::Call { from, to, name, inner } => {
                let (a, b) = (id(from), id(to));
                out.push_str(&format!("{pad}p{a}->>p{b}: {}()\n", in_sequence(name)));
                if !inner.is_empty() {
                    out.push_str(&format!("{pad}activate p{b}\n"));
                    write_items(inner, people, deep, out);
                    if a != b {
                        out.push_str(&format!("{pad}p{b}-->>p{a}: done\n"));
                    }
                    out.push_str(&format!("{pad}deactivate p{b}\n"));
                }
            }
            Item::Block { kind, parts } => {
                for (i, (title, items)) in parts.iter().enumerate() {
                    let word = if i == 0 { kind } else { "else" };
                    let title = in_sequence(title);
                    let title = if i > 0 && title == "else" { String::new() } else { format!(" {title}") };
                    out.push_str(&format!("{pad}{word}{title}\n"));
                    write_items(items, people, deep + 1, out);
                }
                out.push_str(&format!("{pad}end\n"));
            }
        }
    }
}

/// What a data flow's boxes are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Thing {
    Input,
    Value,
    Process,
    /// A field of the object, kept after the function ends.
    Store,
    Output,
}

struct Data<'a> {
    src: &'a str,
    boxes: Vec<(Thing, String)>,
    edges: Vec<(usize, usize)>,
    /// The box of each variable and field by its name.
    known: HashMap<String, usize>,
    calls: HashMap<usize, usize>,
    skip: HashSet<&'static str>,
    cut: bool,
}

impl<'a> Data<'a> {
    fn add(&mut self, thing: Thing, label: String) -> usize {
        self.boxes.push((thing, label));
        self.boxes.len() - 1
    }

    fn link(&mut self, from: usize, to: usize) {
        if from != to && !self.edges.contains(&(from, to)) {
            if self.edges.len() >= MAX_FLOWS {
                self.cut = true;
                return;
            }
            self.edges.push((from, to));
        }
    }

    fn is_identifier(kind: &str) -> bool {
        matches!(kind, "identifier" | "shorthand_property_identifier" | "shorthand_field_identifier")
    }

    /// `self.a`, `this.a`: the field's name.
    fn field(&self, node: Node) -> Option<String> {
        if !matches!(
            node.kind(),
            "field_expression" | "attribute" | "member_expression" | "member_access_expression" | "field_access"
        ) {
            return None;
        }
        let t: String = text(node, self.src).chars().filter(|c| !c.is_whitespace()).collect();
        let (on, field) = t.split_once("->").or_else(|| t.split_once('.'))?;
        (matches!(on, "self" | "this") && field.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(t)
    }

    /// Where the value of an expression comes from: the boxes it reads.
    fn sources(&mut self, node: Node, deep: usize) -> Vec<usize> {
        if deep > MAX_NESTING || self.cut {
            return Vec::new();
        }
        if let Some(store) = self.field(node) {
            return vec![self.store(store)];
        }
        if Self::is_identifier(node.kind()) {
            return self.known.get(text(node, self.src)).copied().into_iter().collect();
        }
        if let Some(call) = call_of(node, self.src) {
            return vec![self.call(node, &call, deep)];
        }
        let mut out = Vec::new();
        let mut c = node.walk();
        let children: Vec<Node> = node.named_children(&mut c).collect();
        for child in children {
            for s in self.sources(child, deep + 1) {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
        out
    }

    fn store(&mut self, name: String) -> usize {
        if let Some(&id) = self.known.get(&name) {
            return id;
        }
        let id = self.add(Thing::Store, name.clone());
        self.known.insert(name, id);
        id
    }

    /// The box of a call, fed by its arguments and by what it's called on.
    fn call(&mut self, node: Node, call: &Call, deep: usize) -> usize {
        if let Some(&id) = self.calls.get(&node.id()) {
            return id;
        }
        let id = self.add(Thing::Process, format!("{}()", call.name));
        self.calls.insert(node.id(), id);
        let mut c = node.walk();
        let children: Vec<Node> = node.named_children(&mut c).collect();
        for child in children {
            // The name itself isn't data, what it's called on is.
            let from = if child.kind().contains("identifier") && node.child_by_field_name("function") == Some(child)
                || node.child_by_field_name("name") == Some(child)
            {
                Vec::new()
            } else if node.child_by_field_name("function") == Some(child) {
                let object = ["value", "argument", "object", "operand", "expression"]
                    .iter()
                    .find_map(|f| child.child_by_field_name(f));
                object.map(|o| self.sources(o, deep + 1)).unwrap_or_default()
            } else {
                self.sources(child, deep + 1)
            };
            for s in from {
                self.link(s, id);
            }
        }
        id
    }

    /// The names a pattern gives values to.
    fn targets(&self, node: Node, out: &mut Vec<String>) {
        if let Some(store) = self.field(node) {
            out.push(store);
            return;
        }
        if Self::is_identifier(node.kind()) || node.kind() == "shorthand_property_identifier_pattern" {
            out.push(text(node, self.src).to_owned());
            return;
        }
        // `a[i] = x`, `a.b = x`: `a` changes.
        let only_first = matches!(
            node.kind(),
            "subscript_expression"
                | "index_expression"
                | "subscript"
                | "element_access_expression"
                | "array_access"
                | "field_expression"
                | "attribute"
                | "member_expression"
                | "member_access_expression"
                | "selector_expression"
                | "field_access"
        );
        let mut c = node.walk();
        for child in node.named_children(&mut c) {
            // A pattern's type isn't a name it gives.
            if self.skip.contains(child.kind()) || node.child_by_field_name("type") == Some(child) {
                continue;
            }
            self.targets(child, out);
            if only_first {
                break;
            }
        }
    }

    fn give(&mut self, targets: Vec<String>, from: &[usize]) {
        for name in targets {
            if name == "_" || name == "self" || name == "this" {
                continue;
            }
            let id = match self.known.get(&name) {
                Some(&id) => id,
                None => {
                    let thing = if name.contains(['.', '>']) { Thing::Store } else { Thing::Value };
                    let id = self.add(thing, name.clone());
                    self.known.insert(name, id);
                    id
                }
            };
            // A parameter given a new value is a value of its own from there on.
            for &s in from {
                self.link(s, id);
            }
        }
    }

    fn walk(&mut self, node: Node, deep: usize) {
        if deep > MAX_NESTING || self.cut {
            return;
        }
        let pair = match node.kind() {
            "let_declaration" | "let_condition" => Some(("pattern", "value")),
            "assignment_expression"
            | "assignment"
            | "augmented_assignment"
            | "compound_assignment_expr"
            | "augmented_assignment_expression"
            | "short_var_declaration"
            | "assignment_statement"
            | "named_expression" => Some(("left", "right")),
            "variable_declarator" => Some(("name", "value")),
            "init_declarator" => Some(("declarator", "value")),
            "for_expression" => Some(("pattern", "value")),
            "for_statement" | "for_in_statement" | "foreach_statement" => Some(("left", "right")),
            "enhanced_for_statement" => Some(("name", "value")),
            "for_range_loop" => Some(("declarator", "right")),
            "range_clause" => Some(("left", "right")),
            _ => None,
        };
        let kind = node.kind();
        let mut done: Vec<Node> = Vec::new();
        if let Some((left, right)) = pair {
            let to = node.child_by_field_name(left).or_else(|| node.child_by_field_name("name"));
            // C#'s declarator has its value after an `=`, with no field.
            let from = node.child_by_field_name(right).or_else(|| {
                let mut c = node.walk();
                let last = node.named_children(&mut c).last();
                last.filter(|l| kind == "variable_declarator" && Some(*l) != to)
            });
            if let (Some(to), Some(from)) = (to, from) {
                let sources = self.sources(from, deep + 1);
                let mut targets = Vec::new();
                self.targets(to, &mut targets);
                self.give(targets, &sources);
                done = vec![to, from];
            }
        } else if matches!(kind, "return_statement" | "return_expression") {
            let mut c = node.walk();
            let children: Vec<Node> = node.named_children(&mut c).collect();
            for child in children {
                let sources = self.sources(child, deep + 1);
                self.output(&sources);
                done.push(child);
            }
        } else if call_of(node, self.src).is_some() {
            self.sources(node, deep + 1);
        }
        let mut c = node.walk();
        let children: Vec<Node> = node.named_children(&mut c).collect();
        for child in children {
            // What was read as a value is looked into for the assignments inside it only.
            if done.contains(&child) && child.named_child_count() == 0 {
                continue;
            }
            self.walk(child, deep + 1);
        }
    }

    fn output(&mut self, from: &[usize]) {
        let id = match self.boxes.iter().position(|b| b.0 == Thing::Output) {
            Some(id) => id,
            None => self.add(Thing::Output, "returns".to_owned()),
        };
        for &s in from {
            self.link(s, id);
        }
    }

    fn mermaid(&self) -> String {
        // Boxes nothing flows to or from say nothing, but for the parameters.
        let used: HashSet<usize> = self.edges.iter().flat_map(|&(a, b)| [a, b]).collect();
        let mut out = String::from("flowchart LR\n");
        for (i, (thing, label)) in self.boxes.iter().enumerate() {
            if !used.contains(&i) && *thing != Thing::Input {
                continue;
            }
            let (open, close) = match thing {
                Thing::Input | Thing::Output => ("[", "]"),
                Thing::Value => ("(", ")"),
                Thing::Process => ("((", "))"),
                Thing::Store => ("[(", ")]"),
            };
            out.push_str(&format!("    n{i}{open}\"{}\"{close}\n", in_flow(label)));
        }
        for (a, b) in &self.edges {
            out.push_str(&format!("    n{a} --> n{b}\n"));
        }
        out
    }
}

/// A data flow diagram.
#[derive(Debug, PartialEq)]
pub struct DataFlow {
    pub name: String,
    /// 1-based.
    pub line: usize,
    pub mermaid: String,
    pub flows: usize,
    pub cut: bool,
}

/// How values flow through the function at byte `offset`: from its parameters and the
/// object's fields, through its variables and calls, to what it returns and keeps.
pub fn data_flow(lang: Lang, src: &str, offset: usize) -> Option<DataFlow> {
    let tree = parse(lang, src)?;
    let (start, end) = function_at(&tree, lang, src, offset)?;
    let mut node = tree.root_node().descendant_for_byte_range(start, end)?;
    let kinds = function_kinds(lang)?;
    while !kinds.contains(&node.kind()) {
        // The function alone in a wrapper of the same length.
        node = node.named_child(0)?;
    }
    let body = node.child_by_field_name("body")?;
    let mut d = Data {
        src,
        boxes: Vec::new(),
        edges: Vec::new(),
        known: HashMap::new(),
        calls: HashMap::new(),
        skip: ["type_identifier", "type_annotation", "primitive_type", "scoped_type_identifier"].into(),
        cut: false,
    };
    for name in parameters(node, src) {
        let id = d.add(Thing::Input, name.clone());
        d.known.insert(name, id);
    }
    d.walk(body, 0);
    // Rust's last expression, and an arrow function's only one, is what it returns.
    let tail = match lang {
        Lang::Rust if body.kind() == "block" => {
            let mut c = body.walk();
            body.named_children(&mut c)
                .filter(|n| !n.kind().contains("comment"))
                .last()
                .filter(|n| !n.kind().ends_with("_statement") && !n.kind().ends_with("_declaration"))
        }
        _ if !body.kind().contains("block") && body.kind() != "compound_statement" => Some(body),
        _ => None,
    };
    if let Some(tail) = tail {
        let sources = d.sources(tail, 0);
        if !sources.is_empty() {
            d.output(&sources);
        }
    }
    Some(DataFlow {
        name: named(node, src)?,
        line: src[..start].matches('\n').count() + 1,
        mermaid: d.mermaid(),
        flows: d.edges.len(),
        cut: d.cut,
    })
}

/// A function's parameters' names.
fn parameters(node: Node, src: &str) -> Vec<String> {
    // C and C++ keep them in the declarator.
    let mut from = Some(node);
    let mut list = None;
    while let Some(n) = from {
        list = n.child_by_field_name("parameters").or_else(|| n.child_by_field_name("parameter"));
        if list.is_some() {
            break;
        }
        from = n.child_by_field_name("declarator");
    }
    let Some(list) = list else { return Vec::new() };
    if list.kind() == "identifier" {
        return vec![text(list, src).to_owned()];
    }
    let mut out = Vec::new();
    let mut c = list.walk();
    for p in list.named_children(&mut c) {
        let mut names: Vec<Node> =
            ["pattern", "declarator"].iter().find_map(|f| p.child_by_field_name(f)).into_iter().collect();
        if names.is_empty() {
            // Go: `a, b int`.
            let mut c = p.walk();
            names = p.children_by_field_name("name", &mut c).collect();
        }
        if names.is_empty() {
            names = vec![p];
        }
        for n in names {
            if let Some(name) = first_identifier(n, src)
                && !matches!(name.as_str(), "self" | "this" | "cls")
            {
                out.push(name);
            }
        }
    }
    out
}

fn first_identifier(node: Node, src: &str) -> Option<String> {
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier_pattern") {
        return Some(text(node, src).to_owned());
    }
    let mut c = node.walk();
    node.named_children(&mut c).find_map(|n| first_identifier(n, src))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> Project {
        let mut p = Project { files: Vec::new(), funcs: Vec::new(), by_name: HashMap::new(), truncated: false };
        for (path, text) in files {
            let lang = Lang::from_extension(path.rsplit('.').next().unwrap()).unwrap();
            p.add((*path).to_owned(), lang, (*text).to_owned());
        }
        p
    }

    fn drawn(files: &[(&str, &str)], at: &str) -> String {
        let p = project(files);
        sequence(&p, files[0].1.find(at).unwrap()).unwrap().mermaid
    }

    /// Each line holds its words in this order.
    fn lines(chart: &str, want: &[&str]) {
        let mut rest = chart.lines();
        for w in want {
            assert!(rest.any(|l| l.trim() == *w), "{w} missing or out of order:\n{chart}");
        }
    }

    #[test]
    fn rust_calls_in_order_across_files() {
        let chart = drawn(
            &[
                (
                    "src/app.rs",
                    "impl App {\n    fn run(&mut self) {\n        let x = parse::read(load());\n        if x > 1 {\n            self.save(x);\n        } else {\n            Log::note(x);\n        }\n        for i in 0..x { self.step(i); }\n        println!(\"x\");\n    }\n    fn save(&self, x: i32) { store(x); }\n    fn step(&self, i: i32) {}\n}\nfn load() -> i32 { 1 }\nfn store(x: i32) {}\n",
                ),
                ("src/parse.rs", "pub fn read(x: i32) -> i32 { x }\n"),
                ("src/log.rs", "impl Log { pub fn note(x: i32) {} }\n"),
            ],
            "let x",
        );
        lines(
            &chart,
            &[
                "participant p0 as App",
                "participant p1 as app",
                "participant p2 as parse",
                "p0->>p1: load()",
                "p0->>p2: read()",
                "alt x > 1",
                "p0->>p0: save()",
                "activate p0",
                "p0->>p1: store()",
                "deactivate p0",
                "else",
                "p0->>p3: note()",
                "end",
                "loop for i in 0..x",
                "p0->>p0: step()",
                "end",
            ],
        );
    }

    #[test]
    fn other_languages() {
        let chart = drawn(
            &[(
                "a.py",
                "class A:\n    def go(self):\n        self.b()\n        C().d()\n    def b(self):\n        self.go()\nclass C:\n    def d(self): pass\n",
            )],
            "self.b",
        );
        // A function that calls itself again isn't followed for ever.
        lines(&chart, &["p0->>p0: b()", "p0->>p0: go()", "p0->>p1: d()"]);
        for (file, src, at, want) in [
            (
                "A.java",
                "class A { void go() { this.b(); B.c(); } void b() {} }\nclass B { static void c() {} }",
                "this",
                "p0->>p1: c()",
            ),
            (
                "a.ts",
                "class A { go() { this.b(); help(1); } b() {} }\nfunction help(n: number) {}\n",
                "this",
                "p0->>p1: help()",
            ),
            ("a.go", "package a\nfunc (s *S) Go() { s.Bee() }\nfunc (s *S) Bee() {}\n", "s.Bee", "p0->>p0: Bee()"),
            ("a.cpp", "void S::go() { bee(); }\nvoid S::bee() {}\n", "bee", "p0->>p0: bee()"),
            ("a.cs", "class A { void Go() { this.Bee(); } void Bee() {} }", "this", "p0->>p0: Bee()"),
        ] {
            let chart = drawn(&[(file, src)], at);
            assert!(chart.contains(want), "{file}: {want}\n{chart}");
        }
    }

    #[test]
    fn what_cannot_be_told_apart_is_left_out() {
        let chart = drawn(
            &[
                (
                    "a.py",
                    "def go(x):\n    x.read()\n    match x:\n        case 1:\n            one()\n        case _:\n            pass\ndef one(): pass\n",
                ),
                ("b.py", "class B:\n    def read(self): pass\n"),
                ("c.py", "class C:\n    def read(self): pass\n"),
            ],
            "x.read",
        );
        assert!(!chart.contains("read()"), "{chart}");
        lines(&chart, &["opt 1", "p0->>p0: one()", "end"]);
        let p = project(&[("a.py", "x = 1\n")]);
        assert!(sequence(&p, 0).is_none());
    }

    #[test]
    fn they_can_be_drawn() {
        let src = "impl A {
    fn run(&mut self, x: i32) -> i32 {
        for i in 0..x {
            match i {
                1 => self.note(i),
                _ => {}
            }
        }
        if x > 1 { self.note(x); } else { end(); }
        self.t = x;
        x
    }
    fn note(&self, x: i32) { end(); }
}
fn end() {}
";
        let at = src.find("for i").unwrap();
        let sequence = drawn(&[("src/a.rs", src)], "for i");
        let flow = data_flow(Lang::Rust, src, at).unwrap().mermaid;
        let activity = crate::analysis::flow::function_activity(Lang::Rust, src, at).unwrap().2;
        for chart in [sequence, flow, activity] {
            let look = crate::language::mermaid::Look::Dark;
            if let Err(e) = crate::language::mermaid::png(&chart, look, 1.0) {
                panic!(
                    "{e}:
{chart}"
                );
            }
        }
    }

    #[test]
    fn rust_data_flow() {
        let src = "impl A {\n    fn total(&mut self, items: &[i32], rate: f64) -> f64 {\n        let sum = add(items);\n        let mut tax = sum * rate;\n        self.last = tax;\n        tax + self.fee\n    }\n}\n";
        let d = data_flow(Lang::Rust, src, src.find("let sum").unwrap()).unwrap();
        assert_eq!((d.name.as_str(), d.line), ("total", 2));
        let ids: HashMap<String, String> = d
            .mermaid
            .lines()
            .filter(|l| l.contains('"'))
            .map(|l| {
                let id: String = l.trim().chars().take_while(|c| c.is_alphanumeric()).collect();
                (l.split('"').nth(1).unwrap().to_owned(), id)
            })
            .collect();
        for (a, b) in [
            ("items", "add()"),
            ("add()", "sum"),
            ("sum", "tax"),
            ("rate", "tax"),
            ("tax", "self.last"),
            ("tax", "returns"),
            ("self.fee", "returns"),
        ] {
            let want = format!("{} --> {}", ids[a], ids[b]);
            assert!(d.mermaid.contains(&want), "{a} to {b}: {want}\n{}", d.mermaid);
        }
        assert!(d.mermaid.contains("[(\"self.last\")]"));
    }

    #[test]
    fn data_flow_in_other_languages() {
        for (lang, src, pairs) in [
            (
                Lang::Python,
                "def f(a, b=1):\n    c = g(a)\n    c += b\n    return c\n",
                [("a", "g()"), ("g()", "c"), ("c", "returns")],
            ),
            (
                Lang::JavaScript,
                "function f(a) { const c = g(a); return c; }",
                [("a", "g()"), ("g()", "c"), ("c", "returns")],
            ),
            (
                Lang::TypeScript,
                "function f(a: number): number { const c: number = g(a); return c; }",
                [("a", "g()"), ("g()", "c"), ("c", "returns")],
            ),
            (
                Lang::Java,
                "class A { int f(int a) { int c = g(a); return c; } }",
                [("a", "g()"), ("g()", "c"), ("c", "returns")],
            ),
            (Lang::C, "int f(int a) { int c = g(a); return c; }", [("a", "g()"), ("g()", "c"), ("c", "returns")]),
            (Lang::Cpp, "int f(int a) { auto c = g(a); return c; }", [("a", "g()"), ("g()", "c"), ("c", "returns")]),
            (
                Lang::CSharp,
                "class A { int F(int a) { var c = g(a); return c; } }",
                [("a", "g()"), ("g()", "c"), ("c", "returns")],
            ),
            (
                Lang::Go,
                "package a\nfunc f(a int) int { c := g(a); return c }",
                [("a", "g()"), ("g()", "c"), ("c", "returns")],
            ),
        ] {
            let d = data_flow(lang, src, src.find("g(a)").unwrap()).unwrap();
            let id = |label: &str| {
                let l = d.mermaid.lines().find(|l| l.split('"').nth(1) == Some(label));
                let l = l.unwrap_or_else(|| panic!("{lang:?} {label}:\n{}", d.mermaid));
                l.trim().chars().take_while(|c| c.is_alphanumeric()).collect::<String>()
            };
            for (a, b) in pairs {
                assert!(d.mermaid.contains(&format!("{} --> {}", id(a), id(b))), "{lang:?} {a} {b}:\n{}", d.mermaid);
            }
        }
        assert!(data_flow(Lang::Python, "x = 1\n", 0).is_none());
    }
}
