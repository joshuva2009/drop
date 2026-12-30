use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Cursor, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tokio::io::AsyncWriteExt;
use zip::ZipArchive;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const PIPE_NAME: &str = r"\\.\pipe\drop_core_ipc";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static REQUEST_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Serialize, Clone)]
pub struct DownloadProgressPayload {
    pub id: String,
    pub progress: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct CoreStatus {
    pub running: bool,
    pub spawned: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct InstalledWidget {
    pub id: String,
    pub name: String,
    pub version: String,
    pub skin: String,
    pub manifest_path: String,
}

#[derive(Debug, Serialize)]
pub struct CachedFileInfo {
    pub filename: String,
    pub path: String,
    pub size_mb: f64,
}

#[derive(Debug, Serialize)]
pub struct CacheInfo {
    pub total_mb: f64,
    pub files: Vec<CachedFileInfo>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ImportedMedia {
    pub filename: String,
    pub path: String,
    pub size_mb: f64,
    pub media_type: String,
}

fn drop_data_root() -> Result<PathBuf, String> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA environment variable is not set".to_string())?;
    let root = local_app_data.join("Drop");
    fs::create_dir_all(&root).map_err(|e| format!("Failed to create Drop AppData dir: {e}"))?;
    Ok(root)
}

fn sanitize_single_segment(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err("Invalid identifier or filename".to_string());
    }
    let path = Path::new(trimmed);
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(seg)), None) => {
            let s = seg.to_string_lossy().to_string();
            if s.contains('/') || s.contains('\\') || s.contains(':') {
                return Err("Path separators are not allowed".to_string());
            }
            Ok(s)
        }
        _ => Err("Path traversal or nested path is not allowed".to_string()),
    }
}

fn sanitize_widget_id(widget_id: &str) -> Result<String, String> {
    let seg = sanitize_single_segment(widget_id)?;
    if !seg
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(format!("Invalid widget id '{widget_id}'"));
    }
    Ok(seg)
}

fn send_pipe_blocking(mut payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("IPC payload must be a JSON object".to_string());
    }
    let obj = payload
        .as_object_mut()
        .ok_or_else(|| "IPC payload must be a JSON object".to_string())?;

    if !obj.contains_key("id") {
        let seq = REQUEST_SEQ.fetch_add(1, Ordering::Relaxed);
        obj.insert("id".to_string(), Value::String(format!("studio-{seq}")));
    }

    let line = format!(
        "{}\n",
        serde_json::to_string(&payload).map_err(|e| format!("Serialize IPC failed: {e}"))?
    );

    let mut last_err = String::new();
    for attempt in 0..8 {
        match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
            Ok(mut pipe) => {
                pipe.write_all(line.as_bytes())
                    .map_err(|e| format!("Failed writing to drop_core pipe: {e}"))?;
                pipe.flush()
                    .map_err(|e| format!("Failed flushing drop_core pipe: {e}"))?;

                let mut reader = BufReader::new(pipe);
                let mut resp_line = String::new();
                reader
                    .read_line(&mut resp_line)
                    .map_err(|e| format!("Failed reading from drop_core pipe: {e}"))?;

                if resp_line.trim().is_empty() {
                    return Err("Empty response from drop_core IPC".to_string());
                }

                return serde_json::from_str::<Value>(resp_line.trim())
                    .map_err(|e| format!("Invalid JSON response from drop_core: {e}"));
            }
            Err(e) => {
                last_err = e.to_string();
                let raw_code = e.raw_os_error().unwrap_or(0);
                // Retry briefly on ERROR_PIPE_BUSY (231) or transient startup
                if raw_code == 231 && attempt < 7 {
                    std::thread::sleep(Duration::from_millis(60));
                    continue;
                }
                break;
            }
        }
    }

    Err(format!("drop_core IPC pipe unreachable ({last_err})"))
}

