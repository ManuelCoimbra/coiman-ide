#!/bin/sh
# Measures what README.md and docs/cm-integration/COMPARISON.md have: `sh compare.sh <new-folder>`. Nothing else should run
# meanwhile. `CM` names the compiler, if it is not on the PATH. Linux only.
set -eu
out=$1
mkdir "$out"
out=$(cd "$out" && pwd)
cd "$(dirname "$0")"
cm=${CM:-cm}
CM_CACHE=
export CM_CACHE
export CARGO_TARGET_DIR="$out/target"

# timed <what> <command...>: seconds, to builds.txt
timed() {
    what=$1
    shift
    start=$(date +%s%N)
    "$@" > "$out/last.log" 2>&1
    end=$(date +%s%N)
    printf '%s\t%s\n' "$what" "$(echo "scale=3; ($end - $start) / 1000000000" | bc)" >> "$out/builds.txt"
}

{
    git log -1 --format='Coiman %h'
    "$cm" --version
    rustc --version
    ${CM_CC:-clang} --version | head -1
    uname -srm
    nproc
} > "$out/environment.txt"

cp -r src "$out/cm-src"
cp -r rust "$out/rust-src"
rm -rf "$out/rust-src/target"
# The client reads find.rs from its place in the repository.
sed -i "s|\.\./\.\./\.\./\.\./crates|$(cd ../.. && pwd)/crates|" "$out/rust-src/src/lib.rs"
for n in 1 2 3; do
    echo "// edit $n" >> "$out/cm-src/find.cm"
    timed "CM: check" "$cm" check "$out/cm-src/main.cm"
    timed "CM: build --quick" "$cm" build --quick "$out/cm-src/main.cm" -o "$out/cm-quick"
    timed "CM: build" "$cm" build "$out/cm-src/main.cm" -o "$out/cm-find"
    timed "CM: tests in CM" "$cm" test "$out/cm-src/find.cm" "$out/cm-src/main.cm"
done
cd "$out/rust-src"
cargo fetch --locked > "$out/last.log" 2>&1
for n in 1 2 3; do
    rm -rf "$out/target"
    timed "Rust: release from nothing" cargo build --release --locked --bin server
done
timed "Rust: dev from nothing" cargo build --locked --bin server
for n in 1 2 3; do
    echo "// edit $n" >> src/lib.rs
    timed "Rust: check after an edit" cargo check --locked --bin server
    timed "Rust: dev after an edit" cargo build --locked --bin server
    timed "Rust: release after an edit" cargo build --release --locked --bin server
done
cargo build --release --locked --bins > "$out/last.log" 2>&1
cp "$out/target/release/server" "$out/rust-server"
for program in cm-find rust-server; do
    strip -o "$out/$program.stripped" "$out/$program"
    printf '%s\t%s\t%s\n' "$program" "$(stat -c %s "$out/$program")" "$(stat -c %s "$out/$program.stripped")" >> "$out/sizes.txt"
done

for n in 1 2 3; do
    "$out/target/release/bench" "$out/cm-find" "$out/rust-server" > "$out/bench-$n.md"
done
"$cm" build "$out/cm-src/parts.cm" -o "$out/parts"
(cd "$OLDPWD/../baseline/find-bench" && cargo run --release --locked -- --write "$out") > "$out/last.log" 2>&1
"$out/parts" "$out/100k.txt" > "$out/parts.md"
echo "done: $out"
