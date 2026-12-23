import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import type { CacheInfo, CoreStats, ImportedMedia, InstalledWidget } from '../types/drop';

export interface CoreStatusResponse {
  running: boolean;
  spawned: boolean;
  message: string;
}

export interface DownloadProgressEvent {
  id: string;
  progress: number;
  downloaded_bytes: number;
  total_bytes: number;
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function ensureCoreRunning(): Promise<CoreStatusResponse> {
  if (!isTauriRuntime()) {
    return { running: false, spawned: false, message: 'Browser preview mode' };
  }
  return invoke<CoreStatusResponse>('ensure_core_running');
}

export async function ipcSend<T = CoreStats>(
  cmd: string,
  payload?: Record<string, unknown>,
): Promise<T | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const resp = await invoke<{
    id: string;
    ok: boolean;
    error?: string;
    data?: T;
  }>('ipc_send', {
    payload: payload ? { cmd, payload } : { cmd },
  });

  if (!resp.ok) {
    throw new Error(resp.error ?? `IPC command ${cmd} failed`);
  }
  return resp.data ?? null;
}

export async function downloadPackAsset(
  packId: string,
  url: string,
  filename: string,
): Promise<string> {
  if (!isTauriRuntime()) {
    return url;
  }
  return invoke<string>('download_pack_asset', {
    packId,
    url,
    filename,
  });
}

export async function installWidgetBundle(params: {
  widgetId: string;
  version: string;
  bundleUrl?: string;
  expectedSha256?: string;
  fallbackManifest?: Record<string, unknown>;
}): Promise<string> {
  if (!isTauriRuntime()) {
    return `local/${params.widgetId}/manifest.json`;
  }
  return invoke<string>('install_widget_bundle', {
    widgetId: params.widgetId,
    version: params.version,
    bundleUrl: params.bundleUrl ?? null,
    expectedSha256: params.expectedSha256 ?? null,
    fallbackManifest: params.fallbackManifest ?? null,
  });
}

export async function uninstallWidgetBundle(widgetId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke('uninstall_widget_bundle', { widgetId });
}

export async function listInstalledWidgets(): Promise<InstalledWidget[]> {
  if (!isTauriRuntime()) return [];
  return invoke<InstalledWidget[]>('list_installed_widgets');
}

export async function getCacheInfo(): Promise<CacheInfo> {
  if (!isTauriRuntime()) return { total_mb: 0, files: [] };
  return invoke<CacheInfo>('get_cache_info');
}

export async function deleteCachedFile(filename: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke('delete_cached_file', { filename });
}

export async function clearCache(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke('clear_cache');
}

export async function importLocalMedia(sourcePath: string): Promise<ImportedMedia> {
  if (!isTauriRuntime()) {
    return {
      filename: sourcePath.split(/[\\/]/).pop() ?? 'import.mp4',
      path: sourcePath,
      size_mb: 1.2,
      media_type: 'video',
    };
  }
  return invoke<ImportedMedia>('import_local_media', { sourcePath });
}

export async function listImportedMedia(): Promise<ImportedMedia[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ImportedMedia[]>('list_imported_media');
}

export async function generateMediaThumbnail(path: string): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>('generate_media_thumbnail', { path });
}

export async function openLogsFolder(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke('open_logs_folder');
}

export async function pickMediaFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await openDialog({
    multiple: false,
    title: 'Import Live Wallpaper or Image',
    filters: [
      {
        name: 'Media Files',
        extensions: ['mp4', 'webm', 'mkv', 'mov', 'png', 'jpg', 'jpeg', 'webp'],
      },
    ],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickImageFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await openDialog({
    multiple: false,
    title: 'Select Image / GIF for Widget',
    filters: [
      {
        name: 'Images & GIF',
        extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'gif'],
      },
    ],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickGifFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await openDialog({
    multiple: false,
    title: 'Select Animated GIF or WebP',
    filters: [
      {
        name: 'Animated Images',
        extensions: ['gif', 'webp'],
      },
    ],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickBackupSavePath(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await saveDialog({
    title: 'Export Drop Backup',
    defaultPath: 'drop-setup.dropbackup.json',
    filters: [{ name: 'Drop Backup', extensions: ['json', 'dropbackup.json'] }],
  });
  return selected ?? null;
}

export async function pickBackupOpenPath(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await openDialog({
    multiple: false,
    title: 'Import Drop Backup',
    filters: [{ name: 'Drop Backup', extensions: ['json'] }],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function listenDownloadProgress(
  handler: (payload: DownloadProgressEvent) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<DownloadProgressEvent>('download-progress', (event) => {
    handler(event.payload);
  });
}

export async function minimizeStudioWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().minimize();
}

export async function toggleMaximizeStudioWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().toggleMaximize();
}

export async function closeStudioWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().close();
}
