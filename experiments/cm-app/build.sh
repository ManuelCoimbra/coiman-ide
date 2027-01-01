#!/bin/sh
# Builds the editor, for the system that it runs on: build/editor and build/bench.
#   Linux and macOS: the engine is beside it, in build/shared. With `--single` there is build/editor-single too, one file with the engine in it.
#   Windows, in a shell like that of Git, with GCC and Rust for `windows-gnu`: always one file.
# `sh build.sh --android` builds build/editor.apk instead. `ABI` can be `x86_64`, for the emulator, and ANDROID_NDK_HOME says where the NDK is.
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
target=${CARGO_TARGET_DIR:-$PWD/engine/target}
mkdir -p build/shared build/static

if [ "${1:-}" = --android ]; then
    abi=${ABI:-arm64-v8a}
    case $abi in
        arm64-v8a) triple=aarch64-linux-android ;;
        x86_64) triple=x86_64-linux-android ;;
        *) echo "no engine for $abi" >&2; exit 1 ;;
    esac
    tools=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
    name=$(echo $triple | tr - _)
    export "CC_$name=$tools/${triple}26-clang" "CXX_$name=$tools/${triple}26-clang++" "AR_$name=$tools/llvm-ar"
    export "CARGO_TARGET_$(echo "$name" | tr a-z A-Z)_LINKER=$tools/${triple}26-clang"
    (cd engine && cargo build --release --locked --target $triple)
    # The settings of the app are beside its main file.
    mkdir -p build/android/engine
    cp src/*.cm build/android/
    # In a folder of its own: beside the shared library, that one would be taken, and it is not in the app.
    cp "$target/$triple/release/libcoiman_engine.a" build/android/engine/
    echo "{ \"name\": \"Coiman trial\", \"id\": \"org.coiman.trial\", \"abis\": [\"$abi\"] }" > build/android/main.android.json
    "$cm" build --android -L build/android/engine build/android/main.cm -o build/editor.apk
    exit
fi

(cd engine && cargo build --release --locked)
cp "$target/release/libcoiman_engine.a" build/static/
case $(uname -s) in
    Linux) library=libcoiman_engine.so; options="-Wl,--gc-sections '-Wl,-rpath,\$ORIGIN/shared'" ;;
    Darwin) library=libcoiman_engine.dylib; options="-Wl,-dead_strip '-Wl,-rpath,@executable_path/shared'" ;;
    *)
        "$cm" build -L build/static src/main.cm -o build/editor.exe
        "$cm" build -L build/static src/bench.cm -o build/bench.exe
        exit
        ;;
esac
cp "$target/release/$library" build/shared/
if [ "$library" = libcoiman_engine.dylib ]; then install_name_tool -id "@rpath/$library" "build/shared/$library"; fi

# Leaves out what is never called, which CM asks for only after 0.24.12, and finds the library beside the program.
# Clang needs less time than GCC.
c=cc
if command -v clang > /dev/null; then c=clang; fi
{
    echo '#!/bin/sh'
    echo "exec $c \"\$@\" $options"
} > build/cc
chmod +x build/cc
CM_CC=$PWD/build/cc
export CM_CC
"$cm" build -L build/shared src/main.cm -o build/editor
"$cm" build -L build/shared src/bench.cm -o build/bench
if [ "${1:-}" = --single ]; then "$cm" build -L build/static src/main.cm -o build/editor-single; fi
