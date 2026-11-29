//! A GraphQL schema, from its own language (`.graphql`, `.graphqls`) or the JSON answer to the
//! introspection query; and what is made from it: an operation's skeleton from a field.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::{Map, Value};

use crate::net::{HIDDEN, is_secret};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Scalar,
    Object,
    Interface,
    Union,
    Enum,
    Input,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Scalar => "scalar",
            Kind::Object => "type",
            Kind::Interface => "interface",
            Kind::Union => "union",
            Kind::Enum => "enum",
            Kind::Input => "input",
        }
    }
}

/// `[User!]!`, as it's written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ty {
    Named(String),
    List(Box<Ty>),
    Required(Box<Ty>),
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Ty::Named(n) => write!(f, "{n}"),
            Ty::List(t) => write!(f, "[{t}]"),
            Ty::Required(t) => write!(f, "{t}!"),
        }
    }
}

impl Ty {
    /// The type's name, without lists and `!`.
    pub fn base(&self) -> &str {
        match self {
            Ty::Named(n) => n,
            Ty::List(t) | Ty::Required(t) => t.base(),
        }
    }
}

/// A field, an argument, or an input's field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub about: String,
    pub args: Vec<Field>,
    pub ty: Ty,
    /// As written.
    pub default: Option<String>,
    /// Why not to use it.
    pub deprecated: Option<String>,
}

impl Field {
    /// It must be given.
    pub fn required(&self) -> bool {
        matches!(self.ty, Ty::Required(_)) && self.default.is_none()
    }

