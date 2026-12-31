import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FolderOpen, RotateCcw, Search, Trash2 } from "lucide-react";
import { HistoryItem, PRESETS, presetLabel } from "../types";

interface Props {
  onReEnqueue: () => void;
}

export function HistoryTab({ onReEnqueue }: Props) {
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState("all");

  const load = useCallback(async () => {
    const res = await invoke<HistoryItem[]>("search_history", {
      query,
      presetFilter: filter,
    });
    setItems(res);
  }, [query, filter]);

  useEffect(() => {
    load();
  }, [load]);

  const formatDate = (ts: number) => {
    return new Date(ts * 1000).toLocaleString("es-ES", {
      day: "2-digit",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
    });
  };

  return (
    <div className="flex flex-col gap-3 h-full">
      <div className="flex gap-2">
        <div className="relative flex-1">
          <Search className="w-4 h-4 text-zinc-500 absolute left-3 top-2.5" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Buscar en el historial..."
            className="w-full bg-zinc-900 border border-zinc-800 rounded-lg pl-9 pr-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-emerald-500"
          />
        </div>
        <select
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          className="bg-zinc-900 border border-zinc-800 rounded-lg px-3 py-2 text-sm text-zinc-200 focus:outline-none focus:border-emerald-500"
        >
          <option value="all">Todos</option>
          {PRESETS.map((p) => (
            <option key={p.id} value={p.id}>
              {p.label}
            </option>
          ))}
        </select>
        {items.length > 0 && (
          <button
            onClick={() => invoke("clear_history").then(load)}
            className="px-3 py-2 text-xs text-zinc-400 hover:text-rose-400 bg-zinc-900 border border-zinc-800 rounded-lg transition-colors"
          >
            Vaciar
          </button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto space-y-2 pr-1">
        {items.length === 0 ? (
          <div className="h-44 flex items-center justify-center text-sm text-zinc-500 border border-dashed border-zinc-800 rounded-xl">
            No hay descargas registradas en el historial.
          </div>
        ) : (
          items.map((item) => (
            <div
              key={item.id}
              className="bg-zinc-900/60 border border-zinc-800/80 rounded-xl p-3 flex items-center justify-between gap-3"
            >
              <div className="min-w-0 flex-1">
                <p className="text-sm font-medium text-zinc-100 truncate">{item.title}</p>
                <div className="flex items-center gap-2 text-xs text-zinc-400 mt-0.5">
                  <span className="px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-300">
                    {presetLabel(item.preset)}
                  </span>
                  <span>{formatDate(item.completedAt)}</span>
                </div>
              </div>
              <div className="flex items-center gap-1 shrink-0">
                <button
                  onClick={() => invoke("open_in_explorer", { path: item.outputPath })}
                  title="Abrir carpeta"
                  className="p-1.5 text-zinc-400 hover:text-emerald-400 rounded-lg hover:bg-zinc-800"
                >
                  <FolderOpen className="w-4 h-4" />
                </button>
                <button
                  onClick={() =>
                    invoke("enqueue_url", {
                      req: { url: item.url, preset: item.preset, metadata: null },
                    }).then(onReEnqueue)
                  }
                  title="Volver a descargar"
                  className="p-1.5 text-zinc-400 hover:text-amber-400 rounded-lg hover:bg-zinc-800"
                >
                  <RotateCcw className="w-4 h-4" />
                </button>
                <button
                  onClick={() => invoke("delete_history_item", { id: item.id }).then(load)}
                  title="Eliminar"
                  className="p-1.5 text-zinc-400 hover:text-rose-400 rounded-lg hover:bg-zinc-800"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
