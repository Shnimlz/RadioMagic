# Radio Magic · Broadcasting

Project Zomboid 42.23 · Multiplayer test build · `RadioMagicBroadcasting`

[Steam Workshop · 3858417058](https://steamcommunity.com/sharedfiles/filedetails/?id=3858417058) · [English](#english) · [Español](#español)

## English

**Only the server grants airtime.** One player can host one frequency. A second request gets a busy signal. This add-on runs in multiplayer, including hosted co-op. It works independently of Radio Magic, music packs and A-Life. A server distributes the same mod to its clients. It does nothing in single-player.

### Choose one ZIP

| Package | What listeners get |
| --- | --- |
| `RadioMagicBroadcasting-42.23.zip` | Lua controls and reservations. Voice sounds like the base game. Other native radio transmissions can still be heard. |
| `RadioMagicBroadcasting-42.23-DSP.zip` | The same server logic plus an optional [ZombieBuddy](https://steamcommunity.com/sharedfiles/filedetails/?id=3619862853) receiver. Each listener who loads it gets the radio effect and hears only the assigned speaker over that station. |

Both ZIPs use the same mod ID. Install one. The server uses Lua in both. The DSP build adds a client JAR. Each listener needs a working ZombieBuddy installation and approval for that JAR to use the effect. Without it they get the Lua behavior. The button tooltip indicates which receiver is available. Java integrations are version-sensitive. Test after a game or loader update.

### Start a station

1. Install the same `mods/RadioMagicBroadcasting` directory on the server and clients under their Zomboid data directory. Add `RadioMagicBroadcasting` to the server's `Mods` list. Set `VoiceEnable=true` and restart. For the DSP build on Steam, add `3858417058` to `WorkshopItems` instead of installing a second copy.
2. Equip or place a Premium Technologies HAM (`Base.HamRadio1`) or Makeshift HAM (`Base.HamRadioMakeShift`). A dropped HAM with its matching item also works. Stay on its floor within four tiles. The military HAM cannot claim a station.
3. Turn the radio on. Pick a free frequency in 0.2 MHz steps. Try **95.2 MHz** if available. Use 88–108 MHz for ordinary FM listeners. The host radio also supports other bands. The game’s named stations and **99.4 MHz** are protected.
4. Unmute the radio yourself and press **Go live**. Wait for **ON AIR**, then use the game's voice chat. Push-to-talk is recommended. Only the primary local player can host on a split-screen client.
5. Listeners tune a powered receiver to the same frequency and raise its volume. The game controls reception, range, proximity chat and player mutes. A station label shows server occupancy, even if the host is out of range.
6. **Mute & stop** mutes that radio and ends the turn. Muting, switching off, retuning, walking away, losing the device, dying or disconnecting also ends it. Closing the panel alone keeps the station active if the radio is still usable.

### Staff and limits

The built-in admin role can **Reserve** a tuned frequency without opening the microphone. Any admin may use the reserved channel, one speaker at a time. End the broadcast before **Release**. Reservations survive normal world saves and restarts. Live speakers never persist. A reservation cannot interrupt an existing show.

- A claim is a server rule for this add-on. It does not make a private or encrypted channel. The optional receiver filters playback locally. It cannot stop a different client from sending base-game VOIP, and proximity chat still works.
- An unmuted two-way radio can already carry native voice before you claim airtime. Keep the radio muted when idle. This mod never activates the microphone, records voices, sends audio to an external service or creates another voice stream.
- No voice conversion to a different person, DJ automation, song library, global relay or change to Radio Magic's CD and music processing. The effect uses a speech band filter, compression and a soft ceiling.
- The server checks active stations once per second. Clients get one initial list and then changes. Idle listeners send no periodic requests after sync. The audio effect runs on receiving clients.

## Español

**El servidor asigna cada frecuencia a un solo locutor.** Cada jugador puede tener una emisión activa. Si dos jugadores solicitan la misma frecuencia, el segundo recibe el aviso de canal ocupado. Funciona en multijugador, incluido el cooperativo alojado. Es independiente de Radio Magic, los álbumes y A-Life. Los clientes usan el mismo mod que el servidor. En solitario queda inactivo.

### Elige un ZIP

| Paquete | Qué reciben los oyentes |
| --- | --- |
| `RadioMagicBroadcasting-42.23.zip` | Controles y reservas en Lua. Se escucha la voz normal del juego y pueden oírse otros transmisores nativos. |
| `RadioMagicBroadcasting-42.23-DSP.zip` | La misma lógica del servidor y un receptor opcional de [ZombieBuddy](https://steamcommunity.com/sharedfiles/filedetails/?id=3619862853). Quien lo carga escucha el efecto de radio y solo al locutor autorizado por esa emisora. |

Ambos paquetes tienen el mismo ID. Instala uno. El servidor usa Lua en los dos. Para el efecto, cada oyente necesita instalar ZombieBuddy y aprobar el JAR del cliente. Si no lo carga, conserva el comportamiento de Lua. El botón de emisión indica el receptor disponible al pasar el cursor. Prueba la compatibilidad después de actualizar el juego o ZombieBuddy.

### Cómo emitir

1. Copia la misma carpeta `mods/RadioMagicBroadcasting` en el directorio de datos de Zomboid del servidor y de los clientes. Agrega `RadioMagicBroadcasting` a la lista `Mods`, configura `VoiceEnable=true` y reinicia el servidor. Para usar la versión con DSP de Steam, añade `3858417058` a `WorkshopItems` y evita instalar otra copia local.
2. Equipa o coloca una radioaficionada Premium Technologies (`Base.HamRadio1`) o improvisada (`Base.HamRadioMakeShift`). También sirve en el suelo si conserva el objeto asociado. Mantente en la misma planta y a un máximo de cuatro casillas. La militar no puede crear una emisora.
3. Enciende la radio. Busca una frecuencia libre en pasos de 0,2 MHz. Prueba **95.2 MHz** si está disponible. Para que se escuche en radios FM normales, usa 88–108 MHz. Las HAM admiten otras bandas. Las emisoras registradas por el juego y el **99.4 MHz** están protegidos.
4. Activa tú mismo el micrófono de la radio y pulsa **Emitir**. Espera a ver **AL AIRE** y habla con el chat de voz del juego. Conviene usar pulsar para hablar. En pantalla dividida solo puede emitir el jugador local principal.
5. El oyente necesita un receptor encendido, con volumen y en la misma frecuencia. El juego controla el alcance, la voz de proximidad y los silencios. Ver una emisora en vivo indica ocupación, incluso fuera de alcance.
6. **Silenciar y finalizar** silencia esa radio y termina el turno. También se libera al silenciarla, apagarla, resintonizarla, alejarte, perder el aparato, morir o desconectarte. Cerrar el panel permite seguir emitiendo si la radio sigue disponible.

### Administración y límites

El rol de administrador del juego puede **Reservar** una frecuencia sintonizada con el micrófono en silencio. La reserva es compartida entre administradores, con un solo locutor por turno. Para **Liberar** la frecuencia hay que terminar la emisión. El mundo guarda las reservas y las recupera al reiniciar. Los turnos en vivo son temporales. Nadie puede quitarle la frecuencia a un locutor activo.

- La exclusividad del turno pertenece al complemento. El canal sigue siendo público. El receptor filtra la reproducción localmente. Un cliente distinto aún puede transmitir mediante la voz nativa. La conversación por proximidad sigue disponible.
- Una radio bidireccional con el micrófono habilitado ya puede transmitir antes de pedir turno. Silénciala cuando termines. El complemento nunca abre el micrófono, graba la voz, envía audio a servicios externos ni crea una segunda transmisión.
- El efecto recorta graves y agudos, comprime la voz y limita los picos. Conserva la identidad del hablante. No incluye DJ automático, álbumes ni retransmisión global. Los CD y la música de Radio Magic conservan su procesamiento.
- El servidor comprueba las emisiones activas una vez por segundo. Al entrar se recibe una lista y después solo los cambios. Los oyentes sincronizados no hacen consultas periódicas. Cada receptor procesa su propio audio.

## Verification / Verificación

From the source checkout, run `bash addons/RadioMagicBroadcasting/build.sh` with JDK 25 or newer and a local copy of Project Zomboid 42.23. Use `PZ_DIR` for the folder containing `projectzomboid.jar`, and `ZOMBIEBUDDY_JAR` if the loader is elsewhere. Use `--lua-only` to omit Java receiver tests and packaging. Set `VOICE_PREVIEWS=1` to generate local before/after WAV files from Radio Magic's existing bilingual morning clips with FFmpeg. The samples are excluded from both ZIPs.

Las pruebas automáticas usan Kahlua, el formato de red y las clases de voz del juego con jugadores simulados. Para validar en vivo, coloca dos clientes fuera del alcance de proximidad. Comprueba voz de A a B, intento simultáneo de B, silencio, cambio de locutor y reinicio con reserva. Repite el intento de interferencia con un tercer transmisor. Compara el receptor DSP con el receptor de Lua.

Automated tests use the game's Kahlua, network format and voice classes with simulated players. For live testing, place two clients outside proximity range. Check A to B voice, B's simultaneous claim, mute, handover and a restart with a reservation. Repeat with a third transmitter on the occupied frequency. Compare the DSP and Lua receivers.
