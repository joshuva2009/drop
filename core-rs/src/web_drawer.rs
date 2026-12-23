use crate::logging::{log_info, log_warn};
use drop_shared::{WebDrawerConfig, WebDrawerPreset};
use std::path::PathBuf;
use std::process::{Child, Command};
use windows::Win32::Foundation::RECT;

pub struct WebDrawerManager {
    config: WebDrawerConfig,
    child: Option<Child>,
    active_url: Option<String>,
}

pub fn validate_drawer_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Web drawer URL cannot be empty".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Web drawer URL contains invalid whitespace or control characters".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err("Only http:// and https:// URLs are permitted in the Web Drawer".to_string());
    }
    let after_scheme = if lower.starts_with("https://") {
        &trimmed[8..]
    } else {
        &trimmed[7..]
    };
    let host = after_scheme.split('/').next().unwrap_or("");
    if host.is_empty() || host.starts_with('.') {
        return Err("Web drawer URL must include a valid host".to_string());
    }
    Ok(trimmed.to_string())
}

impl WebDrawerManager {
    pub fn new(config: WebDrawerConfig) -> Self {
        Self {
            config,
            child: None,
            active_url: None,
        }
    }

    pub fn config(&self) -> WebDrawerConfig {
        self.config.clone()
    }

    pub fn set_config(&mut self, cfg: WebDrawerConfig) {
        self.config = cfg;
    }

    pub fn is_open(&mut self) -> bool {
        if let Some(ref mut ch) = self.child {
            match ch.try_wait() {
                Ok(None) => return true,
                Ok(Some(_)) | Err(_) => {
                    self.child = None;
                    self.active_url = None;
                }
            }
        }
        false
    }

    pub fn active_url(&mut self) -> Option<String> {
        if self.is_open() {
            self.active_url.clone()
        } else {
            None
        }
    }

    pub fn resolve_preset(&self, id: Option<&str>) -> WebDrawerPreset {
        let wanted = id.unwrap_or(&self.config.active_preset_id);
        self.config
            .presets
            .iter()
            .find(|p| p.id == wanted)
            .cloned()
            .or_else(|| self.config.presets.first().cloned())
            .unwrap_or_default()
    }

    pub fn open(
        &mut self,
        url_override: Option<&str>,
        preset_id: Option<&str>,
        width_override: Option<u32>,
        height_override: Option<u32>,
        over_games_override: Option<bool>,
        monitor_rect: RECT,
        island_offset_x: i32,
        island_height: i32,
    ) -> Result<String, String> {
        let preset = self.resolve_preset(preset_id);
        let raw_url = url_override.unwrap_or(&preset.url);
        let valid_url = validate_drawer_url(raw_url)?;

        let w = width_override.unwrap_or(preset.width).clamp(320, 1200);
        let h = height_override.unwrap_or(preset.height).clamp(280, 960);
        let over_games = over_games_override.unwrap_or(self.config.over_games);

        self.close();

        let studio_exe = find_studio_exe().ok_or_else(|| {
            "drop_studio.exe not found next to drop_core.exe".to_string()
        })?;

        let mon_w = (monitor_rect.right - monitor_rect.left).max(640);
        let center_x = monitor_rect.left + mon_w / 2 + island_offset_x;
        let x = (center_x - (w as i32) / 2)
            .clamp(monitor_rect.left + 8, monitor_rect.right - (w as i32) - 8);
        let y = monitor_rect.top + island_height.max(32) + 12;

        let mut cmd = Command::new(&studio_exe);
        cmd.arg("--web-drawer")
            .arg(&valid_url)
            .arg("--x")
            .arg(x.to_string())
            .arg("--y")
            .arg(y.to_string())
            .arg("--w")
            .arg(w.to_string())
            .arg("--h")
            .arg(h.to_string());
        if over_games {
            cmd.arg("--over-games");
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed spawning web drawer: {e}"))?;
        log_info(&format!("WebDrawer opened {} ({}x{} at {},{})", valid_url, w, h, x, y));
        self.child = Some(child);
        self.active_url = Some(valid_url.clone());
        Ok(valid_url)
    }

    pub fn close(&mut self) -> bool {
        if let Some(mut ch) = self.child.take() {
            match ch.try_wait() {
                Ok(Some(_)) => {
                    self.active_url = None;
                    return true;
                }
                _ => {
                    if let Err(e) = ch.kill() {
                        log_warn(&format!("WebDrawer child kill warning: {e}"));
                    }
                    let _ = ch.wait();
                    self.active_url = None;
                    return true;
                }
            }
        }
        self.active_url = None;
        false
    }

    pub fn toggle(
        &mut self,
        url_override: Option<&str>,
        preset_id: Option<&str>,
        monitor_rect: RECT,
        island_offset_x: i32,
        island_height: i32,
    ) -> Result<bool, String> {
        if self.is_open() {
            self.close();
            Ok(false)
        } else {
            self.open(
                url_override,
                preset_id,
                None,
                None,
                None,
                monitor_rect,
                island_offset_x,
                island_height,
            )?;
            Ok(true)
        }
    }

    pub fn shutdown(&mut self) {
        self.close();
    }
}

fn find_studio_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidates = [
        dir.join("drop_studio.exe"),
        dir.join("../../../studio/src-tauri/target/release/drop_studio.exe"),
        dir.join("../../../studio/src-tauri/target/debug/drop_studio.exe"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}
