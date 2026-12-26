//! A function's control flow as a Mermaid flowchart or a UML activity diagram: its ifs (yes
//! and no), matches and switches (each case), loops (each time round, and done), returns,
//! breaks, continues and throws, with runs of plain statements as one box. Read with
//! tree-sitter, by the fields grammars share (`condition`, `consequence`, `alternative`,
//! `body`), for the languages Code Health reads.

use tree_sitter::{Node, Parser};

use crate::language::syntax::Lang;

/// Where control comes from into the next box: a node, and the label on that edge.
type Pred = (usize, Option<String>);

#[derive(Default)]
struct Flow {
    /// (shape, label): shape `[`, `{` or `([`.
    nodes: Vec<(&'static str, String)>,
    edges: Vec<(usize, usize, Option<String>)>,
    /// Loops and switches being walked: (the node, its breaks, whether it's a loop).
    loops: Vec<(usize, Vec<Pred>, bool)>,
    end: usize,
    /// How many statements the current one is in.
    depth: usize,
}

/// Statements inside more others than this are one box, `…`.
const MAX_DEPTH: usize = 100;

const MAX_LABEL: usize = 48;

/// The first line of a node's text, short, for a box.
fn label(node: Node, src: &str) -> String {
    let text = node.utf8_text(src.as_bytes()).unwrap_or_default();
    let first = text.lines().next().unwrap_or_default().trim().trim_end_matches('{').trim();
    let mut out: String = first.chars().take(MAX_LABEL).collect();
    if first.chars().count() > MAX_LABEL {
        out.push('…');
    }
    out
}

fn is_if(kind: &str) -> bool {
    kind == "if_expression" || kind == "if_statement" || kind == "elif_clause"
}

fn is_loop(kind: &str) -> bool {
    [
        "for_expression",
        "while_expression",
        "loop_expression",
        "for_statement",
        "for_in_statement",
        "for_range_loop",
        "enhanced_for_statement",
        "foreach_statement",
        "while_statement",
        "do_statement",
    ]
    .contains(&kind)
}

fn is_return(kind: &str) -> bool {
    kind == "return_expression" || kind == "return_statement"
}

fn is_break(kind: &str) -> bool {
    kind == "break_expression" || kind == "break_statement"
}

fn is_continue(kind: &str) -> bool {
    kind == "continue_expression" || kind == "continue_statement"
}

fn is_throw(kind: &str) -> bool {
    kind == "throw_statement" || kind == "raise_statement"
}

/// Anything control doesn't just pass through.
fn turns(kind: &str) -> bool {
    is_if(kind)
        || is_loop(kind)
        || is_return(kind)
        || is_break(kind)
        || is_continue(kind)
        || is_throw(kind)
        || super::diagrams::is_choice(kind)
}

fn is_comment(kind: &str) -> bool {
    kind.contains("comment")
}

/// The statements inside a block, or the node itself when it isn't one.
fn statements(node: Node) -> Vec<Node> {
    let kind = node.kind();
    if kind.contains("block")
        || kind == "compound_statement"
        || kind == "statement_list"
        || kind == "statement_block"
        || kind == "body"
    {
        let mut c = node.walk();
        let found: Vec<Node> = node.named_children(&mut c).filter(|n| !is_comment(n.kind())).collect();
        // Go's blocks hold one list of statements.
        match found.as_slice() {
            [list] if list.kind() == "statement_list" => statements(*list),
            _ => found,
        }
    } else if kind == "else_clause" {
        // `else { … }` / `else if …`: what follows the keyword.
        let mut c = node.walk();
        node.named_children(&mut c).filter(|n| !is_comment(n.kind())).flat_map(statements).collect()
    } else {
        vec![node]
    }
}

/// An expression statement that only wraps an if or a loop counts as that if or loop.
fn unwrap(node: Node) -> Node {
    if node.kind() == "expression_statement" && node.named_child_count() == 1 {
        let inner = node.named_child(0).unwrap_or(node);
        let k = inner.kind();
        if turns(k) {
            return inner;
        }
    }
    node
}

impl Flow {
    fn add(&mut self, shape: &'static str, label: String) -> usize {
        self.nodes.push((shape, label));
        self.nodes.len() - 1
    }

