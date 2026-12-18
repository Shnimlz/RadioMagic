# Radio Magic · Album Kit · Project Zomboid 42.23

[English](#english) · [Español](#español) · [GitHub Releases](https://github.com/Shnimlz/RadioMagic/releases/latest)

## English

Add songs to **99.4 FM** and collectible CD loot without replacing the five demos. Each pack is a separate mod that requires Radio Magic. Only the creator needs the kit.

### 1. Try the included song

Download **RadioMagic-AlbumKit-Linux.tar.gz** from Releases. Use Linux x86-64, Bash, Node.js 22+ and FFmpeg with libvorbis. The kit includes the DSP renderer. Open a terminal in the download directory.

```bash
tar -xzf RadioMagic-AlbumKit-Linux.tar.gz
cd AlbumKit
node tools/album.mjs albums/example/album.json albums/example/music ./test-output
```

Expect **test-output/RMAlbumNightDemo**. This is a local test. Nothing is uploaded. Continue from inside **AlbumKit**.

### 2. Prepare your songs

```bash
mkdir -p albums/Coast93/music
cp albums/example/album.json albums/Coast93/album.json
cp albums/example/cover.png albums/Coast93/cover.png
```

Replace the placeholder cover with your own square PNG. Copy two songs into the empty music folder. This example uses the following layout.

```text
albums/Coast93/
├── album.json
├── cover.png
└── music/
    ├── 001 - Sunrise.flac
    └── 002 - Back Home.mp3
```

Use three digits, a space, a hyphen, a space and a title. Supported formats include FLAC, WAV, OGG, MP3, M4A, Opus and WebM. Keep the files directly inside music.

### 3. Edit albums/Coast93/album.json

```json
{
  "id": "Coast93",
  "title": "Coast Radio",
  "description": {
    "EN": "Two songs for a coastal drive.",
    "ES": "Dos canciones para conducir por la costa."
  },
  "count": 2,
  "translations": {
    "001": {
      "ES": "Amanecer",
      "EN": "Sunrise"
    }
  }
}
```

Choose your own unique **id** before sharing. Use 2–24 ASCII letters or digits, beginning with a letter. The id determines the generated folder name. Set **count** to the number of songs and fill in both descriptions. **translations** is optional. Here, track 001 displays as Amanecer in Spanish and 002 keeps Back Home in both languages.

### 4. Build and test

```bash
node tools/album.mjs albums/Coast93/album.json albums/Coast93/music "$HOME/Zomboid/Workshop"
```

Look for **~/Zomboid/Workshop/RMAlbumCoast93**. It contains workshop.txt, preview.png and Contents. Each song produces one CD and six OGG files (`Clean`, `Radio` 16 kHz mono, `Tape` 24 kHz, `Stereo` and `Bass` 32 kHz and shared `Far` 16 kHz mono). Set `RM_PROFILE=full` if you want 48 kHz stereo for `Clean`/`Tape`/`Stereo`/`Bass`. For a first local test, copy only the generated mod.

```bash
pack="$HOME/Zomboid/Workshop/RMAlbumCoast93"
mkdir -p "$HOME/Zomboid/mods"
cp -Rn "$pack/Contents/mods/RMAlbumCoast93" "$HOME/Zomboid/mods/"
```

Enable Radio Magic, then **Radio Magic - Coast Radio**. Analog Acoustics is optional. Restart PZ. In Debug → Items List search for **Radio Magic CD** or **Base.RMTape_Coast93001**, then insert the CD in a deck. Tune a powered radio to 99.4 FM to hear the expanded playlist. Other songs and Luna may play first.

### 5. Publish or update

Open Workshop in PZ through Steam, select RMAlbumCoast93, check credits and rights for both music and cover, then submit privately. Add Radio Magic as a required item when available. Upload only your pack. Avoid duplicate local and Workshop installs. Multiplayer requires matching versions on every client and the server.

- **Output exists** — use a new output directory such as ./rebuild as the last argument. Keep the original workshop.txt and its Workshop ID. Back up the old package, then replace Contents and preview.png and review the description.
- **Missing or duplicate tracks** — check count, file extensions and repeated numbers. Keep each published number tied to its original song. Eject discs before removing a pack.
- **Invalid album metadata** — check the id, title and both descriptions. Use double quotes and remove trailing commas.

## Español

Añade canciones a **99.4 FM** y CD al botín sin reemplazar las cinco demos. Cada álbum es un mod independiente que requiere Radio Magic. Solo quien crea el álbum necesita el kit.

### 1. Prueba el ejemplo incluido

Descarga **RadioMagic-AlbumKit-Linux.tar.gz** desde Releases. Usa Linux x86-64, Bash, Node.js 22 o superior y FFmpeg con libvorbis. El kit incluye el procesador DSP. Abre una terminal en la carpeta de descargas.

```bash
tar -xzf RadioMagic-AlbumKit-Linux.tar.gz
cd AlbumKit
node tools/album.mjs albums/example/album.json albums/example/music ./test-output
```

Debe aparecer **test-output/RMAlbumNightDemo**. La prueba es local y no sube nada a Steam. Ejecuta los siguientes pasos dentro de **AlbumKit**.

### 2. Prepara tus canciones

```bash
mkdir -p albums/Coast93/music
cp albums/example/album.json albums/Coast93/album.json
cp albums/example/cover.png albums/Coast93/cover.png
```

Sustituye la portada de ejemplo por tu propio PNG cuadrado. Copia dos canciones a la carpeta music vacía. Así queda este ejemplo.

```text
albums/Coast93/
├── album.json
├── cover.png
└── music/
    ├── 001 - Sunrise.flac
    └── 002 - Back Home.mp3
```

Usa tres dígitos, espacio, guion, espacio y título. Se admiten FLAC, WAV, OGG, MP3, M4A, Opus y WebM. Coloca los archivos directamente en music.

### 3. Edita albums/Coast93/album.json

```json
{
  "id": "Coast93",
  "title": "Coast Radio",
  "description": {
    "EN": "Two songs for a coastal drive.",
    "ES": "Dos canciones para conducir por la costa."
  },
  "count": 2,
  "translations": {
    "001": {
      "ES": "Amanecer",
      "EN": "Sunrise"
    }
  }
}
```

Elige un **id** único antes de compartir el álbum. Usa de 2 a 24 letras ASCII o dígitos y empieza con una letra. El id determina el nombre de la carpeta generada. Ajusta **count** al total de canciones y completa las dos descripciones. **translations** es opcional. La pista 001 aparecerá como Amanecer en español y la 002 conservará Back Home en ambos idiomas.

### 4. Genera y prueba el álbum

```bash
node tools/album.mjs albums/Coast93/album.json albums/Coast93/music "$HOME/Zomboid/Workshop"
```

Busca **~/Zomboid/Workshop/RMAlbumCoast93**. Contiene workshop.txt, preview.png y Contents. Cada canción produce un CD y seis archivos OGG (`Clean`, `Radio` 16 kHz mono, `Tape` 24 kHz, `Stereo` y `Bass` 32 kHz y `Far` compartido 16 kHz mono). Usa `RM_PROFILE=full` si quieres 48 kHz estéreo para `Clean`/`Tape`/`Stereo`/`Bass`. Para la primera prueba local copia solo el mod generado.

```bash
pack="$HOME/Zomboid/Workshop/RMAlbumCoast93"
mkdir -p "$HOME/Zomboid/mods"
cp -Rn "$pack/Contents/mods/RMAlbumCoast93" "$HOME/Zomboid/mods/"
```

Activa Radio Magic y luego **Radio Magic - Coast Radio**. Analog Acoustics es opcional. Reinicia PZ. En Debug → Items List busca **Radio Magic CD** o **Base.RMTape_Coast93001** e inserta el CD en un reproductor. Sintoniza 99.4 FM para escuchar la lista ampliada. Puede que primero escuches otros temas o a Luna.

### 5. Publica o actualiza

Abre PZ desde Steam, entra en Workshop y selecciona RMAlbumCoast93. Revisa los créditos y permisos de música y portada y envía la primera versión como privada. Añade Radio Magic como requisito cuando esté disponible. Sube solo tu álbum. Evita activar juntas las copias local y de Workshop. En multijugador, servidor y clientes necesitan las mismas versiones.

- **Destino existente** — usa una carpeta nueva como ./rebuild en el último argumento. Conserva el workshop.txt original con su ID de Workshop. Respalda el paquete anterior, sustituye Contents y preview.png y revisa la descripción.
- **Faltan temas o hay duplicados** — revisa count, extensiones y números repetidos. Conserva el número de cada canción publicada. Expulsa los discos antes de retirar el pack.
- **Metadatos inválidos** — revisa id, título y ambas descripciones. Usa comillas dobles y elimina las comas finales.
