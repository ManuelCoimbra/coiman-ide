//! A Maven `pom.xml`: its name, version and the rest read and changed in place, and what it
//! builds with (Java version, dependencies, plugins) read. No host calls: tested alone.

use std::ops::Range;

/// Each element, as its path from the top ("project/licenses/license/name") and its inner
/// text's byte range, in the order they close (children before their parent).
pub fn elements(text: &str) -> Vec<(String, Range<usize>)> {
    let mut out = Vec::new();
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut i = 0;
    while let Some(off) = text[i..].find('<') {
        let at = i + off;
        let rest = &text[at..];
        let skip_to = |end: &str| rest.find(end).map_or(text.len(), |e| at + e + end.len());
        if rest.starts_with("<!--") {
            i = skip_to("-->");
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            i = skip_to("]]>");
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            i = skip_to(">");
            continue;
        }
        let Some(close) = rest.find('>') else { break };
        let tag = &text[at + 1..at + close];
        i = at + close + 1;
        let path = |stack: &[(String, usize)], last: &str| {
            let mut p: Vec<&str> = stack.iter().map(|(n, _)| n.as_str()).collect();
            p.push(last);
            p.join("/")
        };
        if let Some(name) = tag.strip_prefix('/') {
            let name = name.trim();
            if let Some(pos) = stack.iter().rposition(|(n, _)| n == name) {
                let start = stack[pos].1;
                out.push((path(&stack[..pos], name), start..at));
                stack.truncate(pos);
            }
            continue;
        }
        let name = tag.trim_end_matches('/').split_whitespace().next().unwrap_or("").to_owned();
        if tag.ends_with('/') {
            out.push((path(&stack, &name), i..i));
        } else {
            stack.push((name, i));
        }
    }
    out
}

