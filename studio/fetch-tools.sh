#!/usr/bin/env bash
# Official standalone releases, pinned for reproducible Studio packages.
set -euo pipefail
cd "$(dirname "$0")"
dest="../target/native/${1:?pass linux or win32}"
mkdir -p "$dest"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
case "$1" in
  linux)
    yt=yt-dlp_linux
    yt_hash=57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a
    platform=unknown-linux-gnu
    deno_hash=96d071a7efe3104f3aab665ea4cfd7be8268a9b0e1ecdb4648b0108da91dd909
    suffix=
    ;;
  win32)
    yt=yt-dlp_win.zip
    yt_hash=838224680e56894d2873fad6441c29a6f52641d96f7ecfd03dd3c799be53a9d7
    platform=pc-windows-msvc
    deno_hash=efdeb5d780faba02b4af2dddaaae6b360c188f97f0e43774df56e0240b7aeade
    suffix=.exe
    ;;
  *) exit 2 ;;
esac
curl --retry 3 -fsSL "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/$yt" -o "$tmp/yt-dlp"
curl --retry 3 -fsSL "https://github.com/denoland/deno/releases/download/v2.9.9/deno-x86_64-$platform.zip" -o "$tmp/deno.zip"
(cd "$tmp" && printf '%s  yt-dlp\n%s  deno.zip\n' "$yt_hash" "$deno_hash" | sha256sum -c -)
unzip -p "$tmp/deno.zip" "deno$suffix" > "$tmp/deno"
install -m755 "$tmp/deno" "$dest/deno$suffix"
if [[ "$1" == win32 ]]; then
  cp "$tmp/yt-dlp" "$dest/$yt"
else
  install -m755 "$tmp/yt-dlp" "$dest/yt-dlp"
fi
