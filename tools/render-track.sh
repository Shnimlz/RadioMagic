#!/usr/bin/env bash
set -euo pipefail
src=$1
prefix=$2
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ffmpeg -loglevel error -xerror -i "$src" -map 0:a:0 -ar 48000 -ac 2 -f f32le "$work/raw"
test -s "$work/raw"
profile=${RM_PROFILE:-full}
if [[ $profile == compact ]]; then
    native=$(ffprobe -v error -select_streams a:0 -show_entries stream=sample_rate -of csv=p=0 "$src")
    [[ $native =~ ^[0-9]+$ ]]
fi
encode() {
    local rate=48000 channels=2 quality=5
    if [[ $profile == compact ]]; then
        quality=2
        case "$2" in
            Clean) rate=$((native < 48000 ? native : 48000)) ;;
            RadioFar) rate=16000 ;;
            Radio*) rate=24000 ;;
            Tape*) rate=32000 ;;
        esac
        if [[ $2 == *Far ]]; then channels=1; fi
    fi
    cmp <(wc -c <"$work/raw") <(wc -c <"$1")
    ffmpeg -v error -f f32le -ar 48000 -ac 2 -i "$1" -ar "$rate" -ac "$channels" -c:a libvorbis -q:a "$quality" "$work/$2.ogg"
    if [[ $profile == compact ]]; then
        local frames hz delta
        frames=$(ffprobe -v error -select_streams a:0 -show_entries stream=duration_ts -of csv=p=0 "$work/$2.ogg")
        hz=$(ffprobe -v error -select_streams a:0 -show_entries stream=sample_rate -of csv=p=0 "$work/$2.ogg")
        delta=$((frames*48000 - $(wc -c < "$work/raw")/8*hz))
        if (( hz != rate || delta < -96000 || delta > 96000 )); then echo "Invalid duration or rate: $2" >&2; exit 1; fi
    fi
}
encode "$work/raw" Clean
for mode in Radio Tape Stereo; do
    target/release/radio-magic "$mode" "$work/far" "$work/cabin" <"$work/raw" >"$work/render"
    encode "$work/render" "$mode"
    encode "$work/far" "${mode}Far"
    encode "$work/cabin" "${mode}Cabin"
done
for file in "$work"/*.ogg; do mv "$file" "${prefix}_${file##*/}"; done