    fn link(&mut self, preds: &[Pred], to: usize) {
        for (from, label) in preds {
            self.edges.push((*from, to, label.clone()));
        }
    }

    /// Goes one statement deeper, or says that it's too deep and puts one box for the rest.
    fn deeper(&mut self, preds: &[Pred]) -> Option<Vec<Pred>> {
        if self.depth < MAX_DEPTH {
            self.depth += 1;
            return None;
        }
        let id = self.add("[", "…".to_owned());
        self.link(preds, id);
        Some(vec![(id, None)])
    }

    /// Walks statements in order; returns where control leaves them.
    fn seq(&mut self, stmts: &[Node], mut preds: Vec<Pred>, src: &str) -> Vec<Pred> {
        if stmts.is_empty() {
            return preds;
        }
        if let Some(rest) = self.deeper(&preds) {
            return rest;
        }
        // Plain statements in a row share one box.
        let mut run: Vec<Node> = Vec::new();
        let flush = |f: &mut Flow, run: &mut Vec<Node>, preds: &mut Vec<Pred>| {
            if run.is_empty() {
                return;
            }
            let mut text = label(run[0], src);
            if run.len() > 1 {
                text.push_str(&format!(" (+{} more)", run.len() - 1));
            }
            let id = f.add("[", text);
            f.link(preds, id);
            *preds = vec![(id, None)];
            run.clear();
        };
        for &stmt in stmts {
            let node = unwrap(stmt);
            let kind = node.kind();
            if turns(kind) {
                flush(self, &mut run, &mut preds);
                if preds.is_empty() {
                    break; // unreachable after a return or break
                }
                preds = self.statement(node, preds, src);
            } else {
                run.push(node);
            }
        }
        if !preds.is_empty() {
            flush(self, &mut run, &mut preds);
        }
        self.depth -= 1;
        preds
    }

