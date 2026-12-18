#!/usr/bin/env bash
set -euo pipefail
src=$1
prefix=$2
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ffmpeg -loglevel error -xerror -i "$src" -map 0:a:0 -ar 48000 -ac 2 -f f32le "$work/raw"
test -s "$work/raw"
encode() {
    cmp <(wc -c <"$work/raw") <(wc -c <"$1")
    ffmpeg -v error -f f32le -ar 48000 -ac 2 -i "$1" -c:a libvorbis -q:a 5 "$work/$2.ogg"
}
encode "$work/raw" Clean
for mode in Radio Tape Stereo; do
    target/release/radio-magic "$mode" "$work/far" "$work/cabin" <"$work/raw" >"$work/render"
    encode "$work/render" "$mode"
    encode "$work/far" "${mode}Far"
    encode "$work/cabin" "${mode}Cabin"
done
for file in "$work"/*.ogg; do mv "$file" "${prefix}_${file##*/}"; done
