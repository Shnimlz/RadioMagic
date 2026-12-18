# Radio Magic Studio

[![Download Studio for Windows or Linux](https://raw.githubusercontent.com/Shnimlz/RadioMagic/main/artwork/RadioMagic-Studio.png)](https://github.com/Shnimlz/RadioMagic/releases/latest)

## English

Open `RadioMagicStudio.exe` on Windows or make `RadioMagicStudio.AppImage` executable on Linux. Without FUSE, run `./RadioMagicStudio.AppImage --appimage-extract-and-run`. FFmpeg, yt-dlp and Deno are included.

1. Studio opens in English. Choose another language on the welcome screen or in **Settings**, where you can also change the theme and replay the guide.
2. Drop in a cover and audio files, or use **Download** to inspect and import single tracks, full playlists (100+ songs), YouTube Mixes, or chaptered mixes. Playlists and split mixes save into their own subfolder and resume without duplicates if interrupted. FLAC avoids an extra lossy encode (OGG or Opus saves disk space on large batches). Keep your source files when saving a JSON project.
3. Enter an album title, a permanent ID and descriptions in English and Spanish. Track order determines CD numbers. Keep them stable when updating.
4. Check the Workshop folder, then choose **Generate pack** and select private or public. Studio creates a local draft (Build 42.23+ with `versionMin=42.23` and no `versionMax`). If the pack already exists, Studio updates it safely while preserving the Steam Workshop `id`, `tags`, and optionally its existing `workshop.txt` description. Use **Update pack** to upgrade an existing private/public Workshop draft or standalone mod without source FLAC/WAV files (adds `Bass` DSP from `_Clean.ogg`, `reverbFactor`/`reverbMaxRange`, `RadioMagicAudioBytes`, and `versionMin=42.23`). Publish through Project Zomboid.

## Español

En Windows x64 abre `RadioMagicStudio.exe`. En Linux x86-64 da permiso de ejecución a `RadioMagicStudio.AppImage` y ábrelo. Si no tienes FUSE, usa `./RadioMagicStudio.AppImage --appimage-extract-and-run`. Los paquetes incluyen FFmpeg, yt-dlp y Deno. La edición y la generación del pack funcionan sin conexión.

## Primer inicio

Elige Español, Português o English. Puedes avanzar por la guía, volver atrás u omitirla. En **Ajustes** puedes repetirla, elegir uno de los diez temas y cambiar el idioma o la carpeta de descarga. El idioma afecta a la interfaz. El mod sigue usando los campos de descripción en inglés y español.

Studio guarda las preferencias independientemente de los proyectos en `%APPDATA%\RadioMagicStudio\settings.json` o `$XDG_CONFIG_HOME/RadioMagicStudio/settings.json` (normalmente `~/.config/RadioMagicStudio/settings.json`).

## Crear un álbum

1. Arrastra la portada JPG/PNG y el audio local, o usa los botones del editor. Pulsa el título de una pista para editarlo. **Oír** abre el reproductor predeterminado.
2. Para importar desde internet, pulsa **Descargar**, pega un enlace HTTP o HTTPS (canción, playlist de 100+ temas, Mix de YouTube o mix largo con capítulos) y pulsa **Analizar**. Elige formato, carpeta y límite (o división por capítulos). Las playlists y mixes se guardan en su propia subcarpeta con deduplicación por ID para poder reanudar sin duplicados si cancelas o YouTube limita peticiones. Las pistas se añaden al álbum conforme terminan. Usa solo material autorizado. La disponibilidad depende de la fuente y Studio no importa sesiones del navegador.
3. **FLAC** es la opción recomendada como archivo de trabajo porque evita añadir otra pérdida de calidad antes del procesado, aunque ocupa más espacio (para lotes de 100+ pistas, OGG u Opus ahorra varios GB). También puedes elegir WAV, MP3 o M4A (AAC). Las descargas quedan en la carpeta indicada, incluso si quitas una pista del álbum.
4. Completa el título, ID y ambas descripciones. Usa un ID único de 2 a 24 caracteres alfanuméricos ASCII que empiece por letra. Al actualizar conserva el ID y los números de CD. Guarda el proyecto JSON fuera del mod. Contiene rutas y títulos, sin copias de los archivos.
5. Cada pista genera seis capas OGG Vorbis para el mod (`Clean`, `Radio`, `Tape`, `Stereo`, `Bass` y `Far`) con propiedades `reverbFactor`/`reverbMaxRange`. **Optimizado** reduce la frecuencia de `Tape` a 24 kHz y de `Stereo`/`Bass` a 32 kHz. **Clásico** conserva las capas musicales a 48 kHz. Ambos usan `Radio` y `Far` a 16 kHz mono.
6. Comprueba la carpeta y pulsa **Generar pack**. Elige **Generar privado** o **Generar público**. Ambas opciones crean un borrador local `RMAlbum<ID>` con `versionMin=42.23` (sin `versionMax`) y la visibilidad correspondiente en `workshop.txt`. Studio no sube archivos a Steam. Para publicar usa Project Zomboid. Activa RadioMagic antes del álbum.
7. Si `RMAlbum<ID>` ya existe, Studio permite actualizarlo atómicamente conservando el `id` de Workshop, `tags` y opcionalmente el texto actual de `workshop.txt`. También puedes pulsar **Actualizar pack** en la vista principal para actualizar un borrador privado/público o un mod local sin los FLAC/WAV originales (sintetiza `_Bass.ogg` desde `_Clean.ogg`, añade `reverbFactor`/`reverbMaxRange`, regenera `RadioMagicAudioBytes` y normaliza `mod.info` a `42.23+`; en packs legados de 10 capas conserva los clips `*Cabin`/`*Far` existentes). Reserva espacio para el audio temporal y la salida.

### Detección de carpetas

Ajustes muestra por separado la instalación de Project Zomboid (Steam 108600) y el destino de los borradores. Studio lee las bibliotecas de Steam y comprueba el manifiesto y el directorio del juego. En Windows consulta el registro y las ubicaciones habituales de Steam. La salida predeterminada es `%USERPROFILE%\Zomboid\Workshop`.

En Linux se prioriza `~/Zomboid/Workshop`. Si falta el perfil nativo, se buscan perfiles existentes en Flatpak y Proton. Si todavía no hay perfil, se propone la ruta nativa. Puedes elegir otra carpeta en el editor y volver a la detectada desde Ajustes. Abrir un proyecto conserva su ruta de salida.

## Desarrollo

Desde la raíz ejecuta `git submodule update --init` para obtener el DSP de axAudio. Usa Rust estable. Las acciones de `.github/workflows/studio-release.yml` documentan las dependencias de compilación.

- Linux · Ejecuta `cargo +stable build --manifest-path studio/Cargo.toml --release --locked`. El binario busca FFmpeg, yt-dlp y Deno a su lado o en PATH. Para empaquetar, coloca FFmpeg en `target/native/linux/ffmpeg`, ejecuta `bash studio/fetch-tools.sh linux` y luego `studio/package.sh` con appimagetool disponible.
- Windows · Coloca FFmpeg x64 en `target/native/win32/ffmpeg` (sin extensión) y ejecuta `bash studio/fetch-tools.sh win32` con Git Bash. Compila con el mismo comando de Cargo en Windows con MSVC y Windows SDK. Las herramientas se integran en el EXE y se extraen a un directorio temporal para su uso.
- Pruebas · `cargo +stable test --manifest-path studio/Cargo.toml --locked`. Para la prueba de importación usa una URL de audio de prueba local en `STUDIO_TEST_URL` y añade `-- --include-ignored` al comando. En Linux incluye los ejecutables en PATH.
- Automatización · `--export proyecto.json [--update] [--rewrite-workshop]` toma el campo `visibility` (`private` o `public`). Los proyectos antiguos sin este campo generan borradores privados. `--update` permite actualizar un pack existente preservando `id` y `tags`. `--upgrade <carpeta-pack> [--visibility private|public]` actualiza un pack existente en su sitio (añade `Bass`, reverb, `RadioMagicAudioBytes` y normaliza `versionMin=42.23` sin `versionMax`).

## Componentes

Fuentes [Syne](https://github.com/google/fonts/tree/main/ofl/syne), [IBM Plex Mono](https://github.com/google/fonts/tree/main/ofl/ibmplexmono) y Space Grotesk con SIL OFL. Licencias en `fonts/*-OFL.txt` y `space-grotesk-LICENSE`.

Los paquetes ejecutan [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12), [Deno](https://github.com/denoland/deno/releases/tag/v2.9.9) y FFmpeg como procesos independientes. El script de descarga fija las versiones de yt-dlp y Deno y verifica SHA-256. Para actualizar, revisa los binarios y cambia versión y sumas de ambas plataformas. FFmpeg de las pruebas locales procede de [ffmpeg-static](https://github.com/eugeneware/ffmpeg-static/releases/tag/b6.0). CI usa [BtbN](https://github.com/BtbN/FFmpeg-Builds). Revisa las licencias y el código fuente correspondientes antes de redistribuir.
