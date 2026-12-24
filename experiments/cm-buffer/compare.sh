#!/bin/sh
# Measures what README.md has: `sh compare.sh <new-folder>`. Nothing else should run meanwhile. `CM` names the compiler, if
# it is not on the PATH. Linux only.
set -eu
mkdir "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")"
CM=${CM:-cm}
export CM
"$CM" build src/bench.cm -o "$out/cm-bench"
(cd rust && cargo build --release --locked --bin bench)
rust=$(cd rust && cargo metadata --locked --no-deps --format-version 1 | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')/release/bench
source=../../crates/coiman-core/src/editor/buffer.rs
for lines in 10000 100000 1000000; do
    copies=$((lines / $(wc -l < "$source") + 1))
    yes "$source" | head -n "$copies" | xargs cat 2> /dev/null | head -n "$lines" > "$out/$lines.rs"
    for n in 1 2 3; do
        "$out/cm-bench" "$out/$lines.rs" > "$out/cm-$lines-$n.txt"
        "$rust" rust "$out/$lines.rs" > "$out/rust-$lines-$n.txt"
        "$rust" cm "$out/$lines.rs" > "$out/calls-$lines-$n.txt"
    done
done
echo "done: $out"
