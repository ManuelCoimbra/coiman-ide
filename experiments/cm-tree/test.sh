#!/bin/sh
# Runs all tests, also with Coiman's own files.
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
CM=$cm
export CM
for file in folders files templates; do "$cm" test src/$file.cm; done
cd rust
cargo test --locked
