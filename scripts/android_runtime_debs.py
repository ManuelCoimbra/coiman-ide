#!/usr/bin/env python3
"""Keeps only the .deb files a system needs to run; used by .github/workflows/android-bootstrap.yml.

termux-packages builds everything from source, so its output folder also holds what was needed
only to build (tor, subversion, gobject-introspection), and its bootstrap script unpacks every
.deb it finds. This follows Depends and Pre-Depends from the packages asked for and deletes the
rest.

    android_runtime_debs.py <folder of .deb files> <package>...
    android_runtime_debs.py --test
"""
import re
import subprocess
import sys
from pathlib import Path

FIELDS = ("Package", "Depends", "Pre-Depends", "Provides")


def names(field):
    """`a (>= 1), b | c` as [["a"], ["b", "c"]]: what is needed, each with its alternatives."""
    groups = []
    for group in (field or "").replace("\n", " ").split(","):
        found = [re.split(r"[\s(:]", one.strip(), maxsplit=1)[0] for one in group.split("|")]
        found = [name for name in found if name]
        if found:
            groups.append(found)
    return groups


def needed(packages, roots):
    """The packages `roots` need, themselves included, and the names nothing here answers to.

    `packages` maps a name to its fields.
    """
    provided = {}
    for name, fields in packages.items():
        for group in names(fields.get("Provides")):
            provided.setdefault(group[0], name)
    keep, missing = set(), set()
    waiting = [[root] for root in roots]
    while waiting:
        group = waiting.pop()
        found = next((n for n in group if n in packages), None)
        found = found or next((provided[n] for n in group if n in provided), None)
        if found is None:
            missing.add(" | ".join(group))
        elif found not in keep:
            keep.add(found)
            for field in ("Pre-Depends", "Depends"):
                waiting += names(packages[found].get(field))
    return keep, missing


def read(deb):
    """The fields of a .deb's control file."""
    text = subprocess.run(
        ["dpkg-deb", "-f", str(deb), *FIELDS], check=True, capture_output=True, text=True
    ).stdout
    fields, last = {}, None
    for line in text.splitlines():
        if line[:1].isspace() and last:
            fields[last] += " " + line.strip()
        elif ":" in line:
            last, value = line.split(":", 1)
            fields[last] = value.strip()
    return fields


def test():
    assert names("a (>= 1.2), b | c (<< 3), d:any,") == [["a"], ["b", "c"], ["d"]]
    assert names(None) == []
    packages = {
        "git": {"Depends": "libcurl (>= 8), pager | less"},
        "libcurl": {"Depends": "openssl, git"},
        "openssl": {"Pre-Depends": "libc++"},
        "libc++": {},
        "less": {},
        "dash": {"Provides": "sh (= 1)"},
        "tor": {"Depends": "libc++"},
        "subversion": {"Depends": "openssl"},
    }
    keep, missing = needed(packages, ["git", "sh", "gone"])
    assert keep == {"git", "libcurl", "openssl", "libc++", "less", "dash"}, keep
    assert missing == {"gone"}, missing
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    folder, roots = Path(sys.argv[1]), sys.argv[2:]
    if not roots:
        sys.exit("say which packages to keep")
    debs = {deb: read(deb) for deb in sorted(folder.glob("*.deb"))}
    packages = {fields["Package"]: fields for fields in debs.values()}
    keep, missing = needed(packages, roots)
    for deb, fields in debs.items():
        if fields["Package"] not in keep:
            deb.unlink()
    print(f"[*] Kept {len(keep)} of {len(packages)} packages: {' '.join(sorted(keep))}")
    if missing:
        print(f"Nothing was built for: {', '.join(sorted(missing))}")
    # Something asked for by name must be there; a dependency's dependency is only reported.
    if missing & set(roots):
        sys.exit(1)


if __name__ == "__main__":
    main()
