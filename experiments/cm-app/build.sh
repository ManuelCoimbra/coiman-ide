#!/bin/sh
# Builds the editor, on Linux: build/editor, which needs the library in build/shared, and with `--single` build/editor-single, which needs nothing beside it.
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
mkdir -p build/shared build/static
(cd engine && cargo build --release --locked)
target=${CARGO_TARGET_DIR:-engine/target}/release
cp "$target/libcoiman_engine.so" build/shared/
ln -sf "$(cd "$target" && pwd)/libcoiman_engine.a" build/static/

# Leaves out what is never called, which CM does not ask for, and finds the library beside the program.
# Clang needs less time than GCC.
c=cc
if command -v clang > /dev/null; then c=clang; fi
{
    echo '#!/bin/sh'
    echo "exec $c \"\$@\" -Wl,--gc-sections '-Wl,-rpath,\$ORIGIN/shared'"
} > build/cc
chmod +x build/cc
CM_CC=$PWD/build/cc
export CM_CC
"$cm" build -L build/shared src/main.cm -o build/editor
"$cm" build -L build/shared src/bench.cm -o build/bench
if [ "${1:-}" = --single ]; then "$cm" build -L build/static src/main.cm -o build/editor-single; fi
