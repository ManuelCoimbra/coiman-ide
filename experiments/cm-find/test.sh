#!/bin/sh
# Builds the CM program and runs all tests, also with the same program in Rust.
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
"$cm" test src/find.cm src/main.cm
mkdir -p build
"$cm" build src/main.cm -o build/cm-find
CM_FIND="$PWD/build/cm-find"
export CM_FIND
cd rust
cargo test --locked
cargo build --release --locked --bins
CM_FIND=$(cargo metadata --locked --no-deps --format-version 1 | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')/release/server
cargo test --locked
