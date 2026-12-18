#!/usr/bin/env bash
# Refresh mod code without replacing a private catalog or its renders.
set -euo pipefail
cd "$(dirname "$0")/.."
dest=${1:?pass the private mods directory}
for mod in RadioMagic RadioMagicAnalog; do
    test -d "$dest/$mod/42/media/sound"
    cp "mods/$mod/42/mod.info" "$dest/$mod/42/"
    mkdir -p "$dest/$mod/42/media/lua/client"
    for src in "mods/$mod/42/media/lua/client/"*.lua; do
        dst="$dest/$mod/42/media/lua/client/${src##*/}"
        if [[ ${src##*/} != RMCustom.lua || ! -e $dst ]]; then cp "$src" "$dst"; fi
    done
done
cp -R mods/RadioMagic/42/media/lua/server "$dest/RadioMagic/42/media/lua/"
cp -R mods/RadioMagicAnalog/42/media/lua/shared "$dest/RadioMagicAnalog/42/media/lua/"
cp mods/RadioMagicAnalog/42/media/sandbox-options.txt "$dest/RadioMagicAnalog/42/media/"
base=RadioMagic/42/media
cp "mods/$base/sandbox-options.txt" "$dest/$base/"
cp "mods/$base/lua/shared/RMAcoustics.lua" "$dest/$base/lua/shared/"
for lang in ES EN; do
    folder=$base/lua/shared/Translate/$lang
    cp "mods/$folder/"{UI,Sandbox}.json "$dest/$folder/"
done
cp "mods/$base/scripts/RMStation.txt" "$dest/$base/scripts/"
cp "mods/$base/sound/"FM_*.ogg "$dest/$base/sound/"
cp "mods/$base/lua/shared/RMAlbums.lua" "$dest/$base/lua/shared/"
analog=RadioMagicAnalog/42/media
cp "mods/$analog/scripts/RMVoiceLayers.txt" "$dest/$analog/scripts/"
cp "mods/$analog/sound/"FM_*.ogg "$dest/$analog/sound/"