    /// `name(first: Int = 10, after: String): [User!]!`
    pub fn signature(&self) -> String {
        let mut out = self.name.clone();
        if !self.args.is_empty() {
            let args: Vec<String> = self.args.iter().map(Field::signature).collect();
            out.push_str(&format!("({})", args.join(", ")));
        }
        out.push_str(&format!(": {}", self.ty));
        if let Some(d) = &self.default {
            out.push_str(&format!(" = {d}"));
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Type {
    pub name: String,
    pub kind: Kind,
    pub about: String,
    pub fields: Vec<Field>,
    pub interfaces: Vec<String>,
    /// A union's members, or the types with an interface.
    pub members: Vec<String>,
    /// An enum's values, and why not to use one.
    pub values: Vec<(String, Option<String>)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schema {
    pub query: Option<String>,
    pub mutation: Option<String>,
    pub subscription: Option<String>,
    pub types: BTreeMap<String, Type>,
}

const BUILT_IN: [&str; 5] = ["Int", "Float", "String", "Boolean", "ID"];

impl Schema {
    /// A schema, from what a file or a server says: the language, or introspection's JSON.
    pub fn read(text: &str) -> Result<Schema, String> {
        let text = text.trim_start_matches('\u{feff}');
        if text.trim_start().starts_with('{')
            && let Ok(v) = serde_json::from_str::<Value>(text)
        {
            return Schema::from_json(&v);
        }
        Schema::from_language(text)
    }

    pub fn root(&self, operation: &str) -> Option<&Type> {
        let name = match operation {
            "query" => &self.query,
            "mutation" => &self.mutation,
            _ => &self.subscription,
        };
        self.types.get(name.as_ref()?)
    }

    /// Which types have each interface.
    fn fill_members(&mut self) {
        let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for t in self.types.values().filter(|t| t.kind == Kind::Object) {
            for i in &t.interfaces {
                members.entry(i.clone()).or_default().push(t.name.clone());
            }
        }
        for (name, list) in members {
            if let Some(t) = self.types.get_mut(&name)
                && t.kind == Kind::Interface
            {
                t.members = list;
            }
        }
    }

    // ----- introspection's JSON -----

    pub fn from_json(v: &Value) -> Result<Schema, String> {
        let s =
            [&v["data"]["__schema"], &v["__schema"]].into_iter().find(|s| s.is_object()).ok_or_else(
                || match errors(v).first() {
                    Some(e) => format!("The server didn't tell its schema: {e}"),
                    None => "There's no __schema in it, so it isn't the answer to introspection".to_owned(),
                },
            )?;
        let name = |v: &Value| v["name"].as_str().map(str::to_owned);
        let mut out = Schema {
            query: name(&s["queryType"]),
            mutation: name(&s["mutationType"]),
            subscription: name(&s["subscriptionType"]),
            types: BTreeMap::new(),
        };
        for t in list(&s["types"]) {
            let Some(name) = name(t) else { continue };
            if name.starts_with("__") || BUILT_IN.contains(&name.as_str()) {
                continue;
            }
            let kind = match t["kind"].as_str() {
                Some("OBJECT") => Kind::Object,
                Some("INTERFACE") => Kind::Interface,
                Some("UNION") => Kind::Union,
                Some("ENUM") => Kind::Enum,
                Some("INPUT_OBJECT") => Kind::Input,
                _ => Kind::Scalar,
            };
            let names = |v: &Value| -> Vec<String> {
                list(v).iter().filter_map(|x| x["name"].as_str().map(str::to_owned)).collect()
            };
            let fields = if kind == Kind::Input { &t["inputFields"] } else { &t["fields"] };
            let values = list(&t["enumValues"]);
            let values = values.iter().filter_map(|x| Some((x["name"].as_str()?.to_owned(), deprecated(x)))).collect();
            out.types.insert(
                name.clone(),
                Type {
                    name,
                    kind,
                    about: about(t),
                    fields: list(fields).iter().filter_map(field).collect(),
                    interfaces: names(&t["interfaces"]),
                    members: names(&t["possibleTypes"]),
                    values,
                },
            );
        }
        if out.types.is_empty() {
            return Err("The schema has no types".to_owned());
        }
        Ok(out)
    }

    // ----- its own language -----

    pub fn from_language(text: &str) -> Result<Schema, String> {
        let mut p = Parser { tokens: lex(text)?, at: 0 };
        let mut out = Schema::default();
        let mut named_roots = false;
        while p.peek().is_some() {
            let about = p.description();
            let extend = p.word("extend");
            let line = p.line();
            let keyword = p.name()?;
            match keyword.as_str() {
                "schema" => {
                    p.directives()?;
                    if p.punct("{") {
                        named_roots = true;
                        while !p.punct("}") {
                            p.description();
                            let op = p.name()?;
                            p.expect(":")?;
                            let t = Some(p.name()?);
                            match op.as_str() {
                                "query" => out.query = t,
                                "mutation" => out.mutation = t,
                                _ => out.subscription = t,
                            }
                        }
                    }
                }
                "directive" => {
                    p.expect("@")?;
                    p.name()?;
                    p.args()?;
                    p.word("repeatable");
                    if !p.word("on") {
                        return Err(p.error("on"));
                    }
                    p.punct("|");
                    p.name()?;
                    while p.punct("|") {
                        p.name()?;
                    }
                }
                "scalar" | "type" | "interface" | "union" | "enum" | "input" => {
                    let name = p.name()?;
                    let kind = match keyword.as_str() {
                        "scalar" => Kind::Scalar,
                        "type" => Kind::Object,
                        "interface" => Kind::Interface,
                        "union" => Kind::Union,
                        "enum" => Kind::Enum,
                        _ => Kind::Input,
                    };
                    let mut t = Type {
                        name: name.clone(),
                        kind,
                        about,
                        fields: Vec::new(),
                        interfaces: Vec::new(),
                        members: Vec::new(),
                        values: Vec::new(),
                    };
                    if matches!(kind, Kind::Object | Kind::Interface) && p.word("implements") {
                        p.punct("&");
                        // Commas were the way to write it once.
                        while matches!(p.peek(), Some(Token::Name(_))) {
                            t.interfaces.push(p.name()?);
                            p.punct("&");
                        }
                    }
                    p.directives()?;
                    if kind == Kind::Union && p.punct("=") {
                        p.punct("|");
                        t.members.push(p.name()?);
                        while p.punct("|") {
                            t.members.push(p.name()?);
                        }
                    }
                    if kind == Kind::Enum && p.punct("{") {
                        while !p.punct("}") {
                            p.description();
                            let value = p.name()?;
                            t.values.push((value, p.directives()?));
                        }
                    }
                    if matches!(kind, Kind::Object | Kind::Interface | Kind::Input) && p.punct("{") {
                        while !p.punct("}") {
                            t.fields.push(p.field()?);
                        }
                    }
                    match out.types.get_mut(&name) {
                        Some(old) => {
                            old.fields.extend(t.fields);
                            old.interfaces.extend(t.interfaces);
                            old.members.extend(t.members);
                            old.values.extend(t.values);
                        }
                        None => {
                            out.types.insert(name, t);
                        }
                    }
                }
                "query" | "mutation" | "subscription" | "fragment" => {
                    return Err(format!("Line {line} is an operation: this file holds queries, not a schema"));
                }
                other => {
                    let what = if extend { format!("extend {other}") } else { other.to_owned() };
                    return Err(format!("Line {line}: a schema has no {what}"));
                }
            }
        }
        if out.types.is_empty() {
            return Err("There are no types in it".to_owned());
        }
        if !named_roots {
            let has = |n: &str| out.types.contains_key(n).then(|| n.to_owned());
            (out.query, out.mutation, out.subscription) = (has("Query"), has("Mutation"), has("Subscription"));
        }
        out.fill_members();
        Ok(out)
    }

    // ----- made from it -----

    /// Types (their own names, fields, arguments and values) that hold `find`, small letters;
    /// the second says which field, "" for the type itself.
    pub fn search(&self, find: &str) -> Vec<(&Type, String)> {
        let find = find.trim().to_lowercase();
        let has = |s: &str| s.to_lowercase().contains(&find);
        let mut out = Vec::new();
        for t in self.types.values() {
            if has(&t.name) {
                out.push((t, String::new()));
            }
            let fields = t.fields.iter().filter(|f| has(&f.name) || f.args.iter().any(|a| has(&a.name)));
            out.extend(fields.map(|f| (t, f.name.clone())));
            out.extend(t.values.iter().filter(|(v, _)| has(v)).map(|(v, _)| (t, v.clone())));
        }
        // A type of that name before the fields that speak of it.
        out.sort_by_key(|(t, f)| (!f.is_empty(), !t.name.to_lowercase().starts_with(&find)));
        out
    }

    /// An operation asking for a field: its text, and its variables as JSON. The arguments that
    /// must be given become variables; the others are named in a comment.
    pub fn skeleton(&self, operation: &str, field: &str) -> Option<(String, String)> {
        let f = self.root(operation)?.fields.iter().find(|f| f.name == field)?;
        let (given, others): (Vec<&Field>, Vec<&Field>) = f.args.iter().partition(|a| a.required());
        let mut name = f.name.clone();
        if let Some(c) = name.get_mut(..1) {
            c.make_ascii_uppercase();
        }
        let mut out = format!("{operation} {name}");
        if !given.is_empty() {
            let vars: Vec<String> = given.iter().map(|a| format!("${}: {}", a.name, a.ty)).collect();
            out.push_str(&format!("({})", vars.join(", ")));
        }
        out.push_str(" {\n");
        if !others.is_empty() {
            let names: Vec<String> = others.iter().map(|a| a.signature()).collect();
            out.push_str(&format!("  # It also takes {}\n", names.join(", ")));
        }
        out.push_str(&format!("  {}", f.name));
        if !given.is_empty() {
            let args: Vec<String> = given.iter().map(|a| format!("{0}: ${0}", a.name)).collect();
            out.push_str(&format!("({})", args.join(", ")));
        }
        self.selection(&f.ty, 1, &mut vec![], &mut out);
        out.push_str("\n}");
        let vars: Map<String, Value> =
            given.iter().map(|a| (a.name.clone(), self.example(&a.name, &a.ty, &mut vec![]))).collect();
        let vars = if vars.is_empty() {
            String::new()
        } else {
            serde_json::to_string_pretty(&Value::Object(vars)).unwrap_or_default()
        };
        Some((out, vars))
    }

    /// ` { id name }` for a type with fields; nothing for a scalar or an enum.
    fn selection(&self, ty: &Ty, depth: usize, path: &mut Vec<String>, out: &mut String) {
        let Some(t) = self.types.get(ty.base()) else { return };
        if matches!(t.kind, Kind::Scalar | Kind::Enum | Kind::Input) {
            return;
        }
        let pad = "  ".repeat(depth + 1);
        path.push(t.name.clone());
        let mut lines = Vec::new();
        for f in &t.fields {
            // A field that must be given something is left to the person writing.
            if f.deprecated.is_some() || f.args.iter().any(Field::required) {
                continue;
            }
            let of = self.types.get(f.ty.base());
            let has_fields = of.is_some_and(|t| matches!(t.kind, Kind::Object | Kind::Interface | Kind::Union));
            if !has_fields {
                lines.push(format!("{pad}{}", f.name));
            } else if depth < 3 && !path.contains(&f.ty.base().to_owned()) {
                let mut inner = format!("{pad}{}", f.name);
                self.selection(&f.ty, depth + 1, path, &mut inner);
                lines.push(inner);
            }
        }
        if matches!(t.kind, Kind::Union | Kind::Interface) {
            lines.insert(0, format!("{pad}__typename"));
            if t.kind == Kind::Union && depth < 3 {
                let members: Vec<&String> = t.members.iter().take(5).filter(|m| !path.contains(m)).collect();
                for m in members {
                    let mut inner = format!("{pad}... on {m}");
                    let before = inner.len();
                    self.selection(&Ty::Named(m.clone()), depth + 1, path, &mut inner);
                    if inner.len() > before {
                        lines.push(inner);
                    }
                }
            }
        }
        if lines.is_empty() {
            lines.push(format!("{pad}__typename"));
        }
        path.pop();
        out.push_str(&format!(" {{\n{}\n{}}}", lines.join("\n"), "  ".repeat(depth)));
    }

    /// A value to start from, of a type.
    fn example(&self, name: &str, ty: &Ty, path: &mut Vec<String>) -> Value {
        match ty {
            Ty::Required(t) => self.example(name, t, path),
            Ty::List(_) => Value::Array(vec![]),
            Ty::Named(n) => match n.as_str() {
                "Int" => 0.into(),
                "Float" => Value::from(0.0),
                "Boolean" => false.into(),
                // A secret is named, not typed.
                _ if is_secret(name) && self.types.get(n).is_none_or(|t| t.kind == Kind::Scalar) => {
                    let var: String =
                        name.chars().flat_map(|c| c.is_uppercase().then_some('_').into_iter().chain([c])).collect();
                    format!("{{{{$processEnv {}}}}}", var.to_uppercase()).into()
                }
                _ => match self.types.get(n) {
                    Some(t) if t.kind == Kind::Enum => t.values.first().map_or(Value::Null, |(v, _)| v.clone().into()),
                    Some(t) if t.kind == Kind::Input => {
                        if path.contains(n) {
                            return Value::Object(Map::new());
                        }
                        path.push(n.clone());
                        let given = t.fields.iter().filter(|f| f.required());
                        let map = given.map(|f| (f.name.clone(), self.example(&f.name, &f.ty, path))).collect();
                        path.pop();
                        Value::Object(map)
                    }
                    _ => "".into(),
                },
            },
        }
    }
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn about(v: &Value) -> String {
    v["description"].as_str().unwrap_or_default().trim().to_owned()
}

fn deprecated(v: &Value) -> Option<String> {
    v["isDeprecated"]
        .as_bool()
        .unwrap_or(false)
        .then(|| v["deprecationReason"].as_str().filter(|r| !r.is_empty()).unwrap_or("no reason given").to_owned())
}

fn ty(v: &Value) -> Option<Ty> {
    Some(match v["kind"].as_str() {
        Some("LIST") => Ty::List(Box::new(ty(&v["ofType"])?)),
        Some("NON_NULL") => Ty::Required(Box::new(ty(&v["ofType"])?)),
        _ => Ty::Named(v["name"].as_str()?.to_owned()),
    })
}

fn field(v: &Value) -> Option<Field> {
    Some(Field {
        name: v["name"].as_str()?.to_owned(),
        about: about(v),
        args: list(&v["args"]).iter().filter_map(field).collect(),
        ty: ty(&v["type"])?,
        default: v["defaultValue"].as_str().map(str::to_owned),
        deprecated: deprecated(v),
    })
}

/// The errors of an answer, each with where it is: `Cannot query field "x" (user.name, 2:5)`.
pub fn errors(v: &Value) -> Vec<String> {
    list(&v["errors"])
        .iter()
        .map(|e| {
            let message = e["message"].as_str().map_or_else(|| e.to_string(), str::to_owned);
            let mut places = Vec::new();
            let path: Vec<String> =
                list(&e["path"]).iter().map(|p| p.as_str().map_or_else(|| p.to_string(), str::to_owned)).collect();
            if !path.is_empty() {
                places.push(path.join("."));
            }
            for l in list(&e["locations"]) {
                if let (Some(line), Some(column)) = (l["line"].as_u64(), l["column"].as_u64()) {
                    places.push(format!("line {line}, column {column}"));
                }
            }
            if places.is_empty() { message } else { format!("{message} ({})", places.join("; ")) }
        })
        .collect()
}

/// What asks a server for its schema.
pub const INTROSPECTION: &str = "query IntrospectionQuery { __schema { queryType { name } mutationType { name } \
subscriptionType { name } types { kind name description fields(includeDeprecated: true) { name description \
args { ...I } type { ...T } isDeprecated deprecationReason } inputFields { ...I } interfaces { name } \
enumValues(includeDeprecated: true) { name isDeprecated deprecationReason } possibleTypes { name } } } } \
fragment I on __InputValue { name description type { ...T } defaultValue } \
fragment T on __Type { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name \
ofType { kind name ofType { kind name ofType { kind name } } } } } } } }";

/// The operations of a query document: kind and name ("" for one with none).
pub fn operations(query: &str) -> Result<Vec<(String, String)>, String> {
    let tokens = lex(query)?;
    let (mut out, mut depth, mut i) = (Vec::new(), 0usize, 0);
    let mut fresh = true;
    while let Some((t, _)) = tokens.get(i) {
        match t {
            Token::Punct('{' | '(' | '[') => {
                if depth == 0 && fresh && *t == Token::Punct('{') {
                    out.push(("query".to_owned(), String::new()));
                }
                fresh = false;
                depth += 1;
            }
            Token::Punct('}' | ')' | ']') => {
                depth = depth.checked_sub(1).ok_or("There's a bracket too many")?;
                fresh = depth == 0 && *t == Token::Punct('}');
            }
            Token::Name(n) if depth == 0 && fresh => {
                fresh = false;
                if matches!(n.as_str(), "query" | "mutation" | "subscription") {
                    let name = match tokens.get(i + 1) {
                        Some((Token::Name(n), _)) => n.clone(),
                        _ => String::new(),
                    };
                    out.push((n.clone(), name));
                } else if n != "fragment" {
                    return Err(format!("A document starts with query, mutation, subscription or {{, not {n}"));
                }
            }
            _ => {}
        }
        i += 1;
    }
    if depth > 0 {
        return Err("A bracket isn't closed".to_owned());
    }
    Ok(out)
}

/// A query's text to be kept: strings given to arguments whose names look secret left out.
pub fn redact_query(query: &str) -> String {
    let Ok(tokens) = lex_spans(query) else { return query.to_owned() };
    let mut out = String::with_capacity(query.len());
    let mut from = 0;
    for w in tokens.windows(3) {
        if let [(Token::Name(n), ..), (Token::Punct(':'), ..), (Token::Text(_) | Token::Number(_), start, end)] = w
            && is_secret(n)
        {
            out.push_str(&query[from..*start]);
            out.push_str(&format!("\"{HIDDEN}\""));
            from = *end;
        }
    }
    out.push_str(&query[from..]);
    out
}

// ----- reading the language -----------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Name(String),
    Text(String),
    Number(String),
    Punct(char),
    Spread,
}

/// Tokens with the line (from 1) each is on.
fn lex(text: &str) -> Result<Vec<(Token, usize)>, String> {
    let (mut line, mut seen) = (1, 0);
    Ok(lex_spans(text)?
        .into_iter()
        .map(|(t, start, _)| {
            line += text[seen..start].matches('\n').count();
            seen = start;
            (t, line)
        })
        .collect())
}

/// Tokens with where each starts and ends.
fn lex_spans(text: &str) -> Result<Vec<(Token, usize, usize)>, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let line = |at: usize| text[..at].matches('\n').count() + 1;
    while i < bytes.len() {
        let start = i;
        match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' | b',' => {
                i += 1;
                continue;
            }
            b'#' => {
                i = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
                continue;
            }
            b'"' if text[i..].starts_with("\"\"\"") => {
                let mut end = i + 3;
                loop {
                    let n = text[end..]
                        .find("\"\"\"")
                        .ok_or_else(|| format!("Line {}: a \"\"\" isn't closed", line(start)))?;
                    end += n;
                    if text[..end].ends_with('\\') {
                        end += 3;
                        continue;
                    }
                    break;
                }
                out.push((Token::Text(block_text(&text[i + 3..end])), start, end + 3));
                i = end + 3;
            }
            b'"' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' && bytes[i] != b'\n' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                if bytes.get(i) != Some(&b'"') {
                    return Err(format!("Line {}: a \" isn't closed", line(start)));
                }
                let raw = &text[start..=i];
                i += 1;
                let value = serde_json::from_str(raw).unwrap_or_else(|_| raw.trim_matches('"').to_owned());
                out.push((Token::Text(value), start, i));
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                out.push((Token::Name(text[start..i].to_owned()), start, i));
            }
            c if c.is_ascii_digit() || c == b'-' => {
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'.' | b'+' | b'-')) {
                    i += 1;
                }
                out.push((Token::Number(text[start..i].to_owned()), start, i));
            }
            b'.' if text[i..].starts_with("...") => {
                i += 3;
                out.push((Token::Spread, start, i));
            }
            c if b"!$&():=@[]{}|".contains(&c) => {
                i += 1;
                out.push((Token::Punct(char::from(c)), start, i));
            }
            _ => {
                let c = text[i..].chars().next().unwrap_or(' ');
                return Err(format!("Line {}: {c:?} isn't GraphQL", line(start)));
            }
        }
    }
    Ok(out)
}