    fn statement(&mut self, node: Node, preds: Vec<Pred>, src: &str) -> Vec<Pred> {
        let kind = node.kind();
        if is_if(kind) {
            let cond = node.child_by_field_name("condition").map_or_else(|| label(node, src), |c| label(c, src));
            let id = self.add("{", format!("{cond}?"));
            self.link(&preds, id);
            let then = node.child_by_field_name("consequence").map(statements).unwrap_or_default();
            let mut out = self.seq(&then, vec![(id, Some("yes".to_owned()))], src);
            // Python lists elif and else as several `alternative`s; others have one.
            let mut c = node.walk();
            let alts: Vec<Node> = node.children_by_field_name("alternative", &mut c).collect();
            match alts.split_first() {
                None => out.push((id, Some("no".to_owned()))),
                Some((first, rest)) if first.kind() == "elif_clause" => {
                    out.extend(self.elif_chain(*first, rest, vec![(id, Some("no".to_owned()))], src));
                }
                Some((first, _)) => {
                    let body = if first.kind() == "else_clause" {
                        first.child_by_field_name("body").map_or_else(|| statements(*first), statements)
                    } else {
                        statements(*first)
                    };
                    out.extend(self.seq(&body, vec![(id, Some("no".to_owned()))], src));
                }
            }
            out
        } else if is_loop(kind) {
            let id = self.add("{", label(node, src));
            self.link(&preds, id);
            self.loops.push((id, Vec::new(), true));
            let body = node.child_by_field_name("body").map(statements).unwrap_or_default();
            let back = self.seq(&body, vec![(id, Some("each".to_owned()))], src);
            self.link(&back, id);
            let (_, breaks, _) = self.loops.pop().unwrap_or((id, Vec::new(), true));
            let mut out = breaks;
            // `loop { }` only ends by a break.
            if kind != "loop_expression" {
                out.push((id, Some("done".to_owned())));
            }
            out
        } else if is_return(kind) {
            let id = self.add("[", label(node, src));
            self.link(&preds, id);
            self.edges.push((id, self.end, None));
            Vec::new()
        } else if is_break(kind) {
            let id = self.add("[", label(node, src));
            self.link(&preds, id);
            if let Some((_, breaks, _)) = self.loops.last_mut() {
                breaks.push((id, None));
            }
            Vec::new()
        } else if is_continue(kind) {
            let id = self.add("[", label(node, src));
            self.link(&preds, id);
            if let Some(&(to, _, _)) = self.loops.iter().rev().find(|l| l.2) {
                self.edges.push((id, to, None));
            }
            Vec::new()
        } else if is_throw(kind) {
            let id = self.add("[", label(node, src));
            self.link(&preds, id);
            self.edges.push((id, self.end, None));
            Vec::new()
        } else if super::diagrams::is_choice(kind) {
            let value = ["value", "condition", "subject"].iter().find_map(|f| node.child_by_field_name(f));
            let id = self.add("{", value.map_or_else(|| label(node, src), |v| format!("{}?", label(v, src))));
            self.link(&preds, id);
            self.loops.push((id, Vec::new(), false));
            let (mut out, mut any) = (Vec::new(), false);
            for arm in super::diagrams::arms(node) {
                let title = super::diagrams::arm_label(arm, src);
                any |= matches!(title.as_str(), "_" | "default" | "else") || kind == "match_expression";
                // What follows the case's `:` or `=>`.
                let mut c = arm.walk();
                let children: Vec<Node> = arm.children(&mut c).collect();
                let mark = children.iter().position(|n| matches!(n.kind(), ":" | "=>" | "->")).map_or(0, |i| i + 1);
                let body: Vec<Node> = children[mark.min(children.len())..]
                    .iter()
                    .filter(|n| n.is_named() && !is_comment(n.kind()))
                    .flat_map(|n| statements(*n))
                    .collect();
                out.extend(self.seq(&body, vec![(id, Some(title))], src));
            }
            if !any {
                out.push((id, Some("none of them".to_owned())));
            }
            let (_, breaks, _) = self.loops.pop().unwrap_or((id, Vec::new(), false));
            out.extend(breaks);
            out
        } else {
            preds
        }
    }

    /// Python's `elif …: … elif …: … else: …`, one condition after another.
    fn elif_chain(&mut self, elif: Node, rest: &[Node], preds: Vec<Pred>, src: &str) -> Vec<Pred> {
        if let Some(rest) = self.deeper(&preds) {
            return rest;
        }
        let cond = elif.child_by_field_name("condition").map_or_else(|| label(elif, src), |c| label(c, src));
        let id = self.add("{", format!("{cond}?"));
        self.link(&preds, id);
        let then = elif.child_by_field_name("consequence").map(statements).unwrap_or_default();
        let mut out = self.seq(&then, vec![(id, Some("yes".to_owned()))], src);
        match rest.split_first() {
            None => out.push((id, Some("no".to_owned()))),
            Some((next, more)) if next.kind() == "elif_clause" => {
                out.extend(self.elif_chain(*next, more, vec![(id, Some("no".to_owned()))], src))
            }
            Some((next, _)) => {
                let body = next.child_by_field_name("body").map_or_else(|| statements(*next), statements);
                out.extend(self.seq(&body, vec![(id, Some("no".to_owned()))], src));
            }
        }
        self.depth -= 1;
        out
    }