fn find_drop_core_exe() -> Option<PathBuf> {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let sibling = dir.join("drop_core.exe");
            if sibling.is_file() {
                return Some(sibling);
            }
            // Dev mode fallbacks from studio/src-tauri/target/{debug,release}/
            let candidates = [
                dir.join("../../../../core-rs/target/release/drop_core.exe"),
                dir.join("../../../core-rs/target/release/drop_core.exe"),
                dir.join("../../core-rs/target/release/drop_core.exe"),
            ];
            for candidate in candidates {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        let candidates = [
            cwd.join("core-rs/target/release/drop_core.exe"),
            cwd.join("../core-rs/target/release/drop_core.exe"),
            cwd.join("../../core-rs/target/release/drop_core.exe"),
        ];
        for candidate in candidates {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

#[tauri::command]
async fn ensure_core_running() -> Result<CoreStatus, String> {
    tokio::task::spawn_blocking(|| {
        if send_pipe_blocking(json!({ "cmd": "get_stats" })).is_ok() {
            return Ok(CoreStatus {
                running: true,
                spawned: false,
                message: "drop_core.exe connected".to_string(),
            });
        }

        let Some(exe) = find_drop_core_exe() else {
            return Ok(CoreStatus {
                running: false,
                spawned: false,
                message: "drop_core.exe binary not found".to_string(),
            });
        };

        let mut cmd = Command::new(&exe);
        cmd.arg("--silent");
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        cmd.spawn()
            .map_err(|e| format!("Failed to launch drop_core.exe: {e}"))?;

        for _ in 0..15 {
            std::thread::sleep(Duration::from_millis(120));
            if send_pipe_blocking(json!({ "cmd": "get_stats" })).is_ok() {
                return Ok(CoreStatus {
                    running: true,
                    spawned: true,
                    message: format!("Launched {}", exe.display()),
                });
            }
        }

        Ok(CoreStatus {
            running: false,
            spawned: true,
            message: format!("Launched {} (IPC pipe pending)", exe.display()),
        })
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
async fn ipc_send(payload: Value) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || send_pipe_blocking(payload))
        .await
        .map_err(|e| format!("IPC task failed: {e}"))?
}

#[tauri::command]
async fn download_pack_asset(
    app: AppHandle,
    pack_id: String,
    url: String,
    filename: String,
) -> Result<String, String> {
    let trimmed_url = url.trim();
    if !trimmed_url.starts_with("http://") && !trimmed_url.starts_with("https://") {
        let local_path = PathBuf::from(trimmed_url);
        if local_path.is_file() {
            let _ = app.emit(
                "download-progress",
                DownloadProgressPayload {
                    id: pack_id,
                    progress: 100,
                    downloaded_bytes: 1,
                    total_bytes: 1,
                },
            );
            return Ok(local_path.to_string_lossy().to_string());
        }
        return Err(format!("Local asset not found: {trimmed_url}"));
    }

    let safe_name = sanitize_single_segment(&filename)?;
    let cache_dir = drop_data_root()?.join("cache");
    tokio::fs::create_dir_all(&cache_dir)
        .await
        .map_err(|e| format!("Failed creating cache dir: {e}"))?;

    let final_path = cache_dir.join(&safe_name);
    if let Ok(meta) = tokio::fs::metadata(&final_path).await {
        if meta.is_file() && meta.len() > 0 {
            let _ = app.emit(
                "download-progress",
                DownloadProgressPayload {
                    id: pack_id,
                    progress: 100,
                    downloaded_bytes: meta.len(),
                    total_bytes: meta.len(),
                },
            );
            return Ok(final_path.to_string_lossy().to_string());
        }
    }

    let tmp_path = cache_dir.join(format!("{safe_name}.tmp"));
    let resp = reqwest::get(trimmed_url)
        .await
        .map_err(|e| format!("Download request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&tmp_path)
        .await
        .map_err(|e| format!("Failed creating temp cache file: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err(format!("Stream read error: {e}"));
            }
        };

        if let Err(e) = file.write_all(&chunk).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!("Failed writing temp cache file: {e}"));
        }

        downloaded += chunk.len() as u64;
        let pct = if total_bytes > 0 {
            ((downloaded * 100) / total_bytes).min(99) as u8
        } else {
            50
        };
        if pct != last_pct {
            last_pct = pct;
            let _ = app.emit(
                "download-progress",
                DownloadProgressPayload {
                    id: pack_id.clone(),
                    progress: pct,
                    downloaded_bytes: downloaded,
                    total_bytes,
                },
            );
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed flushing temp cache file: {e}"))?;
    drop(file);

    if tokio::fs::try_exists(&final_path).await.unwrap_or(false) {
        let _ = tokio::fs::remove_file(&final_path).await;
    }
    tokio::fs::rename(&tmp_path, &final_path)
        .await
        .map_err(|e| format!("Failed finalizing cache file: {e}"))?;

    let _ = app.emit(
        "download-progress",
        DownloadProgressPayload {
            id: pack_id,
            progress: 100,
            downloaded_bytes: downloaded,
            total_bytes: total_bytes.max(downloaded),
        },
    );

    Ok(final_path.to_string_lossy().to_string())
}

pub fn verify_and_extract_widget_zip(
    safe_id: &str,
    bytes: &[u8],
    expected_sha256: Option<&str>,
    widgets_root: &Path,
) -> Result<PathBuf, String> {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual_hex = hex::encode(hasher.finalize());

    if let Some(expected) = expected_sha256.filter(|s| !s.trim().is_empty()) {
        if !actual_hex.eq_ignore_ascii_case(expected.trim()) {
            return Err(format!(
                "SHA-256 verification failed for {safe_id}: expected {expected}, got {actual_hex}"
            ));
        }
    }

    fs::create_dir_all(widgets_root)
        .map_err(|e| format!("Failed creating widgets dir: {e}"))?;

    let target_dir = widgets_root.join(safe_id);
    let tmp_dir = widgets_root.join(format!(".{safe_id}.tmp"));
    if tmp_dir.exists() {
        let _ = fs::remove_dir_all(&tmp_dir);
    }
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Failed creating widget staging dir: {e}"))?;

    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Invalid widget zip bundle: {e}")
    })?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| {
            let _ = fs::remove_dir_all(&tmp_dir);
            format!("Zip entry error: {e}")
        })?;
        let raw_name = entry.name().to_string();
        if raw_name.contains("..") || raw_name.starts_with('/') || raw_name.starts_with('\\') {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err(format!("Zip-slip path rejected in widget bundle: {raw_name}"));
        }
        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err("Zip-slip path rejected in widget bundle".to_string());
        };
        let out_path = tmp_dir.join(enclosed);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed creating zip dir: {e}"))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating zip parent dir: {e}"))?;
            }
            let mut out_file = fs::File::create(&out_path)
                .map_err(|e| format!("Failed extracting file: {e}"))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Failed copying zip entry: {e}"))?;
        }
    }

    let manifest_file = tmp_dir.join("manifest.json");
    if !manifest_file.is_file() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("Widget bundle missing manifest.json".to_string());
    }
    let manifest_text = fs::read_to_string(&manifest_file).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Failed reading extracted manifest.json: {e}")
    })?;
    serde_json::from_str::<Value>(&manifest_text).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Invalid manifest.json in bundle: {e}")
    })?;

    if target_dir.exists() {
        fs::remove_dir_all(&target_dir)
            .map_err(|e| format!("Failed removing previous widget dir: {e}"))?;
    }
    fs::rename(&tmp_dir, &target_dir)
        .map_err(|e| format!("Failed activating widget bundle: {e}"))?;

    Ok(target_dir.join("manifest.json"))
}

