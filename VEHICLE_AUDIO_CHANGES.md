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

## Known Limitations & In-Game Test Checklist

- Real-time per-vehicle DSP/EQ is impossible in pure Lua (no FMOD filter API); differentiation uses 4 real pre-rendered DSP layers (`Radio`/`Tape`/`Stereo`/`Bass`) + `Clean`/`Far` + per-vehicle acoustic/gain/seal/range/reverb/3D parameters.
- KI5 catalog covers all 343 powered vehicles + 136 prefix rules from the installed `KI5EngineSounds` catalog; newer KI5 vehicles released after Dec 2026 fall back to DAMN year heuristic or `DEFAULT`.
- Not yet playtested inside live PZ 42.23 GUI/audio:
  - Test open driver window vs open passenger door 3D left/right panning outside a car.
  - Test house interior (closed door, closed window, open window, open door, closed door + open window) vs listening from inside a parked car.
  - Test `Bass Boost` on `Base.SportsCar`, `Base.92nissanGTR`, or `Base.04vwTouran` (and fallback to `Stereo` with `RMAlbumMidnight93`).
  - Test `ZombieDestroyVehicles = true` and `ZombieDestroyRadios = true` in Sandbox / ModOptions.
  - Test `Base.RMDeck` battery drain + eject/insert `Base.Battery`.
- `studio/` and `tools/album.mjs` do not export `_Bass.ogg` yet (intentional scope limit pending playtest).
- **NOT pushed to GitHub** (`origin/main` stays at `6523b36`).