    /// The boxes as UML's activity diagrams draw them: a dot where it starts, a ringed dot
    /// where it ends, actions with round corners, decisions as diamonds with their guards.
    fn activity(&self) -> String {
        let mut out = String::from("flowchart TD\n");
        for (i, (shape, text)) in self.nodes.iter().enumerate() {
            let text = text.replace('"', "#quot;");
            let drawn = match (i, *shape) {
                (0, _) => "((\" \"))".to_owned(),
                (i, _) if i == self.end => "(((\" \")))".to_owned(),
                (_, "{") => format!("{{\"{text}\"}}"),
                _ => format!("(\"{text}\")"),
            };
            out.push_str(&format!("    n{i}{drawn}\n"));
        }
        for (from, to, label) in &self.edges {
            match label {
                Some(l) => out.push_str(&format!("    n{from} -->|\"[{}]\"| n{to}\n", l.replace('"', "#quot;"))),
                None => out.push_str(&format!("    n{from} --> n{to}\n")),
            }
        }
        out.push_str(&format!("    style n0 fill:#888,stroke:#888\n    style n{} fill:#888,stroke:#888\n", self.end));
        out
    }

    fn mermaid(&self) -> String {
        let mut out = String::from("flowchart TD\n");
        for (i, (shape, text)) in self.nodes.iter().enumerate() {
            let close = match *shape {
                "{" => "}",
                "([" => "])",
                _ => "]",
            };
            let text = text.replace('"', "#quot;");
            out.push_str(&format!("    n{i}{shape}\"{text}\"{close}\n"));
        }
        for (from, to, label) in &self.edges {
            match label {
                Some(l) if l.chars().all(|c| c.is_alphanumeric() || c == ' ') => {
                    out.push_str(&format!("    n{from} -->|{l}| n{to}\n"));
                }
                Some(l) => out.push_str(&format!("    n{from} -->|\"{}\"| n{to}\n", l.replace('"', "#quot;"))),
                None => out.push_str(&format!("    n{from} --> n{to}\n")),
            }
        }
        out
    }
}

/// The function around byte `offset` of `src`: its name, 1-based line, and flowchart.
pub fn function_flow(lang: Lang, src: &str, offset: usize) -> Option<(String, usize, String)> {
    read(lang, src, offset).map(|(name, line, flow)| (name, line, flow.mermaid()))
}

/// The same as a UML activity diagram.
pub fn function_activity(lang: Lang, src: &str, offset: usize) -> Option<(String, usize, String)> {
    read(lang, src, offset).map(|(name, line, flow)| (name, line, flow.activity()))
}

fn read(lang: Lang, src: &str, offset: usize) -> Option<(String, usize, Flow)> {
    let functions = super::complexity::function_kinds(lang)?;
    let mut parser = Parser::new();
    parser.set_language(&lang.language()).ok()?;
    let tree = parser.parse(src, None).filter(|t| !crate::language::syntax::too_deep(t))?;
    let mut node = tree.root_node().descendant_for_byte_range(offset, offset)?;
    while !functions.contains(&node.kind()) {
        node = node.parent()?;
    }
    let name = super::complexity::name_of_function(node, src.as_bytes());
    let body = node.child_by_field_name("body")?;
    let mut flow = Flow::default();
    let start = flow.add("([", format!("{name}()"));
    flow.end = flow.add("([", "end".to_owned());
    let exits = flow.seq(&statements(body), vec![(start, None)], src);
    let end = flow.end;
    flow.link(&exits, end);
    Some((name, node.start_position().row + 1, flow))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn very_deep_statements_are_one_box() {
        let deep = |levels: usize| format!("void a() {{ {} b(); {} }}", "if (x) {".repeat(levels), "}".repeat(levels));
        let chart = |levels: usize| function_flow(Lang::C, &deep(levels), 9).unwrap().2;
        assert!(chart(90).contains("b();") && !chart(90).contains("…"));
        assert!(!chart(110).contains("b();") && chart(110).contains("[\"…\"]"));
        // One after another isn't deep.
        let row = format!("void a() {{ {} b(); }}", "if (x) { y(); }\n".repeat(300));
        assert!(!function_flow(Lang::C, &row, 9).unwrap().2.contains("…"));
    }

    #[test]
    fn rust_if_loop_and_return() {
        let src = "fn pick(xs: &[i32]) -> i32 {\n    let mut best = 0;\n    for x in xs {\n        if *x > best {\n            best = *x;\n        } else {\n            continue;\n        }\n    }\n    if best == 0 {\n        return -1;\n    }\n    best\n}\n";
        let (name, line, chart) = function_flow(Lang::Rust, src, src.find("best = *x").unwrap()).unwrap();
        assert_eq!((name.as_str(), line), ("pick", 1));
        for want in [
            "n0([\"pick()\"])",
            "n2[\"let mut best = 0;\"]",
            "n3{\"for x in xs\"}",
            "n4{\"*x > best?\"}",
            "n0 --> n2",
            "n3 -->|each| n4",
            "n4 -->|yes| n5",
            "n3 -->|done| n7",
            "n8[\"return -1\"]",
            "n8 --> n1",
        ] {
            assert!(chart.contains(want), "{want} missing:\n{chart}");
        }
    }

    #[test]
    fn matches_switches_and_continues() {
        let src = "fn f(x: i32) {\n    for i in 0..x {\n        if i == 2 { continue; }\n        match i {\n            1 => one(),\n            _ => { two(); }\n        }\n    }\n}\n";
        let (_, _, chart) = function_activity(Lang::Rust, src, 20).unwrap();
        for want in [
            "n0((\" \"))",
            "n1(((\" \")))",
            "n2{\"for i in 0..x\"}",
            "n4(\"continue\")",
            "n4 --> n2",
            "n5{\"i?\"}",
            "n5 -->|\"[1]\"| n6",
            "n5 -->|\"[_]\"| n7",
            "n7 --> n2",
        ] {
            assert!(chart.contains(want), "{want} missing:\n{chart}");
        }
        for (lang, src) in [
            (Lang::C, "int f(int x) { switch (x) { case 1: one(); break; default: two(); } return 0; }"),
            (Lang::Cpp, "int f(int x) { switch (x) { case 1: one(); break; default: two(); } return 0; }"),
            (Lang::JavaScript, "function f(x) { switch (x) { case 1: one(); break; default: two(); } return 0; }"),
            (Lang::Java, "class A { int f(int x) { switch (x) { case 1: one(); break; default: two(); } return 0; } }"),
            (
                Lang::CSharp,
                "class A { int F(int x) { switch (x) { case 1: one(); break; default: two(); break; } return 0; } }",
            ),
            (Lang::Go, "package a\nfunc f(x int) int { switch x { case 1: one()\n default: two() }\n return 0 }"),
            (
                Lang::Python,
                "def f(x):\n    match x:\n        case 1:\n            one()\n        case _:\n            two()\n    return 0\n",
            ),
        ] {
            let (_, _, chart) = function_flow(lang, src, src.find("one").unwrap()).unwrap();
            for want in ["-->|1|", "one()", "two()", "return 0"] {
                assert!(chart.contains(want), "{lang:?} {want}:\n{chart}");
            }
            assert!(!chart.contains("none of them"), "{lang:?}:\n{chart}");
        }
    }

    #[test]
    fn python_elif_chain_and_quotes() {
        let src = "def size(n):\n    if n < 10:\n        return \"small\"\n    elif n < 100:\n        x = 1\n    else:\n        x = 2\n    return x\n";
        let (_, _, chart) = function_flow(Lang::Python, src, 5).unwrap();
        assert!(chart.contains("{\"n < 10?\"}") && chart.contains("{\"n < 100?\"}"), "{chart}");
        assert!(chart.contains("return #quot;small#quot;"), "{chart}");
        assert!(chart.contains("-->|no|"), "{chart}");
        assert!(function_flow(Lang::Python, "x = 1\n", 0).is_none(), "not in a function");
    }
}