#[tauri::command]
async fn install_widget_bundle(
    widget_id: String,
    version: String,
    bundle_url: Option<String>,
    expected_sha256: Option<String>,
    fallback_manifest: Option<Value>,
) -> Result<String, String> {
    let safe_id = sanitize_widget_id(&widget_id)?;
    let widgets_root = drop_data_root()?.join("widgets");
    tokio::fs::create_dir_all(&widgets_root)
        .await
        .map_err(|e| format!("Failed creating widgets dir: {e}"))?;

    let target_dir = widgets_root.join(&safe_id);

    if let Some(url) = bundle_url.filter(|u| {
        let t = u.trim();
        t.starts_with("http://") || t.starts_with("https://")
    }) {
        let resp = reqwest::get(url.trim())
            .await
            .map_err(|e| format!("Widget download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Widget download HTTP {}", resp.status()));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Widget body read failed: {e}"))?
            .to_vec();

        let id_clone = safe_id.clone();
        let root_clone = widgets_root.clone();
        let manifest_path = tokio::task::spawn_blocking(move || {
            verify_and_extract_widget_zip(
                &id_clone,
                &bytes,
                expected_sha256.as_deref(),
                &root_clone,
            )
        })
        .await
        .map_err(|e| format!("Extraction task failed: {e}"))??;

        return Ok(manifest_path.to_string_lossy().to_string());
    }

    let mut manifest = fallback_manifest
        .ok_or_else(|| format!("No bundle URL or offline fallback manifest for {safe_id}"))?;
    if let Some(obj) = manifest.as_object_mut() {
        obj.insert("id".to_string(), Value::String(safe_id.clone()));
        if !version.trim().is_empty() {
            obj.insert("version".to_string(), Value::String(version));
        }
    }

    tokio::fs::create_dir_all(&target_dir)
        .await
        .map_err(|e| format!("Failed creating widget dir: {e}"))?;
    let manifest_path = target_dir.join("manifest.json");
    let pretty = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed serializing manifest.json: {e}"))?;
    tokio::fs::write(&manifest_path, pretty)
        .await
        .map_err(|e| format!("Failed writing manifest.json: {e}"))?;

    Ok(manifest_path.to_string_lossy().to_string())
}

