#!/bin/sh
# Measures what Coiman costs to build, test and run a search before any CM is in it.
# Usage: sh experiments/baseline/measure.sh <new-work-folder>
# It works in a clone of the last commit, so your files and your target/ stay as they are.
# Close other programs first: the steps run one after the other because they are timed.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
work=${1:?"give a folder that does not exist yet"}
mkdir "$work"
work=$(cd "$work" && pwd)
git clone -q "$root" "$work/src"
bench="$root/experiments/baseline/find-bench"
cd "$work/src"
unset CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never
log="$work/log.txt"
rows="$work/timings.tsv"

# step <name> <command...>: runs it, and keeps the seconds and the exit code.
step() {
    name=$1
    shift
    echo "== $name: $*" | tee -a "$log"
    start=$(date +%s.%N)
    code=0
    "$@" >>"$log" 2>&1 || code=$?
    end=$(date +%s.%N)
    seconds=$(echo "$end - $start" | bc)
    printf '%s\t%.2f\t%s\t%s\n' "$name" "$seconds" "$code" "$*" | tee -a "$rows"
}
# A real change of the search engine: a public function more each time.
edit() { echo "pub fn baseline_edit_$1() -> usize { $1 }" >>crates/coiman-core/src/editor/find.rs; }

{
    echo "commit $(git rev-parse HEAD)"
    uname -srm
    nproc
    rustc -vV
    cargo -V
    cc --version | head -1
} | tee "$work/environment.txt"

cargo fetch --locked >>"$log" 2>&1
step test-build-clean cargo test --workspace --locked --no-run
step test-build-again cargo test --workspace --locked --no-run
step test-run cargo test --workspace --locked --no-fail-fast
step dev-build cargo build --locked
for i in 1 2 3; do
    edit "$i"
    step "dev-edit-$i" cargo build --locked
done
for i in 4 5 6; do
    edit "$i"
    step "core-test-edit-$i" cargo test --locked -p coiman-core --lib editor::find
done
git checkout -q -- crates
step release-clean cargo build --release --locked -p coiman-ide
step editor-bench cargo bench --locked -p coiman-core --bench editor
ls -l target/release/coiman-ide | tee -a "$work/environment.txt"

# Starting the program: milliseconds until the window is ready, then until the first frame.
# On a virtual screen, drawn by the processor, and with settings of its own.
if command -v xvfb-run >/dev/null; then
    mkdir "$work/home"
    for i in 1 2 3 4 5; do
        HOME="$work/home" XDG_CONFIG_HOME="$work/home/c" XDG_DATA_HOME="$work/home/d" LIBGL_ALWAYS_SOFTWARE=1 \
            timeout 60 xvfb-run -a -s "-screen 0 1280x800x24" \
            target/release/coiman-ide --measure-startup "$work/startup-$i.txt" >>"$log" 2>&1 || echo "start $i failed" | tee -a "$log"
    done
    # Memory of an empty window, once it has settled.
    HOME="$work/home" XDG_CONFIG_HOME="$work/home/c" XDG_DATA_HOME="$work/home/d" LIBGL_ALWAYS_SOFTWARE=1 \
        xvfb-run -a -s "-screen 0 1280x800x24" sh -c \
        'target/release/coiman-ide & p=$!; sleep 6; grep VmRSS "/proc/$p/status"; kill "$p"' \
        2>>"$log" | tee "$work/idle.txt" || echo "idle memory failed" | tee -a "$log"
fi

step find-bench-build cargo build --release --locked --manifest-path "$bench/Cargo.toml" --target-dir "$work/find-target"
for i in 1 2 3; do
    "$work/find-target/release/find-bench" >"$work/find-bench-$i.md"
done
echo done
