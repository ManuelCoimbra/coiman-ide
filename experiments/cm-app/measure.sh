#!/bin/sh
# Sizes, start, memory and the time of building again, on Linux with a virtual screen. The programs are built before, by `build.sh --single`.
# What it changes in the sources is in a copy.
set -eu
cd "$(dirname "$0")"
cm=${CM:-cm}
here=$PWD
CM_CC=$here/build/cc
export CM_CC here
file=${1:-$here/../../crates/coiman-core/src/editor/buffer.rs}
now() { date +%s%N; }
since() { echo "$((($(now) - $1) / 1000000)) ms"; }

echo "Sizes:"
for made in build/editor build/shared/libcoiman_engine.so build/editor-single; do
    [ -e "$made" ] || continue
    strip -o build/stripped "$made"
    echo "  $(($(wc -c < build/stripped) / 100000))00 KB $made"
    rm build/stripped
done

cat > build/start.sh <<'END'
for i in 1 2 3 4 5 6; do
    a=$(date +%s%N)
    "$here/build/editor" --once "$here" "$1"
    echo "  $((($(date +%s%N) - a) / 1000000)) ms"
done
"$here/build/editor" "$here" "$1" &
sleep 4
grep VmRSS /proc/$!/status
grep RssAnon /proc/$!/status
kill $!
END
echo "From the start to the end of a program that closes after its first picture, and the memory with a file open:"
xvfb-run -a -s '-screen 0 1100x720x24' sh build/start.sh "$file"

copy=$(mktemp -d)
cp -r src "$copy/"
printf '[packages]\nrules = { path = "%s/../../crates/coiman-cm/cm" }\n' "$here" > "$copy/cm.toml"
CM_CACHE=$copy/cache
export CM_CACHE
build() { "$cm" build "$@" -o "$copy/editor"; }
echo "Building it:"
for how in "--quick -L build/shared" "-L build/shared"; do
    t=$(now); build $how "$copy/src/main.cm"; echo "  from nothing, $how: $(since "$t")"
done
for i in 1 2 3; do
    sed -i "s/No results[0-9]*/No results$i/" "$copy/src/app.cm"
    sed -i "1i // A line more." "$copy/src/app.cm"
    for how in "--quick -L build/shared" "-L build/shared" "--quick -L build/static"; do
        case $how in *static*) [ -e build/editor-single ] || continue ;; esac
        t=$(now); build $how "$copy/src/main.cm"; echo "  after a change, $how: $(since "$t")"
    done
done
rm -r "$copy"
