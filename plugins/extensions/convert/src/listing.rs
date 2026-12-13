//! What a compiler printed, read into lines that each know the source line they came from.

use std::collections::{HashMap, HashSet};

/// A line of the result, and the line of the source it was made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    /// 1-based.
    pub from: Option<u32>,
}

fn line(text: impl Into<String>, from: Option<u32>) -> Line {
    Line { text: text.into(), from }
}

/// The last part of a path, either way its slashes lean.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The quoted strings of a line.
fn quoted(s: &str) -> Vec<&str> {
    s.split('"').skip(1).step_by(2).collect()
}

/// The number `s` starts with.
fn number(s: &str) -> Option<u32> {
    s[..s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len())].parse().ok()
}

/// Directives that put something in the program, so they stay in the listing.
const DATA: [&str; 20] = [
    ".ascii", ".asciz", ".string", ".byte", ".2byte", ".4byte", ".8byte", ".short", ".value", ".word", ".hword",
    ".long", ".int", ".quad", ".xword", ".dword", ".zero", ".space", ".float", ".double",
];
/// Sections that aren't part of the program as it runs.
const NOT_CODE: [&str; 8] = [".debug", "__debug", "__DWARF", ".note", ".comment", ".eh_frame", ".llvm", ".drectve"];

/// Assembly as GCC, Clang or rustc writes it (`-S -g1`): the instructions, data and labels of
/// the program, without what is only for the assembler, the linker and the debugger. `file` is
/// the source's path.
pub fn assembly(text: &str, file: &str) -> Vec<Line> {
    let name = file_name(file);
    let mut files: HashSet<&str> = HashSet::new();
    let mut from = None;
    let mut aside = false;
    let mut kept = Vec::new();
    for raw in text.lines() {
        let trimmed = raw.trim();
        let mut words = trimmed.split_whitespace();
        let Some(first) = words.next() else { continue };
        match first {
            ".file" => {
                // `.file 1 "dir" "name" md5 0x…`, or `.file "name"` for the whole.
                let id = words.next().unwrap_or_default();
                let ours = quoted(trimmed).iter().take(2).any(|n| file_name(n) == name);
                if id.parse::<u32>().is_ok() && ours {
                    files.insert(id);
                }
                continue;
            }
            ".loc" => {
                // Code from a header keeps the line that used it. Line 0 is the compiler's own.
                let ours = words.next().is_some_and(|n| files.contains(n));
                if let Some(l) = words.next().and_then(|l| l.parse().ok())
                    && ours
                {
                    from = (l > 0).then_some(l);
                }
                continue;
            }
            ".section" | ".text" | ".data" | ".bss" => {
                aside = NOT_CODE.iter().any(|d| trimmed.contains(d));
                continue;
            }
            _ => {}
        }
        // `name = value` is for the assembler.
        if aside || words.next() == Some("=") || trimmed.starts_with(['#', ';']) || trimmed.starts_with("//") {
            continue;
        }
        // Newer GCC writes every name in quotes; only text needs them to be read.
        let data = DATA.contains(&first);
        let code = if data { trimmed.to_owned() } else { without_comment(&trimmed.replace('"', "")).to_owned() };
        if code.ends_with(':') {
            // Another function: what a library wrote is from none of the file's lines.
            if !is_local(&code) {
                from = None;
            }
            kept.push(line(code, None));
        } else if !first.starts_with('.') || data {
            kept.push(line(format!("    {}", code.replace('\t', " ")), from));
        }
    }
    // Labels nothing names are the debugger's and the assembler's own.
    let mut named: HashSet<String> = HashSet::new();
    for l in kept.iter().filter(|l| !l.text.ends_with(':')) {
        named.extend(symbols(&l.text).map(str::to_owned));
    }
    kept.retain(|l| {
        let Some(label) = l.text.strip_suffix(':') else { return true };
        !is_local(label) || named.contains(label)
    });
    // A label belongs to what follows it.
    let mut next = None;
    for l in kept.iter_mut().rev() {
        if l.text.ends_with(':') {
            l.from = next;
        } else {
            next = l.from;
        }
    }
    kept
}

/// Labels inside a function, not names of one: `.LC0`, and on the Mac `LBB0_1`, `Lfunc_end0`.
fn is_local(label: &str) -> bool {
    [".L", "LBB", "LCPI", "Lfunc", "Ltmp", "l_", "ltmp"].iter().any(|p| label.starts_with(p))
}

/// Without the compiler's remark after an instruction (`# 4-byte Reload`, `// =0x3`).
fn without_comment(text: &str) -> &str {
    let remarks = ["\t# ", " # ", "\t// ", " // ", " ## ", "\t## ", " ; "];
    let end = remarks.iter().filter_map(|c| text.find(c)).min().unwrap_or(text.len());
    text[..end].trim_end()
}

