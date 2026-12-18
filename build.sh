#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export LC_ALL=C
cargo +stable build --release --locked
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
base=RadioMagic/42/media
out=${RM_OUTPUT:-mods}
analog=RadioMagicAnalog/42/media
mkdir -p "$work"/{"$base","$analog"}/{scripts,sound} "$work/$base/lua/"{shared,shared/Translate/{ES,EN}}
items=$work/$base/scripts/RMItems.txt
tracks=$work/$base/lua/shared/RMTracks.lua
names=$work/$base/lua/shared/Translate
cat > "$items" <<'ITEM'
module Base
{
    item RMDeck
    {
        DisplayCategory = Electronics,
        ItemType = base:normal,
        Weight = 0.8,
        Icon = CDplayer,
        WorldStaticModel = CDplayer,
    }
ITEM
echo 'RadioMagicTracks = {' > "$tracks"
echo '{"Base.RMDeck": "Radio Magic - Portable deck"' > "$names/EN/ItemName.json"
echo '{"Base.RMDeck": "Radio Magic - Reproductor portátil"' > "$names/ES/ItemName.json"
for dir in "$base" "$analog"; do printf 'module Base\n{\n' > "$work/$dir/scripts/RMSounds${dir%%/*}.txt"; done
declare -A seen
library=${1:-music}
for f in "$library"/*.*; do
    [[ -f $f ]] || continue
    title=${f##*/}
    title=${title%.*}
    id=${title%% - *}
    title=${title#* - }
    if [[ ! $id =~ ^[A-Za-z0-9]+$ || -n ${seen[${id,,}]+x} || $title == *[\"\\[:cntrl:]]* || -z $title ]]; then
        echo "Invalid or duplicate ID/title: $f" >&2
        exit 1
    fi
    seen[${id,,}]=1
    echo "    \"$id\"," >> "$tracks"
    for lang in ES EN; do printf ',\n"Base.RMTape_%s": "Radio Magic CD - %s"' "$id" "$title" >> "$names/$lang/ItemName.json"; done
    cat >> "$items" <<ITEM
    item RMTape_$id
    {
        DisplayCategory = Entertainment,
        ItemType = base:normal,
        Weight = 0.1,
        Icon = Disc,
        WorldStaticModel = Disk,
    }
ITEM
    ffmpeg -v error -xerror -y -i "$f" -map 0:a:0 -ar 48000 -ac 2 -f f32le "$work/raw"
    test -s "$work/raw"
    for mode in Clean Radio RadioFar RadioCabin Tape TapeFar TapeCabin Stereo StereoFar StereoCabin; do
        sound=RM_${id}_$mode
        dir=$analog
        case "$mode" in
            Clean) dir=$base; cp "$work/raw" "$work/render" ;;
            *Far) mv "$work/far" "$work/render" ;;
            *Cabin) mv "$work/cabin" "$work/render" ;;
            *) target/release/radio-magic "$mode" "$work/far" "$work/cabin" < "$work/raw" > "$work/render" ;;
        esac
        cmp <(wc -c < "$work/raw") <(wc -c < "$work/render")
        # FMOD decodes a sample synchronously on first play. Ship PCM for the
        # five demos. Identical L/R channels only need one stored channel.
        rate=48000 channels=2
        case "$mode" in
            Radio*|*Far) rate=16000 channels=1 ;;
            Tape*) rate=32000 ;;
            Stereo*) rate=44100 ;;
        esac
        ffmpeg -v error -f f32le -ar 48000 -ac 2 -i "$work/render" -ar "$rate" -ac "$channels" -c:a pcm_s16le "$work/$dir/sound/$sound.wav"
        cat >> "$work/$dir/scripts/RMSounds${dir%%/*}.txt" <<SOUND
    sound $sound
    {
        category = RadioMagic,
        is3D = true,
        clip
        {
            file = media/sound/$sound.wav,
            distanceMin = 8,
            distanceMax = 45,
        }
    }
SOUND
    done
done
test ${#seen[@]} -gt 0
node tools/durations.mjs "$work/$base" RMBase
for file in "$items" "$tracks" "$names"/*/*.json "$work"/*/42/media/scripts/RMSounds*.txt; do echo '}' >> "$file"; done
for dir in "$base" "$analog"; do
    mkdir -p "$out/$dir"
    rm -f "$out/$dir"/sound/RM_*.{ogg,wav}
    cp -R "$work/$dir/." "$out/$dir/"
done
if [[ $out != mods ]]; then tools/sync-private.sh "$out"; fi
