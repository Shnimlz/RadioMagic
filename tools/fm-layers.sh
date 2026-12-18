#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
dest=mods/RadioMagicAnalog/42/media
work=${1:-$(mktemp -d)}
if [[ $# == 0 ]]; then
    trap 'rm -r "$work"' EXIT
    cargo +stable build --release --locked
fi
rm -f "$dest"/sound/FM_*.ogg
script=$dest/scripts/RMVoiceLayers.txt
echo 'module Base' >"$script"
echo '{' >>"$script"
for src in mods/RadioMagic/42/media/sound/FM_*.ogg; do
    name=$(basename "$src" .ogg)
    if [[ $# == 0 ]]; then RM_PROFILE=compact tools/render-track.sh "$src" "$work/$name"; fi
    for mode in Radio Tape Stereo Bass Far; do
        sound=${name}_$mode
        cp "$work/$sound.ogg" "$dest/sound/"
        reverb=0.68
        rmax=28
        if [[ $mode == Far ]]; then
            reverb=0.88
            rmax=45
        elif [[ $mode == Bass ]]; then
            reverb=0.72
            rmax=32
        fi
        cat >>"$script" <<SOUND
    sound $sound
    {
        category = RadioMagic,
        is3D = true,
        clip
        {
            file = media/sound/$sound.ogg,
            distanceMin = 8,
            distanceMax = 45,
            reverbFactor = $reverb,
            reverbMaxRange = $rmax,
        }
    }
SOUND
    done
done
echo '}' >>"$script"
node tools/durations.mjs "$dest" RMAnalog --bytes-only
