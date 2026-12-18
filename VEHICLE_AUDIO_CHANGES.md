# Radio Magic — Vehicle Audio, 3D Surround, World Damage & Battery Reference

Status: **Implemented & locally tested — synced to `~/Zomboid/mods/` — NOT pushed to GitHub / NOT published to Workshop**
Base commit: `6523b36` (Build 42.23)

## Verified Engine Facts (`projectzomboid.jar`)

- **`fmod.fmod.FMODSoundEmitter`**: Exposes only `setVolume`, `setPitch`, `set3D`, `setPos`, `stopSoundLocal`, `playSoundImpl`, and FMOD Studio event parameters (`setParameterValueByName`, unused by raw `.ogg`/`.wav` `FileSound` clips). There is **no** realtime Lua DSP/EQ/lowpass/stereo-width/pan API.
- **`zombie.scripting.objects.GameSoundScript`**: Parses `distanceMin` (int), `distanceMax` (int), `volume` (float), `pitch` (float), `reverbFactor` (float), `reverbMaxRange` (float), `stopImmediate`. `FMODSoundEmitter$FileSound` passes `reverbFactor`/`reverbMaxRange` to `FMOD_Channel_SetReverbProperties` and manages `FMOD_Channel_Set3DOcclusion`.
- **`fmod.fmod.SoundListener`**: Fixed isometric forward axis (`vec.x = -1, vec.y = -1`), so moving a dedicated `IsoWorld.getFreeEmitter` to the open car door/window yields genuine left/right/depth 3D panning on screen.
- **`zombie.vehicles.BaseVehicle.Thump(IsoMovingObject, int)`**: Exits immediately if `getPartByPartId(VehiclePart.LIGHTBAR) == null`. Non-lightbar cars are never thumped by vanilla zombies lured via `addSound`. `IsoRadio`/`IsoWorldInventoryObject` are not `Thumpable`.
- **Battery drain**:
  - Car radios: `Vehicles.Update.Radio` natively drains vehicle battery (`-0.000025 * elapsedMinutes`) when turned on and engine is off.
  - Vanilla portable/world radios: `DeviceData.update()` natively drains AA battery (`powerDelta -= useDelta * elapsedMinutes`) and sets `isTurnedOn = false` at 0.
  - `Base.RMDeck` (custom portable CD deck): Plain `ItemType = base:normal` with no `DeviceData`; previously had zero battery drain.

## Summary of Implemented Changes

### 1. Pre-rendered `Bass` DSP preset + Reverb script parameters
- `src/main.rs`: Added `"Bass"` mode backed by `axAudio`'s `"bass-boost-3d"` preset (HP 28 Hz, LP 17500 Hz, drive 1.08, stereo width 1.15).
- `build.rs` + `Cargo.toml`: Split root CLI build script from `studio/build.rs` so `bash build.sh` compiles cleanly without `embed-resource` (zero changes to `Cargo.lock` or `studio/`).
- `build.sh`, `tools/render-track.sh`, `tools/fm-layers.sh`: Render `_Bass.ogg` (32 kHz stereo) for all 5 demo tracks and 20 FM voice clips, and emit `reverbFactor` + `reverbMaxRange` across all 130 sound entries:
  - `Clean`: `reverbFactor = 0.55`, `reverbMaxRange = 24`
  - `Radio` / `Tape` / `Stereo`: `reverbFactor = 0.68`, `reverbMaxRange = 28`
  - `Bass`: `reverbFactor = 0.72`, `reverbMaxRange = 32`
  - `Far`: `reverbFactor = 0.88`, `reverbMaxRange = 45`
- Audio footprint: `13M` (`RadioMagic`) + `82M` (`RadioMagicAnalog`) = `95M` total.
- Regenerated `RMBaseDurations.lua` and `RMAnalogAudio.lua`.
- `RMPlayer.lua`: `resolveLayerSound()` falls back seamlessly from `_Bass` to `_Stereo` when an older album pack lacks `_Bass`.

