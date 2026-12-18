# Radio Magic Studio 0.3 · Escritorio

Windows x64: abre RadioMagicStudio.exe. Linux x86-64: concede permiso de ejecución y abre RadioMagicStudio.AppImage. En equipos sin FUSE usa `./RadioMagicStudio.AppImage --appimage-extract-and-run`. Usa una ventana nativa con aceleración gráfica. No requiere navegador, Node.js ni instalaciones de FFmpeg.

1. Añade la portada PNG/JPG y las canciones desde el explorador o arrastrando archivos. Oír abre el reproductor predeterminado.
2. Completa los datos. Usa un ID único y conserva los números de los CD ya publicados. Guarda el proyecto JSON fuera del mod. Contiene rutas y títulos, sin copias de tus archivos originales.
3. Optimizado usa Vorbis Q2 y 16–48 kHz con las capas lejanas en mono. Clásico usa Q5 y 48 kHz estéreo. Comprueba FMOD en partida. Las voces de Luna son parte del mod base.
4. Generar crea un borrador privado en Zomboid/Workshop/RMAlbum<ID> bajo tu perfil o en la carpeta elegida. No sobrescribe álbumes. Para actualizar exporta en otra carpeta y conserva el workshop.txt original con su ID. Activa RadioMagic antes del álbum. RadioMagicAnalog es opcional.
5. Conserva espacio libre para el audio temporal y la salida. Publica solo material autorizado.

## Desarrollo

La app usa GPUI y rfd. Ejecuta `git submodule update --init` desde la raíz para obtener el DSP de axAudio. En studio usa `cargo +stable build --release --locked`. Para Windows añade FFmpeg x64 en `target/native/win32/ffmpeg` desde la raíz. En Linux usa `studio/package.sh` con appimagetool y FFmpeg en `target/native/linux/ffmpeg`. Para automatizar usa `--export proyecto.json`.

From the repository root run `git submodule update --init`, then `cargo +stable build --manifest-path studio/Cargo.toml --release --locked`. Windows builds need FFmpeg x64 at `target/native/win32/ffmpeg`. Linux packaging uses appimagetool and `target/native/linux/ffmpeg`.

Incluye Space Grotesk (SIL OFL, véase space-grotesk-LICENSE) y ejecuta FFmpeg como proceso separado. Los binarios de prueba de FFmpeg se obtuvieron de https://github.com/eugeneware/ffmpeg-static/releases/tag/b6.0 y conservan sus licencias. Revisar licencias y código fuente correspondiente antes de redistribuir estos binarios.
