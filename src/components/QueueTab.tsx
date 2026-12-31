import { useState, useRef, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, FolderOpen, RotateCcw, Tag, Trash2, X } from "lucide-react";
import { DownloadItem, Id3Metadata, PRESETS, presetLabel } from "../types";

interface Props {
  queue: DownloadItem[];
  defaultPreset: string;
  onRefresh: () => void;
}

export function QueueTab({ queue, defaultPreset, onRefresh }: Props) {
  const [url, setUrl] = useState("");
  const [preset, setPreset] = useState(defaultPreset || "music_mp3");
  const [showId3, setShowId3] = useState(false);
  const [meta, setMeta] = useState<Id3Metadata>({});
  const [submitting, setSubmitting] = useState(false);
  const [err, setErr] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setPreset(defaultPreset || "music_mp3");
  }, [defaultPreset]);

  // Global Ctrl+V to paste URL quickly when not typing in another input
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const active = document.activeElement;
      if (active && (active.tagName === "INPUT" || active.tagName === "TEXTAREA")) {
        return;
      }
      const text = e.clipboardData?.getData("text")?.trim();
      if (text && /^https?:\/\//i.test(text)) {
        setUrl(text);
        inputRef.current?.focus();
      }
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, []);

  const isAudio = PRESETS.find((p) => p.id === preset)?.isAudio ?? false;

  const handleEnqueue = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = url.trim();
    if (!trimmed) return;
    setSubmitting(true);
    setErr("");
    try {
      const hasMeta =
        isAudio &&
        showId3 &&
        (meta.title?.trim() || meta.artist?.trim() || meta.album?.trim() || meta.year?.trim());
      await invoke("enqueue_url", {
        req: {
          url: trimmed,
          preset,
          metadata: hasMeta ? meta : null,
        },
      });
      setUrl("");
      setMeta({});
      onRefresh();
    } catch (error) {
      setErr(String(error));
    } finally {
      setSubmitting(false);
    }
  };

  const hasFinished = queue.some((q) =>
    ["completed", "failed", "cancelled"].includes(q.status)
  );

  return (
    <div className="flex flex-col gap-4 h-full">
      <form onSubmit={handleEnqueue} className="bg-zinc-900/70 border border-zinc-800 rounded-xl p-3.5 flex flex-col gap-2.5">
        <div className="flex gap-2">
          <input
            ref={inputRef}
            type="text"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            placeholder="Pega una URL o playlist de YouTube, Spotify o ~1700 sitios (Ctrl+V)..."
            className="flex-1 bg-zinc-950 border border-zinc-800 rounded-lg px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-emerald-500"
          />
          <select
            value={preset}
            onChange={(e) => setPreset(e.target.value)}
            className="bg-zinc-950 border border-zinc-800 rounded-lg px-3 py-2 text-sm text-zinc-200 focus:outline-none focus:border-emerald-500"
          >
            {PRESETS.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
          </select>
          <button
            type="submit"
            disabled={submitting || !url.trim()}
            className="bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-sm font-medium px-4 py-2 rounded-lg flex items-center gap-1.5 transition-colors"
          >
            <Download className="w-4 h-4" />
            Descargar
          </button>
        </div>

        <div className="flex items-center justify-between text-xs text-zinc-400">
          {isAudio ? (
            <button
              type="button"
              onClick={() => setShowId3((v) => !v)}
              className="flex items-center gap-1 hover:text-zinc-200 transition-colors"
            >
              <Tag className="w-3.5 h-3.5" />
              {showId3 ? "Ocultar metadatos ID3" : "Editar metadatos ID3 (opcional)"}
            </button>
          ) : (
            <span />
          )}
          {err && <span className="text-rose-400">{err}</span>}
        </div>

        {isAudio && showId3 && (
          <div className="grid grid-cols-4 gap-2 pt-1">
            <input
              type="text"
              placeholder="Título"
              value={meta.title ?? ""}
              onChange={(e) => setMeta({ ...meta, title: e.target.value })}
              className="bg-zinc-950 border border-zinc-800 rounded-md px-2.5 py-1.5 text-xs text-zinc-100 focus:outline-none focus:border-emerald-500"
            />
            <input
              type="text"
              placeholder="Artista"
              value={meta.artist ?? ""}
              onChange={(e) => setMeta({ ...meta, artist: e.target.value })}
              className="bg-zinc-950 border border-zinc-800 rounded-md px-2.5 py-1.5 text-xs text-zinc-100 focus:outline-none focus:border-emerald-500"
            />
            <input
              type="text"
              placeholder="Álbum"
              value={meta.album ?? ""}
              onChange={(e) => setMeta({ ...meta, album: e.target.value })}
              className="bg-zinc-950 border border-zinc-800 rounded-md px-2.5 py-1.5 text-xs text-zinc-100 focus:outline-none focus:border-emerald-500"
            />
            <input
              type="text"
              placeholder="Año"
              value={meta.year ?? ""}
              onChange={(e) => setMeta({ ...meta, year: e.target.value })}
              className="bg-zinc-950 border border-zinc-800 rounded-md px-2.5 py-1.5 text-xs text-zinc-100 focus:outline-none focus:border-emerald-500"
            />
          </div>
        )}
      </form>

      <div className="flex items-center justify-between text-xs text-zinc-400 px-1">
        <span>Cola de descargas ({queue.length})</span>
        {hasFinished && (
          <button
            onClick={() => invoke("clear_finished_queue").then(onRefresh)}
            className="hover:text-zinc-200 transition-colors"
          >
            Limpiar finalizadas
          </button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto space-y-2 pr-1">
        {queue.length === 0 ? (
          <div className="h-44 flex items-center justify-center text-sm text-zinc-500 border border-dashed border-zinc-800 rounded-xl">
            No hay descargas en cola. Pega un enlace arriba para comenzar.
          </div>
        ) : (
          queue.map((item) => (
            <div
              key={item.id}
              className="bg-zinc-900/60 border border-zinc-800/80 rounded-xl p-3 flex flex-col gap-2"
            >
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0 flex-1">
                  <p className="text-sm font-medium text-zinc-100 truncate" title={item.title}>
                    {item.title}
                  </p>
                  <div className="flex items-center gap-2 text-xs text-zinc-400 mt-0.5">
                    <span className="px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-300">
                      {presetLabel(item.preset)}
                    </span>
                    <span className="capitalize">{item.source}</span>
                    {item.status === "downloading" && item.speed && (
                      <span>• {item.speed} {item.eta ? `• ETA ${item.eta}` : ""}</span>
                    )}
                    {item.status === "processing" && <span>• Procesando audio/video...</span>}
                    {item.status === "completed" && <span className="text-emerald-400">• Completado</span>}
                    {item.status === "failed" && (
                      <span className="text-rose-400 truncate" title={item.error}>
                        • Error: {item.error}
                      </span>
                    )}
                    {item.status === "cancelled" && <span className="text-zinc-500">• Cancelado</span>}
                  </div>
                </div>

                <div className="flex items-center gap-1 shrink-0">
                  {item.status === "completed" && item.outputPath && (
                    <button
                      onClick={() => invoke("open_in_explorer", { path: item.outputPath })}
                      title="Abrir carpeta"
                      className="p-1.5 text-zinc-400 hover:text-emerald-400 rounded-lg hover:bg-zinc-800"
                    >
                      <FolderOpen className="w-4 h-4" />
                    </button>
                  )}
                  {(item.status === "failed" || item.status === "cancelled") && (
                    <button
                      onClick={() => invoke("retry_download", { id: item.id }).then(onRefresh)}
                      title="Reintentar"
                      className="p-1.5 text-zinc-400 hover:text-amber-400 rounded-lg hover:bg-zinc-800"
                    >
                      <RotateCcw className="w-4 h-4" />
                    </button>
                  )}
                  {(item.status === "queued" || item.status === "downloading" || item.status === "processing") && (
                    <button
                      onClick={() => invoke("cancel_download", { id: item.id }).then(onRefresh)}
                      title="Cancelar"
                      className="p-1.5 text-zinc-400 hover:text-rose-400 rounded-lg hover:bg-zinc-800"
                    >
                      <X className="w-4 h-4" />
                    </button>
                  )}
                  {(item.status === "completed" || item.status === "failed" || item.status === "cancelled") && (
                    <button
                      onClick={() => invoke("remove_queue_item", { id: item.id }).then(onRefresh)}
                      title="Quitar de la cola"
                      className="p-1.5 text-zinc-400 hover:text-zinc-200 rounded-lg hover:bg-zinc-800"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  )}
                </div>
              </div>

              {(item.status === "downloading" || item.status === "processing") && (
                <div className="w-full bg-zinc-800 h-1.5 rounded-full overflow-hidden">
                  <div
                    className="bg-emerald-500 h-full transition-all duration-150"
                    style={{ width: `${Math.max(2, item.progress)}%` }}
                  />
                </div>
              )}
            </div>
          ))
        )}
      </div>
    </div>
  );
}