fn symbols(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || "_.$@?".contains(c))).filter(|s| !s.is_empty())
}

/// Names the compiler wrote (`_ZN4core3fmt…`) as they are in the source.
pub fn readable(text: &str) -> String {
    if !text.contains("_Z") && !text.contains("_R") {
        return text.to_owned();
    }
    let name = |word: &str| -> Option<String> {
        // Rust's first: its older names look like C++'s too.
        if let Ok(rust) = rustc_demangle::try_demangle(word) {
            return Some(format!("{rust:#}"));
        }
        // On a Mac every name starts with one more `_`.
        let cpp = if word.starts_with("__Z") { &word[1..] } else { word };
        cpp_demangle::Symbol::new(cpp.starts_with("_Z").then_some(cpp)?).ok()?.demangle().ok()
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let in_name = |c: char| c.is_alphanumeric() || "_$.".contains(c);
        let end = rest.find(|c| !in_name(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        out.push_str(name(word).as_deref().unwrap_or(word));
        let gap = after.find(in_name).unwrap_or(after.len());
        out.push_str(&after[..gap]);
        rest = &after[gap..];
    }
    out
}

/// Without the functions of Rust's own library that were compiled along: those with no line of
/// the file in them. `lines` have readable names.
pub fn without_library(lines: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let opens = |l: &Line| l.text.ends_with(':') && !is_local(&l.text);
    for part in lines.chunk_by(|_, next| !opens(next)) {
        let name = part[0].text.as_str();
        let library = ["core::", "std::", "alloc::"].iter().any(|l| name.contains(l));
        if !(library && opens(&part[0]) && part.iter().all(|l| l.from.is_none())) {
            out.extend_from_slice(part);
        }
    }
    out
}

/// LLVM IR, whose instructions name a record further down (`!dbg !12`) that has the line.
pub fn llvm_ir(text: &str) -> Vec<Line> {
    let mut lines: HashMap<u32, u32> = HashMap::new();
    for l in text.lines().filter(|l| l.starts_with('!')) {
        if let Some((id, rest)) = l[1..].split_once(" = ")
            && rest.contains("!DILocation(")
            && let (Some(id), Some(at)) = (number(id), rest.split("line: ").nth(1).and_then(number))
        {
            lines.insert(id, at);
        }
    }
    let mut out = Vec::new();
    for raw in text.lines() {
        let aside = raw.is_empty()
            || raw.starts_with(['!', ';', '$'])
            || ["attributes ", "source_filename", "target "].iter().any(|s| raw.starts_with(s))
            || raw.trim_start().starts_with("#dbg_")
            || raw.contains("@llvm.dbg.");
        if aside {
            continue;
        }
        if let Some((function, _)) = raw.split_once(" !dbg ")
            && raw.starts_with("define")
        {
            out.push(line(format!("{function} {{"), None));
            continue;
        }
        let (code, mark) = raw.split_once(", !dbg !").unwrap_or((raw, ""));
        let code = code.split(", !tbaa ").next().unwrap_or(code);
        out.push(line(code, number(mark).and_then(|id| lines.get(&id).copied())));
    }
    out
}

/// A C or C++ file after its `#include`s and macros: only what stands in the file itself, told
/// by the marks the preprocessor leaves (`# 12 "main.c"`).
pub fn preprocessed(text: &str, file: &str) -> Vec<Line> {
    let name = file_name(file);
    let (mut ours, mut at) = (false, 0);
    let mut out = Vec::new();
    for raw in text.lines() {
        if let Some(mark) = raw.strip_prefix("# ").or_else(|| raw.strip_prefix("#line "))
            && let Some(n) = number(mark)
        {
            at = n;
            ours = quoted(mark).first().is_some_and(|f| file_name(f) == name);
            continue;
        }
        if ours && !raw.trim().is_empty() {
            out.push(line(raw, Some(at)));
        }
        at += 1;
    }
    out
}

/// What `javap -c -p -l` prints: the methods with their instructions. The table that follows
/// each method says which line its instructions are from, by their numbers.
pub fn javap(text: &str) -> Vec<Line> {
    #[derive(PartialEq)]
    enum At {
        Outside,
        Code,
        Lines,
        Aside,
    }
    let mut out: Vec<Line> = Vec::new();
    // This method's instructions, as (index in `out`, number), and its table, as (number, line).
    let mut code: Vec<(usize, u32)> = Vec::new();
    let mut table: Vec<(u32, u32)> = Vec::new();
    let mut at = At::Outside;
    // One more empty line, to settle the last method.
    for raw in text.lines().chain([""]) {
        let t = raw.trim();
        match t {
            "" | "}" => {
                table.sort_unstable();
                for (i, offset) in code.drain(..) {
                    let after = table.partition_point(|(start, _)| *start <= offset);
                    out[i].from = after.checked_sub(1).map(|k| table[k].1);
                }
                table.clear();
                at = At::Outside;
            }
            "Code:" => {
                at = At::Code;
                continue;
            }
            "LineNumberTable:" => {
                at = At::Lines;
                continue;
            }
            "LocalVariableTable:" | "StackMapTable:" => {
                at = At::Aside;
                continue;
            }
            _ => {}
        }
        match at {
            At::Lines => {
                if let Some((l, offset)) = t.strip_prefix("line ").and_then(|r| r.split_once(": "))
                    && let (Ok(l), Ok(offset)) = (l.parse(), offset.parse())
                {
                    table.push((offset, l));
                }
            }
            At::Aside => {}
            At::Code => {
                if let Some(offset) = t.split_once(": ").and_then(|(n, _)| n.parse().ok()) {
                    code.push((out.len(), offset));
                }
                out.push(line(format!("      {t}"), None));
            }
            At::Outside if !t.is_empty() && !t.starts_with("Compiled from") => out.push(line(raw, None)),
            At::Outside => {}
        }
    }
    out
}

/// What [`PYTHON`] prints: the line, a tab, the text.
pub fn numbered(text: &str) -> Vec<Line> {
    text.lines().filter_map(|l| l.split_once('\t')).map(|(n, t)| line(t, n.parse().ok().filter(|n| *n > 0))).collect()
}

/// Lines that stayed where they were (types taken out of TypeScript).
pub fn in_place(text: &str) -> Vec<Line> {
    (1..).zip(text.lines()).filter(|(_, l)| !l.trim().is_empty()).map(|(n, l)| line(l.trim_end(), Some(n))).collect()
}

/// As it is, for what doesn't say where it came from.
pub fn plain(text: &str) -> Vec<Line> {
    text.lines().filter(|l| !l.trim().is_empty()).map(|l| line(l, None)).collect()
}

/// Prints each instruction of the file named by its argument, with its line. Runs nothing of it.
pub const PYTHON: &str = r#"
import dis, sys, types
sys.stdout.reconfigure(encoding="utf-8", errors="replace")
def show(code, name):
    print(f"{code.co_firstlineno}\t{name}:")
    line = 0
    for i in dis.get_instructions(code):
        p = getattr(i, "positions", None)
        start = i.starts_line if type(i.starts_line) is int else None
        line = (p.lineno if p else start) or (0 if p else line)
        arg = "" if i.arg is None else f"{i.arg} ({i.argrepr})" if i.argrepr else str(i.arg)
        if isinstance(i.argval, types.CodeType):
            arg = f"code of {i.argval.co_name}"
        print(f"{line}\t    {i.offset:>4} {i.opname:<26} {arg}".rstrip().replace("\n", " "))
    for c in code.co_consts:
        if isinstance(c, types.CodeType):
            show(c, c.co_name if name == "file" else f"{name}.{c.co_name}")
path = sys.argv[1]
try:
    with open(path, "rb") as f:
        code = compile(f.read(), path, "exec")
except SyntaxError as e:
    sys.exit(f"{path}:{e.lineno}: {e.msg}")
show(code, "file")
"#;

/// Prints the TypeScript file named by its argument as JavaScript, after a line that says who
/// did it: the project's own TypeScript when it has one (which also converts `enum` and JSX),
/// else Node.js, which takes the types out and leaves every line in its place.
pub const NODE: &str = r#"
const fs = require("fs"), path = process.argv[1], text = fs.readFileSync(path, "utf8");
let ts;
try { ts = require(require.resolve("typescript", { paths: [process.cwd()] })); } catch {}
if (ts && ts.transpileModule) {
  const r = ts.transpileModule(text, { fileName: path, reportDiagnostics: true, compilerOptions: {
    target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext, jsx: ts.JsxEmit.ReactJSX } });
  if (r.diagnostics && r.diagnostics.length) {
    console.error(r.diagnostics.map(d => ts.flattenDiagnosticMessageText(d.messageText, "\n")).join("\n"));
    process.exit(1);
  }
  process.stdout.write("typescript\n" + r.outputText);
} else {
  const strip = require("module").stripTypeScriptTypes;
  if (!strip) { console.error("This needs Node.js 22.13 or later, or TypeScript in the project."); process.exit(1); }
  try { process.stdout.write("node\n" + strip(text)); }
  catch (e) { console.error(e.message); process.exit(1); }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    const GCC: &str = "\t.file\t\"a.c\"\n\t.intel_syntax noprefix\n\t.text\n.Ltext0:\n\t.file 0 \"C:/x\" \"src/a.c\"\n\
        \t.section .rdata,\"dr\"\n.LC0:\n\t.ascii \"%d\\12\\0\"\n\t.text\n\t.globl\t\"main\"\n\"main\":\n.LFB1:\n\
        \t.file 1 \"src/a.c\"\n\t.loc 1 8 16\n\tsub\trsp, 40\n\t.loc 1 10 5 discriminator 1\n\
        \tlea\trcx, .LC0[rip]\n\tcall\t\"printf\"\n\t.file 2 \"/usr/include/stdio.h\"\n\t.loc 2 99 1\n\tnop\n\
        \tret\n.LFE1:\n\t.section\t.debug_info,\"dr\"\n\t.long\t0xbc\n";

    #[test]
    fn assembly_keeps_the_program_and_its_lines() {
        let got: Vec<(String, Option<u32>)> =
            assembly(GCC, "src/a.c").into_iter().map(|l| (l.text.trim().to_owned(), l.from)).collect();
        let want = [
            (".LC0:", None),
            (".ascii \"%d\\12\\0\"", None),
            ("main:", Some(8)),
            ("sub rsp, 40", Some(8)),
            ("lea rcx, .LC0[rip]", Some(10)),
            ("call printf", Some(10)),
            ("nop", Some(10)),
            ("ret", Some(10)),
        ];
        assert_eq!(got, want.map(|(t, l)| (t.to_owned(), l)));
    }

    #[test]
    fn remarks_are_left_out() {
        assert_eq!(without_comment("mov\tw9, #3                          // =0x3"), "mov\tw9, #3");
        assert_eq!(without_comment("main:                                   # @main"), "main:");
        assert_eq!(without_comment("add w0, w0, #12"), "add w0, w0, #12");
    }

    #[test]
    fn names_are_made_readable() {
        assert_eq!(readable("    call _Z3addii"), "    call add(int, int)");
        assert_eq!(readable("__ZN4math3addEii:"), "math::add(int, int):", "as a Mac writes it");
        assert_eq!(readable("_ZN4main3sum17h0123456789abcdefE:"), "main::sum:");
        assert_eq!(readable("    mov eax, _Zero"), "    mov eax, _Zero");
    }

    #[test]
    fn rusts_own_functions_are_left_out() {
        let lines = [
            line("std::rt::lang_start::<()>:", None),
            line("    ret", None),
            line("a::f:", Some(2)),
            line(".LBB1_2:", Some(2)),
            line("    nop", Some(2)),
            line("<a::T as core::fmt::Debug>::fmt:", Some(1)),
            line("    ret", Some(1)),
        ];
        assert_eq!(without_library(lines.to_vec()), lines[2..]);
    }

    #[test]
    fn llvm_places_are_followed() {
        let ir = "source_filename = \"a.c\"\ndefine i32 @f(i32 %0) #0 !dbg !5 {\n  %2 = mul i32 %0, 3, !dbg !12\n\
            \x20 ret i32 %2, !dbg !13\n}\n\n!5 = distinct !DISubprogram(line: 1)\n\
            !12 = !DILocation(line: 2, column: 5, scope: !5)\n!13 = !DILocation(line: 3, scope: !5)\n";
        let got = llvm_ir(ir);
        let want = [
            line("define i32 @f(i32 %0) #0 {", None),
            line("  %2 = mul i32 %0, 3", Some(2)),
            line("  ret i32 %2", Some(3)),
            line("}", None),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn only_the_files_own_lines_after_the_preprocessor() {
        let text = "# 0 \"a.c\"\n# 1 \"/usr/include/x.h\" 1\nint hidden;\n# 3 \"a.c\" 2\nint a = 4;\n\nint b;\n";
        assert_eq!(preprocessed(text, "src/a.c"), [line("int a = 4;", Some(3)), line("int b;", Some(5))]);
    }

    #[test]
    fn java_instructions_find_their_lines() {
        let text = "Compiled from \"J.java\"\npublic class J {\n  static int f(int);\n    Code:\n       0: iload_0\n\
            \x20      1: iconst_3\n       2: imul\n       3: ireturn\n    LineNumberTable:\n      line 4: 0\n\
            \x20     line 5: 2\n    LocalVariableTable:\n      Start  Length  Slot  Name   Signature\n\
            \x20         0       4     0     a   I\n}\n";
        let got = javap(text);
        let want = [
            line("public class J {", None),
            line("  static int f(int);", None),
            line("      0: iload_0", Some(4)),
            line("      1: iconst_3", Some(4)),
            line("      2: imul", Some(5)),
            line("      3: ireturn", Some(5)),
            line("}", None),
        ];
        assert_eq!(got, want);
    }
}