### 2. Detailed per-vehicle profiles (Base PZ 42.23 + KI5)
- `tools/gen-vehicle-profiles.py` → generated `mods/RadioMagicAnalog/42/media/lua/shared/RMVehicleProfiles.lua`:
  - **152** exact base Project Zomboid 42.23 vehicles: `124 Radio`, `9 Tape`, `8 Stereo`, `11 Bass`.
  - **343** exact powered KI5 vehicles (works even without KI5 mods installed): `99 Radio`, `138 Tape`, `79 Stereo`, `27 Bass`.
  - **136** KI5 prefix fallback rules for variant/unreleased trims + DAMN model-year heuristic (`<30` → `Bass`, `>=90` → `Stereo`, `>=80` → `Tape`).
  - Unique per-vehicle parameters: `preset`, `gain`, `seal`, `bleed`, `glass`, `door`, `range`, `openTop`, `reverb`, `ox/oy/oz`, `era`, `class` (deterministic subtle micro-tuning per trim/variant).
- `mods/RadioMagicAnalog/42/media/lua/client/RMAnalog.lua`:
  - Added `RadioMagicModes[5]` (`Bass Boost`, suffix `"Bass"`, fallback `"Stereo"`).
  - Menu/Sandbox `Preset` bumped to `numValues = 6` (`default = 4` = By vehicle, `5 = Stereo`, `6 = Bass Boost`).
  - `RadioMagicVehicleProfile(car)` guards `car.getScript` and merges string or table entries from `RadioMagicOverrides`.
- Updated `mods/RadioMagicAnalog/42/media/lua/client/RMCustom.lua`, `sandbox-options.txt`, and EN/ES `Translate` JSONs.

### 3. Solid 3D positioning & house-vs-car acoustics
- `mods/RadioMagic/42/media/lua/shared/RMAcoustics.lua`:
  - `RM.reach(volume, rangeScale)` and `RM.noise(source, volume, seal, maxRange, rangeScale)`.
  - `RM.seal(car, profile)` now returns `(seal, info)` capturing `doorOpen`, `missingDoor`, `windowOpen`, `windowFrac`, `openTop`, and `openAreas`.
  - `RM.emitterTarget(car, profile, info)` projects sound onto open passenger door/window centers via `car:getAreaCenter(...)`.
- `mods/RadioMagic/42/media/lua/client/RMEnvironment.lua`:
  - Kept `Env.trace(...)` intact for existing assertions.
  - Added `Env.traceDetailed(...)` and room/building classification in `Env.barriers(...)`: distinguishes `same_room`, `house_inner`, `house_vs_out`, `house_vs_car`, `car_vs_car`, `multi_floor`, `outside` with distinct attenuation and muffle for walls (`0.42`), closed doors (`0.58`), closed windows (`0.72`), closed door + open window combo, open/smashed windows (`0.95`), and open doors (`0.98`).
- `mods/RadioMagic/42/media/lua/client/RMPlayer.lua`:
  - Dedicated `getWorld():getFreeEmitter(...)` for vehicles (separates radio from engine/sirens) with smooth `lerp` position tracking (`updateEmitterPos`), including remote vehicles while `updateMix` is throttled.
  - Applies per-vehicle `gain`, `rangeScale`, `glassLoss`, `doorLoss`, `bleed`, `doorOpen`/`windowOpen` outward boost, and subtle `large`/`metal` cabin cavity tail inside cars (keeping sedans/coupes crisp inside). Clamps final volumes to `[0, 1]`.

### 4. Opt-in zombie destruction (vehicles & world radios)
- Added `RadioMagic.ZombieDestroyVehicles` (default `false`) and `RadioMagic.ZombieDestroyRadios` (default `false`) to `mods/RadioMagic/42/media/sandbox-options.txt`, EN/ES translations, and `RMEnvironment.lua` ModOptions.
- `RMAcoustics.damageNearbyVehicle(...)` and `RMAcoustics.damageNearbyWorldRadio(...)`:
  - O(1) scan limited to `±3`/`±2` tiles around active loud (`volume >= 0.25`) sources on a `4000 ms` cooldown (never whole-map scans).
  - Vehicles: hits intact outer windows/windshields/doors first; once breached, 20% chance to hit `Radio` part; turns radio off when `Radio` hits 0 HP; plays `ZombieThumpVehicle`.
  - World radios: tracks `modData.rmDeviceHP` (starts at `100`); plays `ZombieThumpGeneric`; at 0 HP sets `rmBroken = true`, turns radio off, and sets item condition to `0`.
