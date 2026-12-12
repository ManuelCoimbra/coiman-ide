#!/usr/bin/env python3
"""The Android terminal's own package repository (docs/ANDROID-APP.md, "Packages on request").

    android_repo.py index <folder of .deb files> <out> [--previous <folder>]
        Writes what `apt` reads: Packages and Release, and the .deb files under names GitHub
        keeps as they are. --previous holds the published Packages and its Release, already
        checked against the key: packages not built this time stay in the list.
    android_repo.py zip <bootstrap.zip>
        Points a built bootstrap at this repository instead of Termux's, in place.
    android_repo.py recipes <termux-packages folder>
        The same in termux-packages' recipes, so packages built from them agree with the zip.
    android_repo.py --test
"""
import email.utils
import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent / "packaging" / "android"
PREFIX = "/data/data/io.github.manuelcoimbra.coimanide/files/usr"
URL = "https://github.com/ManuelCoimbra/coiman-ide/releases/download/android-packages"
# The public half of the signing key. Until the owner makes it there is no repository, and the
# terminal says so instead of asking Termux's.
KEY = HERE / "coiman-packages.gpg"
KEY_AT = "share/coiman/coiman-packages.gpg"
HASHES = {"MD5Sum": "md5", "SHA256": "sha256"}


def sources(with_key):
    """The text of etc/apt/sources.list."""
    if not with_key:
        return "# Coiman's package repository isn't published yet.\n"
    return f"# Coiman's packages, built for its own folder.\ndeb [signed-by={PREFIX}/{KEY_AT}] {URL} /\n"


def asset_name(name):
    """The name a release file has once GitHub has taken it: other characters become dots."""
    return re.sub(r"[^A-Za-z0-9._-]", ".", name)


def entries(text):
    """`Packages` as {package name: its paragraph}."""
    found = {}
    for paragraph in re.split(r"\n\s*\n", text.replace("\r\n", "\n").strip()):
        name = re.search(r"^Package: (\S+)", paragraph, re.M)
        if name:
            found[name[1]] = paragraph.strip("\n")
    return found


def entry(control, file_name, data):
    """A package's paragraph: its control file, and where its .deb is and what it must be."""
    lines = [control.replace("\r\n", "\n").strip("\n"), f"Filename: {file_name}", f"Size: {len(data)}"]
    lines += [f"MD5sum: {hashlib.md5(data).hexdigest()}", f"SHA256: {hashlib.sha256(data).hexdigest()}"]
    return "\n".join(lines)


def release(packages, date):
    """The Release file, which the key signs: it vouches for Packages, which vouches for the rest."""
    data = packages.encode()
    lines = ["Origin: Coiman IDE", "Label: Coiman IDE packages", "Suite: stable", "Codename: stable"]
    lines += [f"Date: {date}", "Architectures: aarch64 all"]
    for field, kind in HASHES.items():
        lines += [f"{field}:", f" {hashlib.new(kind, data).hexdigest()} {len(data)} Packages"]
    return "\n".join(lines) + "\n"


def vouched(release_text, packages):
    """Whether a Release names exactly this Packages."""
    sums = f" {hashlib.sha256(packages).hexdigest()} {len(packages)} Packages"
    return sums in release_text.replace("\r\n", "\n").split("SHA256:\n")[-1].split("\n")


def control_of(deb):
    return subprocess.run(
        ["dpkg-deb", "-f", str(deb)], check=True, capture_output=True, encoding="utf-8"
    ).stdout


def index(debs, out, previous=None, control=control_of, date=None):
    """Writes the repository of `debs` to `out`; gives how many are new and how many in all."""
    listed = {}
    if previous:
        old = (previous / "Packages").read_bytes()
        if not vouched((previous / "Release").read_text(encoding="utf-8"), old):
            sys.exit("the published Packages isn't the one its Release vouches for")
        listed = entries(old.decode())
    out.mkdir(parents=True, exist_ok=True)
    names, new = {}, {}
    for deb in sorted(debs.glob("*.deb")):
        name = asset_name(deb.name)
        if name in names:
            sys.exit(f"{deb.name} and {names[name]} would have the same name on GitHub: {name}")
        names[name] = deb.name
        text = entry(control(deb), name, deb.read_bytes())
        found = entries(text)
        if len(found) != 1 or set(found) & set(new):
            sys.exit(f"{deb.name}: no package name, or two files of one package")
        new |= found
        shutil.copyfile(deb, out / name)
    if not new:
        sys.exit(f"no .deb files in {debs}")
    listed |= new
    packages = "\n\n".join(listed[name] for name in sorted(listed)) + "\n"
    (out / "Packages").write_bytes(packages.encode())
    (out / "Release").write_bytes(release(packages, date or email.utils.formatdate(usegmt=True)).encode())
    return len(new), len(listed)


def rewrite_zip(path, pkg, key):
    """The bootstrap with Coiman's `pkg`, source and key in place of Termux's."""
    put = {"bin/pkg": pkg, "etc/apt/sources.list": sources(key is not None).encode()}
    if key is not None:
        put[KEY_AT] = key
    # Termux's way of choosing one of its servers.
    drop = set(put) | {"bin/termux-change-repo", KEY_AT}
    draft = path.with_name(path.name + ".part")
    with zipfile.ZipFile(path) as old, zipfile.ZipFile(draft, "w", zipfile.ZIP_DEFLATED) as new:
        if "etc/apt/sources.list" not in {i.filename.removeprefix("./") for i in old.infolist()}:
            sys.exit(f"{path}: no etc/apt/sources.list in it; is it a bootstrap?")
        for item in old.infolist():
            if item.filename.removeprefix("./") not in drop:
                new.writestr(item, old.read(item))
        for name, data in put.items():
            new.writestr(name, data)
    draft.replace(path)


