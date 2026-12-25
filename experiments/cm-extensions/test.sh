#!/bin/sh
# Builds the program in CM and the one with Coiman's own host, and compares what they say about the same scripts.
# `CM` names the compiler, if it is not on the PATH; `WASMTIME_C` a `libwasmtime_c.a` that is already built.
set -eu
cd "$(dirname "$0")"
cm=${CM:-cm}
want="cm $(cat cm-version)"
have=$("$cm" --version)
if [ "$have" != "$want" ]; then
    echo "this experiment is for $want, and $cm is $have" >&2
    exit 1
fi
mkdir -p build
target() { cargo metadata --locked --no-deps --format-version 1 | sed 's/.*"target_directory":"\([^"]*\)".*/\1/'; }
if [ -z "${WASMTIME_C:-}" ]; then
    (cd wasmtime-c && cargo build --release --locked)
    WASMTIME_C=$(cd wasmtime-c && target)/release/libwasmtime_c.a
fi
ln -sf "$WASMTIME_C" build/libwasmtime_c.a
"$cm" build src/main.cm -o build/cm-extensions
"$cm" test src/value.cm
(cd rust && cargo build --release --locked)
rust=$(cd rust && target)/release/cm-extensions-compare

plugins=../../plugins
# shellcheck disable=SC2046
build/cm-extensions load $(find $plugins ../../crates/coiman-core/tests/fixtures -name plugin.wasm -not -path '*/target/*' -exec dirname {} \;) 2> build/load.txt

same() {
    for who in cm rust; do
        rm -rf "$PWD/build/work"
        mkdir build/work
        echo secret > build/work/outside.txt
        cp -r tests/folder build/work/folder
        ln -s ../outside.txt build/work/folder/link.txt
        ln -s .. build/work/folder/linked
        case $who in
            cm) set -- "$1" "$2" build/cm-extensions ;;
            rust) set -- "$1" "$2" "$rust" ;;
        esac
        # The errors have times, which are never the same, and what CM left in memory.
        if ! CM_LEAK_CHECK=1 "$3" "$2" build/work/folder < "tests/scripts/$1.txt" > "build/$who.txt" 2> "build/$who-errors.txt"; then
            cat "build/$who-errors.txt" >&2
            exit 1
        fi
        # Nothing may appear outside the folder.
        [ "$(ls build/work | tr '\n' ' ')" = "folder outside.txt " ]
    done
    diff build/rust.txt build/cm.txt
    grep -qx 'cm: live allocations at exit: 0' build/cm-errors.txt
    echo "$(basename "$2"): $(wc -l < build/cm.txt) lines, the same"
}
same test-plugin ../../crates/coiman-core/tests/fixtures/test-plugin
same word-count $plugins/examples/word-count
for name in color-preview comment-highlights trailing-spaces scs-sii; do
    same built-in "$plugins/built-in/$name"
done