- Wired into `RMConvoy.lua` (MP server-authoritative `OnTick`) and `RMEnvironment.maybeDamage` (SP local).

### 5. Normal battery drain
- Confirmed `RadioMagic` never overrides vanilla `DeviceData.update()` or `Vehicles.Update.Radio`.
- Added real AA battery (`Base.Battery`) support and normal game-time drain (`0.0003 * elapsedMinutes` while playing, auto-init `0.75` on legacy/new decks) to `Base.RMDeck` in `RMPlayer.lua` + `RMWindow.lua` (shows battery % and `Battery +` / `Battery -` swap button, stops playback at 0%).
- `RMWindow.lua` also displays vehicle era in `EQ / <Preset> (<era>)` and shows `Broken by zombies` / `No battery` status.

### 6. Studio & Album Kit update (6-layer `Bass` DSP, reverb, existing packs, Build 42.23+)
- **Forward-compatibility audit (`projectzomboid.jar`)**:
  - `ChooseGameInfo$Mod.isAvailableSelf()` enforces `versionMin` and optional `versionMax`; omitting `versionMax` already allows 42.23 and all later builds.
  - `ZomboidFileSystem.getModVersionDirName()` compares the `42/` folder against `Core.getBreakModGameVersion()`, so true version-independence across arbitrary future PZ major updates is impossible without updating the folder/APIs when PZ breaks compatibility.
  - Confirmed `mods/RadioMagic/42/mod.info`, `mods/RadioMagicAnalog/42/mod.info`, `studio/src/album.rs`, and `tools/album.mjs` all use `versionMin=42.23` with no `versionMax`. Updated Studio navbar badge `B42.23` → `B42.23+` and `workshop.txt` boilerplate text to `Build 42.23+`.
- **`studio/src/render.rs`**: Added `"Bass" => ("bass-boost-3d", 28., 17500., 1.08, 1.15)` matching `src/main.rs`.
- **`studio/src/album.rs`**:
  - Added `LAYERS_PER_TRACK = 6`, `MIN_PZ_VERSION = "42.23"`, `Bass` layer encoding (`32000` Hz stereo q:a 3 in Optimized/compact, `48000` Hz stereo q:a 5 in Classic), and `reverbFactor`/`reverbMaxRange` script emission matching `build.sh` (`Clean`/`Cabin`: `0.55/24`, `Radio`/`Tape`/`Stereo`: `0.68/28`, `Bass`: `0.72/32`, `Far`: `0.88/45`).
  - Added `ExportOptions`, `read_workshop_summary`, `inspect_existing_pack`, and `upgrade_existing_pack` with atomic staged swaps (`swap_staged_dir` with rollback on rename failure and hardlink-with-copy fallback).
  - Full rebuild over an existing `RMAlbum<ID>` now updates atomically while preserving Workshop `id=`, `tags=`, and optionally existing `workshop.txt` description lines (`keep_workshop_text`).
  - In-place upgrade works for both Workshop drafts (private or public) and standalone `Zomboid/mods/RMAlbum*` folders without original FLAC/WAV files: synthesizes missing `RM_<key>_Bass.ogg` from `RM_<key>_Clean.ogg` (auto-detecting Compact vs Classic from `_Stereo.ogg` rate), injects/updates `reverbFactor`/`reverbMaxRange` + missing `sound RM_<key>_Bass` blocks across all script `.txt` files (idempotent), regenerates `RadioMagicDurations` + `RadioMagicAudioBytes` via pure-Rust header/EOS reader, normalizes `mod.info` (`versionMin>=42.23`, strips `versionMax`, ensures `require=RadioMagic`), preserves `workshop.txt` `id=`, `tags=`, and descriptions verbatim (allowing visibility keep/toggle), and keeps legacy 10-layer `*Cabin`/`*Far` files intact.
