"""Makes the C of the components written in CM: crates/coiman-cm/cm/ -> crates/coiman-cm/generated/coiman.c.

Only for whoever changes those components. Building Coiman needs no CM: the C is committed.
The environment variable CM names the compiler (default: cm), in the version that crates/coiman-cm/cm-version says.
"""

import hashlib
import os
import pathlib
import subprocess
import sys

CRATE = pathlib.Path(__file__).resolve().parent.parent / "crates" / "coiman-cm"
OUT = CRATE / "generated" / "coiman.c"


def sources():
    """One number for all of the CM code. tests/generated.rs calculates the same."""
    digest = hashlib.sha256()
    for path in sorted(CRATE.glob("cm/*.cm"), key=lambda p: p.name):
        digest.update(path.name.encode() + b"\n")
        digest.update(path.read_bytes().replace(b"\r\n", b"\n"))
    return digest.hexdigest()


def main():
    cm = os.environ.get("CM", "cm")
    want = "cm " + (CRATE / "cm-version").read_text().strip()
    have = subprocess.run([cm, "--version"], capture_output=True, text=True, check=True).stdout.strip()
    if have != want:
        sys.exit(f"these components are for {want}, and {cm} is {have}")
    run = lambda *args: subprocess.run([cm, *args], cwd=CRATE, check=True)
    run("fmt", "--check", "cm")
    for path in sorted(CRATE.glob("cm/*.cm")):
        if '\ntest "' in path.read_text(encoding="utf-8"):
            run("test", f"cm/{path.name}")
    # Always with `/`, so that the C is the same wherever it is made.
    run("emit-c", "--lib", "cm/coiman.cm", "-o", "generated/coiman.c")
    code = OUT.read_bytes().replace(b"\r\n", b"\n")
    head = f"/* Made by scripts/build-cm.py with {have}, from the CM code with the SHA-256 {sources()}. */\n"
    OUT.write_bytes(head.encode() + code)
    print(f"{OUT}: {len(code.splitlines())} lines")


main()
