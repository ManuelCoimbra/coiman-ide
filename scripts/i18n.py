"""The interface's translations: what there is to translate, and what each language still lacks.

    python scripts/i18n.py                   how much of each language is done
    python scripts/i18n.py missing pt-PT     the texts pt-PT lacks, as lines to fill in its catalog
    python scripts/i18n.py stale pt-PT       texts in pt-PT's catalog the code no longer has
    python scripts/i18n.py bare              interface text shown without t!, as file:line: text
    python scripts/i18n.py check             fails if any text is shown without t! or untranslated

The texts are the English ones in the code: in t!(...) and tn!(...), the command titles
(coiman-core's COMMANDS), and the Settings window's rows. The catalogs are
crates/coiman-core/locales/<language>.toml (see crates/coiman-core/src/i18n.rs).
"""
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCALES = ROOT / "crates/coiman-core/locales"
LIT = r'"((?:[^"\\]|\\.)*)"'


def unescape(s):
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            if n == "u" and s[i + 2 : i + 3] == "{":
                end = s.index("}", i)
                out.append(chr(int(s[i + 3 : end], 16)))
                i = end + 1
                continue
            out.append({"n": "\n", "t": "\t", "r": "\r", "0": "\0", "\\": "\\", '"': '"', "'": "'"}.get(n, n))
            if n == "\n":
                # A line continuation: the next line's leading spaces go too.
                out.pop()
                i += 2
                while i < len(s) and s[i] in " \t":
                    i += 1
                continue
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


def texts():
    """Every text to translate, in the order first met: {text: first place}."""
    found = {}

    def add(text, where):
        # Only text with words in it, besides the {names} filled in.
        if re.search(r"[A-Za-z]{2,}", re.sub(r"\{[^{}]*\}", "", text)):
            found.setdefault(text, where)

    for crate in ("coiman-ide", "coiman-core"):
        for f in sorted((ROOT / "crates" / crate / "src").rglob("*.rs")):
            if f.name == "i18n.rs":
                continue  # its examples aren't interface text
            src = f.read_text(encoding="utf-8")
            # The tests at the end, not a test-only item inside the code.
            cut = src.rfind("\n#[cfg(test)]\n")
            src = src if cut < 0 else src[:cut]
            rel = f.relative_to(ROOT).as_posix()
            for m in re.finditer(r"\bt[x]?!\(\s*" + LIT, src):
                add(unescape(m[1]), rel)
            for m in re.finditer(r"\btn!\(\s*" + LIT + r"\s*,\s*" + LIT, src):
                add(unescape(m[2]), rel)
    cmds = (ROOT / "crates/coiman-core/src/editor/commands.rs").read_text(encoding="utf-8")
    block = cmds[cmds.index("pub const COMMANDS") :]
    block = block[: block.index("\n];")]
    for m in re.finditer(r"\(Command::\w+,\s*" + LIT + r"\)", block):
        add(unescape(m[1]), "commands")
    ui = (ROOT / "crates/coiman-ide/src/app/shell/settings_ui.rs").read_text(encoding="utf-8")
    ui = ui[: ui.index("fn card()")]
    for m in re.finditer(LIT, ui):
        text = unescape(m[1])
        # Table and key names are lower case without spaces; what people read isn't.
        # Language codes (pt-PT) aren't read either.
        if (" " in text or any(c.isupper() for c in text)) and not re.fullmatch(r"[a-z]{2}(-[A-Za-z]+)?", text):
            add(text, "settings")
    return found


# Calls whose text arguments people read: a literal given to one of them is shown as it is.
SHOWN = (
    "button|small_button|label|heading|selectable_label|checkbox|radio|radio_value|on_hover_text|"
    "on_disabled_hover_text|hint_text|menu_button|collapsing|RichText::new|small|white|clickable|dim"
)
# A line holding this is text that stays as it is (a name, a code, an example).
AS_IS = "i18n: as is"


def args_of(src, start):
    """The text of a call's arguments, from just after its `(`, brackets balanced."""
    depth, i, in_str = 1, start, False
    while i < len(src) and depth:
        c = src[i]
        if in_str:
            if c == "\\":
                i += 1
            elif c == '"':
                in_str = False
        elif c == '"':
            in_str = True
        elif c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        i += 1
    return src[start : i - 1]