#[tauri::command]
async fn uninstall_widget_bundle(widget_id: String) -> Result<(), String> {
    let safe_id = sanitize_widget_id(&widget_id)?;
    let id_clone = safe_id.clone();

    let _ = tokio::task::spawn_blocking(move || {
        let _ = send_pipe_blocking(json!({
            "cmd": "unmount_widget",
            "payload": { "widget_id": id_clone }
        }));
    })
    .await;

    let target_dir = drop_data_root()?.join("widgets").join(&safe_id);
    if tokio::fs::try_exists(&target_dir).await.unwrap_or(false) {
        tokio::fs::remove_dir_all(&target_dir)
            .await
            .map_err(|e| format!("Failed removing widget dir: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn list_installed_widgets() -> Result<Vec<InstalledWidget>, String> {
    tokio::task::spawn_blocking(|| {
        let widgets_root = drop_data_root()?.join("widgets");
        if !widgets_root.exists() {
            return Ok(Vec::new());
        }

        let mut list = Vec::new();
        let entries = fs::read_dir(&widgets_root)
            .map_err(|e| format!("Failed reading widgets directory: {e}"))?;

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if dir_name.starts_with('.') {
                continue;
            }
            let manifest_path = path.join("manifest.json");
            if !manifest_path.is_file() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&manifest_path) {
                if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                    let id = val
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&dir_name)
                        .to_string();
                    let name = val
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&id)
                        .to_string();
                    let version = val
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("1.0.0")
                        .to_string();
                    let skin = val
                        .get("skin")
                        .and_then(|v| v.as_str())
                        .unwrap_or("mono")
                        .to_string();

                    list.push(InstalledWidget {
                        id,
                        name,
                        version,
                        skin,
                        manifest_path: manifest_path.to_string_lossy().to_string(),
                    });
                }
            }
        }

        list.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(list)
    })
    .await
    .map_err(|e| format!("List widgets task failed: {e}"))?
}

#[tauri::command]
async fn get_cache_info() -> Result<CacheInfo, String> {
    tokio::task::spawn_blocking(|| {
        let cache_dir = drop_data_root()?.join("cache");
        if !cache_dir.exists() {
            return Ok(CacheInfo {
                total_mb: 0.0,
                files: Vec::new(),
            });
        }

        let mut files = Vec::new();
        let mut total_bytes: u64 = 0;

        let entries = fs::read_dir(&cache_dir)
            .map_err(|e| format!("Failed reading cache directory: {e}"))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let filename = entry.file_name().to_string_lossy().to_string();
            if filename.ends_with(".tmp") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                let len = meta.len();
                total_bytes += len;
                files.push(CachedFileInfo {
                    filename,
                    path: path.to_string_lossy().to_string(),
                    size_mb: (len as f64) / (1024.0 * 1024.0),
                });
            }
        }

        files.sort_by(|a, b| a.filename.cmp(&b.filename));
        Ok(CacheInfo {
            total_mb: (total_bytes as f64) / (1024.0 * 1024.0),
            files,
        })
    })
    .await
    .map_err(|e| format!("Cache info task failed: {e}"))?
}

