import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Download, History, Settings, AlertTriangle } from "lucide-react";
import { QueueTab } from "./components/QueueTab";
import { HistoryTab } from "./components/HistoryTab";
import { SettingsTab } from "./components/SettingsTab";
import { AppSettings, BinaryStatus, DownloadItem, ProgressPayload } from "./types";

type Tab = "queue" | "history" | "settings";

export default function App() {
  const [tab, setTab] = useState<Tab>("queue");
  const [queue, setQueue] = useState<DownloadItem[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [binaries, setBinaries] = useState<BinaryStatus>({
    ytdlpInstalled: true,
    ffmpegInstalled: true,
  });

  const refreshQueue = useCallback(async () => {
    const q = await invoke<DownloadItem[]>("get_queue");
    setQueue(q);
  }, []);

  useEffect(() => {
    refreshQueue();
    invoke<AppSettings>("get_settings").then(setSettings);
    invoke<BinaryStatus>("get_binary_status").then(setBinaries);

    const unlistenPromise = listen<ProgressPayload>("download-progress", (event) => {
      const p = event.payload;
      setQueue((prev) =>
        prev.map((item) =>
          item.id === p.id
            ? {
                ...item,
                status: p.status,
                progress: p.progress,
                speed: p.speed,
                eta: p.eta,
                title: p.title ?? item.title,
                outputPath: p.outputPath ?? item.outputPath,
                error: p.error ?? item.error,
              }
            : item
        )
      );
    });

    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, [refreshQueue]);

  const handleSaveSettings = async (next: AppSettings) => {
    await invoke("update_settings", { settings: next });
    setSettings(next);
  };

  const activeCount = queue.filter((q) =>
    ["queued", "downloading", "processing"].includes(q.status)
  ).length;
  const missingDeps = !binaries.ytdlpInstalled || !binaries.ffmpegInstalled;

  return (
    <div className="h-screen flex flex-col bg-zinc-950 text-zinc-100 select-none">
      {/* Header & Tabs */}
      <header className="border-b border-zinc-800/80 px-5 py-3 flex items-center justify-between bg-zinc-950/90">
        <div className="flex items-center gap-2.5">
          <div className="w-7 h-7 rounded-lg bg-emerald-600/20 border border-emerald-500/30 flex items-center justify-center text-emerald-400">
            <Download className="w-4 h-4" />
          </div>
          <span className="font-semibold text-sm tracking-tight">EasyDownloader v2</span>
        </div>

        <nav className="flex items-center gap-1 bg-zinc-900 p-1 rounded-lg border border-zinc-800">
          <button
            onClick={() => setTab("queue")}
            className={`px-3 py-1.5 rounded-md text-xs font-medium flex items-center gap-1.5 transition-colors ${
              tab === "queue"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Download className="w-3.5 h-3.5" />
            Cola
            {activeCount > 0 && (
              <span className="px-1.5 py-0.2 rounded-full bg-emerald-500/20 text-emerald-400 text-[10px]">
                {activeCount}
              </span>
            )}
          </button>

          <button
            onClick={() => setTab("history")}
            className={`px-3 py-1.5 rounded-md text-xs font-medium flex items-center gap-1.5 transition-colors ${
              tab === "history"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <History className="w-3.5 h-3.5" />
            Historial
          </button>

          <button
            onClick={() => setTab("settings")}
            className={`px-3 py-1.5 rounded-md text-xs font-medium flex items-center gap-1.5 transition-colors ${
              tab === "settings"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Settings className="w-3.5 h-3.5" />
            Ajustes
          </button>
        </nav>
      </header>

      {/* Missing binaries banner */}
      {missingDeps && (
        <div className="bg-amber-500/10 border-b border-amber-500/20 px-5 py-2 flex items-center justify-between text-xs text-amber-300">
          <span className="flex items-center gap-2">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            Faltan binarios necesarios ({!binaries.ytdlpInstalled ? "yt-dlp" : ""}
            {!binaries.ytdlpInstalled && !binaries.ffmpegInstalled ? " y " : ""}
            {!binaries.ffmpegInstalled ? "ffmpeg" : ""}) para descargar y convertir.
          </span>
          <button
            onClick={() => setTab("settings")}
            className="underline font-medium hover:text-amber-200"
          >
            Ir a Ajustes para instalar
          </button>
        </div>
      )}

      {/* Main Content */}
      <main className="flex-1 overflow-hidden p-5">
        {tab === "queue" && (
          <QueueTab
            queue={queue}
            defaultPreset={settings?.defaultPreset ?? "music_mp3"}
            onRefresh={refreshQueue}
          />
        )}
        {tab === "history" && (
          <HistoryTab
            onReEnqueue={() => {
              refreshQueue();
              setTab("queue");
            }}
          />
        )}
        {tab === "settings" && settings && (
          <SettingsTab
            settings={settings}
            binaries={binaries}
            onSave={handleSaveSettings}
            onBinariesUpdated={setBinaries}
          />
        )}
      </main>
    </div>
  );
}
