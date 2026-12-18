#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ../dist
cargo +stable build --release --locked
dir=$(mktemp -d)
chmod 755 "$dir"
trap 'rm -rf "$dir"' EXIT
cp target/release/radio-magic-studio "$dir/AppRun"
if [ -f ../target/native/linux/ffmpeg ]; then
  cp ../target/native/linux/ffmpeg "$dir/ffmpeg"
fi
cp ../workshop/preview.png "$dir/radio-magic.png"
cp space-grotesk-LICENSE README.md ../LICENSE-MIT "$dir"
cat > "$dir/radio-magic.desktop" <<'DESKTOP'
[Desktop Entry]
Name=Radio Magic Studio
Type=Application
Exec=AppRun
Icon=radio-magic
Categories=AudioVideo;Audio;
Terminal=false
DESKTOP
if [ -x ../target/native/squashfs-root/AppRun ]; then
  ARCH=x86_64 ../target/native/squashfs-root/AppRun --runtime-file ../target/native/runtime "$dir" ../dist/RadioMagicStudio.AppImage
else
  ARCH=x86_64 appimagetool "$dir" ../dist/RadioMagicStudio.AppImage
fi
chmod +x ../dist/RadioMagicStudio.AppImage
