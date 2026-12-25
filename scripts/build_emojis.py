"""Write the emojis and flags that Insert Emoji or Flag finds: crates/coiman-core/data/emojis.tsv.

    python scripts/build_emojis.py PATH/dist/picker.js PATH/dist/LICENSES.txt

Both files are from Flags Revamp, whose picker has the same names. Flags of regions are left out: they are made of hidden
characters, which the editor marks.
"""
import json
import re
import sys
import unicodedata
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "crates/coiman-core/data/emojis.tsv"


def plain(text):
    return "".join(c for c in unicodedata.normalize("NFD", text.lower()) if not unicodedata.combining(c))


def main(picker, licenses):
    source = Path(picker).read_text("utf-8")
    bases = re.search(r'^const TONE_BASES = "(.*)";$', source, re.M)[1]
    items = json.loads(source.split("const ITEMS = ")[1].rstrip().rstrip(";").replace(",\n]", "\n]"))
    lines = ["Emojis and flags of countries, in Unicode's order, with their names in English, Portuguese and Brazilian Portuguese.",
             "Written by scripts/build_emojis.py: text, 1 if it comes in skin tones, code, names (the Brazilian one if it is another), words to search for.",
             "", *Path(licenses).read_text("utf-8").split("follow.\n", 1)[1].strip().split("\n")]
    out = [f"# {line}".rstrip() for line in lines]
    out.append(f"tones\t{bases}")
    for text, name, group, code, portuguese, more, *rest in items:
        if group == "Regions" or any(0xE0000 <= ord(c) for c in text):
            continue
        toned, brazilian = rest[:1] == [1], rest[1] if len(rest) > 1 else ""
        words = re.findall(r"[^\s,:()]+", plain(f"{name} {code} {portuguese} {brazilian} {more}"))
        out.append("\t".join([text, "1" if toned else "", code, name, portuguese, brazilian, " ".join(dict.fromkeys(words))]))
    OUT.write_text("\n".join(out) + "\n", "utf-8", newline="\n")
    print(sum(not line.startswith("#") for line in out) - 1, "entries,", OUT.stat().st_size, "bytes")


if __name__ == "__main__":
    main(*sys.argv[1:])