#[tauri::command]
async fn delete_cached_file(filename: String) -> Result<(), String> {
    let safe_name = sanitize_single_segment(&filename)?;
    let target = drop_data_root()?.join("cache").join(safe_name);
    if tokio::fs::try_exists(&target).await.unwrap_or(false) {
        tokio::fs::remove_file(&target)
            .await
            .map_err(|e| format!("Failed deleting cached file: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn clear_cache() -> Result<(), String> {
    let cache_dir = drop_data_root()?.join("cache");
    if tokio::fs::try_exists(&cache_dir).await.unwrap_or(false) {
        let mut entries = tokio::fs::read_dir(&cache_dir)
            .await
            .map_err(|e| format!("Failed reading cache dir: {e}"))?;
        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| format!("Failed iterating cache dir: {e}"))?
        {
            let path = entry.path();
            if path.is_file() {
                let _ = tokio::fs::remove_file(&path).await;
            }
        }
    }
    Ok(())
}

#[tauri::command]
async fn import_local_media(source_path: String) -> Result<ImportedMedia, String> {
    let src = PathBuf::from(source_path.trim());
    if !src.is_file() {
        return Err("Selected file does not exist".to_string());
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| "Unsupported file without extension".to_string())?;

    let media_type = match ext.as_str() {
        "mp4" | "webm" | "mkv" | "mov" => "video",
        "png" | "jpg" | "jpeg" | "webp" => "image",
        _ => return Err(format!("Unsupported media extension '.{ext}'")),
    };

    let filename = src
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| "Invalid source filename".to_string())?;

    let imports_dir = drop_data_root()?.join("imports");
    tokio::fs::create_dir_all(&imports_dir)
        .await
        .map_err(|e| format!("Failed creating imports directory: {e}"))?;

    let dest = imports_dir.join(&filename);
    if src != dest {
        tokio::fs::copy(&src, &dest)
            .await
            .map_err(|e| format!("Failed importing media file: {e}"))?;
    }

    let meta = tokio::fs::metadata(&dest)
        .await
        .map_err(|e| format!("Failed reading imported file metadata: {e}"))?;

    Ok(ImportedMedia {
        filename,
        path: dest.to_string_lossy().to_string(),
        size_mb: (meta.len() as f64) / (1024.0 * 1024.0),
        media_type: media_type.to_string(),
    })
}

#[tauri::command]
async fn list_imported_media() -> Result<Vec<ImportedMedia>, String> {
    tokio::task::spawn_blocking(|| {
        let imports_dir = drop_data_root()?.join("imports");
        if !imports_dir.exists() {
            return Ok(Vec::new());
        }
        let mut items = Vec::new();
        let entries = fs::read_dir(&imports_dir)
            .map_err(|e| format!("Failed reading imports dir: {e}"))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let media_type = match ext.as_str() {
                "mp4" | "webm" | "mkv" | "mov" => "video",
                "png" | "jpg" | "jpeg" | "webp" => "image",
                _ => continue,
            };
            if let Ok(meta) = entry.metadata() {
                items.push(ImportedMedia {
                    filename: entry.file_name().to_string_lossy().to_string(),
                    path: path.to_string_lossy().to_string(),
                    size_mb: (meta.len() as f64) / (1024.0 * 1024.0),
                    media_type: media_type.to_string(),
                });
            }
        }
        items.sort_by(|a, b| a.filename.cmp(&b.filename));
        Ok(items)
    })
    .await
    .map_err(|e| format!("List imports task failed: {e}"))?
}

#[tauri::command]
async fn open_logs_folder() -> Result<(), String> {
    let logs_dir = drop_data_root()?.join("logs");
    tokio::fs::create_dir_all(&logs_dir)
        .await
        .map_err(|e| format!("Failed creating logs dir: {e}"))?;

    Command::new("explorer.exe")
        .arg(&logs_dir)
        .spawn()
        .map_err(|e| format!("Failed opening Explorer: {e}"))?;
    Ok(())
}

fn thumbnail_cache_key(path: &Path) -> String {
    let norm = path.to_string_lossy().to_ascii_lowercase();
    let mut hasher = Sha256::new();
    hasher.update(norm.as_bytes());
    let digest = hex::encode(hasher.finalize());
    digest.chars().take(16).collect()
}

fn generate_media_thumbnail_blocking(raw_path: &str) -> Result<Option<String>, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let src = PathBuf::from(trimmed);
    if !src.is_file() {
        return Ok(None);
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
        return Ok(Some(src.to_string_lossy().to_string()));
    }
    if !matches!(ext.as_str(), "mp4" | "webm" | "mkv" | "mov") {
        return Ok(None);
    }

    let thumbs_dir = drop_data_root()?.join("cache").join("thumbs");
    fs::create_dir_all(&thumbs_dir)
        .map_err(|e| format!("Failed creating thumbs cache dir: {e}"))?;

    let prefix = thumbnail_cache_key(&src);
    let thumb_path = thumbs_dir.join(format!("{prefix}.jpg"));
    if thumb_path.is_file() && fs::metadata(&thumb_path).map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(Some(thumb_path.to_string_lossy().to_string()));
    }

    let tmp_path = thumbs_dir.join(format!("{prefix}.tmp.jpg"));
    for seek in ["00:00:01", "00:00:00"] {
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-loglevel",
            "error",
            "-ss",
            seek,
            "-i",
        ])
        .arg(&src)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=640:-2",
            "-q:v",
            "4",
        ])
        .arg(&tmp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let status = match cmd.status() {
            Ok(s) => s,
            Err(_) => return Ok(None), // ffmpeg absent on PATH
        };

        if status.success()
            && tmp_path.is_file()
            && fs::metadata(&tmp_path).map(|m| m.len() > 0).unwrap_or(false)
        {
            let _ = fs::rename(&tmp_path, &thumb_path);
            if thumb_path.is_file() {
                return Ok(Some(thumb_path.to_string_lossy().to_string()));
            }
        }
        let _ = fs::remove_file(&tmp_path);
    }

    Ok(None)
}