/// A `"""` text with the indentation its lines share taken off.
fn block_text(raw: &str) -> String {
    let raw = raw.replace("\\\"\"\"", "\"\"\"");
    let shared =
        raw.lines().skip(1).filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let lines: Vec<&str> =
        raw.lines().enumerate().map(|(i, l)| if i == 0 { l } else { l.get(shared..).unwrap_or("") }).collect();
    lines.join("\n").trim().to_owned()
}

struct Parser {
    tokens: Vec<(Token, usize)>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|(t, _)| t)
    }

    fn line(&self) -> usize {
        self.tokens.get(self.at).or(self.tokens.last()).map_or(1, |(_, l)| *l)
    }

    fn error(&self, wanted: &str) -> String {
        let got = match self.peek() {
            None => "the end".to_owned(),
            Some(Token::Name(n) | Token::Number(n)) => n.clone(),
            Some(Token::Text(_)) => "a text".to_owned(),
            Some(Token::Punct(c)) => c.to_string(),
            Some(Token::Spread) => "...".to_owned(),
        };
        format!("Line {}: {wanted} should be here, not {got}", self.line())
    }

    fn name(&mut self) -> Result<String, String> {
        match self.peek() {
            Some(Token::Name(n)) => {
                let n = n.clone();
                self.at += 1;
                Ok(n)
            }
            _ => Err(self.error("a name")),
        }
    }

    /// Passes a name if it's that one.
    fn word(&mut self, word: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Name(n)) if n == word);
        self.at += usize::from(found);
        found
    }

    fn punct(&mut self, p: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Punct(c)) if p.starts_with(*c));
        self.at += usize::from(found);
        found
    }

    fn expect(&mut self, p: &str) -> Result<(), String> {
        if self.punct(p) { Ok(()) } else { Err(self.error(p)) }
    }

    fn description(&mut self) -> String {
        match self.peek() {
            Some(Token::Text(t)) => {
                let t = t.clone();
                self.at += 1;
                t
            }
            _ => String::new(),
        }
    }

    fn ty(&mut self, depth: usize) -> Result<Ty, String> {
        if depth > 20 {
            return Err(self.error("a type less deep"));
        }
        let t = if self.punct("[") {
            let inner = self.ty(depth + 1)?;
            self.expect("]")?;
            Ty::List(Box::new(inner))
        } else {
            Ty::Named(self.name()?)
        };
        Ok(if self.punct("!") { Ty::Required(Box::new(t)) } else { t })
    }

    fn args(&mut self) -> Result<Vec<Field>, String> {
        let mut out = Vec::new();
        if self.punct("(") {
            while !self.punct(")") {
                out.push(self.field()?);
            }
        }
        Ok(out)
    }

    /// A field, an argument or an input's field.
    fn field(&mut self) -> Result<Field, String> {
        let about = self.description();
        let name = self.name()?;
        let args = self.args()?;
        self.expect(":")?;
        let ty = self.ty(0)?;
        let default = if self.punct("=") { Some(self.value(0)?) } else { None };
        let deprecated = self.directives()?;
        Ok(Field { name, about, args, ty, default, deprecated })
    }

    /// Passes directives; the reason of `@deprecated`, if it's among them.
    fn directives(&mut self) -> Result<Option<String>, String> {
        let mut found = None;
        while self.punct("@") {
            let name = self.name()?;
            let mut reason = None;
            if self.punct("(") {
                while !self.punct(")") {
                    let arg = self.name()?;
                    self.expect(":")?;
                    if let Some(Token::Text(t)) = self.peek()
                        && arg == "reason"
                    {
                        reason = Some(t.clone());
                    }
                    self.value(0)?;
                }
            }
            if name == "deprecated" {
                found = Some(reason.unwrap_or_else(|| "no reason given".to_owned()));
            }
        }
        Ok(found)
    }

    /// A value, as it's written.
    fn value(&mut self, depth: usize) -> Result<String, String> {
        if depth > 20 {
            return Err(self.error("a value less deep"));
        }
        let Some(t) = self.peek().cloned() else { return Err(self.error("a value")) };
        self.at += 1;
        Ok(match t {
            Token::Name(n) | Token::Number(n) => n,
            Token::Text(t) => serde_json::to_string(&t).unwrap_or_default(),
            Token::Punct('$') => format!("${}", self.name()?),
            Token::Punct('[') => {
                let mut items = Vec::new();
                while !self.punct("]") {
                    items.push(self.value(depth + 1)?);
                }
                format!("[{}]", items.join(", "))
            }
            Token::Punct('{') => {
                let mut items = Vec::new();
                while !self.punct("}") {
                    let name = self.name()?;
                    self.expect(":")?;
                    items.push(format!("{name}: {}", self.value(depth + 1)?));
                }
                format!("{{{}}}", items.join(", "))
            }
            _ => {
                self.at -= 1;
                return Err(self.error("a value"));
            }
        })
    }
}

