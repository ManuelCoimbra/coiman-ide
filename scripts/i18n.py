"""The interface's translations: what there is to translate, and what each language still lacks.

    python scripts/i18n.py                   how much of each language is done
    python scripts/i18n.py missing pt-PT     the texts pt-PT lacks, as lines to fill in its catalog
    python scripts/i18n.py stale pt-PT       texts in pt-PT's catalog the code no longer has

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
            cut = src.find("#[cfg(test)]")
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