- **`studio/src/main.rs` & `studio/src/panels.rs`**:
  - Updated all `5`-layer counters/progress denominators/EN+ES+PT copy to `6` layers (incl. `Bass`).
  - Added `Update pack` button on hero row → `Page::Upgrade` panel with inspection summary, Workshop ID/visibility/tags pills, honest lossy-to-lossy and legacy 10-layer notices, visibility selector, and progress bar.
  - Updated `Page::Visibility` and left-card pill to detect existing packs (`Will update`), warn on track count shrink, toggle `keep_workshop_text`, and highlight existing visibility.
  - Added CLI flags `--export <project.json> [--update] [--rewrite-workshop]` and `--upgrade <pack-dir> [--visibility private|public]`.
- **`tools/album.mjs`, `tests/check-pack.mjs`, `studio/README.md`**: Updated to emit and verify 6 layers (`Bass` included) with exact `reverbFactor`/`reverbMaxRange` values and `42.23+` documentation.

## Verification Results (Facts)

- `bash build.sh` & `bash tools/fm-layers.sh`: OK (all 5 demo tracks × 6 layers + 20 FM clips × 5 layers, 130/130 script entries contain `reverbFactor` and `reverbMaxRange`).
- `luac -p` across all 14 `.lua` files: 14/14 OK.
- `tests/Compile.java` (real Kahlua2 bytecode compiler): 14/14 OK.
- `tests/Sandbox.java` (real PZ `CustomSandboxOptions`): 5/5 options verified (`ZombieAttraction=true`, `ZombieDestroyVehicles=false`, `ZombieDestroyRadios=false`, `LowCPU=true`, `Preset=4` with `numValues=6`).
- Translation JSON validation: 10/10 valid JSON.
- `lua tests/player.lua <PZ> EN` and `ES`: 18/18 test suites passed in both languages.
- `lua tests/convoy_flood.lua`: PASS.
- `KahluaStress.java` (real Kahlua2 VM): `ALL KAHLUA2 HEAVY TESTS PASSED`.
- Local game sync: `diff -rq` confirms `~/Zomboid/mods/RadioMagic` and `~/Zomboid/mods/RadioMagicAnalog` match repo identically (without touching `default.txt`, `damnlib`, or album mods).
- **Workshop shadowing fix (`projectzomboid.jar` verified):** `ZomboidFileSystem.getAllModFolders()` defaults `modFoldersOrder` to `workshop,steam,mods`, so stale `~/Zomboid/Workshop/RadioMagic/Contents/mods/{RadioMagic,RadioMagicAnalog}` (`Dec 18 07:44`, missing `ZombieDestroy*`, `RMVehicleProfiles.lua`, and `*_Bass.ogg`) shadowed `~/Zomboid/mods/`. Synced both `~/Zomboid/Workshop/RadioMagic/Contents/mods/` directories from `mods/` (`workshop.txt` and `preview.png` preserved, nothing uploaded); `diff -rq` confirms all four copies match identically.
- **Local Studio `.desktop` install:** `~/.local/share/applications/radio-magic-studio.desktop` points to `~/Applications/RadioMagicStudio/RadioMagicStudio.AppImage`. Packaged `d9adf34` locally using the installed BtbN `ffmpeg`/`yt-dlp`/`deno` and atomically replaced `RadioMagicStudio.AppImage` (SHA256 `032be7021e0f9012ab4bc6f2267faf9481920fe8199d0e2ab145005583e2bb11`), `radio-magic-studio` (SHA256 `e7cc4beb6d197acc38db4459a2aaf1b20338c4c4cf32c9da7fbc9f43eebbacfa`), `README.md`, and `icon.png`. Verified `--upgrade` handler inside the installed AppImage; `~/.config/RadioMagicStudio/settings.json` unchanged (`ad8f4761c93b718f3c0612c70eedc3ae03d1be53c303b4d9e7e866a5e494e6fa`). `dist/` remains on CI build `6523b36` until push.
- **Kahlua2 crash fix (`RMEnvironment.lua:240` & `RMAcoustics.lua:202`):** Live PZ console log showed `attempted index: size of non-table: []` on `sRoom:getTileList()` (`java.util.Vector`) when tuning a placed/military radio in `same_room` (freezing gameplay under `-debug` Break On Error). Replaced with `sRoom:getRoomDef()` → `roomDef:getArea()` (`int`, matching vanilla PZ Lua) and removed the dot-index `.size`/`.get` probe on `sq:getMovingObjects()` in `RMAcoustics.lua:202`. Added regression test in `tests/player.lua`; passed `luac -p`, `Compile.java`, and `lua tests/player.lua` (18/18 EN & ES). Synced to both `~/Zomboid/mods/RadioMagic` and `~/Zomboid/Workshop/RadioMagic/Contents/mods/RadioMagic` (`diff -rq` clean).
- **Window escape & house diffraction fix (`RMAcoustics.lua`, `RMPlayer.lua`, `RMEnvironment.lua`):**
  - Car windows: `RMAcoustics.seal()` now uses `(frac ^ 0.40) * (0.85 + 0.30 * bleed)` so opening 1 window on a 4–5 window car (`69charger`, `CarNormal`) vents sharply (`seal` `0.81 → 0.34`, vs `0` door open). `RMPlayer.lua` tightens sealed `srcDirect` (`0.30 → 0.50` base coeff) and adjusts `windowOpen` `bleedScale` (`1.0 + 0.06 * bleed`), giving a clear 4-step ladder (e.g. `69charger`: closed `0.54` total / `0.15` clear → 1 window `0.85` / `0.60` → door open `1.00` / `1.00`).
  - House windows: `Env.traceDetailed()` previously cast only one straight ray and never checked off-axis open windows (comment on line 195 was unimplemented). Added `findNearbyOpenPortal()` scanning `±3` tiles around the first blocked edge while matching the exact `(hitRoomA, hitRoomB)` room pair so open house windows/doors vent around closed doors/walls without leaking from unrelated rooms.
  - Added regression tests in `tests/player.lua` (off-axis open window bypass, room isolation, and `69charger` window/door ladder); passed `luac -p`, `Compile.java`, and `lua tests/player.lua` (18/18 EN & ES). Synced to both `~/Zomboid/mods/RadioMagic` and `~/Zomboid/Workshop/RadioMagic/Contents/mods/RadioMagic` (`diff -rq` clean).
