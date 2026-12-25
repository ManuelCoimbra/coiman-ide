#!/bin/sh
# Builds the CM program and runs all tests, also with Coiman's own buffer.
# `CM` names the compiler, if it is not on the PATH.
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
CM=$cm
export CM
"$cm" build src/main.cm -o build/cm-buffer
CM_BUFFER="$PWD/build/cm-buffer"
export CM_BUFFER
"$cm" test src/rope.cm src/buffer.cm src/undo_tree.cm src/vim.cm
cd rust
cargo test --locked
