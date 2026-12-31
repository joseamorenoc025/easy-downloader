# EasyDownloader v2

Aplicación de escritorio ligera para Windows (**~4 MB** de instalador) para descargar videos, música y playlists desde **YouTube, Spotify y ~1700 sitios**, construida con **Tauri v2 + Rust + React + TypeScript**.

## Descarga

Descarga el instalador para Windows (x64) desde la sección de [Releases](https://github.com/joseamorenoc025/easy-downloader/releases/latest).

> Al ejecutarlo, se instala formalmente en tu PC y crea un acceso directo en el escritorio.

## Características principales

- **Descargas de múltiples fuentes**: YouTube, SoundCloud, Spotify (tracks, playlists y álbumes) y ~1700 sitios compatibles con `yt-dlp`.
- **Carpetas automáticas para playlists**: guarda automáticamente cada playlist en su propia subcarpeta numerada (`01 - Título.ext`), con tolerancia a videos privados o eliminados (`--ignore-errors`).
- **Presets listos para usar**:
  - Música (`MP3 320k`) con portada y metadatos
  - Audio Lossless (`FLAC`) con portada y metadatos
  - Video HD (`MP4 1080p`)
  - Video Ligero (`MP4 720p`)
- **Metadatos ID3 opcionales**: edita título, artista, álbum y año antes de descargar audio.
- **Cola e historial persistentes (SQLite)**: reintentos, cancelación incluso durante el procesado, búsqueda en historial y apertura directa del archivo seleccionado en el Explorador (`/select,`).
- **Motor gestionado desde la app**: detecta e instala automáticamente `yt-dlp.exe` y `ffmpeg.exe`, e incluye botón para **actualizar `yt-dlp`** sin salir de Ajustes.
- **Cookies de YouTube (opcional)**: soporte para archivo Netscape `.txt` para contenido autenticado.
- **Ligera y cómoda**: bandeja del sistema (System Tray), instancia única y soporte de modo portable (`--portable` o archivo `portable.flag`).

## Desarrollo

Requisitos: [Node.js](https://nodejs.org/) y [Rust](https://www.rust-lang.org/).

```bash
npm install
npx tauri dev
```

Para generar el instalador NSIS de Windows:

```bash
npx tauri build --bundles nsis
```

El instalador se genera en `src-tauri/target/release/bundle/nsis/`.

## Notas

- Las playlists públicas de Spotify se leen mediante el endpoint público `/embed/` (Spotify suele devolver hasta ~100 pistas por bloque sin credenciales de API).
- Las descargas de audio de Spotify se resuelven automáticamente buscando la mejor coincidencia oficial en YouTube.

## Licencia

Uso personal y educativo.