def change(text, pattern, to, what):
    """One replacement that must be there: a recipe that changed stops the build."""
    text, count = re.subn(pattern, lambda _: to, text, flags=re.S)
    if count != 1:
        sys.exit(f"{what}: found {count} times, not once")
    return text


def rewrite_recipes(root, pkg, key):
    apt, tools = root / "packages/apt/build.sh", root / "packages/termux-tools/build.sh"
    put = "\tcat > $TERMUX_PREFIX/etc/apt/sources.list <<'COIMAN'\n" + sources(key is not None) + "COIMAN\n"
    if key is not None:
        put += f'\tinstall -Dm644 "$TERMUX_PKG_BUILDER_DIR/{KEY.name}" "$TERMUX_PREFIX/{KEY_AT}"\n'
        (apt.parent / KEY.name).write_bytes(key)
    text = apt.read_text(encoding="utf-8")
    text = change(text, r"\t\{\n(?:\t\techo [^\n]*\n)+\t\} > \$TERMUX_PREFIX/etc/apt/sources\.list\n", put, "apt's source")
    apt.write_text(text, encoding="utf-8", newline="\n")
    start = "termux_step_post_make_install() {\n"
    put = start + '\tinstall -Dm700 "$TERMUX_PKG_BUILDER_DIR/pkg" "$TERMUX_PREFIX/bin/pkg"\n'
    put += '\trm -f "$TERMUX_PREFIX/bin/termux-change-repo"\n'
    text = change(tools.read_text(encoding="utf-8"), re.escape(start), put, "termux-tools' install step")
    tools.write_text(text, encoding="utf-8", newline="\n")
    (tools.parent / "pkg").write_bytes(pkg)
    # nano's own site was down for a whole build (2026-12-12). GNU keeps the same file, and the
    # recipe's checksum says whether it is.
    nano = root / "packages/nano/build.sh"
    text = change(nano.read_text(encoding="utf-8"), r"https://nano-editor\.org/dist/latest/", "https://ftp.gnu.org/gnu/nano/", "nano's source")
    nano.write_text(text, encoding="utf-8", newline="\n")


def test():
    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        debs = temp / "debs"
        debs.mkdir()
        # A version with an epoch or a + is a name GitHub would change.
        (debs / "make_4.4+1_aarch64.deb").write_bytes(b"make")
        (debs / "jq_1.7_aarch64.deb").write_bytes(b"jq")
        control = lambda deb: f"Package: {deb.name.split('_')[0]}\nVersion: {deb.name.split('_')[1]}\nDescription: a\n b\n"
        date = "Sat, 12 Dec 2026 12:00:00 GMT"
        assert index(debs, temp / "one", control=control, date=date) == (2, 2)
        first = (temp / "one/Packages").read_bytes()
        assert b"Filename: make_4.4.1_aarch64.deb\nSize: 4\n" in first
        assert (temp / "one/make_4.4.1_aarch64.deb").read_bytes() == b"make"
        assert vouched((temp / "one/Release").read_text(), first)
        # A later build of one package keeps the other, and takes the new version.
        for deb in debs.iterdir():
            deb.unlink()
        (debs / "jq_1.8_aarch64.deb").write_bytes(b"jq 8")
        assert index(debs, temp / "two", temp / "one", control, date) == (1, 2)
        second = entries((temp / "two/Packages").read_text())
        assert "Version: 1.8" in second["jq"] and "Version: 4.4+1" in second["make"], second
        # A list that isn't the signed one is refused.
        (temp / "one/Packages").write_bytes(first.replace(b"Size: 4", b"Size: 5"))
        try:
            index(debs, temp / "three", temp / "one", control, date)
            raise AssertionError("a changed Packages was taken")
        except SystemExit:
            pass

        boot = temp / "bootstrap.zip"
        for key in (None, b"key"):
            with zipfile.ZipFile(boot, "w") as out:
                for name in ("bin/bash", "bin/pkg", "bin/termux-change-repo", "etc/apt/sources.list"):
                    out.writestr(name, "deb https://packages-cf.termux.dev x")
                out.writestr("SYMLINKS.txt", "bash←./bin/sh\n")
            rewrite_zip(boot, b"ours", key)
            rewrite_zip(boot, b"ours", key)  # again changes nothing
            with zipfile.ZipFile(boot) as done:
                names = done.namelist()
                assert len(names) == len(set(names)), names
                assert "bin/termux-change-repo" not in names and "SYMLINKS.txt" in names
                assert done.read("bin/pkg") == b"ours"
                text = done.read("etc/apt/sources.list").decode()
                assert "termux" not in text and ("\ndeb [" in text) == (key is not None), text
                assert (KEY_AT in names) == (key is not None)
    print("ok")


def main():
    args = sys.argv[1:]
    if args == ["--test"]:
        return test()
    pkg = (HERE / "pkg").read_bytes().replace(b"\r\n", b"\n")
    key = KEY.read_bytes() if KEY.exists() else None
    if len(args) in (3, 5) and args[0] == "index" and (len(args) == 3 or args[3] == "--previous"):
        new, total = index(Path(args[1]), Path(args[2]), Path(args[4]) if len(args) == 5 else None)
        print(f"{new} packages built, {total} in the repository")
    elif len(args) == 2 and args[0] == "zip":
        rewrite_zip(Path(args[1]), pkg, key)
        print("The bootstrap uses " + ("Coiman's repository." if key else "no repository: there is no key yet."))
    elif len(args) == 2 and args[0] == "recipes":
        rewrite_recipes(Path(args[1]), pkg, key)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
