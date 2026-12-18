#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ../dist
cargo +stable build --release --locked
dir=$(mktemp -d)
chmod 755 "$dir"
trap 'rm -rf "$dir"' EXIT
cp target/release/radio-magic-studio "$dir/AppRun"
install -m755 ../target/native/linux/{ffmpeg,yt-dlp,deno} "$dir/"
cp fonts/*-OFL.txt "$dir/"
cp icon.png "$dir/radiomagicstudio.png"
cp space-grotesk-LICENSE README.md ../LICENSE-MIT "$dir"
cat > "$dir/radio-magic-studio.desktop" <<'DESKTOP'
[Desktop Entry]
Name=Radio Magic Studio
Type=Application
Exec=AppRun
Icon=radiomagicstudio
StartupWMClass=radio-magic-studio
Categories=AudioVideo;Audio;
Terminal=false
DESKTOP
if [ -x ../target/native/squashfs-root/AppRun ]; then
  ARCH=x86_64 ../target/native/squashfs-root/AppRun --runtime-file ../target/native/runtime "$dir" ../dist/RadioMagicStudio.AppImage
else
  ARCH=x86_64 appimagetool "$dir" ../dist/RadioMagicStudio.AppImage
fi
chmod +x ../dist/RadioMagicStudio.AppImage