- **Surface materials & curtains (`RMEnvironment.lua`):**
  - Added `Env.classifyMaterial(obj)` / `Env.classifyFloor(sq)` using verified B42.23 `IsoPropertyType` keys (`FootstepMaterial`, `FloorMaterial`, `Material`, `MaterialType`, `WallType`, `ThumpSound`) plus sprite/texture name fallback.
  - Walls (`findWallObject` via `getWall(false/true)` matching `cutW`/`cutN` bytecode): `wood` `0.49/0.58`, `metal` `0.38/0.72`, `masonry` (`brick`/`concrete`/`stone`/`tile`) `0.32/0.78`, `glass` `0.68/0.36`, `default` `0.42/0.66`. Closed doors differentiate `wood` (`0.58/0.48`), `metal` (`0.50/0.58`), `glass` (`0.70/0.36`).
  - Curtains (verified `IsoCurtain`, `IsoDoor`, `IsoWindow` exposed in `LuaManager$Exposer`): closed window curtain damps open window (`0.95/0.08 → 0.86/0.22`) and closed window (`0.72/0.34 → 0.65/0.44`), also applied via `findNearbyOpenPortal()`; closed door curtain subtracts `0.04` gain / adds `0.08` muffle.
  - Floors (`FLOOR_BIAS`, averaged between source and listener squares): `metal` `+0.04/-0.07`, `masonry` `+0.02/-0.04`, `wood` `-0.01/+0.03`, `carpet` `-0.04/+0.10`, `soft_ground` `-0.02/+0.05`.
  - Added regression tests in `tests/player.lua` (wood vs metal vs brick walls, open vs closed curtains on open/closed windows, metal vs wood vs carpet floors in `same_room`); passed `luac -p`, `Compile.java`, and `lua tests/player.lua` (18/18 EN & ES). Synced to both mod copies (`diff -rq` clean).
