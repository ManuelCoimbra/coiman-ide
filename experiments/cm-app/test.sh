#!/bin/sh
# Builds the editor and runs all tests, those of the engine and those of the editor without a window. On Linux, macOS and Windows.
set -eu
cd "$(dirname "$0")"
sh build.sh
case $(uname -s) in
    # The library for tests is found by its folder.
    Linux | Darwin)
        CM_CC=$PWD/build/cc-test
        export CM_CC
        sed "s|,[\$@][A-Za-z_]*/shared|,$PWD/build/shared|" build/cc > "$CM_CC"
        chmod +x "$CM_CC"
        folder=build/shared
        ;;
    *) folder=build/static ;;
esac
"${CM:-cm}" test -L $folder src/test.cm
cd engine
cargo test --release --locked
