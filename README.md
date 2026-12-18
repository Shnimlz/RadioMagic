# Radio Magic · Project Zomboid 42.23

[English](#english) · [Español](#español) · [Music pack guide / Guía de packs](ALBUMS.md)

[Downloads / Descargas](https://github.com/Shnimlz/RadioMagic/releases/latest) · **RadioMagic-42.23.zip** (game / juego) · **RadioMagic-AlbumKit-Linux.tar.gz** (creators / creadores)

## English

**License.** The [Community License](LICENSE) covers the mod and project artwork on this branch. Personal play, noncommercial community servers and independent packs are welcome. Link to the official item in collections. Reuploads, bundled copies and commercial use of the mod require written permission. [v0.1.0](https://github.com/Shnimlz/RadioMagic/tree/v0.1.0) retains its original MIT terms.

Use the release ZIP for installation. The source tree omits generated song audio.

Tune a car radio to **99.4 MHz** and take a walk around it. Open a door, move behind a wall or listen from a second car. Radio Magic follows the sound from the radio to your character. Luna introduces songs in English or Spanish, with greetings that follow the in-game clock.

### Start listening

1. Copy the folders inside `mods/` to `~/Zomboid/mods/` or install the Workshop package. Enable **Radio Magic** first. Enable **Radio Magic [Analog Acoustics]** for vehicle profiles. Enable any music packs after the core and restart the game.
2. **FM** — Open a powered car, placed or inventory radio. Save **99.4 MHz**, select the preset and press **Tune in**. Stop the CD if one is playing. The five built-in demos by DURU-AI are Roomscene Lo-Fi, Galaxy Collision, Droopy Socks Blues, Rhythm Game, Sleepy Bossa. Music packs expand the playlist and loot.
3. **CD** — Search electronic stores, CD crates, bedside tables and band practice supplies. Right-click the portable deck or open **Radio Magic / CD** in a car. Insert a disc and press Play. On a compatible radio, drag the disc into Media. Stop leaves the disc loaded. Eject returns it to your inventory. In debug, search for `Radio Magic CD` or `Base.RMDeck`.

### What you will hear

- Each radio follows its own playlist. Luna alternates two greetings for each period, starting at 06:00, 12:00, 15:00 and 20:00. She waits for the song to end. With Low CPU audio off, consecutive songs with duration metadata crossfade for up to four seconds. The transition follows elapsed time and does not match beats.
- **By vehicle** assigns approximate equipment profiles to 152 base-game script names. Supported KI5 vehicles use the year prefix when registered by [that DAMN Library](https://steamcommunity.com/workshop/filedetails/?id=3171167894). Unknown vehicles default to Radio Mode. Choose Radio Mode, Warm Tape, Stereo or Original in Mod Options. Changes apply to the next track.
- For a manual override, add `RadioMagicOverrides["Base.MyCar"] = "Stereo"` to `RadioMagicAnalog/42/media/lua/client/RMCustom.lua`. Valid values are `Radio`, `Tape`, `Stereo` and `Clean`. Keep a copy when updating.
- Windows, doors, walls, distance and both vehicle cabins affect the mix. Sound obstruction is approximate. The **Music attracts zombies** option controls extra alerts from this mod. Engine, horn and native radio noise remain under game control.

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

Con Analog Acoustics activo, abre Opciones → Mods → Radio Magic [Analog Acoustics] → Preset de sonido. Elige Por vehículo, Radio Mode, Warm Tape, Original o Stereo. La selección se aplica en la siguiente pista. Las configuraciones anteriores conservan su valor guardado. Sin el complemento se usa Original.

Por vehículo utiliza una tabla de 152 nombres de scripts de B42.23 en RMAnalog.lua. La elección es una aproximación por modelo y gama. Por ejemplo CarNormal usa Radio Mode, CarStationWagon usa Warm Tape y ModernCar usa Stereo (38 Hz a 16 kHz y ancho completo). No hay datos fiables del equipo de fábrica de cada versión.

Con that DAMN Library (Workshop 3171167894, id damnlib), solo se interpreta el prefijo de año en modelos registrados por DAMN como Base.85clubMan. Los prefijos 30–79 usan Radio Mode, 80–89 Warm Tape y 90–99 o 00–29 Stereo. Los nombres no reconocidos y equipos sin vehículo usan Radio Mode. La biblioteca es opcional y no se redistribuye.

Para definir una excepción, añade una línea en RadioMagicAnalog/42/media/lua/client/RMCustom.lua y reinicia el juego. Usa el identificador completo y uno de Radio, Tape, Stereo o Clean. En MP distribuye la misma tabla a todos los clientes.

    RadioMagicOverrides["Base.MiAuto"] = "Stereo"



Radio Mode mezcla en mono y Warm Tape conserva estéreo reducido. En el coche, las ventanas cerradas refuerzan los graves y suavizan los agudos. El porcentaje de cabina indica la mezcla aplicada. Una ventana rota o sin cristal cuenta como abierta. El capó y la cajuela no intervienen. Una puerta lateral abierta o todas las ventanillas abiertas devuelven la mezcla normal. El juego consulta el vehículo cada 100 ms y suaviza una transición completa en 400 ms. Desde fuera, una cabina cerrada atenúa el sonido y deja pasar menos agudos. Original conserva la grabación sin estos cambios y sigue atenuándose con la distancia.

Para probarlo, deja el coche estacionado con la radio encendida y reproduce una pista. Baja una ventanilla y observa el porcentaje. Abre las demás y comprueba que llega a cero, cierra todas y compara. Baja del vehículo, aléjate y regresa. La cabina usa audio 2D centrado y el exterior usa sonido 3D. El medidor exterior indica ganancia antes de la atenuación adicional de FMOD.

El generador Rust usa axAudio DspChain a 48 kHz. Cada pista tiene un original y tres capas para cada preset analógico. La capa de cabina se obtiene antes del filtro de graves de Radio Mode, baja el corte de 250 a 155 Hz y aplica filtros de estantería (+2 dB a 120 Hz y −1.5 dB en agudos). Warm Tape conserva el corte de 50 Hz. La capa lejana usa paso bajo de 1450 Hz y 15 % de señal directa. Las capas se lanzan en el mismo ciclo. El motor puede introducir desfase entre archivos. Lua ajusta las ganancias durante la partida, sin ejecutar Rust en PZ.

## Entorno y zombis

En Opciones → Mods → Radio Magic, «La música atrae zombis» viene activado. Desmarca y aplica para suprimir los avisos de ruido de los CD. El motor, la bocina, las señales de la radio original y los sonidos de otros mods siguen las reglas de PZ. Los avisos ya emitidos pueden haber orientado a los zombis.

El equipo emite un aviso al iniciar la música y aproximadamente cada cuatro segundos de reproducción. Los radios máximos de diseño son 60 casillas para un auto abierto, 18 para uno cerrado, 40 para un equipo colocado y 18 para un portátil. El volumen reduce proporcionalmente radio e intensidad. En silencio o con auriculares conectados a la radio de inventario no se emite el aviso adicional. El radio indica el estímulo enviado a PZ y no garantiza que todos los zombis dentro de él respondan.

La audición de los jugadores se calcula aparte. A 20 % de volumen la música exterior se desvanece a 13,4 casillas, a 50 % a 21,5 y al máximo a 35. Se evalúan las cabinas del emisor y del oyente por separado. Una cabina cerrada deja pasar el 45 % de la ganancia. Dos cerradas dejan pasar cerca del 20 % antes de la distancia y de FMOD. Con los presets analógicos se amortiguan además los agudos. No se aplica aislamiento doble dentro del propio coche.

En un mismo piso se estima el camino directo por casillas cada 250 ms. Las paredes y puertas o ventanas cerradas reducen el nivel. Los cristales rotos dejan pasar sonido. Entre pisos se aplica un factor por planta sin contar paredes. Es una aproximación sin reflexión ni difracción.

## Multijugador

Instala el mismo catálogo e identificadores en servidor y clientes. Activa Radio Magic y, para usar los presets analógicos, también Analog Acoustics. El servidor decide en Sandbox → Radio Magic. Alternativamente, con el servidor detenido, integra estas claves en la tabla SandboxVars del archivo ~/Zomboid/Server/<servidor>_SandboxVars.lua sin duplicar la entrada RadioMagic.

```lua
RadioMagic = {
    Preset = 4, -- 1 Radio Mode, 2 Warm Tape, 3 Original, 4 Por vehículo, 5 Stereo
    ZombieAttraction = true, -- false desactiva el ruido adicional de los CD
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

## Low CPU audio / Audio ligero

The five built-in tracks use 16-bit PCM WAV to reduce first-play pauses. Both modules together need about 800 MiB installed. Third-party OGG packs can still pause on first play. Update the server and clients together and keep the same pack order so an FM handover preserves the remaining shuffled tracks.

Las cinco demos usan WAV PCM de 16 bits para reducir las pausas de la primera reproducción. Ambos módulos ocupan unos 800 MiB instalados. Los packs externos en OGG aún pueden provocar pausas. Actualiza el servidor y los clientes juntos y conserva el orden de los packs para mantener la cola aleatoria durante el relevo de FM.

**Enabled by default.** One layer per source keeps distance and isolation
while fixing the filter at track start and disabling FM crossfades. Disable
**Sandbox → Radio Magic → Low CPU audio** for full mixing. Zombie attraction
is independent. Existing explicit values take precedence.

**Activo por defecto.** Cada fuente usa una capa. Se conservan la distancia
y el aislamiento. El filtro se elige al inicio de la pista y se desactivan
los fundidos de FM. Para recuperar la mezcla completa desmarca **Sandbox →
Radio Magic → Audio ligero**. La atracción de zombis se configura por separado.

### Dedicated server / Servidor dedicado

Stop the server and back up the active profile's `<name>_SandboxVars.lua`.
On GPORTAL use FTP and look for `world_SandboxVars.lua`. Inside `SandboxVars`,
edit only `LowCPU` in the existing `RadioMagic` table. If absent, add the
following section before the final brace, with a comma after the previous
entry. Save and restart. Use matching mod versions on all clients.

Detén el servidor y respalda el archivo `<nombre>_SandboxVars.lua` del perfil
activo. En [GPORTAL](https://www.g-portal.com/wiki/en/how-do-i-activate-the-in-game-map-on-my-project-zomboid-server/)
usa FTP y busca `world_SandboxVars.lua`. Dentro de `SandboxVars`, si ya existe
`RadioMagic`, cambia solo `LowCPU`. Si falta la sección, añade este bloque antes
de la última llave y comprueba que la entrada anterior termine en coma.

```lua
RadioMagic = {
    LowCPU = true,
},
```

`true` = lightweight / ligero. `false` = full mix / mezcla completa.
Guarda, reinicia y comprueba que todos usen la misma versión. Un valor
explícito previo se conserva. No hay mediciones de CPU con usuarios reales.