- `cargo +stable clippy --manifest-path studio/Cargo.toml --all-targets --locked -- -D warnings`: 0 warnings.
- `cargo +stable test --manifest-path studio/Cargo.toml --release --locked`: 63 passed, 0 failed, 1 ignored (includes `bass_dsp_render_accepts_bass_mode`, `bass_layer_and_reverb_match_mod_spec`, `mod_info_normalization_is_forward_compatible`, `workshop_rewrite_preserves_id_tags_and_descriptions`, `sound_script_update_is_idempotent_and_appends_bass`, `upgrade_five_layer_pack_adds_bass_reverb_and_preserves_workshop_id`).
- `cargo +stable build --manifest-path studio/Cargo.toml --release --locked`: OK (`studio/target/release/radio-magic-studio`).
- `node tools/album.mjs` + `node tests/check-pack.mjs` on `albums/example`: passed both `compact` and `full` profiles (`1 CDs, 6 OGGs, 20.0 seconds`).
- `--upgrade` verified on isolated `/tmp` copies of real packs (originals untouched):
  - `RMAlbumMidnight93` (public, `id=3858047507`, 10-layer legacy Classic 48 kHz): pass 1 `bass=1, reverb=300, audio=11`, pass 2 `bass=0, reverb=0, audio=11`; preserved `id=3858047507`, `tags=Build 42;Audio`, `visibility=public`, full custom tracklist; generated 48 kHz `Bass` matching `Stereo` byte count (`21651696`).
  - `RMAlbumMixesYoutube` (private, 5-layer Compact 32 kHz): pass 1 `bass=1, reverb=250, audio=6`, pass 2 `bass=0, reverb=0, audio=6`; generated 32 kHz `Bass` matching `Stereo` byte count (`18918636`).

## Known Limitations & In-Game Test Checklist

- Real-time per-vehicle DSP/EQ is impossible in pure Lua (no FMOD filter API); differentiation uses 4 real pre-rendered DSP layers (`Radio`/`Tape`/`Stereo`/`Bass`) + `Clean`/`Far` + per-vehicle acoustic/gain/seal/range/reverb/3D parameters.
- KI5 catalog covers all 343 powered vehicles + 136 prefix rules from the installed `KI5EngineSounds` catalog; newer KI5 vehicles released after Dec 2026 fall back to DAMN year heuristic or `DEFAULT`.
- True version-agnostic PZ compatibility across arbitrary future breaking updates is impossible (`Core.getBreakModGameVersion()` gates the `42/` folder and future API changes can break Lua); mods/packs only omit `versionMax` with `versionMin=42.23`.
- In-place pack upgrade synthesizes missing `_Bass.ogg` from existing `_Clean.ogg` (lossy-to-lossy) and preserves legacy 10-layer `*Cabin`/`*Far` clips (11 files/track); re-exporting from original FLAC/WAV masters produces cleaner, smaller 6-layer packs.
- Not yet playtested inside live PZ 42.23 GUI/audio:
  - Test open driver window vs open passenger door 3D left/right panning outside a car.
  - Test house interior (closed door, closed window, open window, open door, closed door + open window) vs listening from inside a parked car.
  - Test `Bass Boost` on `Base.SportsCar`, `Base.92nissanGTR`, or `Base.04vwTouran` (and fallback to `Stereo` with `RMAlbumMidnight93`).
  - Test `ZombieDestroyVehicles = true` and `ZombieDestroyRadios = true` in Sandbox / ModOptions.
  - Test `Base.RMDeck` battery drain + eject/insert `Base.Battery`.
  - Test Studio GUI `Page::Upgrade` and `Page::Visibility` update flow visually in desktop window (`~/Applications/RadioMagicStudio` and `dist/` remain on CI build `6523b36` until user asks to push/package).
- **NOT pushed to GitHub** (`origin/main` stays at `6523b36`).