#[derive(Debug, Clone, Serialize)]
struct LaunchIntent {
    tab: Option<String>,
    widget: Option<String>,
}

#[tauri::command]
fn get_launch_intent() -> Option<LaunchIntent> {
    let args: Vec<String> = std::env::args().collect();
    let mut tab: Option<String> = None;
    let mut widget: Option<String> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--tab" => {
                tab = args.get(i + 1).cloned();
                i += 2;
            }
            "--widget" => {
                widget = args.get(i + 1).cloned();
                i += 2;
            }
            _ => i += 1,
        }
    }
    if tab.is_some() || widget.is_some() {
        Some(LaunchIntent { tab, widget })
    } else {
        None
    }
}

#[tauri::command]
async fn generate_media_thumbnail(path: String) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || generate_media_thumbnail_blocking(&path))
        .await
        .map_err(|e| format!("Thumbnail generation task failed: {e}"))?
}

#[derive(Debug, Clone)]
struct WebDrawerArgs {
    url: String,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    over_games: bool,
}

fn validate_web_drawer_url(raw: &str) -> Result<tauri::Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Web drawer URL cannot be empty".to_string());
    }
    let parsed = tauri::Url::parse(trimmed)
        .map_err(|e| format!("Invalid web drawer URL '{trimmed}': {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {
            if parsed.host_str().is_none() {
                return Err("Web drawer URL must have a valid host".to_string());
            }
            Ok(parsed)
        }
        other => Err(format!("Blocked unsupported URL scheme '{other}'")),
    }
}

fn parse_web_drawer_args() -> Option<WebDrawerArgs> {
    let args: Vec<String> = std::env::args().collect();
    let idx = args.iter().position(|a| a == "--web-drawer")?;
    let url = args.get(idx + 1)?.clone();
    let mut x = 520i32;
    let mut y = 230i32;
    let mut w = 440u32;
    let mut h = 580u32;
    let mut over_games = false;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--x" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<i32>().ok()) {
                    x = v;
                }
                i += 2;
            }
            "--y" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<i32>().ok()) {
                    y = v;
                }
                i += 2;
            }
            "--w" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u32>().ok()) {
                    w = v.clamp(320, 1200);
                }
                i += 2;
            }
            "--h" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u32>().ok()) {
                    h = v.clamp(280, 960);
                }
                i += 2;
            }
            "--over-games" => {
                over_games = true;
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    Some(WebDrawerArgs {
        url,
        x,
        y,
        w,
        h,
        over_games,
    })
}

#[tauri::command]
async fn compute_file_sha256(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Read;
        let mut f = fs::File::open(&path).map_err(|e| format!("Failed to open file: {e}"))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = f.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(|e| format!("SHA-256 task failed: {e}"))?
}


