export interface Id3Metadata {
  title?: string;
  artist?: string;
  album?: string;
  year?: string;
}

export interface DownloadItem {
  id: string;
  url: string;
  title: string;
  status: "queued" | "downloading" | "processing" | "completed" | "failed" | "cancelled";
  progress: number;
  speed: string;
  eta: string;
  preset: string;
  source: "youtube" | "spotify" | "other";
  outputPath?: string;
  error?: string;
  metadata?: Id3Metadata;
  createdAt: number;
}

export interface HistoryItem {
  id: string;
  url: string;
  title: string;
  preset: string;
  source: string;
  outputPath: string;
  completedAt: number;
}

export interface AppSettings {
  downloadDir: string;
  maxConcurrent: number;
  minimizeToTray: boolean;
  cookiesPath: string;
  defaultPreset: string;
  playlistSubfolders: boolean;
  isPortable: boolean;
}

export interface BinaryStatus {
  ytdlpInstalled: boolean;
  ytdlpPath?: string;
  ffmpegInstalled: boolean;
  ffmpegPath?: string;
}

export interface ProgressPayload {
  id: string;
  title?: string;
  status: DownloadItem["status"];
  progress: number;
  speed: string;
  eta: string;
  outputPath?: string;
  error?: string;
}

export const PRESETS = [
  { id: "music_mp3", label: "Música (MP3 320k)", isAudio: true },
  { id: "audio_flac", label: "Audio Lossless (FLAC)", isAudio: true },
  { id: "video_hd", label: "Video HD (MP4 1080p)", isAudio: false },
  { id: "video_sd", label: "Video Ligero (MP4 720p)", isAudio: false },
] as const;

export function presetLabel(id: string): string {
  return PRESETS.find((p) => p.id === id)?.label ?? id;
}
