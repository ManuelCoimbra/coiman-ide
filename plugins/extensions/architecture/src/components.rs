//! The project as a UML component diagram: its packages (or its folders, without them) as
//! components, the files others import as the interfaces they provide, and who requires them.

use std::collections::{BTreeMap, BTreeSet};

use crate::build::Package;
use crate::deps::Graph;

/// Components drawn, and interfaces drawn for each, at most.
const MAX_COMPONENTS: usize = 30;
const MAX_INTERFACES: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Interface {
    /// The file others import, as its component has it.
    pub name: String,
    /// The components that import it, and how many of their files do.
    pub users: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub name: String,
    pub files: usize,
    /// Most used first.
    pub provides: Vec<Interface>,
    /// Interfaces past the ones drawn, and who uses them.
    pub more: usize,
    pub more_users: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Components {
    pub all: Vec<Component>,
    /// Components past the ones drawn.
    pub left_out: usize,
    pub by_package: bool,
}

/// Folders that hold the code rather than a part of it.
const HOLDERS: &[&str] = &["src", "source", "lib", "app", "apps", "crates", "packages", "modules"];

/// Where a file belongs when packages don't say: its top folder past the ones every file is in,
/// or the one below a folder that only holds the code (`src/net`).
fn folder<'a>(path: &'a str, below: &'a str) -> &'a str {
    let rest = path.strip_prefix(below).unwrap_or(path);
    let skipped = path.len() - rest.len();
    match rest.find('/') {
        Some(i) if HOLDERS.contains(&&rest[..i]) => match rest[i + 1..].find('/') {
            Some(j) => &path[..skipped + i + 1 + j],
            None => &path[..skipped + i],
        },
        Some(i) => &path[..skipped + i],
        None => below.trim_end_matches('/'),
    }
}

/// The folders every file is in (`src/`, `app/src/main/java/org/x/`), ending in `/`.
fn shared(paths: &[&str]) -> String {
    let mut out = String::new();
    loop {
        let next: BTreeSet<Option<&str>> = paths
            .iter()
            .map(|p| p.strip_prefix(out.as_str()).and_then(|rest| rest.split_once('/')).map(|(dir, _)| dir))
            .collect();
        match (next.len(), next.into_iter().next().flatten()) {
            (1, Some(dir)) => out.push_str(&format!("{dir}/")),
            _ => return out,
        }
    }
}

pub fn read(graph: &Graph, packages: &[Package]) -> Components {
    let mut dirs: Vec<(String, &str)> = packages
        .iter()
        .map(|p| (p.manifest.rfind('/').map_or(String::new(), |i| p.manifest[..=i].to_owned()), p.name.as_str()))
        .collect();
    // The innermost package a file is in.
    dirs.sort_by_key(|(dir, _)| std::cmp::Reverse(dir.len()));
    let by_package =
        dirs.iter().filter(|(d, _)| graph.nodes.iter().any(|n| n.path.starts_with(d.as_str()))).count() > 1;
    let paths: Vec<&str> = graph.nodes.iter().map(|n| n.path.as_str()).collect();
    let below = shared(&paths);
    let name_of = |path: &str| -> String {
        if by_package && let Some((_, name)) = dirs.iter().find(|(d, _)| path.starts_with(d.as_str())) {
            return (*name).to_owned();
        }
        match folder(path, &below) {
            "" => "(top)".to_owned(),
            dir => dir.to_owned(),
        }
    };
    let names: Vec<String> = paths.iter().map(|p| name_of(p)).collect();
    let mut files: BTreeMap<&str, usize> = BTreeMap::new();
    for n in &names {
        *files.entry(n).or_default() += 1;
    }
    // The largest, when there are more than can be drawn.
    let mut order: Vec<(&str, usize)> = files.into_iter().collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let left_out = order.len().saturating_sub(MAX_COMPONENTS);
    order.truncate(MAX_COMPONENTS);
    order.sort();
    let place: BTreeMap<&str, usize> = order.iter().enumerate().map(|(i, (n, _))| (*n, i)).collect();
    // Each file others import: the files that do, by their component.
    let mut used: BTreeMap<usize, BTreeMap<usize, BTreeSet<usize>>> = BTreeMap::new();
    for e in &graph.edges {
        let (Some(&from), Some(&to)) = (place.get(names[e.from].as_str()), place.get(names[e.to].as_str())) else {
            continue;
        };
        if from != to {
            used.entry(e.to).or_default().entry(from).or_default().insert(e.from);
        }
    }
    let mut all: Vec<Component> = order
        .iter()
        .map(|&(name, files)| Component {
            name: name.to_owned(),
            files,
            provides: Vec::new(),
            more: 0,
            more_users: Vec::new(),
        })
        .collect();
    let mut found: Vec<(usize, Interface)> = used
        .into_iter()
        .map(|(file, users)| {
            let users: Vec<(usize, usize)> = users.into_iter().map(|(c, files)| (c, files.len())).collect();
            (place[names[file].as_str()], Interface { name: crate::arch::label(paths[file]), users })
        })
        .collect();
    found.sort_by_key(|(_, i)| std::cmp::Reverse(i.users.iter().map(|u| u.1).sum::<usize>()));
    for (c, interface) in found {
        let c = &mut all[c];
        if c.provides.len() < MAX_INTERFACES {
            c.provides.push(interface);
            continue;
        }
        c.more += 1;
        for (user, n) in interface.users {
            match c.more_users.iter_mut().find(|u| u.0 == user) {
                Some(u) => u.1 += n,
                None => c.more_users.push((user, n)),
            }
        }
    }
    Components { all, left_out, by_package }
}

/// A count with its noun: "1 file", "2 files".
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn quoted(s: &str) -> String {
    s.replace('"', "#quot;").replace('<', "#lt;")
}

impl Components {
    /// Components as boxes, interfaces as circles on them (what UML calls a lollipop), and a
    /// dashed arrow from each component that requires one.
    pub fn mermaid(&self) -> String {
        let mut out = String::from("flowchart LR\n");
        for (i, c) in self.all.iter().enumerate() {
            let files = count(c.files, "file");
            out.push_str(&format!("    c{i}[[\"{}<br/>{files}\"]]\n", quoted(&c.name)));
        }
        for (i, c) in self.all.iter().enumerate() {
            let mut circle = |k: usize, name: &str, users: &[(usize, usize)]| {
                out.push_str(&format!("    i{i}_{k}((\"{}\"))\n    c{i} --- i{i}_{k}\n", quoted(name)));
                for (user, n) in users {
                    out.push_str(&format!("    c{user} -.->|{n}| i{i}_{k}\n"));
                }
            };
            for (k, p) in c.provides.iter().enumerate() {
                circle(k, &p.name, &p.users);
            }
            if c.more > 0 {
                circle(MAX_INTERFACES, &format!("{} more", c.more), &c.more_users);
            }
        }
        out
    }

    /// The same for PlantUML, which draws UML's own shapes.
    pub fn plantuml(&self) -> String {
        let clean = |s: &str| s.replace(['"', '[', ']'], "'");
        let mut out = String::from("@startuml\nleft to right direction\n");
        for (i, c) in self.all.iter().enumerate() {
            out.push_str(&format!("component \"{}\" as c{i}\n", clean(&c.name)));
        }
        for (i, c) in self.all.iter().enumerate() {
            let more = format!("{} more", c.more);
            let last = (c.more > 0).then_some((more.as_str(), c.more_users.as_slice()));
            let all = c.provides.iter().map(|p| (p.name.as_str(), p.users.as_slice())).chain(last);
            for (k, (name, users)) in all.enumerate() {
                out.push_str(&format!("interface \"{}\" as i{i}_{k}\nc{i} -- i{i}_{k}\n", clean(name)));
                for (user, n) in users {
                    out.push_str(&format!("c{user} ..> i{i}_{k} : {n}\n"));
                }
            }
        }
        out.push_str("@enduml\n");
        out
    }

    pub fn page(&self) -> String {
        let what = if self.by_package { "packages" } else { "folders" };
        let more = match self.left_out {
            0 => String::new(),
            n => format!(" The {MAX_COMPONENTS} largest; {n} more left out."),
        };
        format!(
            "# Components\n\nThe project's {what}, read from the imports. A circle is a file others import: what \
             its component provides. A dashed arrow is a component that requires it, with how many of its files \
             do.{more}\n\n```mermaid\n{}```\n\n<details><summary>For PlantUML</summary>\n\n```text\n{}```\n\n\
             </details>\n",
            self.mermaid(),
            self.plantuml()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deps::{Edge, Lang, Node};

    fn graph(paths: &[&str], edges: &[(usize, usize)]) -> Graph {
        Graph {
            nodes: paths.iter().map(|p| Node { path: (*p).to_owned(), lang: Lang::Rust, test: false }).collect(),
            edges: edges.iter().map(|&(from, to)| Edge { from, to, line: 1 }).collect(),
            ..Graph::default()
        }
    }

    #[test]
    fn packages_and_what_they_provide() {
        let g = graph(
            &["core/src/a.rs", "core/src/b.rs", "app/src/x.rs", "app/src/y.rs"],
            &[(2, 0), (3, 0), (2, 1), (0, 1), (3, 2)],
        );
        let package =
            |name: &str, manifest: &str| Package { name: name.into(), manifest: manifest.into(), tool: "Cargo" };
        let c = read(
            &g,
            &[package("core", "core/Cargo.toml"), package("app", "app/Cargo.toml"), package("all", "Cargo.toml")],
        );
        assert!(c.by_package);
        let names: Vec<(&str, usize)> = c.all.iter().map(|c| (c.name.as_str(), c.files)).collect();
        assert_eq!(names, [("app", 2), ("core", 2)]);
        assert!(c.all[0].provides.is_empty(), "its own files don't count");
        assert_eq!(c.all[1].provides[0], Interface { name: "a.rs".into(), users: vec![(0, 2)] });
        assert_eq!(c.all[1].provides[1].users, [(0, 1)]);
        let chart = c.mermaid();
        for want in ["c0[[\"app<br/>2 files\"]]", "i1_0((\"a.rs\"))", "c1 --- i1_0", "c0 -.->|2| i1_0"] {
            assert!(chart.contains(want), "{want}\n{chart}");
        }
        assert!(c.plantuml().contains("c0 ..> i1_0 : 2\n"));
        assert!(c.page().contains("<details>"));
    }

    #[test]
    fn folders_without_packages() {
        let g = graph(&["src/main.rs", "src/ui/a.rs", "src/ui/b.rs", "src/db/c.rs"], &[(0, 1), (1, 3), (2, 3)]);
        let c = read(&g, &[]);
        let names: Vec<(&str, usize)> = c.all.iter().map(|c| (c.name.as_str(), c.files)).collect();
        assert_eq!(names, [("src", 1), ("src/db", 1), ("src/ui", 2)]);
        assert_eq!(c.all[1].provides[0].users, [(2, 2)]);
        let c = read(&graph(&["src/a.rs", "src/net/b.rs", "tests/c.rs"], &[]), &[]);
        let names: Vec<&str> = c.all.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["src", "src/net", "tests"]);
    }

    #[test]
    fn many_interfaces_and_components() {
        let mut paths: Vec<String> = (0..8).map(|i| format!("lib/f{i}.rs")).collect();
        paths.push("app/x.rs".into());
        paths.extend((0..40).map(|i| format!("z{i:02}/a.rs")));
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        let edges: Vec<(usize, usize)> = (0..8).map(|i| (8, i)).collect();
        let c = read(&graph(&refs, &edges), &[]);
        assert_eq!((c.all.len(), c.left_out), (MAX_COMPONENTS, 12));
        let lib = c.all.iter().find(|c| c.name == "lib").unwrap();
        assert_eq!((lib.provides.len(), lib.more), (MAX_INTERFACES, 4));
        assert_eq!(lib.more_users[0].1, 4);
        assert!(c.mermaid().contains("4 more"));
        assert_eq!(read(&graph(&[], &[]), &[]).all.len(), 0);
    }
}
