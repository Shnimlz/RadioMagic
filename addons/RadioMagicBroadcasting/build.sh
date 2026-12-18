#!/usr/bin/env bash
# Build and test in a staging directory. Do not modify the game or install a mod.
set -euo pipefail
addon=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$addon/../.." && pwd)
game=${PZ_DIR:-"$HOME/.local/share/Steam/steamapps/common/ProjectZomboid/projectzomboid"}
game=$(cd "$game" && pwd)
gamejar="$game/projectzomboid.jar"
zb=${ZOMBIEBUDDY_JAR:-"$game/ZombieBuddy.jar"}
java="$game/jre64/bin/java"
if [[ ! -x $java ]]; then java=java; fi
case "${1:-}" in
    --lua-only) enhanced=false ;;
    "") enhanced=true ;;
    *) echo "Usage: $0 [--lua-only]" >&2; exit 2 ;;
esac
if [[ $enhanced == true && ! -f $zb ]]; then
    echo 'Set ZOMBIEBUDDY_JAR or use --lua-only.' >&2
    exit 2
fi
mkdir -p "$repo/target" "$repo/dist"
work=$(mktemp -d "$repo/target/broadcast.XXXXXXXX")
stage="$work/staging"
mod="$stage/mods/RadioMagicBroadcasting/42"
mkdir -p "$work"/{home,test,classes} "$stage"
cp -R "$addon/mods" "$stage/"
cp "$addon/README.md" "$stage/"
cp "$repo/LICENSE" "$repo/LICENSE-MIT" "$stage/"
run_java() {
    "$java" -XX:ActiveProcessorCount=2 -Xmx512m -Duser.home="$work/home" -Djava.awt.headless=true \
        -Dzomboid.steam=0 --enable-native-access=ALL-UNNAMED "$@"
}
javac --release 25 -proc:none -cp "$gamejar" -d "$work/test" "$addon"/tests/*.java
(
    cd "$game"
    run_java -cp "$work/test:$gamejar" BroadcastTest "$addon"
    run_java -cp "$work/test:$gamejar" TranslationTest "$stage"
)

package_broadcast() {
    local filename="RadioMagicBroadcasting-42.23$1.zip"
    jar --create --no-manifest --date=2026-12-18T00:00:00Z --file="$work/$filename" \
        -C "$stage" mods -C "$stage" README.md -C "$stage" LICENSE -C "$stage" LICENSE-MIT
    unzip -tq "$work/$filename"
    cp "$work/$filename" "$repo/dist/$filename"
    echo "Built $repo/dist/$filename"
}

package_broadcast ""
if [[ $enhanced == false ]]; then exit 0; fi
src=radio/magic/broadcasting
javac --release 25 -proc:none -cp "$gamejar:$zb" -d "$work/classes" "$addon/java/src/main/java/$src/"*.java
mkdir -p "$mod/media/java/client"
receiver="$mod/media/java/client/RadioMagicBroadcasting.jar"
jar --create --no-manifest --date=2026-12-18T00:00:00Z --file="$receiver" -C "$work/classes" radio
printf '%s\n' 'javaJarFile=media/java/client/RadioMagicBroadcasting.jar' \
    'javaPkgName=radio.magic.broadcasting' >> "$mod/mod.info"
javac --release 25 -proc:none -cp "$gamejar:$zb:$receiver" -d "$work/test" "$addon/java/src/test/java/$src/"*.java
(
    cd "$game"
    classpath="$work/test:$receiver:$gamejar:$zb"
    run_java -cp "$classpath" radio.magic.broadcasting.ReceiverTest
    run_java -cp "$classpath" radio.magic.broadcasting.BroadcastBindingTest
)
package_broadcast "-DSP"

# Optional previews are local files outside both mod packages.
if [[ ${VOICE_PREVIEWS:-0} == 1 ]]; then
    for lang in EN ES; do
        suffix=$lang
        if [[ $lang == ES ]]; then suffix=""; fi
        voice="$repo/mods/RadioMagic/42/media/sound/FM_Morning1${suffix}.ogg"
        ffmpeg -nostdin -loglevel error -i "$voice" -ar 24000 -ac 1 -f s16le - \
            | run_java -cp "$work/test:$receiver" radio.magic.broadcasting.VoicePreview \
            | ffmpeg -nostdin -loglevel error -f s16le -ar 24000 -ac 1 -i - -y \
                "$repo/dist/RadioMagicBroadcasting-Demo-$lang.wav"
    done
fi
