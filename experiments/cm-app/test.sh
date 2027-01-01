#!/bin/sh
# Builds the editor and runs all tests, those of the engine and those of the editor without a window.
set -eu
cd "$(dirname "$0")"
sh build.sh
LD_LIBRARY_PATH=$PWD/build/shared
export LD_LIBRARY_PATH
"${CM:-cm}" test -L build/shared src/test.cm
cd engine
cargo test --release --locked