#[tauri::command]
async fn download_cloud_wallpaper(
    app: tauri::AppHandle,
    url: String,
    slug: String,
    expected_sha256: Option<String>,
    ext: String,
) -> Result<String, String> {
    use futures_util::StreamExt;
    use std::io::Write;
    use tauri::Emitter;

    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only http/https wallpaper URLs are permitted".to_string());
    }
    let clean_slug: String = slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect();
    let clean_ext = ext
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if clean_slug.is_empty()
        || !matches!(
            clean_ext.as_str(),
            "mp4" | "webm" | "png" | "jpg" | "jpeg" | "webp"
        )
    {
        return Err("Invalid wallpaper slug or extension".to_string());
    }

    let dir = drop_data_root()?.join("library").join("cloud");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating cloud library dir: {e}"))?;
    let target = dir.join(format!("{clean_slug}.{clean_ext}"));
    if target.is_file() {
        let _ = app.emit(
            "cloud-download-progress",
            json!({ "slug": clean_slug, "pct": 100, "cached": true }),
        );
        return Ok(target.to_string_lossy().to_string());
    }

    let tmp = dir.join(format!("{clean_slug}.{clean_ext}.part"));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Download request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file =
        fs::File::create(&tmp).map_err(|e| format!("Failed creating temp download file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut received: u64 = 0;
    let mut last_pct: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Stream error: {e}"))?;
        file.write_all(&chunk)
            .map_err(|e| format!("Disk write error: {e}"))?;
        hasher.update(&chunk);
        received += chunk.len() as u64;
        if total > 0 {
            let pct = ((received * 100) / total).min(99);
            if pct >= last_pct + 2 || pct == 99 {
                last_pct = pct;
                let _ = app.emit(
                    "cloud-download-progress",
                    json!({ "slug": clean_slug, "pct": pct, "cached": false }),
                );
            }
        }
    }
    drop(file);
    let digest = hex::encode(hasher.finalize());
    if let Some(exp) = expected_sha256.as_deref() {
        let exp_clean = exp.trim().to_ascii_lowercase();
        if !exp_clean.is_empty() && digest != exp_clean {
            let _ = fs::remove_file(&tmp);
            return Err("SHA-256 verification failed for downloaded wallpaper".to_string());
        }
    }
    fs::rename(&tmp, &target).map_err(|e| format!("Failed finalizing download: {e}"))?;
    let _ = app.emit(
        "cloud-download-progress",
        json!({ "slug": clean_slug, "pct": 100, "cached": false }),
    );
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
async fn install_style_fonts() -> Result<Value, String> {
    let fonts_dir = drop_data_root()?.join("fonts");
    fs::create_dir_all(&fonts_dir).map_err(|e| format!("Failed creating fonts dir: {e}"))?;

    // Verified SIL OFL 1.1 open-source fonts from official Google Fonts repository
    let catalog: &[(&str, &str)] = &[
        (
            "ReggaeOne-Regular.ttf",
            "https://raw.githubusercontent.com/google/fonts/main/ofl/reggaeone/ReggaeOne-Regular.ttf",
        ),
        (
            "CormorantGaramond-SemiBold.ttf",
            "https://raw.githubusercontent.com/google/fonts/main/ofl/cormorantgaramond/CormorantGaramond%5Bwght%5D.ttf",
        ),
        (
            "Syne-Bold.ttf",
            "https://raw.githubusercontent.com/google/fonts/main/ofl/syne/Syne%5Bwght%5D.ttf",
        ),
        (
            "Cinzel-SemiBold.ttf",
            "https://raw.githubusercontent.com/google/fonts/main/ofl/cinzel/Cinzel%5Bwght%5D.ttf",
        ),
    ];

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut installed = Vec::<String>::new();
    let mut skipped = Vec::<String>::new();
    let mut failed = Vec::<String>::new();

    for &(filename, url) in catalog {
        let dest = fonts_dir.join(filename);
        if dest.is_file() {
            skipped.push(filename.to_string());
            continue;
        }
        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                Ok(bytes) if bytes.len() > 4096 => {
                    if fs::write(&dest, &bytes).is_ok() {
                        installed.push(filename.to_string());
                    } else {
                        failed.push(filename.to_string());
                    }
                }
                _ => failed.push(filename.to_string()),
            },
            _ => failed.push(filename.to_string()),
        }
    }

    // Notify running drop_core.exe to refresh typography live
    let _ = ipc_send(json!({ "id": "fonts", "cmd": "reload_typography" })).await;

    Ok(json!({
        "fonts_dir": fonts_dir.to_string_lossy().to_string(),
        "installed": installed,
        "skipped": skipped,
        "failed": failed,
    }))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let drawer_args = parse_web_drawer_args();
    let is_drawer = drawer_args.is_some();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            if let Some(args) = drawer_args {
                let parsed_url = match validate_web_drawer_url(&args.url) {
                    Ok(u) => u,
                    Err(e) => {
                        eprintln!("{e}");
                        app.handle().exit(1);
                        return Ok(());
                    }
                };
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.destroy();
                }
                let _over_games = args.over_games;
                let builder = tauri::WebviewWindowBuilder::new(
                    app,
                    "web_drawer",
                    tauri::WebviewUrl::External(parsed_url),
                )
                .title("Drop Web Drawer")
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .inner_size(args.w as f64, args.h as f64)
                .position(args.x as f64, args.y as f64)
                .resizable(true)
                .initialization_script(
                    "window.addEventListener('keydown', (e) => { if (e.key === 'Escape') window.close(); });",
                );
                let _ = builder.build()?;
            }
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if !is_drawer || window.label() == "web_drawer" {
                    let _ = window.hide();
                    api.prevent_close();
                    let app_handle = window.app_handle().clone();
                    app_handle.exit(0);
                    // Ensure WM_CLOSE / Alt+F4 exits cleanly without hanging on WebView2 teardown
                    // while leaving detached drop_core.exe running.
                    std::thread::spawn(|| {
                        std::thread::sleep(Duration::from_millis(120));
                        std::process::exit(0);
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            ensure_core_running,
            ipc_send,
            download_pack_asset,
            install_widget_bundle,
            uninstall_widget_bundle,
            list_installed_widgets,
            get_cache_info,
            delete_cached_file,
            clear_cache,
            import_local_media,
            list_imported_media,
            generate_media_thumbnail,
            open_logs_folder,
            get_launch_intent,
            compute_file_sha256,
            download_cloud_wallpaper,
            install_style_fonts,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Drop Studio");
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn build_test_zip(entries: &[(&str, &str)]) -> (Vec<u8>, String) {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            for (name, body) in entries {
                zw.start_file(*name, opts).unwrap();
                zw.write_all(body.as_bytes()).unwrap();
            }
            zw.finish().unwrap();
        }
        let bytes = buf.into_inner();
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let sha = hex::encode(hasher.finalize());
        (bytes, sha)
    }

    #[test]
    fn valid_zip_with_matching_sha256_extracts_atomically() {
        let root = std::env::temp_dir().join(format!("drop_test_valid_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        let manifest_v1 = r#"{"id":"drop-clock","name":"Solitude Clock","version":"1.0.0","min_engine_version":"1.0.0","width":280,"height":124,"skin":"mono","elements":[{"type":"rect","x":0,"y":0,"w":280,"h":124}]}"#;
        let (zip_bytes, sha) = build_test_zip(&[("manifest.json", manifest_v1)]);

        let out_manifest =
            verify_and_extract_widget_zip("drop-clock", &zip_bytes, Some(&sha), &root)
                .expect("valid zip should extract cleanly");
        assert!(out_manifest.is_file());
        let parsed: Value =
            serde_json::from_str(&fs::read_to_string(&out_manifest).unwrap()).unwrap();
        assert_eq!(parsed["version"], "1.0.0");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mismatched_sha256_preserves_existing_widget() {
        let root = std::env::temp_dir().join(format!("drop_test_badsha_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        let manifest_v1 = r#"{"id":"drop-clock","name":"Solitude Clock","version":"1.0.0","min_engine_version":"1.0.0","width":280,"height":124,"skin":"mono","elements":[{"type":"rect","x":0,"y":0,"w":280,"h":124}]}"#;
        let (v1_bytes, v1_sha) = build_test_zip(&[("manifest.json", manifest_v1)]);
        let out_manifest =
            verify_and_extract_widget_zip("drop-clock", &v1_bytes, Some(&v1_sha), &root).unwrap();

        let manifest_v2 = manifest_v1.replace("1.0.0", "1.0.1");
        let (v2_bytes, _) = build_test_zip(&[("manifest.json", &manifest_v2)]);
        let err = verify_and_extract_widget_zip(
            "drop-clock",
            &v2_bytes,
            Some("0000000000000000000000000000000000000000000000000000000000000000"),
            &root,
        )
        .unwrap_err();
        assert!(err.contains("SHA-256 verification failed"));

        let preserved: Value =
            serde_json::from_str(&fs::read_to_string(&out_manifest).unwrap()).unwrap();
        assert_eq!(preserved["version"], "1.0.0");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn zip_slip_entry_is_rejected_without_escaping() {
        let root = std::env::temp_dir().join(format!("drop_test_slip_{}", std::process::id()));
        let widgets_dir = root.join("widgets");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&widgets_dir).unwrap();

        let manifest = r#"{"id":"drop-clock","name":"Solitude Clock","version":"1.0.0","min_engine_version":"1.0.0","width":280,"height":124,"skin":"mono","elements":[{"type":"rect","x":0,"y":0,"w":280,"h":124}]}"#;
        let (evil_bytes, evil_sha) = build_test_zip(&[
            ("../evil.txt", "pwned"),
            ("manifest.json", manifest),
        ]);

        let err = verify_and_extract_widget_zip("drop-clock", &evil_bytes, Some(&evil_sha), &widgets_dir)
            .unwrap_err();
        assert!(err.contains("Zip-slip"));
        assert!(!root.join("evil.txt").exists());
        assert!(!widgets_dir.join("evil.txt").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn thumbnail_missing_or_unsupported_returns_none_gracefully() {
        let missing = generate_media_thumbnail_blocking(r"Q:\drop\__does_not_exist_12345.mp4")
            .expect("missing file should not error");
        assert!(missing.is_none());

        let k1 = thumbnail_cache_key(Path::new(r"C:\Media\Loop.MP4"));
        let k2 = thumbnail_cache_key(Path::new(r"c:\media\loop.mp4"));
        assert_eq!(k1.len(), 16);
        assert_eq!(k1, k2);
    }
}
