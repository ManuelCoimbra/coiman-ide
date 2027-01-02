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
# All at the same time, each with a folder of its own for its files.
temp=$(mktemp -d)
beside() {
    mkdir "$temp/$1"
    TMPDIR=$temp/$1 TEMP=$temp/$1 TMP=$temp/$1 "${CM:-cm}" test -L $folder "src/test_$1.cm" > "$temp/$1.out" 2>&1 &
}
beside project
project=$!
beside terminal
terminal=$!
"${CM:-cm}" test -L $folder src/test.cm && good=1 || good=0
wait $project || good=0
wait $terminal || good=0
cat "$temp/project.out" "$temp/terminal.out"
rm -r "$temp"
[ $good = 1 ]
cd engine
cargo test --release --locked
