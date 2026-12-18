#!/usr/bin/env bash
set -euo pipefail
src=$1
prefix=$2
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ffmpeg -loglevel error -xerror -i "$src" -map 0:a:0 -ar 48000 -ac 2 -f f32le "$work/raw"
test -s "$work/raw"
profile=${RM_PROFILE:-compact}
if [[ $profile == compact ]]; then
    native=$(ffprobe -v error -select_streams a:0 -show_entries stream=sample_rate -of csv=p=0 "$src")
    [[ $native =~ ^[0-9]+$ ]]
fi
encode() {
    local rate=48000 channels=2 quality=5
    case "$2" in
        Radio|Far)
            rate=16000
            channels=1
            [[ $profile == compact ]] && quality=2 || quality=5
            ;;
        Tape)
            if [[ $profile == compact ]]; then rate=24000; quality=2; fi
            ;;
        Stereo|Bass)
            if [[ $profile == compact ]]; then rate=32000; quality=3; fi
            ;;
        Clean)
            if [[ $profile == compact ]]; then
                rate=$((native < 48000 ? native : 48000))
                quality=3
            fi
            ;;
    esac
    cmp <(wc -c <"$work/raw") <(wc -c <"$1")
    ffmpeg -v error -f f32le -ar 48000 -ac 2 -i "$1" -ar "$rate" -ac "$channels" -c:a libvorbis -q:a "$quality" "$work/$2.ogg"
    local frames hz delta
    frames=$(ffprobe -v error -select_streams a:0 -show_entries stream=duration_ts -of csv=p=0 "$work/$2.ogg")
    hz=$(ffprobe -v error -select_streams a:0 -show_entries stream=sample_rate -of csv=p=0 "$work/$2.ogg")
    delta=$((frames*48000 - $(wc -c < "$work/raw")/8*hz))
    if (( hz != rate || delta < -96000 || delta > 96000 )); then echo "Invalid duration or rate: $2" >&2; exit 1; fi
}
encode "$work/raw" Clean
target/release/radio-magic Radio <"$work/raw" >"$work/render"
encode "$work/render" Radio
target/release/radio-magic Tape "$work/far" <"$work/raw" >"$work/render"
encode "$work/render" Tape
encode "$work/far" Far
target/release/radio-magic Stereo <"$work/raw" >"$work/render"
encode "$work/render" Stereo
target/release/radio-magic Bass <"$work/raw" >"$work/render"
encode "$work/render" Bass
for file in "$work"/*.ogg; do mv "$file" "${prefix}_${file##*/}"; done
