# Radio Magic · Project Zomboid 42.23

[English](#english) · [Español](#español) · [Music pack guide / Guía de packs](ALBUMS.md)

[Downloads / Descargas](https://github.com/Shnimlz/RadioMagic/releases/latest) · **RadioMagic-42.23.zip** (game / juego) · **RadioMagicStudio** (Windows / Linux) · **RadioMagic-AlbumKit-Linux.tar.gz** (CLI)

[Radio Magic on Steam](https://steamcommunity.com/sharedfiles/filedetails/?id=3858039415) · [Broadcasting on Steam](https://steamcommunity.com/sharedfiles/filedetails/?id=3858417058) · [Broadcasting guide / Guía de Broadcasting](addons/RadioMagicBroadcasting/README.md)

[![Radio Magic Studio for Windows and Linux](artwork/RadioMagic-Studio.png)](https://github.com/Shnimlz/RadioMagic/releases/latest)

## English

**Radio Magic 0.3.0** adds Bass Boost, [vehicle and building acoustics](VEHICLE_AUDIO_CHANGES.md), replaceable deck batteries and optional zombie damage. [Broadcasting](addons/RadioMagicBroadcasting/README.md) is a separate experimental multiplayer mod for live HAM stations. Voice effects require ZombieBuddy on each listening client. Music and CDs work without it.

**License.** The [Community License](LICENSE) covers the mod and project artwork on this branch. Personal play, noncommercial community servers and independent packs are welcome. Link to the official item in collections. Reuploads, bundled copies and commercial use of the mod require written permission. [v0.1.0](https://github.com/Shnimlz/RadioMagic/tree/v0.1.0) retains its original MIT terms.

Use the release ZIP for installation. The source tree omits generated song audio.

Tune a car radio to **99.4 MHz** and take a walk around it. Open a door, move behind a wall or listen from a second car. Radio Magic follows the sound from the radio to your character. Luna introduces songs in English or Spanish, with greetings that follow the in-game clock.

### Start listening

1. Copy the folders inside `mods/` to `~/Zomboid/mods/` or install the Workshop package. Enable **Radio Magic** first. Enable **Radio Magic [Analog Acoustics]** for vehicle profiles. Enable any music packs after the core and restart the game.
2. **FM** — Open a powered car, placed or inventory radio. Save **99.4 MHz**, select the preset and press **Tune in**. Stop the CD if one is playing. The five built-in demos by DURU-AI are Roomscene Lo-Fi, Galaxy Collision, Droopy Socks Blues, Rhythm Game, Sleepy Bossa. Music packs expand the playlist and loot.
3. **CD** — Search electronic stores, CD crates, bedside tables and band practice supplies. Right-click the portable deck or open **Radio Magic / CD** in a car. Insert a disc and press Play. On a compatible radio, drag the disc into Media. Stop leaves the disc loaded. Eject returns it to your inventory. In debug, search for `Radio Magic CD` or `Base.RMDeck`.

### What you will hear

- Each radio follows its own playlist. Luna alternates two greetings for each period, starting at 06:00, 12:00, 15:00 and 20:00. She waits for the song to end. With Low CPU audio off, consecutive songs with duration metadata crossfade for up to four seconds. The transition follows elapsed time and does not match beats.
- **By vehicle** includes 152 base game and 343 KI5 script IDs, with additional matching rules for variants. These profiles approximate factory equipment. Choose Radio Mode, Warm Tape, Original, Stereo or Bass Boost to override them. Older packs without a Bass layer fall back to Stereo. Changes apply to the next track.
- For a manual override, add `RadioMagicOverrides["Base.MyCar"] = "Stereo"` to `RadioMagicAnalog/42/media/lua/client/RMCustom.lua`. Valid values are `Radio`, `Tape`, `Stereo`, `Bass` and `Clean`. Keep a copy when updating.
- Windows, doors, walls, distance and both vehicle cabins affect the mix. Sound obstruction is approximate. The **Music attracts zombies** option controls extra alerts from this mod. Engine, horn and native radio noise remain under game control. The portable deck uses a replaceable battery. Zombie damage to vehicles and placed radios is optional and off by default.

### Multiplayer and limits

Use matching mods, pack versions, track IDs and overrides on every client and the server. Server Sandbox settings control the preset and zombie attraction. The driver starts vehicle FM, or a passenger can start it in an empty driver seat. Keep your CD in your inventory while playing it in multiplayer.

Vehicle audio is shared within listening range, up to 35 tiles at full volume. The server checks the current audience once per second. After three seconds out of range, a listener can be released. A nearby listener can take over FM without reshuffling the remaining songs. Keep the same pack load order on every client. Closing an audio session leaves the physical power switch under game control. Inventory and placed radios play locally.

Late arrivals wait for the next segment. The car must be loaded at the start. Playback timing can differ between clients. Live multiplayer performance still needs verification. Loading several audio layers can cause a hitch. To reduce FM layers set `singleLayer=true` in `RMPlayer.lua`. Set `crossfadeMs=0` to disable overlaps.

### Protect your save

With an empty catalog, 99.4 FM displays **No music · Enable a pack**. The standard release includes five demos. If a saved disc shows **Missing pack**, restore its original pack and restart before ejecting it.

- Eject discs before removing a pack or destroying a player. Single-player restores the disc ID, condition and favorite flag. Other mods’ custom data may be lost.
- Avoid duplicate local and Workshop installations. Back up saves before changing the catalog. Keep album and track IDs stable.
- Use a pack for new music. Loose audio files and streaming URLs cannot be tuned directly. Running `./build.sh` replaces the base catalog and generated music files.

### For creators

Build a standalone album from the [bilingual Album Kit guide](ALBUMS.md). The kit generates one CD per song, audio layers, track durations, localized item names and a private English Workshop draft. Distribute only tracks and artwork you have permission to share. The [Album Kit and tools](LICENSE-MIT) remain under MIT. The five bundled tracks are [DURU-AI music under CC0 1.0](https://github.com/uncle-sheepsky/duru-ai-cc0-bgm). Game assets, third-party music, libraries and voices have their own terms.

Source builds require Node.js 22+, Bash, FFmpeg with libvorbis, stable Rust and Git. Run `git submodule update --init` before building the CLI or Studio to fetch the pinned axAudio DSP. Use the prebuilt Album Kit to create packs without Rust. Players only need the installed mods. See [build commands](#crear-un-catálogo) and [test commands](#pruebas).

## Español

**Radio Magic 0.3.0** añade Bass Boost, acústica de vehículos y edificios, pilas reemplazables y daños opcionales por zombis. [Broadcasting](addons/RadioMagicBroadcasting/README.md) es un complemento experimental independiente para emisoras HAM en multijugador. El efecto de voz requiere ZombieBuddy en cada cliente que escucha. La música y los CD funcionan sin él.

**Licencia.** La [licencia comunitaria](LICENSE) cubre el mod y el arte del proyecto en esta rama. Permite jugar, usar servidores comunitarios sin fines comerciales y crear packs independientes. En colecciones enlaza al mod oficial. Para resubirlo, incluir una copia en un paquete o explotarlo comercialmente necesitas permiso por escrito. La [v0.1.0](https://github.com/Shnimlz/RadioMagic/tree/v0.1.0) conserva sus condiciones MIT originales.

Instala el ZIP de la versión publicada. El árbol de código omite el audio generado de las canciones. Para añadir música usa la [guía del Album Kit](ALBUMS.md#español).

Sintoniza **99.4 MHz**, baja del coche y escucha cómo cambia la música al abrir una puerta, pasar detrás de una pared o subir a otro vehículo. Luna presenta las canciones en español o inglés según el idioma de la partida. El paquete base incluye cinco demos de DURU-AI (Roomscene Lo-Fi, Galaxy Collision, Droopy Socks Blues, Rhythm Game, Sleepy Bossa). Los packs amplían la programación y el botín.

### Primeros pasos

Copia las carpetas de `mods/` a `~/Zomboid/mods/` o usa Workshop. Activa primero Radio Magic, después Analog Acoustics si quieres perfiles por vehículo y finalmente los packs. Reinicia el juego. Para escuchar FM, enciende la radio, guarda **99.4 MHz**, selecciona la memoria y pulsa **Sintonizar**. Detén el CD si está sonando.

Busca discos en tiendas de electrónica, cajas de CD, mesitas de noche y suministros de bandas. Cada disco contiene una canción.

### Antes de cambiar el catálogo

Con el catálogo vacío, 99.4 FM muestra **Sin música · Activa un pack**. La versión pública incluye cinco demos. Si un CD guardado indica **Falta el pack**, reactiva su pack original y reinicia antes de expulsarlo.

- Haz una copia de la partida y expulsa los discos antes de retirar un pack o destruir el equipo. Conserva los identificadores de álbumes y canciones.
- Evita activar a la vez una copia local y otra de Workshop. Elige una sola instalación por mod.
- Para añadir tu música, usa la [guía de packs](ALBUMS.md). La emisora reproduce contenido instalado. Para incorporar MP3, crea un pack con archivos autorizados. La reproducción directa desde enlaces de streaming queda fuera de las funciones actuales.
- En servidores, las pruebas actuales son simulaciones. Falta medir el rendimiento en partidas reales. La carga de varias capas puede producir tirones. El fundido usa tiempo estimado y puede acortarse al cargar un tema.

## Reproducir un CD

- Portátil. Clic derecho en Radio Magic - Reproductor portátil → Abrir reproductor. Selecciona el CD del inventario, pulsa Insertar CD y Play. Ajusta el volumen con − y +. El botón ... vuelve a buscar discos.
- Auto. Desde el interior abre la radio, enciéndela y despliega Radio Magic / CD. Selecciona el disco, pulsa Insertar CD y Reproducir CD. Volver a FM detiene el CD y conserva el disco. El volumen y el encendido son los de la radio del coche. No necesitas llevar el portátil.
- Radio con lector nativo. En Media, arrastra el CD desde el inventario al icono del disco, pulsa Play y usa el botón derecho sobre el icono para expulsar. Acércate a las radios colocadas antes de manipularlas. La radio FM se silencia durante la reproducción del CD. La sintonización se conserva y los textos de emisiones del juego pueden seguir apareciendo.
- También puedes hacer clic derecho en un CD para insertarlo en una unidad vacía. Si está equipado, guárdalo primero. Expulsar CD devuelve el objeto al inventario. Stop conserva el disco dentro. El indicador EQ muestra el preset que se está escuchando.
- En un jugador se guarda la pista insertada, su condición y su marca de favorito en el reproductor o la radio instalada. Al expulsarla se reconstruye el objeto. No conserva metadatos arbitrarios de otros mods. Expulsa el disco antes de eliminar la pista o destruir la unidad.
- Al salir del coche la música sigue en el vehículo mientras esté cargado y encendido. El indicador muestra distancia en casillas y ganancia aplicada por el mod antes de la atenuación de FMOD. La reproducción se detiene al descargar el coche, terminar la canción o salir de la partida.

En debug busca Radio Magic CD en Lista de objetos. Base.RMDeck es el portátil. Las demos usan Base.RMTape_D01 a Base.RMTape_D05. Los dos CD anteriores requieren su catálogo original. Ahora usan los recursos Disc y Disk del juego. Solo se admiten CD del catálogo Radio Magic.

## Radio Magic 99.4 FM

Con Audio ligero desactivado, crossfadeMs=4000 en RMPlayer.lua mezcla los últimos cuatro segundos de un tema con el inicio del siguiente. Usa 0 para desactivarlo. Las locuciones y los álbumes sin duraciones conservan la pausa. El kit genera las duraciones al empaquetar. El cruce usa tiempo real estimado y puede acortarse si FMOD tarda en cargar.

Sintoniza 99.4 MHz en el auto o abre el panel de una radio colocada o de inventario. Al bajar del auto la pista sigue en 3D mientras el vehículo esté cargado. La siguiente empieza dentro del alcance audible. Luna alterna dos saludos por franja según la hora de la partida. Mañana de 06 a 12, mediodía de 12 a 15, tarde de 15 a 20 y noche de 20 a 06. El cambio espera al final del tema. Al volver a sintonizar se pasa al tema siguiente. Cada aparato guarda la posición y los saludos escuchados. El CD tiene prioridad.

En RMPlayer.lua, RadioMagicFM controla gapMs (850 ms más el margen del sondeo de 100 ms) y every (2, o 0 para quitar las identificaciones). Evita frecuencias de otras emisoras. Las voces de Inworld son Itzel (ES) y Ashley (EN). Las grabaciones están en media/sound/FM_*.ogg. Con Analog Acoustics, FM usa la mezcla dinámica de los CD para música y voz. Para reducir la carga inicial configura singleLayer=true. La frecuencia se define en RMAcoustics.lua. Al reemplazar las locuciones ejecuta bash tools/fm-layers.sh para regenerar las capas.

## Perfiles por vehículo

Con Analog Acoustics activo, abre Opciones → Mods → Radio Magic [Analog Acoustics] → Preset de sonido. Elige Por vehículo, Radio Mode, Warm Tape, Original, Stereo o Bass Boost. La selección se aplica en la siguiente pista. Las configuraciones anteriores conservan su valor guardado. Sin el complemento se usa Original.

La opción Por vehículo incluye 152 identificadores del juego base y 343 de KI5 en `RMVehicleProfiles.lua`. Los perfiles aproximan la acústica de cada modelo. Si un pack anterior no tiene capa de graves, Bass Boost usa Stereo.

La tabla usa reglas adicionales para variantes de KI5. Si tienes [that DAMN Library](https://steamcommunity.com/workshop/filedetails/?id=3171167894), se puede estimar el perfil de otros vehículos registrados a partir del año del modelo. Los vehículos sin coincidencia usan Radio Mode.

Para definir una excepción, añade una línea en RadioMagicAnalog/42/media/lua/client/RMCustom.lua y reinicia el juego. Usa el identificador completo y uno de Radio, Tape, Stereo, Bass o Clean. En MP distribuye la misma tabla a todos los clientes.

    RadioMagicOverrides["Base.MiAuto"] = "Stereo"



Radio Mode usa mono a 16 kHz y Warm Tape conserva estéreo reducido a 24 kHz. Stereo y Bass Boost usan 32 kHz en el perfil compacto. Original reproduce la capa limpia. Desde el exterior, puertas, cristales, ventanillas y materiales de construcción influyen en la mezcla. La dirección del sonido depende de las aberturas disponibles.

El generador Rust usa axAudio DspChain a 48 kHz y exporta seis capas por tema (`Clean`, `Radio`, `Tape`, `Stereo`, `Bass` y una capa `Far` compartida). Los packs externos antiguos de diez capas (`*Far` por preset y `*Cabin`) siguen funcionando por compatibilidad automática. Si quieres reactivar la tercera capa `*Cabin` en packs antiguos con mezcla completa, establece `RadioMagicFM.cabinLayer = true`. Con `Low CPU audio` desactivado, Radio Magic precarga la siguiente canción de FM de forma escalonada (una capa por ciclo antes del fundido) para no apilar decodificaciones en un mismo fotograma. Lua ajusta las ganancias durante la partida, sin ejecutar Rust en PZ.

## Entorno y zombis

En Opciones → Mods → Radio Magic, «La música atrae zombis» viene activado. Desmarca y aplica para suprimir los avisos de ruido de los CD. El motor, la bocina, las señales de la radio original y los sonidos de otros mods siguen las reglas de PZ. Los avisos ya emitidos pueden haber orientado a los zombis. El reproductor portátil consume una pila reemplazable. Los daños de zombis a vehículos y radios colocadas son opcionales y están desactivados por defecto.

El equipo emite un aviso al iniciar la música y aproximadamente cada cuatro segundos de reproducción. Los radios máximos de diseño son 60 casillas para un auto abierto, 18 para uno cerrado, 40 para un equipo colocado y 18 para un portátil. El volumen reduce proporcionalmente radio e intensidad. En silencio o con auriculares conectados a la radio de inventario no se emite el aviso adicional. El radio indica el estímulo enviado a PZ y no garantiza que todos los zombis dentro de él respondan.

La audición de los jugadores se calcula aparte. A 20 % de volumen la música exterior se desvanece a 13,4 casillas, a 50 % a 21,5 y al máximo a 35. Se evalúan las cabinas del emisor y del oyente por separado. Una cabina cerrada deja pasar el 45 % de la ganancia. Dos cerradas dejan pasar cerca del 20 % antes de la distancia y de FMOD. Con los presets analógicos se amortiguan además los agudos. No se aplica aislamiento doble dentro del propio coche.

En un mismo piso se estima el camino directo por casillas cada 250 ms. Las paredes y puertas o ventanas cerradas reducen el nivel. Los cristales rotos dejan pasar sonido. Entre pisos se aplica un factor por planta sin contar paredes. Es una aproximación sin reflexión ni difracción.

## Multijugador

Instala el mismo catálogo e identificadores en servidor y clientes. Activa Radio Magic y, para usar los presets analógicos, también Analog Acoustics. El servidor decide en Sandbox → Radio Magic. Alternativamente, con el servidor detenido, integra estas claves en la tabla SandboxVars del archivo ~/Zomboid/Server/<servidor>_SandboxVars.lua sin duplicar la entrada RadioMagic.

```lua
RadioMagic = {
    Preset = 4, -- 1 Radio Mode, 2 Warm Tape, 3 Original, 4 Por vehículo, 5 Stereo, 6 Bass Boost
    ZombieAttraction = true, -- false desactiva el ruido adicional de los CD
    LowCPU = true,
    ZombieDestroyVehicles = false,
    ZombieDestroyRadios = false,
},
```

En convoy, el conductor inicia cada segmento de FM. Si el asiento está vacío puede iniciarlo un pasajero. El servidor valida el canal y transmite identificadores a los oyentes cercanos. Cada cliente elige el idioma de Luna. Al bajar, el emisor puede continuar cerca del auto. Si se aleja, el servidor puede transferir FM a un oyente del segmento que siga dentro del alcance. El relevo conserva el audio activo y estima el contador de canciones desde la pista actual. Las radios de mesa e inventario son locales.

El servidor valida que el ocupante tenga el CD, la radio esté encendida y el coche no tenga otra sesión. Comparte cada inicio dentro del alcance de volumen (8 + 27 × volumen, máximo 35 casillas). El servidor revisa cada segundo los oyentes del segmento. Tras tres segundos fuera del alcance libera la reproducción en ese cliente. Sin audiencia cierra la sesión de audio. El interruptor físico sigue bajo control del juego. Cada cliente debe tener el vehículo cargado en ese momento. Se calcula la mezcla por oyente y el servidor emite el ruido del coche una sola vez. Los equipos portátiles y colocados reproducen música local. En MP el disco permanece en el inventario del propietario y no se guarda en el vehículo. Soltarlo, desconectarse o apagar la radio termina la sesión.

No hay incorporación a mitad de canción ni sincronización al milisegundo. Si alguien se acerca tarde o vuelve a cargar el coche, deberá esperar al próximo inicio de reproducción. Para probar un convoy, reúne ambos coches antes de pulsar Play. Compara el sonido desde el segundo coche con ambas cabinas abiertas, una cerrada y las dos cerradas. Comprueba también que detener el CD del primer coche no corta la música del segundo.

## Crear un catálogo

Solo para desarrollo del mod base. Para añadir tus discos sin reemplazar las demos, usa el [Album Kit](ALBUMS.md#español).

Requisitos de construcción: Node.js 22+, Bash, FFmpeg con libvorbis, rustup stable y Git. Ejecuta `git submodule update --init` para descargar el DSP de axAudio antes de compilar la herramienta o Studio. Desde la raíz:

    ./build.sh

Usa IDs alfanuméricos únicos y estables. Evita comillas dobles, barras inversas y caracteres de control en los títulos. Conserva todas las pistas que quieras mantener. El generador reemplaza el catálogo y los archivos de audio RM_*. Para preparar una copia personal fuera del paquete distribuible, parte de una copia completa de mods y usa otra biblioteca:

    mkdir -p target/private
    cp -R mods target/private/
    RM_OUTPUT=target/private/mods ./build.sh /ruta/biblioteca

El directorio target se borra con cargo clean. Guarda los originales fuera de él. Copia los dos mods resultantes al perfil. Distribuye solo pistas autorizadas.

## Pruebas

    cargo +stable clippy --no-deps -- -D warnings
    lua tests/player.lua "$HOME/.local/share/Steam/steamapps/common/ProjectZomboid/projectzomboid"
    java -cp "$HOME/.local/share/Steam/steamapps/common/ProjectZomboid/projectzomboid/projectzomboid.jar" tests/Sandbox.java mods/*/42/media/sandbox-options.txt
    java -cp "$HOME/.local/share/Steam/steamapps/common/ProjectZomboid/projectzomboid/projectzomboid.jar" tests/Compile.java $(find mods -name '*.lua')

La simulación usa Lua 5.4 o posterior y los scripts de PZ instalados. Kahlua comprueba sintaxis. En partida comprueba inserción, reproducción, salida del vehículo, regreso y expulsión. Comprueba también que el CD siga dentro al guardar y cargar.

El [Album Kit y las herramientas](LICENSE-MIT) conservan la licencia MIT. Las cinco demos son de [DURU-AI bajo CC0 1.0](https://github.com/uncle-sheepsky/duru-ai-cc0-bgm). axAudio y los recursos del juego conservan sus propias condiciones.

## Server performance profiles & Low CPU audio / Perfiles de servidor y audio ligero

The five built-in demos have six layers per track. Radio and shared Far are 16 kHz mono WAV. Clean, Tape, Stereo and Bass are OGG. The complete music mod installs about 94 MiB. Studio and the Album Kit export six OGG files per song. Only the layers needed for playback are opened.

Las cinco demos usan seis capas por tema. Radio y Far son WAV mono de 16 kHz. Clean, Tape, Stereo y Bass son OGG. El mod musical completo ocupa unos 94 MiB instalado. Studio y el Album Kit exportan seis archivos OGG por canción. El reproductor abre las capas necesarias para la reproducción.

**Enabled by default (`LowCPU = true`).** One layer per source keeps distance,
walls and cabin isolation while disabling FM crossfades and mid-track EQ swaps.
Disable **Sandbox → Radio Magic → Low CPU audio** for 2-layer mixing (`Near` +
`Far`), equal-power FM crossfades and staggered 1-layer-per-tick FM preloading.

**Activo por defecto (`LowCPU = true`).** Una capa por fuente conserva
distancia, paredes y aislamiento de cabina, y desactiva los fundidos FM.
Desmarca **Sandbox → Radio Magic → Audio ligero** para mezcla de dos capas
(`Near` + `Far`), fundidos FM y precarga escalonada de una capa por ciclo.

### Recommended server settings / Configuración recomendada por tipo de servidor

| Profile / Perfil | `LowCPU` | `Preset` | Notes / Notas |
|---|---:|---:|---|
| **Light / Roleplay (8–16 GB clients)** | `true` | `1` (Radio Mode) | 1 layer (16 kHz mono), ~6.8 MiB FMOD RAM per 3.5 min track (~400 MiB for 60 tracks). Minimal hitches and RAM. |
| **Balanced / RP (16+ GB clients)** | `false` | `1` or `4` | 2 layers (`Near` + shared `Far`), FM crossfades, staggered preloading. |
| **High-performance / Immersion** | `false` | `4` (By vehicle) | Vehicle profiles (`Radio`/`Tape`/`Stereo`/`Bass`) + shared `Far` + crossfades. |

> **Heavy servers note (50+ players, huge modlists, 100+ songs, multi-hour sessions):**
> Project Zomboid 42.23 loads every file-based audio clip synchronously via `FMODManager.loadSound` and keeps the decoded PCM sample cached in native FMOD memory (`fileToSoundMap`) until the player restarts the game. Pure Lua cannot stream files or free that cache. On heavy servers:
> - Keep `LowCPU = true` and `Preset = 1` (`Radio Mode`) so clients cache one 16 kHz mono layer (~6.8 MiB/track) instead of multiple 32–48 kHz copies per car preset.
> - Prefer compact six-layer packs (or rebuild legacy 48 kHz packs with the updated Studio/Album Kit). Legacy 48 kHz stereo packs can accumulate 2.5–6+ GiB of native FMOD RAM over long sessions with `LowCPU = false`.
> - Curate seasonal playlists (e.g. 40–100 tracks) rather than mounting hundreds of tracks at once, and advise players with 8–16 GB RAM to restart the client between long sessions.
>
> **Nota para servidores pesados (50+ jugadores, listas grandes de mods, 100+ canciones, sesiones largas):**
> Project Zomboid 42.23 carga todo audio basado en archivos de forma síncrona mediante `FMODManager.loadSound` y mantiene el PCM decodificado en memoria nativa de FMOD (`fileToSoundMap`) hasta que el jugador cierra el juego. Desde Lua puro no es posible hacer streaming ni liberar esa caché. En servidores pesados:
> - Mantén `LowCPU = true` y `Preset = 1` (`Radio Mode`) para que cada cliente cachee una sola capa mono de 16 kHz (~6,8 MiB/tema) en lugar de varias copias de 32–48 kHz según el coche.
> - Usa packs compactos de seis capas (o reexporta packs antiguos de 48 kHz con Studio o el Album Kit actualizado). Los packs antiguos de 48 kHz estéreo pueden acumular 2,5–6+ GiB de RAM nativa en sesiones largas con `LowCPU = false`.
> - Limita el catálogo activo por temporada (p. ej. 40–100 temas) en vez de activar cientos a la vez, y recomienda reiniciar el cliente tras sesiones de varias horas en equipos con 8–16 GB de RAM.

### Debug monitor (`-debug` only) / Monitor de depuración (solo en `-debug`)

When Project Zomboid runs with `-debug`, Radio Magic displays a single diagnostic line for **Radio Magic only** (zero overhead and hidden in normal play):

- **Client HUD & `RMPlayer.debugStats()`:** main-thread wall time spent inside Radio Magic callbacks + synchronous FMOD loads (`Lua+Load ms/s`, `%` of 1 core, 10 s peak `pk`, last cold load `Load`), active sessions (`Sess`), active FMOD channels (`Ch`), and Radio Magic's cached FMOD audio RAM (`AudioRAM` exact from `RadioMagicAudioBytes` for v0.2 assets; marked `AudioRAM~` with `N est` when legacy packs without metadata are loaded).
- **Server (`RadioMagicServerStats()` & `[RadioMagic DBG]` every 30 s when active):** server Lua wall time (`ms/s`, `%`, peak), active convoy sessions, listener count, and rate-limiter buckets.
- **Engine limit:** PZ's Lua API cannot read FMOD's native background audio-mixing thread CPU or isolate Radio Magic's tiny Lua table allocations from the shared JVM heap (`collectgarbage("count")` reports the whole game heap and is intentionally not used).

Con Project Zomboid en modo `-debug`, Radio Magic muestra una línea de diagnóstico **exclusiva del mod** (oculta y sin coste fuera de `-debug`):

- **HUD cliente y `RMPlayer.debugStats()`:** tiempo de hilo principal dentro de callbacks de Radio Magic + cargas síncronas de FMOD (`Lua+Load ms/s`, `%` de 1 núcleo, pico de 10 s `pk`, última carga fría `Load`), sesiones activas (`Sess`), canales FMOD activos (`Ch`) y RAM de audio cacheada por Radio Magic (`AudioRAM` exacta mediante `RadioMagicAudioBytes` en contenido v0.2; marcada `AudioRAM~` con `N est` si hay packs antiguos sin metadatos).
- **Servidor (`RadioMagicServerStats()` y línea `[RadioMagic DBG]` cada 30 s con actividad):** tiempo Lua del servidor (`ms/s`, `%`, pico), sesiones de convoy activas, oyentes y cubetas del limitador.
- **Límite del motor:** Lua en PZ no expone la CPU del hilo nativo de mezcla de FMOD ni permite aislar las tablas Lua de un mod dentro del heap JVM compartido (`collectgarbage("count")` mide todo el juego y no se usa).

### Dedicated server / Servidor dedicado

Stop the server and back up the active profile's `<name>_SandboxVars.lua`.
On GPORTAL use FTP and look for `world_SandboxVars.lua`. Inside `SandboxVars`,
edit `LowCPU` and `Preset` in the existing `RadioMagic` table. If absent, add
the following section before the final brace, with a comma after the previous
entry. Save and restart. Use matching mod versions on all clients.

Detén el servidor y respalda el archivo `<nombre>_SandboxVars.lua` del perfil
activo. En [GPORTAL](https://www.g-portal.com/wiki/en/how-do-i-activate-the-in-game-map-on-my-project-zomboid-server/)
usa FTP y busca `world_SandboxVars.lua`. Dentro de `SandboxVars`, si ya existe
`RadioMagic`, ajusta `LowCPU` y `Preset`. Si falta la sección, añade este bloque
antes de la última llave y comprueba que la entrada anterior termine en coma.

```lua
RadioMagic = {
    Preset = 1, -- 1 Radio Mode (recommended for light/heavy servers), 4 By vehicle
    LowCPU = true, -- true = 1 layer (lightweight), false = 2 layers + crossfade
    ZombieAttraction = true,
},
```

Guarda, reinicia y comprueba que todos usen la misma versión. Un valor
explícito previo se conserva.