/// Names a field's type leads to that aren't GraphQL's own.
pub fn own_types(schema: &Schema, f: &Field) -> Vec<String> {
    let mut names = BTreeSet::new();
    names.insert(f.ty.base().to_owned());
    names.extend(f.args.iter().map(|a| a.ty.base().to_owned()));
    names.into_iter().filter(|n| schema.types.contains_key(n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOP: &str = r#"
"""
The shop.
  Indented.
"""
schema @link(url: "x") { query: Root mutation: Change }
directive @auth(role: Role = ADMIN) repeatable on FIELD_DEFINITION | OBJECT
scalar Date
enum Role { ADMIN, USER @deprecated(reason: "old") }
interface Node { id: ID! }
type User implements Node & Named @key(fields: "id") {
  id: ID!
  "The name"
  name: String!
  role: Role
  friends(first: Int = 10, after: String): [User!]!
  orders: [Order!]!
  old: String @deprecated
  one(id: ID!): User
}
type Order implements Node { id: ID!, total: Float!, when: Date, user: User, thing: Thing }
union Thing = | User | Order
input Login { user: String!, password: String!, again: Boolean! = false, role: Role! }
type Root { user(id: ID!, deep: Boolean): User, all: [Thing], node: Node, version: String }
type Change { login(input: Login!, roles: [Role!]!, accessToken: String!): String }
extend type Root { late: Int }
interface Named { name: String! }
"#;

    #[test]
    fn language() {
        let s = Schema::read(SHOP).unwrap();
        assert_eq!(
            (s.query.as_deref(), s.mutation.as_deref(), s.subscription.as_deref()),
            (Some("Root"), Some("Change"), None)
        );
        let user = &s.types["User"];
        assert_eq!(user.interfaces, ["Node", "Named"]);
        assert_eq!(user.fields[3].signature(), "friends(first: Int = 10, after: String): [User!]!");
        assert_eq!(user.fields[1].about, "The name");
        assert_eq!(user.fields[5].deprecated.as_deref(), Some("no reason given"));
        assert_eq!(s.types["Role"].values, [("ADMIN".into(), None), ("USER".into(), Some("old".into()))]);
        assert_eq!(s.types["Node"].members, ["Order", "User"]);
        assert_eq!(s.types["Thing"].members, ["User", "Order"]);
        assert!(s.root("query").unwrap().fields.iter().any(|f| f.name == "late"));
        assert_eq!(s.types["Login"].fields[2].default.as_deref(), Some("false"));

        assert!(Schema::read("type A { x }").unwrap_err().contains("Line 1: : should be here, not }"));
        assert!(Schema::read("query A { x }").unwrap_err().contains("holds queries, not a schema"));
        assert!(Schema::read("type A {\n x: [Int").unwrap_err().contains("not the end"));
        assert!(Schema::read("\n\"open").unwrap_err().contains("Line 2"));
        assert!(Schema::read("").is_err() && Schema::read("type A ; {").is_err());
        assert!(Schema::read(&format!("type A {{ x: {} }}", "[".repeat(5000))).is_err());
        let def = format!("input A {{ x: Int = {}", "[".repeat(5000));
        assert!(Schema::read(&def).is_err());
    }

    #[test]
    fn skeletons() {
        let s = Schema::read(SHOP).unwrap();
        let (q, v) = s.skeleton("query", "user").unwrap();
        assert_eq!(
            q,
            "query User($id: ID!) {\n  # It also takes deep: Boolean\n  user(id: $id) {\n    id\n    name\n    role\n    orders {\n      id\n      total\n      when\n      thing {\n        __typename\n      }\n    }\n  }\n}"
        );
        assert_eq!(v, "{\n  \"id\": \"\"\n}");
        let (q, v) = s.skeleton("query", "version").unwrap();
        assert_eq!((q.as_str(), v.as_str()), ("query Version {\n  version\n}", ""));
        let (q, _) = s.skeleton("query", "all").unwrap();
        assert!(q.contains("__typename\n    ... on User {\n      id"), "{q}");
        let (_, v) = s.skeleton("mutation", "login").unwrap();
        let v: Value = serde_json::from_str(&v).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"input": {"user": "", "password": "{{$processEnv PASSWORD}}", "role": "ADMIN"},
                "roles": [], "accessToken": "{{$processEnv ACCESS_TOKEN}}"})
        );
        assert!(s.skeleton("query", "nothing").is_none());
        // Every skeleton is a whole document.
        for (op, root) in [("query", "Root"), ("mutation", "Change")] {
            for f in &s.types[root].fields {
                let (q, _) = s.skeleton(op, &f.name).unwrap();
                assert_eq!(operations(&q).unwrap().len(), 1, "{q}");
            }
        }
    }

    #[test]
    fn json() {
        let v = serde_json::json!({"data": {"__schema": {"queryType": {"name": "Query"}, "mutationType": null,
            "types": [
                {"kind": "OBJECT", "name": "Query", "fields": [{"name": "users", "args": [
                    {"name": "first", "type": {"kind": "SCALAR", "name": "Int"}, "defaultValue": "5"}],
                    "type": {"kind": "NON_NULL", "ofType": {"kind": "LIST", "ofType": {"kind": "OBJECT", "name": "User"}}},
                    "isDeprecated": true, "deprecationReason": "use people"}]},
                {"kind": "ENUM", "name": "E", "enumValues": [{"name": "A", "isDeprecated": false}]},
                {"kind": "INPUT_OBJECT", "name": "I", "inputFields": [{"name": "x", "type": {"kind": "SCALAR", "name": "ID"}}]},
                {"kind": "OBJECT", "name": "__Type"}, {"kind": "SCALAR", "name": "String"}]}}});
        let s = Schema::read(&v.to_string()).unwrap();
        assert_eq!(s.types.keys().collect::<Vec<_>>(), ["E", "I", "Query"]);
        let f = &s.types["Query"].fields[0];
        assert_eq!(
            (f.signature().as_str(), f.deprecated.as_deref()),
            ("users(first: Int = 5): [User]!", Some("use people"))
        );
        let refused = serde_json::json!({"errors": [{"message": "introspection is off", "path": ["a", 0], "locations": [{"line": 1, "column": 2}]}]});
        assert_eq!(
            Schema::from_json(&refused).unwrap_err(),
            "The server didn't tell its schema: introspection is off (a.0; line 1, column 2)"
        );
        assert!(Schema::read("{}").is_err());
        assert!(operations(INTROSPECTION).unwrap() == [("query".to_owned(), "IntrospectionQuery".to_owned())]);
    }

    #[test]
    fn documents() {
        assert_eq!(operations("{ a }").unwrap(), [("query".into(), "".into())]);
        assert_eq!(
            operations("query A($x: In = {a: 1}) { query } mutation B { b } fragment F on T { x }").unwrap(),
            [("query".into(), "A".into()), ("mutation".into(), "B".into())]
        );
        assert!(operations("{ a").is_err() && operations("a }").is_err() && operations("{ a }}").is_err());
        assert_eq!(
            redact_query("mutation { login(user: \"ann\", password: \"p\\\"w\", pin: 1234) { token } }"),
            "mutation { login(user: \"ann\", password: \"•••\", pin: \"•••\") { token } }"
        );
        let s = Schema::read(SHOP).unwrap();
        let found: Vec<String> = s.search("us").iter().map(|(t, f)| format!("{}.{f}", t.name)).collect();
        assert_eq!(found[0], "User.");
        assert!(found.contains(&"Root.user".to_owned()) && found.contains(&"Role.USER".to_owned()), "{found:?}");
        assert_eq!(own_types(&s, &s.types["Change"].fields[0]), ["Login", "Role"]);
    }
}
