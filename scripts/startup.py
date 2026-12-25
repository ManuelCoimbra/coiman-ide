#!/usr/bin/env python3
"""How long it takes until the first typed letter is on the screen, also in messy folders.

    python scripts/startup.py [--runs 5] [--quick] [--only NAME] [--exe PATH]

It makes folders like those that have made editors wait (tens of thousands of folders in
node_modules, a very large project, one folder with very many files), and starts the program in
each as a person would: with the project and five files open from last time. From the first frame
on it types a letter in every frame (`--measure-typing`), until one is in the file that was open.

The program gets settings of its own, so yours are neither read nor written, and all that is made
is in a temporary folder that is deleted at the end. On Linux without a screen it needs xvfb-run.
Files that were just written are in the computer's memory: a start after a restart takes longer.
"""

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LINES = "".join(f"/// Line {i}.\npub fn number_{i}(a: u32) -> u32 {{\n    a + {i}\n}}\n\n" for i in range(400))


def few_files(root, scale):
    """Only the open files."""


def modules(root, scale):
    """86,000 folders in node_modules, which .gitignore leaves out."""
    (root / ".gitignore").write_text("node_modules/\n")
    for a in range(860 // scale):
        for b in range(10):
            deep = root / "node_modules" / f"package-{a}" / f"part-{b}"
            for c in range(9):
                (deep / f"d{c}").mkdir(parents=True)
            (deep / "index.js").write_text("module.exports = 1;\n")


def source(root, scale):
    """20,000 folders with 100,000 files that belong to the project."""
    for a in range(200 // scale):
        for b in range(100):
            deep = root / "lib" / f"area{a}" / f"unit{b}"
            deep.mkdir(parents=True)
            for c in range(5):
                (deep / f"file{c}.rs").write_text("pub const N: u32 = 1;\n")


def flat(root, scale):
    """20,000 files in one folder."""
    (root / "data").mkdir()
    for i in range(20000 // scale):
        (root / "data" / f"record-{i:05}.txt").write_text(f"{i}\n")


PROJECTS = {"few files": few_files, "node_modules": modules, "large project": source, "one full folder": flat}


def session(root):
    """What Coiman writes when it is closed with five files open and the last one in front."""
    docs = []
    (root / "src").mkdir(parents=True)
    for i in range(5):
        path = root / "src" / f"open{i}.rs"
        path.write_text(LINES)
        docs.append({"path": str(path), "untitled_index": 0, "backup": None, "group": None, "cursor": 0})
    return {"version": 1, "root": str(root), "active": 0, "docs": docs, "window": None}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--quick", action="store_true", help="a tenth of the files, and three runs")
    parser.add_argument("--only", choices=PROJECTS)
    parser.add_argument("--exe", type=Path, help="the program, by default the release build")
    parser.add_argument("--front", type=int, default=4, help="which of the five open files is in front, from 0")
    args = parser.parse_args()
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    exe = args.exe or target / "release" / ("coiman-ide.exe" if os.name == "nt" else "coiman-ide")
    if not exe.is_file():
        sys.exit(f"{exe} is missing: cargo build --release -p coiman-ide")
    runs, scale = (min(args.runs, 3), 10) if args.quick else (args.runs, 1)
    command = [str(exe.resolve())]
    env = dict(os.environ)
    if sys.platform.startswith("linux") and not (env.get("DISPLAY") or env.get("WAYLAND_DISPLAY")):
        command = ["xvfb-run", "-a", "-s", "-screen 0 1280x800x24", *command]
        env["LIBGL_ALWAYS_SOFTWARE"] = "1"

    work = Path(tempfile.mkdtemp(prefix="coiman-startup-"))
    print("Milliseconds from the start, the middle of", runs, "runs (and the slowest):\n")
    print(f"{'':16} {'window':>8} {'first frame':>18} {'letter shows':>18}   letters lost, in other files")
    failed = False
    try:
        for name, fill in PROJECTS.items():
            if args.only not in (None, name):
                continue
            root = work / "project"
            saved = session(root)
            saved["active"] = args.front
            fill(root, scale)
            rows = []
            for run in range(runs):
                home = work / f"home{run}"
                config = home / "coiman-ide"
                config.mkdir(parents=True)
                (config / "session.json").write_text(json.dumps(saved))
                env.update(APPDATA=str(home), XDG_CONFIG_HOME=str(home), XDG_DATA_HOME=str(home / "data"), XDG_STATE_HOME=str(home / "state"))
                env.update(HOME=str(home)) if os.name != "nt" else None
                out = work / "out.txt"
                out.unlink(missing_ok=True)
                try:
                    subprocess.run([*command, "--measure-typing", str(out)], env=env, timeout=120, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                    rows.append([int(n) for n in out.read_text().split()])
                except (OSError, subprocess.TimeoutExpired):
                    rows.append([])
                shutil.rmtree(home, ignore_errors=True)
            good = [r for r in rows if len(r) == 5]
            if len(good) < runs:
                failed = True
                print(f"{name:16} in {runs - len(good)} of {runs} runs no letter showed")
            if good:
                window, first, letter, lost, elsewhere = zip(*good)
                cell = lambda t: f"{statistics.median(t):.0f} ({max(t)})"
                print(f"{name:16} {statistics.median(window):8.0f} {cell(first):>18} {cell(letter):>18}   {max(lost)}, {max(elsewhere)}", flush=True)
            shutil.rmtree(root)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    sys.exit(failed)


if __name__ == "__main__":
    main()