def top_level_literals(args):
    """String literals directly in an argument list, or as a `format!` text, not inside t!()."""
    out = []
    depth, i = 0, 0
    while i < len(args):
        c = args[i]
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == '"':
            m = re.match(LIT, args[i:])
            before = args[:i].rstrip()
            # At the top, as a format! text, or as what a branch gives: `{ "A" }`, `=> "A"`.
            branch = re.search(r"(\{|=>)$", before) and not re.search(r"\b(?:format|t[xn]?)!\($", before)
            if branch and m and not re.match(r"\s*(?:\.(?:to_owned|into|to_string)\(\))?\s*[},]", args[i + len(m[0]):]):
                branch = None  # a literal used in a bigger expression, not given as is
            if m and (depth == 0 or branch or re.search(r"\bformat!\($", before)) and not re.search(r"\bt[xn]?!\($", before):
                out.append(unescape(m[1]))
            i += len(m[0]) if m else 1
            continue
        i += 1
    return out


def readable(text):
    """Whether a literal is words people read, not a key, path, code or symbol."""
    bare = re.sub(r"\{[^{}]*\}", "", text).strip()
    if not re.search(r"[A-Za-z]{2,}", bare) or text in same():
        return False
    if re.fullmatch(r"[\w.\-/\\:*@#$%^&+=<>~`|]+", bare) and not re.fullmatch(r"[A-Z][a-z]+", bare):
        return False  # one word of code: a key, a file name, a flag
    return bool(re.search(r"[A-Z]", bare[:1]) or " " in bare)


def bare():
    """Interface text given to egui or the status bar without t!: [(file, line, text)]."""
    found = []
    call = re.compile(r"(?:\.|\b)(" + SHOWN + r")\(")
    status = re.compile(r"\b(?:status|notice|message)\s*=\s*Some\(\s*(format!\(\s*)?" + LIT)
    for f in sorted((ROOT / "crates" / "coiman-ide" / "src").rglob("*.rs")):
        src = f.read_text(encoding="utf-8")
        # The tests at the end, not a test-only item inside the code.
        cut = src.rfind("\n#[cfg(test)]\n")
        src = src if cut < 0 else src[:cut]
        rel = f.relative_to(ROOT).as_posix()
        if rel.endswith("shell/settings_ui.rs"):
            # Its table of rows is looked up when drawn (see texts()); what follows isn't.
            card = src.index("fn card()")
            src = re.sub(r"[^\n]", " ", src[:card]) + src[card:]
        lines = src.splitlines()

        def note(at, text):
            line = src.count("\n", 0, at) + 1
            if AS_IS not in lines[line - 1] and readable(text):
                found.append((rel, line, text))

        for m in call.finditer(src):
            for text in top_level_literals(args_of(src, m.end())):
                note(m.start(), text)
        for m in status.finditer(src):
            note(m.start(), unescape(m[2]))
    seen, out = set(), []
    for item in found:
        if item not in seen:
            seen.add(item)
            out.append(item)
    return out


def same():
    lines = (LOCALES / "same.txt").read_text(encoding="utf-8").splitlines()
    return {line for line in lines if line and not line.startswith("# ")}


def catalog(code):
    data = tomllib.loads((LOCALES / f"{code}.toml").read_text(encoding="utf-8"))
    base = data.pop("_base", None)
    whole = catalog(base) if base else {}
    whole.update(data)
    whole.update({text: text for text in same()})
    return whole


def main():
    args = sys.argv[1:]
    all_texts = texts()
    codes = sorted(p.stem for p in LOCALES.glob("*.toml"))
    if not args:
        print(f"{len(all_texts)} texts to translate")
        for code in codes:
            have = catalog(code)
            done = sum(1 for t in all_texts if t in have)
            stale = sum(1 for t in have if t not in all_texts)
            print(f"{code:8} {done:5} done  {len(all_texts) - done:5} to do  {stale:4} no longer in the code")
        return
    if args[0] == "check":
        problems = [f"{rel}:{line}: shown without t!: {text}" for rel, line, text in bare()]
        for code in codes:
            have = catalog(code)
            problems += [f"{code}: not translated: {text} ({where})" for text, where in all_texts.items() if text not in have]
        for p in problems:
            print(p)
        if problems:
            print(f"{len(problems)} interface texts need work: see scripts/i18n.py", file=sys.stderr)
            sys.exit(1)
        print(f"Interface text: {len(all_texts)} texts, translated in {len(codes)} languages")
        return
    if args[0] == "bare":
        found = bare()
        for rel, line, text in found:
            print(f"{rel}:{line}: {text}")
        print(f"{len(found)} texts shown without t!", file=sys.stderr)
        sys.exit(1 if found else 0)
    what, code = args[0], args[1]
    have = catalog(code)
    if what == "missing":
        for text, where in all_texts.items():
            if text not in have:
                print(f"{toml_string(text)} = \"\"  # {where}")
    elif what == "stale":
        for text in have:
            if text not in all_texts:
                print(toml_string(text))


def toml_string(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


if __name__ == "__main__":
    main()
