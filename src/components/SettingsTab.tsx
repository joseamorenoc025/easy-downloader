import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, Download, Folder, AlertTriangle, RefreshCw } from "lucide-react";
import { AppSettings, BinaryStatus, PRESETS } from "../types";

interface Props {
  settings: AppSettings;
  binaries: BinaryStatus;
  onSave: (s: AppSettings) => Promise<void>;
  onBinariesUpdated: (b: BinaryStatus) => void;
}

export function SettingsTab({ settings, binaries, onSave, onBinariesUpdated }: Props) {
  const [form, setForm] = useState<AppSettings>(settings);
  const [installing, setInstalling] = useState(false);
  const [updatingYtdlp, setUpdatingYtdlp] = useState(false);
  const [updateMsg, setUpdateMsg] = useState("");
  const [savedMsg, setSavedMsg] = useState("");
  const [binError, setBinError] = useState("");

  const pickFolder = async () => {
    const selected = await open({ directory: true, defaultPath: form.downloadDir });
    if (typeof selected === "string") {
      const next = { ...form, downloadDir: selected };
      setForm(next);
      await onSave(next);
      setSavedMsg("Guardado");
      setTimeout(() => setSavedMsg(""), 1500);
    }
  };

  const pickCookies = async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "Cookies Netscape", extensions: ["txt"] }],
    });
    if (typeof selected === "string") {
      const next = { ...form, cookiesPath: selected };
      setForm(next);
      await onSave(next);
      setSavedMsg("Guardado");
      setTimeout(() => setSavedMsg(""), 1500);
    }
  };

  const updateField = async <K extends keyof AppSettings>(key: K, val: AppSettings[K]) => {
    const next = { ...form, [key]: val };
    setForm(next);
    await onSave(next);
    setSavedMsg("Guardado");
    setTimeout(() => setSavedMsg(""), 1500);
  };

  const handleInstallBinaries = async () => {
    setInstalling(true);
    setBinError("");
    setUpdateMsg("");
    try {
      const status = await invoke<BinaryStatus>("install_binaries");
      onBinariesUpdated(status);
    } catch (e) {
      setBinError(String(e));
    } finally {
      setInstalling(false);
    }
  };

  const handleUpdateYtdlp = async () => {
    setUpdatingYtdlp(true);
    setBinError("");
    setUpdateMsg("");
    try {
      const msg = await invoke<string>("update_ytdlp");
      setUpdateMsg(msg);
    } catch (e) {
      setBinError(String(e));
    } finally {
      setUpdatingYtdlp(false);
    }
  };

  return (
    <div className="space-y-4 overflow-y-auto pr-1 h-full">
      <div className="bg-zinc-900/60 border border-zinc-800 rounded-xl p-4 space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold text-zinc-100">General</h2>
          <div className="flex items-center gap-2">
            {settings.isPortable && (
              <span className="text-xs px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                Modo Portable activo
              </span>
            )}
            {savedMsg && <span className="text-xs text-emerald-400">{savedMsg}</span>}
          </div>
        </div>

        <div className="space-y-1.5">
          <label className="text-xs text-zinc-400">Carpeta de descargas</label>
          <div className="flex gap-2">
            <input
              type="text"
              readOnly
              value={form.downloadDir}
              className="flex-1 bg-zinc-950 border border-zinc-800 rounded-lg px-3 py-2 text-sm text-zinc-300"
            />
            <button
              type="button"
              onClick={pickFolder}
              className="px-3 py-2 bg-zinc-800 hover:bg-zinc-700 text-zinc-100 rounded-lg text-sm flex items-center gap-1.5"
            >
              <Folder className="w-4 h-4" />
              Cambiar
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label className="text-xs text-zinc-400">Preset por defecto</label>
            <select
              value={form.defaultPreset}
              onChange={(e) => updateField("defaultPreset", e.target.value)}
              className="w-full bg-zinc-950 border border-zinc-800 rounded-lg px-3 py-2 text-sm text-zinc-200"
            >
              {PRESETS.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs text-zinc-400">Descargas simultáneas (1–5)</label>
            <input
              type="number"
              min={1}
              max={5}
              value={form.maxConcurrent}
              onChange={(e) => updateField("maxConcurrent", Number(e.target.value) || 3)}
              className="w-full bg-zinc-950 border border-zinc-800 rounded-lg px-3 py-2 text-sm text-zinc-200"
            />
          </div>
        </div>

        <div className="space-y-1.5">
          <label className="text-xs text-zinc-400">Archivo de cookies Netscape (opcional, para YouTube autenticado)</label>
          <div className="flex gap-2">
            <input
              type="text"
              readOnly
              placeholder="Ninguno seleccionado"
              value={form.cookiesPath}
              className="flex-1 bg-zinc-950 border border-zinc-800 rounded-lg px-3 py-2 text-sm text-zinc-300"
            />
            <button
              type="button"
              onClick={pickCookies}
              className="px-3 py-2 bg-zinc-800 hover:bg-zinc-700 text-zinc-100 rounded-lg text-sm"
            >
              Elegir .txt
            </button>
            {form.cookiesPath && (
              <button
                type="button"
                onClick={() => updateField("cookiesPath", "")}
                className="px-3 py-2 bg-zinc-800 hover:bg-rose-900/40 text-zinc-300 rounded-lg text-sm"
              >
                Quitar
              </button>
            )}
          </div>
        </div>

        <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer pt-1">
          <input
            type="checkbox"
            checked={form.playlistSubfolders}
            onChange={(e) => updateField("playlistSubfolders", e.target.checked)}
            className="rounded border-zinc-700 bg-zinc-950 text-emerald-500 focus:ring-0"
          />
          Guardar playlists automáticamente en una carpeta con su nombre
        </label>

        <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer">
          <input
            type="checkbox"
            checked={form.minimizeToTray}
            onChange={(e) => updateField("minimizeToTray", e.target.checked)}
            className="rounded border-zinc-700 bg-zinc-950 text-emerald-500 focus:ring-0"
          />
          Minimizar a la bandeja del sistema (System Tray) al cerrar la ventana
        </label>
      </div>

      <div className="bg-zinc-900/60 border border-zinc-800 rounded-xl p-4 space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold text-zinc-100">Motor de descargas</h2>
            <p className="text-xs text-zinc-400">Binarios nativos requeridos (yt-dlp y ffmpeg)</p>
          </div>
          <div className="flex items-center gap-2">
            {binaries.ytdlpInstalled && (
              <button
                onClick={handleUpdateYtdlp}
                disabled={updatingYtdlp}
                className="bg-zinc-800 hover:bg-zinc-700 disabled:opacity-50 text-zinc-100 text-xs font-medium px-3 py-2 rounded-lg flex items-center gap-1.5"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${updatingYtdlp ? "animate-spin" : ""}`} />
                {updatingYtdlp ? "Actualizando..." : "Actualizar yt-dlp"}
              </button>
            )}
            {(!binaries.ytdlpInstalled || !binaries.ffmpegInstalled) && (
              <button
                onClick={handleInstallBinaries}
                disabled={installing}
                className="bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-xs font-medium px-3 py-2 rounded-lg flex items-center gap-1.5"
              >
                <Download className="w-3.5 h-3.5" />
                {installing ? "Descargando..." : "Instalar faltantes"}
              </button>
            )}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3 text-xs">
          <div className="bg-zinc-950 border border-zinc-800 rounded-lg p-3 flex items-center gap-2.5">
            {binaries.ytdlpInstalled ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            ) : (
              <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
            )}
            <div className="min-w-0">
              <p className="font-medium text-zinc-200">yt-dlp.exe</p>
              <p className="text-zinc-500 truncate">
                {binaries.ytdlpInstalled ? binaries.ytdlpPath : "No instalado"}
              </p>
            </div>
          </div>

          <div className="bg-zinc-950 border border-zinc-800 rounded-lg p-3 flex items-center gap-2.5">
            {binaries.ffmpegInstalled ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            ) : (
              <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
            )}
            <div className="min-w-0">
              <p className="font-medium text-zinc-200">ffmpeg.exe</p>
              <p className="text-zinc-500 truncate">
                {binaries.ffmpegInstalled ? binaries.ffmpegPath : "No instalado"}
              </p>
            </div>
          </div>
        </div>

        {updateMsg && <p className="text-xs text-emerald-400">{updateMsg}</p>}
        {binError && <p className="text-xs text-rose-400">{binError}</p>}
      </div>
    </div>
  );
}