fn unescape(v: &str) -> String {
    v.trim()
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn escape(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Where each field is kept.
fn path_of(key: &str) -> Option<&'static str> {
    Some(match key {
        "name" => "project/name",
        "version" => "project/version",
        "description" => "project/description",
        "license" => "project/licenses/license/name",
        "repository" => "project/scm/url",
        _ => return None,
    })
}

/// The text of the first element at `path` ("" when it isn't there; None when it holds other
/// elements rather than text).
pub fn value(text: &str, path: &str) -> Option<String> {
    let Some((_, r)) = elements(text).into_iter().find(|(p, _)| p == path) else { return Some(String::new()) };
    let inner = &text[r];
    (!inner.contains('<') || inner.trim_start().starts_with("<![CDATA["))
        .then(|| unescape(inner.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>")))
}

/// What `key` holds ("" when it isn't there; None when it isn't plain text).
pub fn get(text: &str, key: &str) -> Option<String> {
    value(text, path_of(key)?)
}

/// `text` with `key` set to `value`, in place. A missing top-level one goes after the
/// `<artifactId>` line; a missing one inside another element has to be added by hand.
pub fn set(text: &str, key: &str, value: &str) -> Result<String, String> {
    let path = path_of(key).ok_or(format!("{key} isn't kept in pom.xml"))?;
    let all = elements(text);
    if let Some((_, r)) = all.iter().find(|(p, _)| p == path) {
        if text[r.clone()].contains('<') || (r.is_empty() && text[..r.start].ends_with("/>")) {
            return Err(format!("{key} isn't plain text here; change it in the file"));
        }
        return Ok(format!("{}{}{}", &text[..r.start], escape(value), &text[r.end..]));
    }
    if value.is_empty() {
        return Ok(text.to_owned());
    }
    let tag = path.rsplit('/').next().unwrap_or(key);
    if path.matches('/').count() > 1 {
        let outer = path.split('/').nth(1).unwrap_or(tag);
        return Err(format!("There's no <{outer}> yet: add it in the file"));
    }
    let after = ["project/description", "project/name", "project/version", "project/artifactId"]
        .iter()
        .find_map(|want| all.iter().find(|(p, _)| p == want))
        .ok_or("pom.xml has no <artifactId>")?;
    // The end of the line the element closes on, with its indent.
    let close_end = text[after.1.end..].find('>').map_or(text.len(), |e| after.1.end + e + 1);
    let line_start = text[..after.1.start].rfind('\n').map_or(0, |n| n + 1);
    let indent: String = text[line_start..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    Ok(format!("{}{nl}{indent}<{tag}>{}</{tag}>{}", &text[..close_end], escape(value), &text[close_end..]))
}

/// `${name}` replaced by the `<properties>` value, when there is one.
fn resolve(v: &str, text: &str) -> String {
    let Some(name) = v.strip_prefix("${").and_then(|r| r.strip_suffix('}')) else { return v.to_owned() };
    let from = match name {
        "project.version" => value(text, "project/version"),
        _ => value(text, &format!("project/properties/{name}")),
    };
    from.filter(|s| !s.is_empty()).unwrap_or_else(|| v.to_owned())
}

/// A dependency or a build plugin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Artifact {
    pub group: String,
    pub artifact: String,
    /// As given, `${…}` replaced from `<properties>`; "" when not given (managed elsewhere).
    pub version: String,
    /// "compile" when not given; only for dependencies.
    pub scope: String,
}

/// The direct children of each element at `path`, as artifacts.
fn artifacts(text: &str, path: &str, default_scope: &str) -> Vec<Artifact> {
    let mut out = Vec::new();
    let mut now = Artifact::default();
    for (p, r) in elements(text) {
        if p == path {
            if now.scope.is_empty() {
                now.scope = default_scope.to_owned();
            }
            out.push(std::mem::take(&mut now));
            continue;
        }
        let Some(child) = p.strip_prefix(path).and_then(|c| c.strip_prefix('/')) else { continue };
        let v = unescape(&text[r]);
        match child {
            "groupId" => now.group = v,
            "artifactId" => now.artifact = v,
            "version" => now.version = resolve(&v, text),
            "scope" => now.scope = v,
            _ => {}
        }
    }
    out
}

pub fn dependencies(text: &str) -> Vec<Artifact> {
    artifacts(text, "project/dependencies/dependency", "compile")
}

pub fn plugins(text: &str) -> Vec<Artifact> {
    artifacts(text, "project/build/plugins/plugin", "")
}

/// The Java version it builds for, from the usual properties or the compiler plugin.
pub fn java_version(text: &str) -> Option<String> {
    let props = ["maven.compiler.release", "maven.compiler.source", "java.version", "maven.compiler.target"];
    let from_props =
        props.iter().find_map(|p| value(text, &format!("project/properties/{p}")).filter(|v| !v.is_empty()));
    let from_plugin = || {
        ["release", "source"].iter().find_map(|k| {
            value(text, &format!("project/build/plugins/plugin/configuration/{k}")).filter(|v| !v.is_empty())
        })
    };
    from_props.or_else(from_plugin).map(|v| resolve(&v, text))
}

/// Facts shown under the form: (label, value), those it has.
pub fn facts(text: &str) -> Vec<(String, String)> {
    let get = |p: &str| value(text, p).filter(|v| !v.is_empty());
    let group = get("project/groupId").or_else(|| get("project/parent/groupId")).unwrap_or_default();
    let mut out = Vec::new();
    if let Some(a) = get("project/artifactId") {
        out.push(("Coordinates".to_owned(), if group.is_empty() { a } else { format!("{group}:{a}") }));
    }
    out.push(("Packaging".to_owned(), get("project/packaging").unwrap_or_else(|| "jar".to_owned())));
    if let Some(j) = java_version(text) {
        out.push(("Java".to_owned(), j));
    }
    if let Some(parent) = get("project/parent/artifactId") {
        out.push(("Parent".to_owned(), parent));
    }
    let modules: Vec<String> = elements(text)
        .into_iter()
        .filter(|(p, _)| p == "project/modules/module")
        .map(|(_, r)| unescape(&text[r]))
        .collect();
    if !modules.is_empty() {
        out.push(("Modules".to_owned(), modules.join(", ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const POM: &str = include_str!("../../../../crates/coiman-core/tests/fixtures/java-maven/pom.xml");

    #[test]
    fn reads_the_fields() {
        assert_eq!(get(POM, "name").unwrap(), "Shop MVP");
        assert_eq!(get(POM, "version").unwrap(), "1.0-SNAPSHOT", "the project's, not a dependency's");
        assert_eq!(get(POM, "description").unwrap(), "A shopping cart in MVP, with the Observer pattern");
        assert_eq!(get(POM, "license").unwrap(), "");
        let with = "<project><artifactId>a</artifactId><licenses><license><name>MIT &amp; more</name></license></licenses><scm><url>https://x</url></scm></project>";
        assert_eq!(get(with, "license").unwrap(), "MIT & more");
        assert_eq!(get(with, "repository").unwrap(), "https://x");
        assert_eq!(get(with, "name").unwrap(), "");
    }

    #[test]
    fn reads_what_it_builds_with() {
        assert_eq!(java_version(POM).as_deref(), Some("17"));
        let deps = dependencies(POM);
        assert_eq!(deps.len(), 2);
        assert_eq!(
            deps[0],
            Artifact {
                group: "org.openjfx".into(),
                artifact: "javafx-controls".into(),
                version: "17.0.2".into(),
                scope: "compile".into()
            }
        );
        assert_eq!(
            (deps[1].artifact.as_str(), deps[1].version.as_str(), deps[1].scope.as_str()),
            ("junit-jupiter", "5.11.4", "test")
        );
        let plugins = plugins(POM);
        assert_eq!(plugins.len(), 1);
        assert_eq!((plugins[0].artifact.as_str(), plugins[0].version.as_str()), ("javafx-maven-plugin", "0.0.8"));
        let facts = facts(POM);
        assert!(facts.contains(&("Coordinates".into(), "pt.estsetubal:shop-mvp".into())), "{facts:?}");
        assert!(facts.contains(&("Java".into(), "17".into())));
        let release = "<project><build><plugins><plugin><artifactId>maven-compiler-plugin</artifactId><configuration><release>21</release></configuration></plugin></plugins></build></project>";
        assert_eq!(java_version(release).as_deref(), Some("21"));
    }

    #[test]
    fn changes_in_place() {
        let t = set(POM, "name", "Shop <MVP>").unwrap();
        assert!(t.contains("    <name>Shop &lt;MVP&gt;</name>"), "{t}");
        assert_eq!(get(&t, "name").unwrap(), "Shop <MVP>");
        assert_eq!(t.len(), POM.len() + "&lt;&gt;".len(), "nothing else changed");
        let t = set(POM, "version", "1.1").unwrap();
        assert!(t.contains("<version>1.1</version>") && t.contains("<version>${javafx.version}</version>"));
        // Missing at the top: added after what's there, with its indent.
        let bare = "<project>\r\n  <groupId>g</groupId>\r\n  <artifactId>a</artifactId>\r\n</project>\r\n";
        let t = set(bare, "description", "D").unwrap();
        assert_eq!(
            t,
            "<project>\r\n  <groupId>g</groupId>\r\n  <artifactId>a</artifactId>\r\n  <description>D</description>\r\n</project>\r\n"
        );
        assert_eq!(set(bare, "license", "").unwrap(), bare);
        assert!(set(bare, "license", "MIT").unwrap_err().contains("<licenses>"));
    }

    #[test]
    fn comments_and_self_closing_tags() {
        let t = "<project><!-- <name>no</name> --><name/><version>2</version></project>";
        assert_eq!(get(t, "name").unwrap(), "");
        assert_eq!(get(t, "version").unwrap(), "2");
    }
}
