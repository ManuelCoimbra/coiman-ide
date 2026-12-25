#!/bin/sh
# Packs a built coiman-ide program as "Coiman IDE.app" in a disk image.
#   sh packaging/macos/build-app.sh <program> <version> <out dir>
# The program may hold both Apple silicon and Intel code (made with lipo). The app is signed
# with no identity (ad hoc): macOS asks once before opening it. See docs/INSTALL.md.
set -eu
program=$1
version=$2
out=$3
mkdir -p "$out"
out=$(cd "$out" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
app="$work/Coiman IDE.app"

mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out"
cp "$program" "$app/Contents/MacOS/coiman-ide"
chmod +x "$app/Contents/MacOS/coiman-ide"
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"

# The icon, from the sizes already drawn.
set_dir="$work/coiman.iconset"
mkdir -p "$set_dir"
for size in 16 32 128 256 512; do
  cp "$root/assets/icon/coiman-$size.png" "$set_dir/icon_${size}x${size}.png"
  double=$((size * 2))
  cp "$root/assets/icon/coiman-$double.png" "$set_dir/icon_${size}x${size}@2x.png"
done
# The English dictionary built in: its licence asks to go with every copy.
cp "$root/crates/coiman-core/assets/dictionaries/en_US-LICENSE.txt" "$app/Contents/Resources/en_US-dictionary-LICENSE.txt"
# The font of emojis and flags built in: so does its licence.
cp "$root/assets/fonts/FlagsRevamp-OFL.txt" "$app/Contents/Resources/FlagsRevamp-font-LICENSE.txt"
iconutil -c icns "$set_dir" -o "$app/Contents/Resources/coiman.icns"

codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"

# The image: the app beside a link to Applications, to drag it onto.
image_dir="$work/image"
mkdir -p "$image_dir"
cp -R "$app" "$image_dir/"
ln -s /Applications "$image_dir/Applications"
hdiutil create -volname "Coiman IDE" -srcfolder "$image_dir" -ov -format UDZO \
  "$out/coiman-ide-$version-macos.dmg"
(cd "$work" && zip -qry "$out/coiman-ide-$version-macos.zip" "Coiman IDE.app")
rm -rf "$work"
ls -l "$out"
