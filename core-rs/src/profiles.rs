use crate::config_store::CoreConfig;
use crate::widgets::WidgetRuntime;
use drop_shared::{SetupProfile, WidgetManifest};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DropBackup {
    pub version: u32,
    pub exported_at_unix: u64,
    pub config: CoreConfig,
    #[serde(default)]
    pub widget_manifests: HashMap<String, WidgetManifest>,
}

pub fn build_profile_from_config(
    name: &str,
    bound_apps: Vec<String>,
    is_default: bool,
    cfg: &CoreConfig,
) -> SetupProfile {
    SetupProfile {
        name: name.to_string(),
        active_wallpaper: cfg.active_wallpaper.clone(),
        monitor_mode: cfg.monitor_mode.clone(),
        monitor_wallpapers: cfg.monitor_wallpapers.clone(),
        scaling: cfg.scaling.clone(),
        fps: cfg.fps,
        playback_rate: cfg.playback_rate,
        muted: cfg.muted,
        widgets_locked: cfg.widgets_locked,
        pack_context: cfg.pack_context.clone(),
        mounted_widgets: cfg.mounted_widgets.clone(),
        island: cfg.island.clone(),
        bound_apps,
        is_default,
    }
}

pub fn upsert_profile(cfg: &mut CoreConfig, mut profile: SetupProfile) {
    if profile.is_default {
        for p in &mut cfg.profiles {
            p.is_default = false;
        }
    }
    if let Some(existing) = cfg
        .profiles
        .iter_mut()
        .find(|p| p.name.eq_ignore_ascii_case(&profile.name))
    {
        profile.name = existing.name.clone();
        *existing = profile;
    } else {
        cfg.profiles.push(profile);
    }
}

pub fn delete_profile(cfg: &mut CoreConfig, name: &str) -> bool {
    let before = cfg.profiles.len();
    cfg.profiles.retain(|p| !p.name.eq_ignore_ascii_case(name));
    if cfg.active_profile.eq_ignore_ascii_case(name) {
        cfg.active_profile.clear();
    }
    cfg.profiles.len() != before
}

pub fn foreground_exe_name() -> Option<(String, bool)> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        if pid == GetCurrentProcessId() {
            return Some((String::new(), true));
        }

        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return None;
        };

        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())?;
        Some((exe, false))
    }
}

pub fn find_matching_profile<'a>(cfg: &'a CoreConfig, exe_name: &str) -> Option<&'a SetupProfile> {
    if exe_name.is_empty() {
        return None;
    }
    cfg.profiles.iter().find(|p| {
        p.bound_apps
            .iter()
            .any(|app| app.trim().eq_ignore_ascii_case(exe_name))
    })
}

pub fn find_default_profile(cfg: &CoreConfig) -> Option<&SetupProfile> {
    cfg.profiles.iter().find(|p| p.is_default)
}

pub fn export_backup_to_file(path: &str, cfg: &CoreConfig) -> Result<(), String> {
    let widgets_dir = WidgetRuntime::widgets_dir();
    let mut manifests = HashMap::new();
    if let Ok(entries) = fs::read_dir(&widgets_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let m_path = p.join("manifest.json");
                if let Ok(raw) = fs::read_to_string(&m_path) {
                    if let Ok(m) = serde_json::from_str::<WidgetManifest>(&raw) {
                        manifests.insert(m.id.clone(), m);
                    }
                }
            }
        }
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let backup = DropBackup {
        version: 1,
        exported_at_unix: now,
        config: cfg.clone(),
        widget_manifests: manifests,
    };

    let pretty = serde_json::to_string_pretty(&backup)
        .map_err(|e| format!("Failed serializing backup: {e}"))?;
    if let Some(parent) = Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    fs::write(path, pretty.as_bytes()).map_err(|e| format!("Failed writing backup: {e}"))
}

pub fn import_backup_from_file(path: &str) -> Result<CoreConfig, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Failed reading backup: {e}"))?;
    let backup: DropBackup = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Invalid .dropbackup.json file: {e}"))?;

    let widgets_dir = WidgetRuntime::widgets_dir();
    for (id, manifest) in &backup.widget_manifests {
        let safe_id: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_id.is_empty() {
            continue;
        }
        let dir = widgets_dir.join(&safe_id);
        let _ = fs::create_dir_all(&dir);
        if let Ok(m_json) = serde_json::to_string_pretty(manifest) {
            let _ = fs::write(dir.join("manifest.json"), m_json.as_bytes());
        }
    }

    Ok(backup.config)
}
