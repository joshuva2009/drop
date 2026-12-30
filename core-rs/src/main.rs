#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "256"]

mod agent_hub;
mod audio_controls;
mod audio_visualizer;
mod calendar_hub;
mod camera_mirror;
mod capture;
mod clipboard_manager;
mod config_store;
mod data_providers;
mod desktop_host;
mod drop_beam;
mod file_shelf;
mod focus_hub;
mod game_strip;
mod gif_player;
mod glass_material;
mod hotkeys;
mod ipc_server;
mod island;
mod island_icons;
mod logging;
mod media_controller;
mod notifications;
mod pause_monitor;
mod playtime;
mod profiles;
mod quick_tools;
mod start_menu;
mod startup_registry;
mod stream_tools;
mod translucent_tb;
mod tray_icon;
mod typography;
mod video_engine;
mod web_drawer;
mod widgets;

use agent_hub::{AgentHub, AGENT_EVT_NEEDS_INPUT, AGENT_PROC_TIMER_ID, WM_AGENT_EVENT};
use audio_controls::{
    has_camera_device, play_test_chime, AudioControls, AUDIO_EVT_CALL, AUDIO_EVT_DEVICE,
    AUDIO_EVT_SESSION_CREATED, AUDIO_EVT_VOLUME, WM_AUDIO_EVENT,
};
use audio_visualizer::{AudioVisualizer, WM_VISUALIZER_FRAME};
use calendar_hub::{
    current_unix_epoch_sec, open_meeting_url, CalendarHub, PendingIcsResult,
    CALENDAR_REFRESH_TIMER_ID, WM_CALENDAR_ICS_LOADED,
};
use camera_mirror::{CameraMirror, WM_CAMERA_FRAME};
use capture::{capture_primary_screenshot, RecordToggleResult, ScreenRecorder};
use clipboard_manager::ClipboardManager;
use config_store::{load_config, save_config, CoreConfig};
use data_providers::{
    DataProviders, BATTERY_POLL_TIMER_ID, GITHUB_POLL_TIMER_ID, SOCIAL_POLL_TIMER_ID,
    SYSTEM_POLL_TIMER_ID, TICKER_POLL_TIMER_ID, WEATHER_POLL_TIMER_ID, WM_PROVIDER_UPDATED,
};
use desktop_host::{DesktopHost, MonitorMode, WM_HOST_RESIZED};
use drop_beam::{
    DeckCommand, DropBeam, BEAM_EVT_CONTROL, BEAM_EVT_FILE_RECEIVED, BEAM_EVT_PAIR_REQUEST,
    BEAM_IDLE_TIMER_ID, WM_BEAM_EVENT,
};
use drop_shared::{
    BentoTodoItem, CalendarEventItem, IslandConfig, IpcRequest, IpcResponse, MountedWidgetConfig,
    PackContext, PinnedApp, PlaylistConfig, SetupProfile, TbStateRule, TranslucentTbConfig,
    WebDrawerPreset,
};
use file_shelf::{
    FileShelf, SHELF_EVT_DROP, SHELF_EVT_ENTER, SHELF_EVT_LEAVE, WM_SHELF_DRAG_EVENT,
};
use focus_hub::{
    FocusHub, HYDRATION_TIMER_ID, POMODORO_TIMER_ID, REMINDER_DUE_TIMER_ID, STOPWATCH_TIMER_ID,
};
use game_strip::{GameFpsStrip, GAME_STRIP_TIMER_ID};
use gif_player::{GifPlayer, GIF_FRAME_TIMER_ID};
use hotkeys::{
    GlobalHotkeys, HOTKEY_GAME_STRIP, HOTKEY_ISLAND, HOTKEY_LOCK, HOTKEY_MIC_MUTE, HOTKEY_NEXT,
    HOTKEY_PAUSE, HOTKEY_PEEK_WIDGETS, HOTKEY_RESTORE_TASKBAR, HOTKEY_START_MENU,
};
use ipc_server::{IpcServer, PendingIpcCall, WM_IPC_DISPATCH};
use island::{DropIsland, IslandAction, IslandTab, WM_ISLAND_ACTION};
use logging::{init_logging, log_error, log_info, log_warn};
use media_controller::{MediaController, WM_MEDIA_STATE_UPDATED};
use notifications::{NotificationsMirror, NOTIFY_EVT_NEW, WM_NOTIFY_EVENT};
use pause_monitor::{pause_flags, PauseMonitor, OCCLUSION_TIMER_ID, WM_PAUSE_EVAL_REQUEST};
use playtime::{format_duration, PlayTimeTracker};
use quick_tools::{
    connect_wifi_profile, disconnect_wifi, get_battery_summary, get_power_mode,
    is_night_light_enabled, is_wifi_connected, launch_bluetooth_settings,
    launch_night_light_settings, launch_screen_snip, launch_sound_settings, launch_wifi_settings,
    list_bluetooth_devices, list_wifi_networks, query_radios_state, set_power_mode,
    set_windows_toast_dnd, toggle_bluetooth_device_audio, toggle_night_light, toggle_radio_kind,
    BtDeviceEntry, Eyedropper, WifiNetworkEntry, WM_EYEDROPPER_RESULT,
};

const WM_RADIO_STATE_REFRESH: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 249;
const WM_CONTROLS_LISTS_READY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 250;
use serde_json::json;
use start_menu::{
    execute_launch_target, system_lock, system_sleep, StartAction, StartMenuLauncher,
    WM_START_MENU_ACTION,
};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
use stream_tools::{
    StreamTools, EXPORT_WATCH_TIMER_ID, STREAM_EVT_EXPORT_DONE, WM_STREAM_EVENT,
};
use translucent_tb::{
    ensure_native_taskbar_shown, get_native_autohide, get_taskbar_alignment,
    restore_native_tb_appearance, rule_from_surface_preset, set_native_autohide,
    set_taskbar_alignment, TranslucentTbManager, TB_CONTRAST_TIMER_ID,
};
use tray_icon::{get_memory_mb, tray_cmd, TrayIcon, TrayState, WM_TRAY_CALLBACK};
use video_engine::{ScalingMode, VideoEngine, COLD_PAUSE_TIMER_ID, WM_MEDIA_ENGINE_EVENT};
use web_drawer::WebDrawerManager;
use widgets::{
    log_widget_ready, WidgetLiveExtras, WidgetRuntime, WidgetUiAction, CLOCK_TIMER_ID,
    WIDGET_FLIP_TIMER_ID, WIDGET_NOTES_COPY_TIMER_ID, WIDGET_SECOND_TIMER_ID,
    WIDGET_SLOW_TIMER_ID, WIDGET_TRIM_TIMER_ID, WM_WIDGET_CLICK, WM_WIDGET_DATA_READY,
    WM_WIDGET_DBLCLICK, WM_WIDGET_DRAG_BEGIN, WM_WIDGET_DRAG_END, WM_WIDGET_DRAG_MOVE,
    WM_WIDGET_HOVER, WM_WIDGET_MOVED, WM_WIDGET_RCLICK, WM_WIDGET_RESIZED, WM_WIDGET_SCROLL,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, RECT,
    WPARAM,
};
use windows::Win32::Media::MediaFoundation::{MFShutdown, MFStartup, MFSTARTUP_FULL, MF_VERSION};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, KillTimer, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SetTimer, SetWindowLongPtrW, SystemParametersInfoW, TranslateMessage,
    UnregisterClassW, CREATESTRUCTW, GWLP_USERDATA, MSG, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMESUSPEND, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER,
    SPI_SETDESKWALLPAPER, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_HOTKEY, WM_NCCREATE, WM_POWERBROADCAST, WM_TIMER, WM_WTSSESSION_CHANGE,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

const CONTROLLER_CLASS: PCWSTR = w!("DropCoreControllerWindow");
const WATCHDOG_TIMER_ID: usize = 2001;
const PLAYLIST_TIMER_ID: usize = 1005;
const CLEARTEXT_EQ_TIMER_ID: usize = 3041;
const WORKING_SET_TRIM_TIMER_ID: usize = 4096;

struct AppState {
    controller_hwnd: HWND,
    taskbar_created_msg: u32,
    original_wallpaper: [u16; 260],
    has_original_wallpaper: bool,
    silent_mode: bool,

    config: CoreConfig,
    desktop_host: DesktopHost,
    video_engine: VideoEngine,
    pause_monitor: PauseMonitor,
    media_controller: MediaController,
    data_providers: DataProviders,
    widget_runtime: WidgetRuntime,
    clipboard: ClipboardManager,
    audio: AudioControls,
    audio_visualizer: AudioVisualizer,
    gif_player: GifPlayer,
    playtime: PlayTimeTracker,
    eyedropper: Eyedropper,
    screen_recorder: ScreenRecorder,
    shelf: FileShelf,
    beam: DropBeam,
    focus: FocusHub,
    agent_hub: AgentHub,
    game_strip: GameFpsStrip,
    notifications: NotificationsMirror,
    web_drawer: WebDrawerManager,
    stream_tools: StreamTools,
    translucent_tb: TranslucentTbManager,
    calendar: CalendarHub,
    camera: CameraMirror,
    start_menu: StartMenuLauncher,
    island: DropIsland,
    hotkeys: GlobalHotkeys,
    tray_icon: TrayIcon,

    eq_phase: u32,
    eq_timer_active: bool,
    tb_contrast_timer_active: bool,
    calendar_tick_count: u32,
    auto_matched_profile: Option<String>,
    last_fg_exe: String,
}

impl AppState {
    fn primary_monitor_rect(&self) -> RECT {
        let mons = self.desktop_host.monitors();
        mons.iter()
            .find(|m| m.info.is_primary)
            .or_else(|| mons.first())
            .map(|m| RECT {
                left: m.info.x,
                top: m.info.y,
                right: m.info.x + m.info.width as i32,
                bottom: m.info.y + m.info.height as i32,
            })
            .unwrap_or(RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            })
    }

    fn sync_media_interest(&mut self) {
        self.media_controller.set_interest(
            self.island.config().enabled,
            self.data_providers.has_media_subscribers(),
            self.island.config().lyrics_enabled || self.widget_runtime.has_lyrics_widget(),
        );
    }

    fn sync_clipboard_to_island(&self) {
        let items = self.clipboard.list_filtered("all");
        let mut thumbs = HashMap::new();
        for e in self.clipboard.entries() {
            if e.kind == "images" && !e.thumb_bgra.is_empty() {
                thumbs.insert(e.id, (e.thumb_w, e.thumb_h, e.thumb_bgra.clone()));
            }
        }
        self.island.set_clipboard(items, thumbs);
    }

    fn sync_shelf_to_island_and_beam(&self) {
        let items = self.shelf.items().to_vec();
        self.island.set_shelf(items.clone());
        self.beam.sync_shelf(&items);
    }

    fn sync_beam_to_island(&self) {
        self.island.set_beam_status(self.beam.status());
    }

    fn sync_focus_to_island(&mut self) {
        let snap = self.focus.snapshot();
        self.island
            .set_focus(snap.clone(), self.focus.reminders().to_vec());
        self.widget_runtime
            .set_focus_snapshot(snap, &self.data_providers);
    }

    fn handle_beam_actions(&mut self) {
        for cmd in self.beam.take_pending_actions() {
            match cmd {
                DeckCommand::Media { action } => match action.as_str() {
                    "play_pause" => self.media_controller.play_pause(),
                    "next" => self.media_controller.next_track(),
                    "prev" => self.media_controller.prev_track(),
                    _ => {}
                },
                DeckCommand::Volume { level } => {
                    self.audio.set_master_volume(level);
                    self.island.set_audio_state(&self.audio);
                }
                DeckCommand::Drop { action } => match action.as_str() {
                    "toggle_pause" => {
                        let next = !self.pause_monitor.is_manual_paused();
                        self.pause_monitor.set_manual_paused(next);
                        self.sync_video_pause();
                    }
                    "next_wallpaper" => {
                        let _ = self.step_playlist(true);
                    }
                    "toggle_mic" => {
                        self.audio.toggle_mic_mute(None);
                        self.island.set_audio_state(&self.audio);
                    }
                    "toggle_lock_widgets" => {
                        let next = !self.widget_runtime.is_locked();
                        self.widget_runtime.set_locked(next);
                        self.persist_config();
                        self.sync_tray_state();
                        self.sync_island_state();
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn sync_island_state(&self) {
        self.island.set_wallpaper_state(
            self.pause_monitor.is_paused(),
            self.widget_runtime.is_locked(),
        );
        self.island
            .set_fullscreen_hidden(self.pause_monitor.is_primary_fullscreen());
        self.island.set_app_tuck_state(
            self.pause_monitor.is_primary_any_app_active(),
            self.pause_monitor.is_primary_top_bezel_covered(),
        );
    }

    fn sync_system_to_island(&mut self) {
        let pm = get_power_mode();
        let wifi = is_wifi_connected();
        let (has_bat, bat_pct, ac) = get_battery_summary();
        let nl = is_night_light_enabled();
        self.island
            .set_system_status(pm, wifi, has_bat, bat_pct, ac);
        self.island
            .set_radio_and_display_status(None, None, Some(nl));
        if !self.controller_hwnd.0.is_null() {
            let hwnd_raw = self.controller_hwnd.0 as isize;
            std::thread::spawn(move || {
                let (w, b) = query_radios_state();
                let wp = match w {
                    Some(true) => 2usize,
                    Some(false) => 1usize,
                    None => 0usize,
                };
                let lp = match b {
                    Some(true) => 2isize,
                    Some(false) => 1isize,
                    None => 0isize,
                };
                unsafe {
                    let _ = PostMessageW(
                        HWND(hwnd_raw as *mut c_void),
                        WM_RADIO_STATE_REFRESH,
                        WPARAM(wp),
                        LPARAM(lp),
                    );
                }
            });
        }
    }

    fn sync_audio_devices_to_island(&mut self) {
        let (render, capture) = self.audio.list_audio_devices();
        let cam = has_camera_device();
        self.island.set_audio_devices(render, capture, cam);
    }

    fn sync_calendar_to_island(&self) {
        let snap = self.calendar.snapshot(current_unix_epoch_sec());
        self.island
            .set_calendar_snapshot(snap.next_event, snap.events_count);
    }

    fn sync_camera_to_island(&self) {
        self.island.set_camera_state(
            self.camera.is_active(),
            self.camera.status_text(),
            self.camera.latest_frame(),
        );
    }

    fn arm_calendar_timer(&self) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, CALENDAR_REFRESH_TIMER_ID);
            let cfg = self.calendar.config();
            if !cfg.events.is_empty() || !cfg.ics_url.trim().is_empty() {
                let _ = SetTimer(self.controller_hwnd, CALENDAR_REFRESH_TIMER_ID, 60_000, None);
            }
        }
    }

    fn active_pack_skin(&self) -> &'static str {
        if self
            .data_providers
            .pack_context()
            .title
            .to_ascii_lowercase()
            .contains("play")
        {
            "play"
        } else {
            "mono"
        }
    }

    fn arm_tb_contrast_timer(&mut self) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        let want = self.translucent_tb.needs_contrast_timer();
        if want == self.tb_contrast_timer_active {
            return;
        }
        unsafe {
            if want {
                let _ = SetTimer(self.controller_hwnd, TB_CONTRAST_TIMER_ID, 1800, None);
            } else {
                let _ = KillTimer(self.controller_hwnd, TB_CONTRAST_TIMER_ID);
            }
        }
        self.tb_contrast_timer_active = want;
    }

    fn evaluate_translucent_tb(&mut self) {
        let accent = self.data_providers.pack_context().accent_color.clone();
        let skin = self.active_pack_skin();
        self.translucent_tb.evaluate(
            self.start_menu.is_open(),
            self.desktop_host.monitors(),
            &accent,
            skin,
        );
        self.arm_tb_contrast_timer();
    }

    fn apply_translucent_tb_config(&mut self, ntb: TranslucentTbConfig) {
        self.config.taskbar.enabled = false;
        self.config.taskbar.hide_native_taskbar = false;
        self.config.taskbar.native_tb = ntb.clone();
        self.hotkeys.set_emergency_taskbar_hotkey(ntb.enabled);
        let accent = self.data_providers.pack_context().accent_color.clone();
        let skin = self.active_pack_skin();
        self.translucent_tb
            .apply_config(ntb, self.start_menu.is_open(), &accent, skin);
        self.arm_tb_contrast_timer();
    }

    fn sync_bento_data_to_island(&mut self) {
        let l2 = self.data_providers.resolve_text("worldclock.label_2", true);
        let t2 = self.data_providers.resolve_text("worldclock.time_2", true);
        let world = format!("{l2} · {t2}");
        let w_temp = self.data_providers.resolve_text("weather.temp", true);
        let w_city = self.data_providers.resolve_text("weather.city", true);
        let w_cond = self.data_providers.resolve_text("weather.condition", true);
        let weather_sub = format!("{w_city} · {w_cond}");
        let cpu = self.data_providers.resolve_text("system.cpu", true);
        let ram = self.data_providers.resolve_text("system.ram", true);
        let pc = format!("CPU {cpu}% · {ram} MB");
        self.island.set_bento_data(world, w_temp, weather_sub, pc);
    }

    fn trigger_screenshot(&mut self) -> Result<String, String> {
        let (png_path, dib) = capture_primary_screenshot()?;
        self.clipboard.copy_dib_silently(&dib);
        self.sync_clipboard_to_island();
        let _ = self.shelf.add_file(&png_path, false);
        self.sync_shelf_to_island_and_beam();
        let fname = PathBuf::from(&png_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("screenshot.png")
            .to_string();
        self.island
            .show_alert("Screenshot Saved", &fname, "#FFFFFF");
        Ok(png_path)
    }

    fn toggle_screen_recording(&mut self) -> Result<(bool, String), String> {
        match self.screen_recorder.toggle()? {
            RecordToggleResult::Started { output_path } => {
                self.island.set_capture_state(true, 0);
                self.island.toggle_expand(Some(false), None);
                Ok((true, output_path))
            }
            RecordToggleResult::Stopped { output_path } => {
                self.island.set_capture_state(false, 0);
                let _ = self.shelf.add_file(&output_path, false);
                self.sync_shelf_to_island_and_beam();
                let fname = PathBuf::from(&output_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("recording.mp4")
                    .to_string();
                self.island.show_alert("Recording Saved", &fname, "#22C55E");
                Ok((false, output_path))
            }
        }
    }

    fn mount_bento_widget_at(&mut self, card: &str, x: i32, y: i32) -> Result<String, String> {
        let wid = match card.to_ascii_lowercase().as_str() {
            "worldclock" => "drop-worldclock",
            "weather" => "drop-weather",
            "battery" => "drop-batteries",
            "pc_stats" => "drop-system",
            "todo" | "focus_timer" => "drop-countdown",
            _ => "drop-clock",
        };
        let w_cfg = MountedWidgetConfig {
            widget_id: wid.to_string(),
            manifest_path: String::new(),
            x,
            y,
            skin: if self
                .config
                .pack_context
                .title
                .to_lowercase()
                .contains("play")
            {
                "play".to_string()
            } else {
                "mono".to_string()
            },
            surface: "obsidian".to_string(),
            palette: "acid-lime".to_string(),
            shape: "rect".to_string(),
            scale: 1.0,
        };
        self.widget_runtime
            .mount_widget(w_cfg, &mut self.data_providers)?;
        self.sync_data_subscriptions();
        self.persist_config();
        self.island.show_alert("Pinned Widget", wid, "#FFFFFF");
        Ok(wid.to_string())
    }

    fn sync_agents_to_island(&mut self) {
        self.island.set_agent_sessions(self.agent_hub.sessions());
    }

    fn sync_notifications_to_island(&mut self) {
        self.island.set_notifications(self.notifications.items());
    }

    fn sync_stream_to_island(&mut self) {
        self.island.set_stream_tools(self.stream_tools.snapshot());
    }

    fn sync_game_strip_visibility(&mut self) {
        let occ = self.pause_monitor.is_primary_occluded();
        self.game_strip.sync_activation(occ);
        self.island.set_game_strip_hidden(self.game_strip.is_active());
    }

    fn sync_data_subscriptions(&mut self) {
        let subs = self.widget_runtime.collect_subscriptions();
        self.data_providers.update_subscriptions(&subs);
        self.audio_visualizer.set_active(
            self.data_providers.has_visualizer_subscribers()
                || self.widget_runtime.has_active_visualizer_edge(),
        );
        let gif_needed = self.data_providers.has_gif_subscribers();
        let wic = self.widget_runtime.shared_factories().1;
        let gif_path = self.data_providers.providers_config().gif_path.clone();
        self.gif_player.sync_source(
            gif_needed,
            &gif_path,
            wic.as_ref(),
            self.pause_monitor.is_paused(),
        );
        self.sync_media_interest();
        self.sync_cleartext_eq_timer();
    }

    fn sync_cleartext_eq_timer(&mut self) {
        let has_ct = self
            .widget_runtime
            .mounted_ids()
            .iter()
            .any(|id| id == "drop-cleartext");
        let playing = self
            .media_controller
            .snapshot()
            .status
            .eq_ignore_ascii_case("playing");
        let want = has_ct && playing;
        if want && !self.eq_timer_active && !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(self.controller_hwnd, CLEARTEXT_EQ_TIMER_ID, 420, None);
            }
            self.eq_timer_active = true;
        } else if !want && self.eq_timer_active && !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, CLEARTEXT_EQ_TIMER_ID);
            }
            self.eq_timer_active = false;
        }
    }

    fn render_widgets_live(&mut self, force: bool) {
        let (bands, _) = self.audio_visualizer.snapshot_bands();
        let pt_rows = self.playtime.top_summary_rows();
        let total_sec = self
            .playtime
            .snapshot((self.pause_monitor.flags() & pause_flags::SESSION_LOCKED) != 0)
            .1;
        let pt_total = format_duration(total_sec);
        let gif_frame = self.gif_player.current_frame();
        let extras = WidgetLiveExtras {
            bands: &bands,
            gif_frame,
            playtime_rows: &pt_rows,
            playtime_total: &pt_total,
            eq_phase: self.eq_phase,
        };
        self.widget_runtime
            .render_dirty_widgets_with_extras(&self.data_providers, force, &extras);
    }

    fn render_matching_live(&mut self, id_prefix: &str) {
        let (bands, _) = self.audio_visualizer.snapshot_bands();
        let pt_rows = self.playtime.top_summary_rows();
        let total_sec = self
            .playtime
            .snapshot((self.pause_monitor.flags() & pause_flags::SESSION_LOCKED) != 0)
            .1;
        let pt_total = format_duration(total_sec);
        let gif_frame = self.gif_player.current_frame();
        let extras = WidgetLiveExtras {
            bands: &bands,
            gif_frame,
            playtime_rows: &pt_rows,
            playtime_total: &pt_total,
            eq_phase: self.eq_phase,
        };
        self.widget_runtime
            .render_matching_widgets(id_prefix, &self.data_providers, &extras);
    }

    fn handle_start_menu_actions(&mut self) {
        for act in self.start_menu.drain_actions() {
            match act {
                StartAction::LaunchEntry(entry) => execute_launch_target(&entry.target),
                StartAction::PowerLock => system_lock(),
                StartAction::PowerSleep => system_sleep(),
                StartAction::OpenStudio => launch_studio_or_notify(&self.tray_icon),
                StartAction::DropAction(cmd) => match cmd.as_str() {
                    "drop:toggle_pause" => {
                        let next = !self.pause_monitor.is_manual_paused();
                        self.pause_monitor.set_manual_paused(next);
                        self.sync_video_pause();
                    }
                    "drop:next_wallpaper" => {
                        let _ = self.step_playlist(true);
                    }
                    "drop:toggle_island" => {
                        self.island.toggle_expand(None, None);
                    }
                    "drop:toggle_beam" => {
                        if self.beam.status().active {
                            self.beam.stop();
                        } else {
                            let _ = self.beam.start();
                        }
                        self.sync_beam_to_island();
                    }
                    "drop:toggle_mic" => {
                        self.audio.toggle_mic_mute(None);
                        self.island.set_audio_state(&self.audio);
                    }
                    "drop:open_studio" => launch_studio_or_notify(&self.tray_icon),
                    "drop:restore_taskbar" => {
                        ensure_native_taskbar_shown();
                        let mut ntb = self.translucent_tb.config().clone();
                        ntb.enabled = false;
                        self.apply_translucent_tb_config(ntb);
                        restore_native_tb_appearance();
                        self.persist_config();
                    }
                    _ => {}
                },
            }
        }
    }

    fn is_other_app_foreground() -> bool {
        unsafe {
            let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let mut pid = 0u32;
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == windows::Win32::System::Threading::GetCurrentProcessId() {
                return false;
            }
            let mut cls = [0u16; 96];
            let len = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(fg, &mut cls) as usize;
            if len == 0 {
                return false;
            }
            let name = String::from_utf16_lossy(&cls[..len]);
            if matches!(
                name.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | "DropWidgetHost"
                    | "DropIslandInput"
                    | "DropIslandVisual"
                    | "DropStartMenuWindow"
            ) {
                return false;
            }
            true
        }
    }

    fn sync_video_pause(&mut self) {
        let paused = self.pause_monitor.is_paused();
        self.video_engine
            .set_auto_muted(paused || Self::is_other_app_foreground());
        self.video_engine
            .sync_pause_states(&self.pause_monitor, self.desktop_host.monitor_mode());
        self.gif_player.update_timer(paused);
        self.widget_runtime.on_occlusion_changed(
            self.pause_monitor.occluded_monitors(),
            self.desktop_host.monitors(),
            &self.data_providers,
        );
        self.sync_game_strip_visibility();
        self.sync_tray_state();
        self.sync_island_state();
    }

    fn sync_wallpaper_accent(&mut self, path: &str) {
        let lower = path.to_ascii_lowercase();
        let is_img = [".png", ".jpg", ".jpeg", ".webp", ".bmp"]
            .iter()
            .any(|ext| lower.ends_with(ext));
        let mut rgb = if is_img {
            let wic = self.widget_runtime.shared_factories().1;
            wallpaper_accent_from_image(wic.as_ref(), path)
        } else {
            None
        };
        if rgb.is_none() {
            rgb = parse_pack_chromatic_rgb(&self.data_providers.pack_context().accent_color);
        }
        if let Some(c) = rgb {
            self.widget_runtime.set_wallpaper_accent_rgb(c);
        }
    }

    fn sync_tray_state(&mut self) {
        let (ws_mb, priv_mb) = get_memory_mb();
        self.tray_icon.update_state(TrayState {
            paused: self.pause_monitor.is_paused(),
            manual_paused: self.pause_monitor.is_manual_paused(),
            widgets_locked: self.widget_runtime.is_locked(),
            pause_on_battery: self.pause_monitor.is_pause_on_battery(),
            has_playlist_next: self.config.playlist.items.len() > 1,
            working_set_mb: ws_mb,
            private_mb: priv_mb,
        });
    }

    fn arm_playlist_timer(&self) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, PLAYLIST_TIMER_ID);
        }
        let p = &self.config.playlist;
        if p.enabled && p.interval_minutes > 0 && p.items.len() > 1 {
            let ms = p.interval_minutes.saturating_mul(60_000).max(5_000);
            unsafe {
                let _ = SetTimer(self.controller_hwnd, PLAYLIST_TIMER_ID, ms, None);
            }
        }
    }

    fn step_playlist(&mut self, forward: bool) -> Option<String> {
        let len = self.config.playlist.items.len();
        if len == 0 {
            return None;
        }
        let next_idx = if len == 1 {
            0
        } else if self.config.playlist.shuffle {
            let tick = unsafe { GetTickCount64() } as usize;
            let cand = tick % len;
            if cand == self.config.playlist.current_index {
                (cand + 1) % len
            } else {
                cand
            }
        } else if forward {
            (self.config.playlist.current_index + 1) % len
        } else if self.config.playlist.current_index == 0 {
            len - 1
        } else {
            self.config.playlist.current_index - 1
        };

        self.config.playlist.current_index = next_idx;
        let path = self.config.playlist.items[next_idx].clone();
        if self.video_engine.load_wallpaper(&path, None) {
            self.sync_video_pause();
            self.persist_config();
            Some(path)
        } else {
            None
        }
    }

    fn persist_config(&mut self) {
        self.config.active_wallpaper = self.video_engine.active_wallpaper().to_string();
        self.config.monitor_mode = self.desktop_host.monitor_mode().as_str().to_string();
        self.config.monitor_wallpapers = self.video_engine.monitor_wallpapers().clone();
        self.config.fps = self.video_engine.target_fps();
        self.config.playback_rate = self.video_engine.playback_rate();
        self.config.auto_pause_fullscreen = self.pause_monitor.is_pause_on_fullscreen();
        self.config.auto_pause_mode = self.pause_monitor.auto_pause_mode().to_string();
        self.config.auto_pause_battery = self.pause_monitor.is_pause_on_battery();
        self.config.font_family = crate::typography::get_font_preference();
        self.config.widgets_locked = self.widget_runtime.is_locked();
        self.config.hotkeys_enabled = self.hotkeys.is_enabled();
        self.config.pack_context = self.data_providers.pack_context().clone();
        self.config.mounted_widgets = self.widget_runtime.mounted_configs();
        self.config.widgets_v2 = self.widget_runtime.export_v2_config();
        self.config.island = self.island.config();
        self.config.reminders = self.focus.reminders().to_vec();
        self.config.focus = self.focus.settings().clone();
        self.config.agent_hub = self.agent_hub.config();
        self.config.game_strip = self.game_strip.config();
        self.config.widget_providers = self.data_providers.providers_config().clone();
        self.config.notifications = self.notifications.config();
        self.config.web_drawer = self.web_drawer.config();
        self.config.stream_tools = self.stream_tools.config();
        self.config.taskbar.enabled = false;
        self.config.taskbar.hide_native_taskbar = false;
        self.config.taskbar.native_tb = self.translucent_tb.config().clone();
        self.config.calendar = self.calendar.config().clone();
        save_config(&self.config);
    }

    fn apply_setup_profile(&mut self, prof: &SetupProfile, is_auto: bool) {
        let mode = MonitorMode::from_str(&prof.monitor_mode);
        if self.desktop_host.set_monitor_mode(mode) {
            self.video_engine.rebind_hosts(self.desktop_host.hosts(), mode);
        }
        self.video_engine
            .set_scaling(ScalingMode::from_str(&prof.scaling));
        self.video_engine.set_target_fps(prof.fps);
        self.video_engine.set_playback_rate(prof.playback_rate);
        self.video_engine.set_muted(prof.muted);
        self.video_engine
            .set_monitor_wallpapers(prof.monitor_wallpapers.clone());
        if !prof.active_wallpaper.is_empty() && PathBuf::from(&prof.active_wallpaper).is_file() {
            let _ = self.video_engine.load_wallpaper(&prof.active_wallpaper, None);
        }
        for (mon_id, wp_path) in &prof.monitor_wallpapers {
            if PathBuf::from(wp_path).is_file() {
                let _ = self.video_engine.load_wallpaper(wp_path, Some(mon_id));
            }
        }

        self.widget_runtime.unmount_all(&mut self.data_providers);
        self.widget_runtime.set_locked(prof.widgets_locked);
        self.data_providers.set_pack_context(prof.pack_context.clone());
        for w_cfg in &prof.mounted_widgets {
            let _ = self
                .widget_runtime
                .mount_widget(w_cfg.clone(), &mut self.data_providers);
        }
        self.widget_runtime
            .render_dirty_widgets(&self.data_providers, true);

        self.widget_runtime.set_island_theme(&prof.island.theme);
        self.island.set_config(prof.island.clone());
        self.island.set_pack_context(prof.pack_context.clone());
        self.evaluate_translucent_tb();
        self.sync_media_interest();
        self.sync_video_pause();

        if is_auto {
            self.auto_matched_profile = Some(prof.name.clone());
            self.island
                .show_alert("Profile · Auto", &prof.name, "#FFFFFF");
        } else {
            self.auto_matched_profile = None;
            self.config.active_profile = prof.name.clone();
            self.persist_config();
            self.island.show_alert("Profile", &prof.name, "#FFFFFF");
        }
    }

    fn check_foreground_profile_trigger(&mut self) {
        let Some((exe, is_self)) = profiles::foreground_exe_name() else {
            return;
        };
        if is_self || exe.is_empty() || exe == self.last_fg_exe {
            return;
        }
        self.last_fg_exe = exe.clone();

        if let Some(matched) = profiles::find_matching_profile(&self.config, &exe).cloned() {
            if self.auto_matched_profile.as_deref() != Some(matched.name.as_str()) {
                self.apply_setup_profile(&matched, true);
            }
        } else if self.auto_matched_profile.is_some() {
            self.auto_matched_profile = None;
            if let Some(def_prof) = profiles::find_default_profile(&self.config).cloned() {
                self.apply_setup_profile(&def_prof, false);
            }
        }
    }

    fn handle_island_actions(&mut self) {
        for act in self.island.drain_actions() {
            match act {
                IslandAction::PersistConfig => self.persist_config(),
                IslandAction::ToggleLyrics(en) => {
                    self.config.island.lyrics_enabled = en;
                    self.media_controller.set_lyrics_enabled(en);
                    self.persist_config();
                }
                IslandAction::MediaPlayPause => self.media_controller.play_pause(),
                IslandAction::MediaNext => self.media_controller.next_track(),
                IslandAction::MediaPrev => self.media_controller.prev_track(),
                IslandAction::MediaSeek(sec) => self.media_controller.seek_seconds(sec),
                IslandAction::RecopyClipboard(id) => {
                    if self.clipboard.recopy_entry(id).is_ok() {
                        self.island.show_alert("Recopied", "Ready to paste", "#FFFFFF");
                    }
                }
                IslandAction::TogglePinClipboard(id, pin) => {
                    self.clipboard.set_pinned(id, pin);
                    self.sync_clipboard_to_island();
                }
                IslandAction::ClearUnpinnedClipboard => {
                    self.clipboard.clear_unpinned();
                    self.sync_clipboard_to_island();
                }
                IslandAction::SetVolume(v) => {
                    self.audio.set_master_volume(v);
                    self.island.set_audio_state(&self.audio);
                }
                IslandAction::ToggleMicMute => {
                    self.audio.toggle_mic_mute(None);
                    self.island.set_audio_state(&self.audio);
                }
                IslandAction::SetBrightness(pct) => {
                    self.audio.set_brightness(pct);
                    self.island.set_audio_state(&self.audio);
                }
                IslandAction::ToggleDnd => {
                    let next = !self.island.dnd_active();
                    self.island.set_dnd_active(next);
                    set_windows_toast_dnd(next);
                }
                IslandAction::ToggleNightLight => {
                    if let Some(next) = toggle_night_light() {
                        self.island
                            .set_radio_and_display_status(None, None, Some(next));
                    } else {
                        launch_night_light_settings();
                    }
                }
                IslandAction::ToggleWifi => {
                    let hwnd_raw = self.controller_hwnd.0 as isize;
                    std::thread::spawn(move || {
                        if let Err(e) = toggle_radio_kind(true) {
                            log_warn(&format!("ToggleWifi failed ({e}); opening settings"));
                            launch_wifi_settings();
                        }
                        let (w, b) = query_radios_state();
                        let wp = match w {
                            Some(true) => 2usize,
                            Some(false) => 1usize,
                            None => 0usize,
                        };
                        let lp = match b {
                            Some(true) => 2isize,
                            Some(false) => 1isize,
                            None => 0isize,
                        };
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut c_void),
                                WM_RADIO_STATE_REFRESH,
                                WPARAM(wp),
                                LPARAM(lp),
                            );
                        }
                    });
                }
                IslandAction::ToggleBluetooth => {
                    let hwnd_raw = self.controller_hwnd.0 as isize;
                    std::thread::spawn(move || {
                        if let Err(e) = toggle_radio_kind(false) {
                            log_warn(&format!("ToggleBluetooth failed ({e}); opening settings"));
                            launch_bluetooth_settings();
                        }
                        let (w, b) = query_radios_state();
                        let wp = match w {
                            Some(true) => 2usize,
                            Some(false) => 1usize,
                            None => 0usize,
                        };
                        let lp = match b {
                            Some(true) => 2isize,
                            Some(false) => 1isize,
                            None => 0isize,
                        };
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut c_void),
                                WM_RADIO_STATE_REFRESH,
                                WPARAM(wp),
                                LPARAM(lp),
                            );
                        }
                    });
                }
                IslandAction::RefreshControlsLists => {
                    let hwnd_raw = self.controller_hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let w_nets = list_wifi_networks();
                        let b_devs = list_bluetooth_devices();
                        let boxed = Box::new((w_nets, b_devs));
                        let ptr = Box::into_raw(boxed) as isize;
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut c_void),
                                WM_CONTROLS_LISTS_READY,
                                WPARAM(0),
                                LPARAM(ptr),
                            );
                        }
                    });
                }
                IslandAction::WifiConnect(profile) => {
                    let hwnd_raw = self.controller_hwnd.0 as isize;
                    std::thread::spawn(move || {
                        if !connect_wifi_profile(&profile) {
                            launch_wifi_settings();
                        }
                        std::thread::sleep(std::time::Duration::from_millis(450));
                        let w_nets = list_wifi_networks();
                        let b_devs = list_bluetooth_devices();
                        let boxed = Box::new((w_nets, b_devs));
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut c_void),
                                WM_CONTROLS_LISTS_READY,
                                WPARAM(0),
                                LPARAM(Box::into_raw(boxed) as isize),
                            );
                        }
                    });
                }
                IslandAction::WifiDisconnect => {
                    let hwnd_raw = self.controller_hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let _ = disconnect_wifi();
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        let w_nets = list_wifi_networks();
                        let b_devs = list_bluetooth_devices();
                        let boxed = Box::new((w_nets, b_devs));
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut c_void),
                                WM_CONTROLS_LISTS_READY,
                                WPARAM(0),
                                LPARAM(Box::into_raw(boxed) as isize),
                            );
                        }
                    });
                }
                IslandAction::BtToggleDevice(addr, connected) => {
                    let hwnd_raw = self.controller_hwnd.0 as isize;
                    std::thread::spawn(move || {
                        if !toggle_bluetooth_device_audio(addr, connected) {
                            launch_bluetooth_settings();
                        }
                        std::thread::sleep(std::time::Duration::from_millis(450));
                        let w_nets = list_wifi_networks();
                        let b_devs = list_bluetooth_devices();
                        let boxed = Box::new((w_nets, b_devs));
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut c_void),
                                WM_CONTROLS_LISTS_READY,
                                WPARAM(0),
                                LPARAM(Box::into_raw(boxed) as isize),
                            );
                        }
                    });
                }
                IslandAction::OpenSoundSettings => launch_sound_settings(),
                IslandAction::SetPowerMode(mode) => {
                    if let Ok(canon) = set_power_mode(mode) {
                        self.sync_system_to_island();
                        self.island.show_alert("Power Mode", canon, "#FFFFFF");
                    }
                }
                IslandAction::AudioSetDefaultDevice(dev_id) => {
                    if self.audio.set_default_audio_device(&dev_id) {
                        self.island.set_audio_state(&self.audio);
                        self.sync_audio_devices_to_island();
                    }
                }
                IslandAction::AudioTestChime => play_test_chime(),
                IslandAction::CaptureScreenshot => {
                    if let Err(e) = self.trigger_screenshot() {
                        self.island.show_alert("Screenshot Error", &e, "#EF4444");
                    }
                }
                IslandAction::LaunchSnip => launch_screen_snip(),
                IslandAction::CaptureRecordToggle => {
                    if let Err(e) = self.toggle_screen_recording() {
                        self.island.show_alert("Recorder Error", &e, "#EF4444");
                    }
                }
                IslandAction::LaunchQuickApp(slot) => {
                    if let Some(app) = self.island.config().quick_apps.get(slot).cloned() {
                        if !app.exe_path.is_empty() {
                            execute_launch_target(&app.exe_path);
                        }
                    }
                }
                IslandAction::DeleteClipboardEntry(cid) => {
                    self.clipboard.delete_entry(cid);
                    self.sync_clipboard_to_island();
                }
                IslandAction::OpenStudio => launch_studio_or_notify(&self.tray_icon),
                IslandAction::ShelfOpen(id) => self.shelf.open_item(id),
                IslandAction::ShelfReveal(id) => self.shelf.reveal_item(id),
                IslandAction::ShelfRemove(id) => {
                    self.shelf.remove(id);
                    self.sync_shelf_to_island_and_beam();
                }
                IslandAction::ShelfClear => {
                    self.shelf.clear();
                    self.sync_shelf_to_island_and_beam();
                }
                IslandAction::ShelfDragOut(id) => self.shelf.start_drag_out(id),
                IslandAction::StartBeam => {
                    if self.beam.start().is_ok() {
                        self.sync_shelf_to_island_and_beam();
                        let snap = self.media_controller.snapshot();
                        self.beam
                            .sync_media(&snap.title, &snap.artist, &snap.status, self.audio.volume());
                        self.sync_beam_to_island();
                    }
                }
                IslandAction::StopBeam => {
                    self.beam.stop();
                    self.sync_beam_to_island();
                }
                IslandAction::ApproveBeamPair(req_id) => {
                    if let Some(dev) = self.beam.approve_pair(req_id.as_deref()) {
                        self.sync_beam_to_island();
                        self.island.show_alert("Paired", &dev, "#22C55E");
                    }
                }
                IslandAction::DenyBeamPair(req_id) => {
                    self.beam.deny_pair(req_id.as_deref());
                    self.sync_beam_to_island();
                }
                IslandAction::CompleteReminder(id) => {
                    self.focus.complete_reminder(id);
                    self.sync_focus_to_island();
                    self.persist_config();
                }
                IslandAction::SnoozeReminder(id) => {
                    self.focus.snooze_reminder(id, 10);
                    self.sync_focus_to_island();
                    self.persist_config();
                }
                IslandAction::TimerToggle => {
                    let act = if self.focus.snapshot().pomodoro_running {
                        "pause"
                    } else {
                        "start"
                    };
                    self.focus.timer_action(act, None, None, None);
                    self.sync_focus_to_island();
                }
                IslandAction::TimerReset => {
                    self.focus.timer_action("reset", None, None, None);
                    self.sync_focus_to_island();
                }
                IslandAction::StopwatchToggle => {
                    let act = if self.focus.snapshot().stopwatch_running {
                        "pause"
                    } else {
                        "start"
                    };
                    self.focus.stopwatch_action(act);
                    self.sync_focus_to_island();
                }
                IslandAction::StopwatchLap => {
                    self.focus.stopwatch_action("lap");
                    self.sync_focus_to_island();
                }
                IslandAction::StopwatchReset => {
                    self.focus.stopwatch_action("reset");
                    self.sync_focus_to_island();
                }
                IslandAction::AgentFocus(sid) => {
                    let _ = self.agent_hub.focus_session(&sid);
                }
                IslandAction::AgentDismiss(sid) => {
                    self.agent_hub.clear(Some(&sid));
                    self.sync_agents_to_island();
                }
                IslandAction::AgentClearAll => {
                    self.agent_hub.clear(None);
                    self.sync_agents_to_island();
                }
                IslandAction::PinWidgetToDesktop(wid) => {
                    let offset = (self.widget_runtime.mounted_ids().len() as i32) * 36;
                    let mon = self.primary_monitor_rect();
                    let w_cfg = MountedWidgetConfig {
                        widget_id: wid.to_string(),
                        manifest_path: String::new(),
                        x: mon.left + 64 + offset,
                        y: mon.top + 80 + offset,
                        skin: self.config.pack_context.title.to_lowercase().contains("play")
                            .then(|| "play".to_string())
                            .unwrap_or_else(|| "mono".to_string()),
                        surface: "obsidian".to_string(),
                        palette: "acid-lime".to_string(),
                        shape: "rect".to_string(),
                        scale: 1.0,
                    };
                    if self
                        .widget_runtime
                        .mount_widget(w_cfg, &mut self.data_providers)
                        .is_ok()
                    {
                        self.sync_media_interest();
                        self.persist_config();
                        self.island.show_alert("Pinned to Desktop", wid, "#FFFFFF");
                    }
                }
                IslandAction::BentoMountAt(card, x, y) => {
                    let _ = self.mount_bento_widget_at(&card, x, y);
                }
                IslandAction::BentoToggleTodo(tid) => {
                    let mut icfg = self.island.config();
                    if let Some(t) = icfg.todo_items.iter_mut().find(|item| item.id == tid) {
                        t.done = !t.done;
                    }
                    self.island.set_config(icfg);
                    self.persist_config();
                }
                IslandAction::NotifyDismiss(nid) => {
                    self.notifications.dismiss(nid);
                    self.sync_notifications_to_island();
                }
                IslandAction::NotifyClearAll => {
                    self.notifications.clear();
                    self.sync_notifications_to_island();
                }
                IslandAction::NotificationsMarkRead => {
                    self.notifications.mark_all_read();
                    self.sync_notifications_to_island();
                }
                IslandAction::WebDrawerToggle(preset_opt) => {
                    let mon = self.primary_monitor_rect();
                    let ic = self.island.config();
                    match self.web_drawer.toggle(
                        None,
                        preset_opt.as_deref(),
                        mon,
                        ic.offset_x,
                        244,
                    ) {
                        Ok(open) => self.island.set_web_drawer_open(open),
                        Err(e) => self.island.show_alert("Web Drawer", &e, "#EF4444"),
                    }
                }
                IslandAction::ObsRecordToggle => {
                    let _ = self.stream_tools.send_obs_request("ToggleRecord");
                }
                IslandAction::ObsRecordPause => {
                    let _ = self.stream_tools.send_obs_request("ToggleRecordPause");
                }
                IslandAction::ObsStreamToggle => {
                    let _ = self.stream_tools.send_obs_request("ToggleStream");
                }
                IslandAction::ProgressClear(id_opt) => {
                    self.stream_tools.clear_progress(id_opt.as_deref());
                    self.sync_stream_to_island();
                }
                IslandAction::CalendarJoin => {
                    let snap = self.calendar.snapshot(current_unix_epoch_sec());
                    if let Some(ev) = snap.next_event {
                        if !open_meeting_url(&ev.meeting_url) {
                            self.island.show_alert("Meeting", "No valid join link", "#EF4444");
                        }
                    }
                }
                IslandAction::ToggleCameraMirror => {
                    self.camera.toggle(self.controller_hwnd);
                    self.sync_camera_to_island();
                }
                IslandAction::StopCameraMirror => {
                    if self.camera.is_active() {
                        self.camera.stop();
                        self.sync_camera_to_island();
                    }
                }
            }
        }
    }

    fn engine_state_label(&self) -> &'static str {
        if !self.video_engine.has_wallpaper() {
            return "idle";
        }
        let flags = self.pause_monitor.flags();
        if flags == pause_flags::NONE {
            "playing"
        } else if self.video_engine.is_cold_paused() {
            "paused_cold"
        } else if (flags & pause_flags::SESSION_LOCKED) != 0 {
            "paused_locked"
        } else if (flags & pause_flags::FULLSCREEN_OR_MAX) != 0 {
            "paused_fullscreen"
        } else if (flags & pause_flags::BATTERY) != 0 {
            "paused_battery"
        } else {
            "paused_manual"
        }
    }

    fn handle_ipc(&mut self, req: IpcRequest) -> IpcResponse {
        let id = req.id.clone();
        let p = &req.payload;

        match req.cmd.as_str() {
            "get_stats" => {
                let (ws_mb, priv_mb) = get_memory_mb();
                let icfg = self.island.config();
                let rec_active = self.screen_recorder.is_recording();
                let rec_elapsed = self.screen_recorder.elapsed_seconds();
                let media_snap = self.media_controller.snapshot();
                let cur_lyric = media_snap
                    .current_lyric_line()
                    .map(|(_, cur, _)| cur.to_string())
                    .unwrap_or_default();
                let profile_summaries: Vec<serde_json::Value> = self
                    .config
                    .profiles
                    .iter()
                    .map(|prof| {
                        json!({
                            "name": prof.name,
                            "bound_apps": prof.bound_apps,
                            "is_default": prof.is_default,
                        })
                    })
                    .collect();
                let csnap = self.calendar.snapshot(current_unix_epoch_sec());
                let calendar_json = json!({
                    "ics_url": csnap.ics_url,
                    "events_count": csnap.events_count,
                    "next_event": csnap.next_event.map(|n| json!({
                        "id": n.id,
                        "title": n.title,
                        "start_epoch_sec": n.start_epoch_sec,
                        "duration_min": n.duration_min,
                        "meeting_url": n.meeting_url,
                        "countdown_label": n.countdown_label,
                        "is_live": n.is_live,
                        "is_soon": n.is_soon,
                    })),
                    "upcoming": csnap.upcoming,
                });
                let data = json!({
                    "ok": true,
                    "state": self.engine_state_label(),
                    "paused": self.pause_monitor.is_paused(),
                    "pause_flags": self.pause_monitor.flags(),
                    "auto_pause_mode": self.pause_monitor.auto_pause_mode(),
                    "pause_reason": self.pause_monitor.pause_reason(),
                    "font_family": self.island.font_info().0,
                    "active_font_name": self.island.font_info().1,
                    "sf_pro_installed": self.island.font_info().2,
                    "ram_mb": (ws_mb * 100.0).round() / 100.0,
                    "private_mb": (priv_mb * 100.0).round() / 100.0,
                    "fps": self.video_engine.target_fps(),
                    "muted": self.video_engine.muted(),
                    "swapchain_handle": self.video_engine.swapchain_handle() as usize,
                    "active_wallpaper": self.video_engine.active_wallpaper(),
                    "media_kind": self.video_engine.media_kind().as_str(),
                    "playback_rate": self.video_engine.playback_rate(),
                    "hotkeys_enabled": self.hotkeys.is_enabled(),
                    "cold_pause_sec": self.config.cold_pause_sec,
                    "monitor_mode": self.desktop_host.monitor_mode().as_str(),
                    "monitors": self.desktop_host.monitor_infos(),
                    "monitor_wallpapers": self.video_engine.monitor_wallpapers(),
                    "playlist": self.config.playlist,
                    "video_width": self.video_engine.video_width(),
                    "video_height": self.video_engine.video_height(),
                    "supported_codecs": self.video_engine.supported_codecs(),
                    "mounted_widgets": self.widget_runtime.mounted_ids(),
                    "mounted_widget_scales": self.widget_runtime.mounted_configs().into_iter().map(|w| (w.widget_id, (w.scale * 100.0).round() / 100.0)).collect::<HashMap<String, f32>>(),
                    "widgets_locked": self.widget_runtime.is_locked(),
                    "widget_count": self.widget_runtime.mounted_ids().len(),
                    "widget_renders_total": self.widget_runtime.widget_renders_total(),
                    "widget_occluded": self.widget_runtime.is_any_occluded(),
                    "active_widget_kinds": self.widget_runtime.active_widget_kinds(),
                    "desktop_peek_active": self.widget_runtime.is_desktop_peek_active(),
                    "widgets_v2": self.widget_runtime.list_json(self.desktop_host.monitors()),
                    "launch_at_startup": startup_registry::is_launch_at_startup_enabled(),
                    "gpu_adapter": self.video_engine.gpu_adapter(),
                    "power_mode": get_power_mode(),
                    "visualizer_active": self.audio_visualizer.is_active(),
                    "visualizer_silent": self.audio_visualizer.is_silent_idle(),
                    "gif_frames": self.gif_player.frame_count(),
                    "capture": {
                        "recording": rec_active,
                        "elapsed_sec": rec_elapsed,
                    },
                    "island": {
                        "enabled": icfg.enabled,
                        "style": icfg.style,
                        "theme": icfg.theme,
                        "accent_hex": icfg.accent_hex,
                        "scrubber_style": icfg.scrubber_style,
                        "resting_music_style": icfg.resting_music_style,
                        "motion_mode": icfg.motion_mode,
                        "acrylic_backdrop": icfg.acrylic_backdrop,
                        "hide_on_fullscreen": icfg.hide_on_fullscreen,
                        "smart_dodge": icfg.smart_dodge,
                        "tuck_mode": icfg.tuck_mode,
                        "nav_tabs": icfg.nav_tabs,
                        "tucked": self.island.is_tucked(),
                        "reminders_over_fullscreen": icfg.reminders_over_fullscreen,
                        "clipboard_alerts": icfg.clipboard_alerts,
                        "lyrics_enabled": icfg.lyrics_enabled,
                        "offset_x": icfg.offset_x,
                        "pinned": icfg.pinned,
                        "quick_apps": icfg.quick_apps,
                        "bento_cards": icfg.bento_cards,
                        "todo_items": icfg.todo_items,
                        "state": if self.island.is_tucked() { "tucked" } else { self.island.view_state().as_str() },
                        "active_tab": self.island.active_tab().as_str(),
                        "x": self.island.rendered_rect().0,
                        "y": self.island.rendered_rect().1,
                        "w": self.island.rendered_rect().2,
                        "h": self.island.rendered_rect().3,
                        "render_count": self.island.render_count(),
                        "render_errors": self.island.render_errors(),
                        "visual_visible": self.island.diagnostics_hw().0,
                        "visual_rect": [self.island.diagnostics_hw().1 .0, self.island.diagnostics_hw().1 .1, self.island.diagnostics_hw().1 .2, self.island.diagnostics_hw().1 .3],
                        "input_visible": self.island.diagnostics_hw().2,
                        "input_rect": [self.island.diagnostics_hw().3 .0, self.island.diagnostics_hw().3 .1, self.island.diagnostics_hw().3 .2, self.island.diagnostics_hw().3 .3],
                        "font_family": self.island.ui_font(),
                        "renderer": self.island.renderer_name(),
                    },
                    "audio": {
                        "mic_muted": self.audio.mic_muted(),
                        "call_active": self.audio.call_active(),
                        "call_seconds": self.audio.call_seconds(),
                        "volume": (self.audio.volume() * 100.0).round() / 100.0,
                        "volume_muted": self.audio.volume_muted(),
                        "brightness": self.audio.brightness_pct(),
                        "brightness_supported": self.audio.brightness_supported(),
                    },
                    "media": {
                        "title": media_snap.title,
                        "artist": media_snap.artist,
                        "album": media_snap.album,
                        "status": media_snap.status,
                        "has_artwork": !media_snap.artwork_bytes.is_empty(),
                        "position_sec": (media_snap.effective_position_sec() * 10.0).round() / 10.0,
                        "duration_sec": (media_snap.duration_sec * 10.0).round() / 10.0,
                        "lyrics_status": media_snap.lyrics_status,
                        "current_lyric": cur_lyric,
                    },
                    "clipboard_count": self.clipboard.total_count(),
                    "shelf_count": self.shelf.items().len(),
                    "shelf_items": self.shelf.items(),
                    "beam": self.beam.status(),
                    "focus": self.focus.snapshot(),
                    "reminders": self.focus.reminders(),
                    "profiles": profile_summaries,
                    "active_profile": self.config.active_profile,
                    "auto_matched_profile": self.auto_matched_profile,
                    "agent_hub": {
                        "config": self.agent_hub.config(),
                        "hook_url": self.agent_hub.hook_url(),
                        "sessions": self.agent_hub.sessions(),
                    },
                    "game_strip": self.game_strip.snapshot(),
                    "game_strip_config": self.game_strip.config(),
                    "widget_providers": self.data_providers.providers_config(),
                    "notifications": {
                        "config": self.notifications.config(),
                        "unread_count": self.notifications.unread_count(),
                        "items": self.notifications.items(),
                    },
                    "web_drawer": {
                        "open": self.web_drawer.is_open(),
                        "active_url": self.web_drawer.active_url(),
                        "config": self.web_drawer.config(),
                    },
                    "stream_tools": self.stream_tools.snapshot(),
                    "stream_tools_config": self.stream_tools.config(),
                    "taskbar": {
                        "config": self.config.taskbar,
                        "native_tb": self.translucent_tb.config(),
                        "native_tb_state": self.translucent_tb.state_label(),
                        "backend": self.translucent_tb.backend_label(),
                        "contrast_boost": self.translucent_tb.contrast_boost_active(),
                        "alignment": get_taskbar_alignment(),
                        "autohide": get_native_autohide(),
                    },
                    "calendar": calendar_json,
                    "camera_mirror_active": self.camera.is_active(),
                    "start_menu_open": self.start_menu.is_open(),
                });
                IpcResponse::ok(id, data)
            }

            "set_wallpaper" => {
                let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
                if path.is_empty() {
                    return IpcResponse::err(id, "Missing wallpaper 'path'");
                }
                let monitor_id = p.get("monitor_id").and_then(|v| v.as_str());
                if let Some(scaling) = p.get("scaling").and_then(|v| v.as_str()) {
                    self.config.scaling = scaling.to_string();
                    self.video_engine.set_scaling(ScalingMode::from_str(scaling));
                }
                if let Some(fps) = p.get("fps").and_then(|v| v.as_u64()) {
                    self.video_engine.set_target_fps(fps as u32);
                }
                if let Some(muted) = p.get("muted").and_then(|v| v.as_bool()) {
                    self.config.muted = muted;
                    self.video_engine.set_muted(muted);
                }

                if self.video_engine.load_wallpaper(path, monitor_id) {
                    self.sync_wallpaper_accent(path);
                    self.pause_monitor
                        .grant_preview_grace(self.desktop_host.monitors());
                    self.sync_video_pause();
                    self.render_widgets_live(false);
                    self.persist_config();
                    self.sync_tray_state();
                    IpcResponse::ok(
                        id,
                        json!({
                            "active_wallpaper": self.video_engine.active_wallpaper(),
                            "media_kind": self.video_engine.media_kind().as_str()
                        }),
                    )
                } else {
                    IpcResponse::err(id, format!("Failed loading wallpaper '{path}'"))
                }
            }

            "set_monitor_mode" => {
                let mode_str = p
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("per_monitor");
                let mode = MonitorMode::from_str(mode_str);
                if self.desktop_host.set_monitor_mode(mode) {
                    self.video_engine
                        .rebind_hosts(self.desktop_host.hosts(), mode);
                }
                self.sync_video_pause();
                self.persist_config();
                IpcResponse::ok(id, json!({ "monitor_mode": mode.as_str() }))
            }

            "set_playback_rate" => {
                let rate = p.get("rate").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                self.video_engine.set_playback_rate(rate);
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({ "playback_rate": self.video_engine.playback_rate() }),
                )
            }

            "set_playlist" => {
                let mut pl: PlaylistConfig = self.config.playlist.clone();
                if let Some(en) = p.get("enabled").and_then(|v| v.as_bool()) {
                    pl.enabled = en;
                }
                if let Some(iv) = p.get("interval_minutes").and_then(|v| v.as_u64()) {
                    pl.interval_minutes = iv as u32;
                }
                if let Some(sh) = p.get("shuffle").and_then(|v| v.as_bool()) {
                    pl.shuffle = sh;
                }
                if let Some(items) = p.get("items").and_then(|v| v.as_array()) {
                    pl.items = items
                        .iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect();
                    if pl.current_index >= pl.items.len() {
                        pl.current_index = 0;
                    }
                }
                if let Some(idx) = p.get("current_index").and_then(|v| v.as_u64()) {
                    pl.current_index = (idx as usize).min(pl.items.len().saturating_sub(1));
                }

                self.config.playlist = pl;
                self.arm_playlist_timer();
                self.persist_config();
                self.sync_tray_state();
                IpcResponse::ok(id, json!({ "playlist": self.config.playlist }))
            }

            "next_wallpaper" => {
                if let Some(path) = self.step_playlist(true) {
                    IpcResponse::ok(
                        id,
                        json!({
                            "active_wallpaper": path,
                            "current_index": self.config.playlist.current_index
                        }),
                    )
                } else {
                    IpcResponse::err(id, "Playlist is empty")
                }
            }

            "prev_wallpaper" => {
                if let Some(path) = self.step_playlist(false) {
                    IpcResponse::ok(
                        id,
                        json!({
                            "active_wallpaper": path,
                            "current_index": self.config.playlist.current_index
                        }),
                    )
                } else {
                    IpcResponse::err(id, "Playlist is empty")
                }
            }

            "set_hotkeys_enabled" => {
                let enabled = p.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                self.hotkeys.set_enabled(enabled);
                self.persist_config();
                IpcResponse::ok(id, json!({ "hotkeys_enabled": self.hotkeys.is_enabled() }))
            }

            "pause" => {
                self.pause_monitor.set_manual_paused(true);
                self.sync_video_pause();
                IpcResponse::ok(id, json!({ "paused": self.pause_monitor.is_paused() }))
            }

            "resume" => {
                self.pause_monitor.set_manual_paused(false);
                self.pause_monitor
                    .grant_preview_grace(self.desktop_host.monitors());
                self.sync_video_pause();
                IpcResponse::ok(
                    id,
                    json!({
                        "paused": self.pause_monitor.is_paused(),
                        "pause_reason": self.pause_monitor.pause_reason(),
                    }),
                )
            }

            "set_auto_pause" => {
                if let Some(fs) = p.get("fullscreen_or_maximized").and_then(|v| v.as_bool()) {
                    self.pause_monitor
                        .set_pause_on_fullscreen(fs, self.desktop_host.monitors());
                }
                if let Some(mode) = p.get("auto_pause_mode").and_then(|v| v.as_str()) {
                    let _ = self
                        .pause_monitor
                        .set_auto_pause_mode(mode, self.desktop_host.monitors());
                }
                if let Some(bat) = p.get("battery").and_then(|v| v.as_bool()) {
                    self.pause_monitor.set_pause_on_battery(bat);
                }
                if let Some(cold_sec) = p.get("cold_pause_sec").and_then(|v| v.as_u64()) {
                    let sec = (cold_sec as u32).max(1);
                    self.config.cold_pause_sec = sec;
                    self.video_engine.set_cold_pause_sec(sec);
                }
                self.sync_video_pause();
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({
                        "paused": self.pause_monitor.is_paused(),
                        "auto_pause_mode": self.pause_monitor.auto_pause_mode(),
                        "pause_reason": self.pause_monitor.pause_reason(),
                    }),
                )
            }

            "mount_widget" => {
                let widget_id = p
                    .get("widget_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if widget_id.is_empty() {
                    return IpcResponse::err(id, "Missing 'widget_id'");
                }
                let existing = self
                    .config
                    .mounted_widgets
                    .iter()
                    .find(|w| w.widget_id == widget_id);

                let cfg = MountedWidgetConfig {
                    widget_id: widget_id.to_string(),
                    manifest_path: p
                        .get("manifest_path")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| existing.map(|e| e.manifest_path.clone()))
                        .unwrap_or_default(),
                    x: p.get("x")
                        .and_then(|v| v.as_i64())
                        .map(|v| v as i32)
                        .or_else(|| existing.map(|e| e.x))
                        .unwrap_or(72),
                    y: p.get("y")
                        .and_then(|v| v.as_i64())
                        .map(|v| v as i32)
                        .or_else(|| existing.map(|e| e.y))
                        .unwrap_or(72),
                    skin: p
                        .get("skin")
                        .and_then(|v| v.as_str())
                        .unwrap_or("mono")
                        .to_string(),
                    surface: p
                        .get("surface")
                        .and_then(|v| v.as_str())
                        .unwrap_or("obsidian")
                        .to_string(),
                    palette: p
                        .get("palette")
                        .and_then(|v| v.as_str())
                        .unwrap_or("acid-lime")
                        .to_string(),
                    shape: p
                        .get("shape")
                        .and_then(|v| v.as_str())
                        .unwrap_or("rect")
                        .to_string(),
                    scale: p
                        .get("scale")
                        .and_then(|v| v.as_f64())
                        .map(|v| (v as f32).clamp(0.75, 1.50))
                        .or_else(|| existing.map(|e| e.scale))
                        .unwrap_or(1.0),
                };

                match self
                    .widget_runtime
                    .mount_widget(cfg, &mut self.data_providers)
                {
                    Ok(()) => {
                        self.sync_data_subscriptions();
                        self.render_widgets_live(false);
                        self.persist_config();
                        IpcResponse::ok(
                            id,
                            json!({ "mounted_widgets": self.widget_runtime.mounted_ids() }),
                        )
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "unmount_widget" => {
                let widget_id = p
                    .get("widget_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if widget_id.is_empty() {
                    return IpcResponse::err(id, "Missing 'widget_id'");
                }
                self.widget_runtime
                    .unmount_widget(widget_id, &mut self.data_providers);
                self.sync_data_subscriptions();
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({ "mounted_widgets": self.widget_runtime.mounted_ids() }),
                )
            }

            "reload_widget" => {
                let widget_id = p
                    .get("widget_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if widget_id.is_empty() {
                    return IpcResponse::err(id, "Missing 'widget_id'");
                }
                match self
                    .widget_runtime
                    .reload_widget(widget_id, &mut self.data_providers)
                {
                    Ok(()) => IpcResponse::ok(id, json!({ "reloaded": widget_id })),
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "set_widgets_locked" => {
                let locked = p.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
                self.widget_runtime.set_locked(locked);
                self.persist_config();
                self.sync_tray_state();
                self.sync_island_state();
                IpcResponse::ok(id, json!({ "widgets_locked": locked }))
            }

            "set_pack_context" => {
                let mut ctx: PackContext = self.data_providers.pack_context().clone();
                if let Some(v) = p.get("pack_id").and_then(|v| v.as_str()) {
                    ctx.pack_id = v.to_string();
                }
                if let Some(v) = p.get("title").and_then(|v| v.as_str()) {
                    ctx.title = v.to_string();
                }
                if let Some(v) = p.get("accent_color").and_then(|v| v.as_str()) {
                    ctx.accent_color = v.to_string();
                }
                if let Some(arr) = p.get("quotes").and_then(|v| v.as_array()) {
                    let q: Vec<String> = arr
                        .iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect();
                    if !q.is_empty() {
                        ctx.quotes = q;
                    }
                }
                if let Some(v) = p.get("countdown_label").and_then(|v| v.as_str()) {
                    ctx.countdown_label = v.to_string();
                }
                if let Some(v) = p.get("countdown_date").and_then(|v| v.as_str()) {
                    ctx.countdown_date = v.to_string();
                }

                self.data_providers.set_pack_context(ctx.clone());
                if let Some(rgb) = parse_pack_chromatic_rgb(&ctx.accent_color) {
                    self.widget_runtime.set_wallpaper_accent_rgb(rgb);
                }
                self.island.set_pack_context(ctx);
                self.evaluate_translucent_tb();
                self.widget_runtime
                    .render_dirty_widgets(&self.data_providers, true);
                self.persist_config();
                IpcResponse::ok(id, json!({ "updated": true }))
            }

            "set_launch_at_startup" => {
                let enabled = p.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                match startup_registry::set_launch_at_startup(enabled) {
                    Ok(()) => IpcResponse::ok(id, json!({ "launch_at_startup": enabled })),
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "set_island_config" => {
                let mut icfg: IslandConfig = self.island.config();
                if let Some(v) = p.get("enabled").and_then(|v| v.as_bool()) {
                    icfg.enabled = v;
                }
                if let Some(v) = p.get("style").and_then(|v| v.as_str()) {
                    icfg.style = v.to_string();
                }
                if let Some(v) = p.get("theme").and_then(|v| v.as_str()) {
                    icfg.theme = v.to_string();
                }
                if let Some(v) = p.get("accent_hex").and_then(|v| v.as_str()) {
                    icfg.accent_hex = v.to_string();
                }
                if let Some(v) = p.get("scrubber_style").and_then(|v| v.as_str()) {
                    icfg.scrubber_style = v.to_string();
                }
                if let Some(v) = p.get("resting_music_style").and_then(|v| v.as_str()) {
                    icfg.resting_music_style = match v {
                        "waveform" => "waveform".to_string(),
                        _ => "vinyl".to_string(),
                    };
                }
                if let Some(v) = p.get("motion_mode").and_then(|v| v.as_str()) {
                    icfg.motion_mode = match v {
                        "balanced" => "balanced".to_string(),
                        "battery_saver" => "battery_saver".to_string(),
                        _ => "fluid".to_string(),
                    };
                }
                if let Some(v) = p.get("acrylic_backdrop").and_then(|v| v.as_bool()) {
                    icfg.acrylic_backdrop = v;
                }
                if let Some(v) = p.get("hide_on_fullscreen").and_then(|v| v.as_bool()) {
                    icfg.hide_on_fullscreen = v;
                }
                if let Some(v) = p.get("smart_dodge").and_then(|v| v.as_bool()) {
                    icfg.smart_dodge = v;
                }
                if let Some(v) = p
                    .get("tuck_mode")
                    .or_else(|| p.get("island_tuck_mode"))
                    .and_then(|v| v.as_str())
                {
                    icfg.tuck_mode = match v {
                        "maximized_only" | "off" => v.to_string(),
                        _ => "any_app".to_string(),
                    };
                }
                if let Some(v) = p.get("reminders_over_fullscreen").and_then(|v| v.as_bool()) {
                    icfg.reminders_over_fullscreen = v;
                }
                if let Some(v) = p.get("clipboard_alerts").and_then(|v| v.as_bool()) {
                    icfg.clipboard_alerts = v;
                }
                if let Some(v) = p.get("lyrics_enabled").and_then(|v| v.as_bool()) {
                    icfg.lyrics_enabled = v;
                }
                if let Some(v) = p.get("offset_x").and_then(|v| v.as_i64()) {
                    icfg.offset_x = v as i32;
                }
                if let Some(v) = p.get("pinned").and_then(|v| v.as_bool()) {
                    icfg.pinned = v;
                }
                if let Some(arr) = p.get("quick_apps") {
                    if let Ok(parsed) = serde_json::from_value::<Vec<PinnedApp>>(arr.clone()) {
                        icfg.quick_apps = parsed.into_iter().take(6).collect();
                    }
                }
                if let Some(arr) = p.get("bento_cards") {
                    if let Ok(parsed) = serde_json::from_value::<Vec<String>>(arr.clone()) {
                        icfg.bento_cards = parsed.into_iter().take(4).collect();
                    }
                }
                if let Some(arr) = p.get("nav_tabs") {
                    if let Ok(parsed) = serde_json::from_value::<Vec<String>>(arr.clone()) {
                        if !parsed.is_empty() {
                            icfg.nav_tabs = parsed.into_iter().take(10).collect();
                        }
                    }
                }
                if let Some(arr) = p.get("todo_items") {
                    if let Ok(parsed) = serde_json::from_value::<Vec<BentoTodoItem>>(arr.clone()) {
                        icfg.todo_items = parsed;
                    }
                }
                self.widget_runtime.set_island_theme(&icfg.theme);
                self.island.set_config(icfg.clone());
                self.render_widgets_live(false);
                self.sync_media_interest();
                self.persist_config();
                IpcResponse::ok(id, json!({ "island": icfg }))
            }

            "island_toggle_expand" => {
                let expanded = p.get("expanded").and_then(|v| v.as_bool());
                let tab_name = p.get("tab").and_then(|v| v.as_str());
                self.sync_system_to_island();
                self.sync_audio_devices_to_island();
                self.sync_bento_data_to_island();
                self.island.toggle_expand_by_name(expanded, tab_name);
                IpcResponse::ok(
                    id,
                    json!({
                        "state": if self.island.is_tucked() { "tucked" } else { self.island.view_state().as_str() },
                        "active_tab": self.island.active_tab().as_str(),
                    }),
                )
            }

            "island_alert" => {
                let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("Drop");
                let subtitle = p.get("subtitle").and_then(|v| v.as_str()).unwrap_or("");
                let accent = p.get("accent").and_then(|v| v.as_str()).unwrap_or("#FFFFFF");
                self.island.show_alert(title, subtitle, accent);
                IpcResponse::ok(id, json!({ "shown": true }))
            }

            "get_clipboard_history" => {
                let filter = p.get("filter").and_then(|v| v.as_str()).unwrap_or("all");
                let items = self.clipboard.list_filtered(filter);
                IpcResponse::ok(
                    id,
                    json!({
                        "total_count": self.clipboard.total_count(),
                        "items": items,
                    }),
                )
            }

            "clipboard_action" => {
                let action = p.get("action").and_then(|v| v.as_str()).unwrap_or("");
                let entry_id = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                match action {
                    "recopy" => match self.clipboard.recopy_entry(entry_id) {
                        Ok(()) => IpcResponse::ok(id, json!({ "recopied": entry_id })),
                        Err(e) => IpcResponse::err(id, e),
                    },
                    "pin" => {
                        let ok = self.clipboard.set_pinned(entry_id, true);
                        self.sync_clipboard_to_island();
                        IpcResponse::ok(id, json!({ "pinned": ok }))
                    }
                    "unpin" => {
                        let ok = self.clipboard.set_pinned(entry_id, false);
                        self.sync_clipboard_to_island();
                        IpcResponse::ok(id, json!({ "unpinned": ok }))
                    }
                    "delete" => {
                        let ok = self.clipboard.delete_entry(entry_id);
                        self.sync_clipboard_to_island();
                        IpcResponse::ok(id, json!({ "deleted": ok }))
                    }
                    "clear_unpinned" => {
                        let removed = self.clipboard.clear_unpinned();
                        self.sync_clipboard_to_island();
                        IpcResponse::ok(id, json!({ "removed": removed }))
                    }
                    _ => IpcResponse::err(id, format!("Unknown clipboard_action '{action}'")),
                }
            }

            "toggle_mic_mute" => {
                let explicit = p.get("muted").and_then(|v| v.as_bool());
                self.audio.toggle_mic_mute(explicit);
                self.island.set_audio_state(&self.audio);
                self.island.show_alert(
                    if self.audio.mic_muted() {
                        "Mic Muted"
                    } else {
                        "Mic Live"
                    },
                    "Global Capture",
                    if self.audio.mic_muted() {
                        "#EF4444"
                    } else {
                        "#22C55E"
                    },
                );
                IpcResponse::ok(
                    id,
                    json!({
                        "mic_muted": self.audio.mic_muted(),
                        "call_active": self.audio.call_active(),
                        "call_seconds": self.audio.call_seconds(),
                    }),
                )
            }

            "set_system_audio" => {
                if let Some(vol) = p.get("volume").and_then(|v| v.as_f64()) {
                    self.audio.set_master_volume(vol as f32);
                }
                if let Some(muted) = p.get("muted").and_then(|v| v.as_bool()) {
                    self.audio.set_master_mute(muted);
                }
                self.island.set_audio_state(&self.audio);
                IpcResponse::ok(
                    id,
                    json!({
                        "volume": self.audio.volume(),
                        "volume_muted": self.audio.volume_muted(),
                    }),
                )
            }

            "set_brightness" => {
                let level = p.get("level").and_then(|v| v.as_u64()).unwrap_or(80) as u32;
                let ok = self.audio.set_brightness(level);
                self.island.set_audio_state(&self.audio);
                IpcResponse::ok(
                    id,
                    json!({
                        "brightness": self.audio.brightness_pct(),
                        "brightness_supported": self.audio.brightness_supported(),
                        "applied": ok,
                    }),
                )
            }

            "media_action" => {
                let action = p.get("action").and_then(|v| v.as_str()).unwrap_or("");
                match action {
                    "play_pause" => self.media_controller.play_pause(),
                    "next" => self.media_controller.next_track(),
                    "prev" => self.media_controller.prev_track(),
                    "seek" => {
                        let pos = p.get("position_sec").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        self.media_controller.seek_seconds(pos);
                    }
                    _ => return IpcResponse::err(id, format!("Unknown media_action '{action}'")),
                }
                IpcResponse::ok(id, json!({ "dispatched": action }))
            }

            "save_profile" => {
                let name = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if name.is_empty() {
                    return IpcResponse::err(id, "Missing profile 'name'");
                }
                let bound_apps: Vec<String> = p
                    .get("bound_apps")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let is_default = p
                    .get("is_default")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                self.persist_config();
                let prof = profiles::build_profile_from_config(
                    name,
                    bound_apps,
                    is_default,
                    &self.config,
                );
                profiles::upsert_profile(&mut self.config, prof);
                self.config.active_profile = name.to_string();
                save_config(&self.config);
                IpcResponse::ok(id, json!({ "profiles": self.config.profiles }))
            }

            "apply_profile" => {
                let name = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let Some(prof) = self
                    .config
                    .profiles
                    .iter()
                    .find(|pr| pr.name.eq_ignore_ascii_case(name))
                    .cloned()
                else {
                    return IpcResponse::err(id, format!("Profile '{name}' not found"));
                };
                self.apply_setup_profile(&prof, false);
                IpcResponse::ok(id, json!({ "active_profile": prof.name }))
            }

            "delete_profile" => {
                let name = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let deleted = profiles::delete_profile(&mut self.config, name);
                save_config(&self.config);
                IpcResponse::ok(id, json!({ "deleted": deleted, "profiles": self.config.profiles }))
            }

            "list_profiles" => IpcResponse::ok(
                id,
                json!({
                    "profiles": self.config.profiles,
                    "active_profile": self.config.active_profile,
                    "auto_matched_profile": self.auto_matched_profile,
                }),
            ),

            "export_backup" => {
                let path = p
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if path.is_empty() {
                    return IpcResponse::err(id, "Missing backup 'path'");
                }
                self.persist_config();
                match profiles::export_backup_to_file(path, &self.config) {
                    Ok(()) => IpcResponse::ok(id, json!({ "exported_path": path })),
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "import_backup" => {
                let path = p
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if path.is_empty() {
                    return IpcResponse::err(id, "Missing backup 'path'");
                }
                match profiles::import_backup_from_file(path) {
                    Ok(restored) => {
                        self.config = restored;
                        self.focus
                            .set_state(self.config.reminders.clone(), self.config.focus.clone());
                        self.sync_focus_to_island();
                        let prof = profiles::build_profile_from_config(
                            "Imported",
                            Vec::new(),
                            false,
                            &self.config,
                        );
                        self.apply_setup_profile(&prof, false);
                        save_config(&self.config);
                        IpcResponse::ok(id, json!({ "imported": true }))
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "shelf_add_file" => {
                let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
                if path.is_empty() {
                    return IpcResponse::err(id, "Missing file 'path'");
                }
                match self.shelf.add_file(path, false) {
                    Ok(item) => {
                        self.sync_shelf_to_island_and_beam();
                        IpcResponse::ok(id, json!({ "item": item, "items": self.shelf.items() }))
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "shelf_remove" => {
                let sid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let removed = self.shelf.remove(sid);
                self.sync_shelf_to_island_and_beam();
                IpcResponse::ok(id, json!({ "removed": removed, "items": self.shelf.items() }))
            }

            "shelf_clear" => {
                let count = self.shelf.clear();
                self.sync_shelf_to_island_and_beam();
                IpcResponse::ok(id, json!({ "cleared": count }))
            }

            "shelf_list" => {
                IpcResponse::ok(id, json!({ "items": self.shelf.items() }))
            }

            "shelf_pin_clipboard" => {
                let cid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let Some(entry) = self.clipboard.entries().iter().find(|e| e.id == cid).cloned()
                else {
                    return IpcResponse::err(id, format!("Clipboard entry {cid} not found"));
                };
                let res = match entry.kind.as_str() {
                    "images" => self.shelf.pin_dib_as_temp_png(&entry.dib_bytes),
                    "files" => entry
                        .files
                        .first()
                        .ok_or_else(|| "No files in entry".to_string())
                        .and_then(|f| self.shelf.add_file(f, false)),
                    _ => self.shelf.pin_text_as_temp_file(&entry.text, "clip"),
                };
                match res {
                    Ok(item) => {
                        self.sync_shelf_to_island_and_beam();
                        IpcResponse::ok(id, json!({ "item": item }))
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "beam_start" => match self.beam.start() {
                Ok(status) => {
                    self.sync_shelf_to_island_and_beam();
                    let snap = self.media_controller.snapshot();
                    self.beam
                        .sync_media(&snap.title, &snap.artist, &snap.status, self.audio.volume());
                    self.sync_beam_to_island();
                    IpcResponse::ok(id, json!(status))
                }
                Err(e) => IpcResponse::err(id, e),
            },

            "beam_stop" => {
                self.beam.stop();
                self.sync_beam_to_island();
                IpcResponse::ok(id, json!(self.beam.status()))
            }

            "beam_approve" => {
                let req_id = p.get("request_id").and_then(|v| v.as_str());
                if let Some(dev) = self.beam.approve_pair(req_id) {
                    self.sync_beam_to_island();
                    self.island.show_alert("Paired", &dev, "#22C55E");
                    IpcResponse::ok(id, json!({ "approved": true, "device": dev }))
                } else {
                    IpcResponse::err(id, "No pending pairing request found")
                }
            }

            "beam_deny" => {
                let req_id = p.get("request_id").and_then(|v| v.as_str());
                let denied = self.beam.deny_pair(req_id);
                self.sync_beam_to_island();
                IpcResponse::ok(id, json!({ "denied": denied }))
            }

            "beam_status" => IpcResponse::ok(id, json!(self.beam.status())),

            "reminder_add" => {
                let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
                if title.is_empty() {
                    return IpcResponse::err(id, "Missing reminder 'title'");
                }
                let due_ms = p.get("due_epoch_ms").and_then(|v| v.as_u64());
                let in_sec = p.get("in_seconds").and_then(|v| v.as_u64());
                let repeat = p.get("repeat").and_then(|v| v.as_str()).unwrap_or("none");
                let item = self.focus.add_reminder(title, due_ms, in_sec, repeat);
                self.sync_focus_to_island();
                self.persist_config();
                IpcResponse::ok(id, json!({ "reminder": item, "reminders": self.focus.reminders() }))
            }

            "reminder_list" => {
                IpcResponse::ok(id, json!({ "reminders": self.focus.reminders() }))
            }

            "reminder_complete" => {
                let rid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let ok = self.focus.complete_reminder(rid);
                self.sync_focus_to_island();
                self.persist_config();
                IpcResponse::ok(id, json!({ "completed": ok, "reminders": self.focus.reminders() }))
            }

            "reminder_snooze" => {
                let rid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let mins = p.get("minutes").and_then(|v| v.as_u64()).unwrap_or(10);
                let ok = self.focus.snooze_reminder(rid, mins);
                self.sync_focus_to_island();
                self.persist_config();
                IpcResponse::ok(id, json!({ "snoozed": ok, "reminders": self.focus.reminders() }))
            }

            "reminder_delete" => {
                let rid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let ok = self.focus.delete_reminder(rid);
                self.sync_focus_to_island();
                self.persist_config();
                IpcResponse::ok(id, json!({ "deleted": ok, "reminders": self.focus.reminders() }))
            }

            "timer_action" => {
                let act = p.get("action").and_then(|v| v.as_str()).unwrap_or("configure");
                let fm = p.get("focus_min").and_then(|v| v.as_u64()).map(|v| v as u32);
                let bm = p.get("break_min").and_then(|v| v.as_u64()).map(|v| v as u32);
                let hm = p
                    .get("hydration_interval_min")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32);
                self.focus.timer_action(act, fm, bm, hm);
                self.sync_focus_to_island();
                if fm.is_some() || bm.is_some() || hm.is_some() {
                    self.persist_config();
                }
                IpcResponse::ok(id, json!({ "focus": self.focus.snapshot() }))
            }

            "stopwatch_action" => {
                let act = p.get("action").and_then(|v| v.as_str()).unwrap_or("reset");
                self.focus.stopwatch_action(act);
                self.sync_focus_to_island();
                IpcResponse::ok(id, json!({ "focus": self.focus.snapshot() }))
            }

            "agent_report" => {
                let session_id = p.get("session_id").and_then(|v| v.as_str()).unwrap_or("");
                if session_id.trim().is_empty() {
                    return IpcResponse::err(id, "Missing 'session_id'");
                }
                let agent = p.get("agent").and_then(|v| v.as_str()).unwrap_or("custom");
                let status = p.get("status").and_then(|v| v.as_str()).unwrap_or("running");
                let task = p.get("task").and_then(|v| v.as_str()).unwrap_or("");
                let progress = p.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let tokens_used = p.get("tokens_used").and_then(|v| v.as_u64()).unwrap_or(0);
                let pid = p.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let hwnd = p.get("hwnd").and_then(|v| v.as_u64()).unwrap_or(0) as isize;
                let session = self.agent_hub.report_event(
                    session_id,
                    agent,
                    status,
                    task,
                    progress,
                    tokens_used,
                    pid,
                    hwnd,
                );
                self.sync_agents_to_island();
                IpcResponse::ok(
                    id,
                    json!({ "session": session, "sessions": self.agent_hub.sessions() }),
                )
            }

            "agent_clear" => {
                let sid = p.get("session_id").and_then(|v| v.as_str());
                let removed = self.agent_hub.clear(sid);
                self.sync_agents_to_island();
                IpcResponse::ok(
                    id,
                    json!({ "removed": removed, "sessions": self.agent_hub.sessions() }),
                )
            }

            "agent_list" => IpcResponse::ok(
                id,
                json!({
                    "config": self.agent_hub.config(),
                    "hook_url": self.agent_hub.hook_url(),
                    "sessions": self.agent_hub.sessions(),
                }),
            ),

            "agent_focus" => {
                let sid = p.get("session_id").and_then(|v| v.as_str()).unwrap_or("");
                let focused = self.agent_hub.focus_session(sid);
                IpcResponse::ok(id, json!({ "focused": focused }))
            }

            "set_agent_hub_config" => {
                let mut cfg = self.agent_hub.config();
                if let Some(v) = p.get("enabled").and_then(|v| v.as_bool()) {
                    cfg.enabled = v;
                }
                if let Some(v) = p.get("watch_processes").and_then(|v| v.as_bool()) {
                    cfg.watch_processes = v;
                }
                self.agent_hub.apply_config(cfg.clone());
                self.sync_agents_to_island();
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({
                        "agent_hub": self.agent_hub.config(),
                        "hook_url": self.agent_hub.hook_url(),
                    }),
                )
            }

            "game_strip_toggle" => {
                let explicit = p.get("active").and_then(|v| v.as_bool());
                let occ = self.pause_monitor.is_primary_occluded();
                let active = self.game_strip.toggle_manual(explicit, occ);
                self.island.set_game_strip_hidden(active);
                IpcResponse::ok(id, json!({ "game_strip": self.game_strip.snapshot() }))
            }

            "set_game_strip_config" => {
                let mut cfg = self.game_strip.config();
                if let Some(v) = p.get("enabled").and_then(|v| v.as_bool()) {
                    cfg.enabled = v;
                }
                if let Some(v) = p.get("auto_on_fullscreen").and_then(|v| v.as_bool()) {
                    cfg.auto_on_fullscreen = v;
                }
                let occ = self.pause_monitor.is_primary_occluded();
                self.game_strip.set_config(cfg.clone(), occ);
                self.island.set_game_strip_hidden(self.game_strip.is_active());
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({
                        "config": self.game_strip.config(),
                        "game_strip": self.game_strip.snapshot(),
                    }),
                )
            }

            "set_widget_providers_config" => {
                let mut next = self.data_providers.providers_config().clone();
                if let Some(v) = p.get("weather_city").and_then(|v| v.as_str()) {
                    next.weather_city = v.to_string();
                }
                if let Some(v) = p.get("weather_lat").and_then(|v| v.as_f64()) {
                    next.weather_lat = v;
                }
                if let Some(v) = p.get("weather_lon").and_then(|v| v.as_f64()) {
                    next.weather_lon = v;
                }
                if let Some(v) = p.get("worldclock_label").and_then(|v| v.as_str()) {
                    next.worldclock_label = v.to_string();
                }
                if let Some(v) = p.get("worldclock_offset_hours").and_then(|v| v.as_f64()) {
                    next.worldclock_offset_hours = v as f32;
                }
                if let Some(v) = p.get("worldclock_label_2").and_then(|v| v.as_str()) {
                    next.worldclock_label_2 = v.to_string();
                }
                if let Some(v) = p.get("worldclock_offset_hours_2").and_then(|v| v.as_f64()) {
                    next.worldclock_offset_hours_2 = v as f32;
                }
                if let Some(v) = p.get("photo_path").and_then(|v| v.as_str()) {
                    next.photo_path = v.to_string();
                }
                if let Some(v) = p.get("github_username").and_then(|v| v.as_str()) {
                    next.github_username = v.to_string();
                }
                if let Some(v) = p.get("visualizer_style").and_then(|v| v.as_str()) {
                    next.visualizer_style = v.to_string();
                }
                if let Some(v) = p.get("visualizer_accent").and_then(|v| v.as_str()) {
                    next.visualizer_accent = v.to_string();
                }
                if let Some(v) = p.get("gif_path").and_then(|v| v.as_str()) {
                    next.gif_path = v.to_string();
                }
                if let Some(v) = p.get("social_platform").and_then(|v| v.as_str()) {
                    next.social_platform = v.to_string();
                }
                if let Some(v) = p.get("social_label").and_then(|v| v.as_str()) {
                    next.social_label = v.to_string();
                }
                if let Some(v) = p.get("social_handle").and_then(|v| v.as_str()) {
                    next.social_handle = v.to_string();
                }
                if let Some(v) = p.get("social_count").and_then(|v| v.as_u64()) {
                    next.social_count = v;
                }
                if let Some(v) = p.get("ticker_symbol").and_then(|v| v.as_str()) {
                    next.ticker_symbol = v.to_string();
                }
                self.data_providers.set_providers_config(next.clone());
                self.sync_data_subscriptions();
                self.render_widgets_live(true);
                self.persist_config();
                IpcResponse::ok(id, json!({ "widget_providers": next }))
            }

            "notify_push" => {
                let app = p.get("app").and_then(|v| v.as_str()).unwrap_or("Drop");
                let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("");
                let body = p.get("body").and_then(|v| v.as_str()).unwrap_or("");
                let item = self.notifications.push(app, title, body);
                self.sync_notifications_to_island();
                IpcResponse::ok(
                    id,
                    json!({
                        "notification": item,
                        "unread_count": self.notifications.unread_count(),
                        "items": self.notifications.items(),
                    }),
                )
            }

            "notify_list" => IpcResponse::ok(
                id,
                json!({
                    "config": self.notifications.config(),
                    "unread_count": self.notifications.unread_count(),
                    "items": self.notifications.items(),
                }),
            ),

            "notify_dismiss" => {
                let nid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let dismissed = self.notifications.dismiss(nid);
                self.sync_notifications_to_island();
                IpcResponse::ok(
                    id,
                    json!({
                        "dismissed": dismissed,
                        "unread_count": self.notifications.unread_count(),
                        "items": self.notifications.items(),
                    }),
                )
            }

            "notify_clear" => {
                self.notifications.clear();
                self.sync_notifications_to_island();
                IpcResponse::ok(
                    id,
                    json!({ "cleared": true, "unread_count": 0, "items": [] }),
                )
            }

            "set_notifications_config" => {
                let mut cfg = self.notifications.config();
                if let Some(v) = p.get("enabled").and_then(|v| v.as_bool()) {
                    cfg.enabled = v;
                }
                if let Some(v) = p.get("island_toasts").and_then(|v| v.as_bool()) {
                    cfg.island_toasts = v;
                }
                if let Some(v) = p.get("observe_os_toasts").and_then(|v| v.as_bool()) {
                    cfg.observe_os_toasts = v;
                }
                self.notifications.apply_config(cfg.clone());
                self.agent_hub.set_notify_toast_flag(cfg.island_toasts);
                self.persist_config();
                IpcResponse::ok(id, json!({ "config": self.notifications.config() }))
            }

            "web_drawer_open" => {
                let url = p.get("url").and_then(|v| v.as_str());
                let preset_id = p.get("preset_id").and_then(|v| v.as_str());
                let w = p.get("width").and_then(|v| v.as_u64()).map(|v| v as u32);
                let h = p.get("height").and_then(|v| v.as_u64()).map(|v| v as u32);
                let over_games = p.get("over_games").and_then(|v| v.as_bool());
                let mon = self.primary_monitor_rect();
                let ic = self.island.config();
                match self.web_drawer.open(url, preset_id, w, h, over_games, mon, ic.offset_x, 244) {
                    Ok(opened_url) => {
                        self.island.set_web_drawer_open(true);
                        IpcResponse::ok(id, json!({ "open": true, "active_url": opened_url }))
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "web_drawer_close" => {
                let closed = self.web_drawer.close();
                self.island.set_web_drawer_open(false);
                IpcResponse::ok(id, json!({ "closed": closed, "open": false }))
            }

            "web_drawer_toggle" => {
                let url = p.get("url").and_then(|v| v.as_str());
                let preset_id = p.get("preset_id").and_then(|v| v.as_str());
                let mon = self.primary_monitor_rect();
                let ic = self.island.config();
                match self.web_drawer.toggle(url, preset_id, mon, ic.offset_x, 244) {
                    Ok(open) => {
                        self.island.set_web_drawer_open(open);
                        IpcResponse::ok(
                            id,
                            json!({ "open": open, "active_url": self.web_drawer.active_url() }),
                        )
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "set_web_drawer_config" => {
                let mut cfg = self.web_drawer.config();
                if let Some(v) = p.get("over_games").and_then(|v| v.as_bool()) {
                    cfg.over_games = v;
                }
                if let Some(v) = p.get("active_preset_id").and_then(|v| v.as_str()) {
                    cfg.active_preset_id = v.to_string();
                }
                if let Some(arr) = p.get("presets") {
                    if let Ok(parsed) = serde_json::from_value::<Vec<WebDrawerPreset>>(arr.clone()) {
                        cfg.presets = parsed;
                    }
                }
                self.web_drawer.set_config(cfg.clone());
                self.island.set_web_presets(cfg.presets);
                self.persist_config();
                IpcResponse::ok(id, json!({ "config": self.web_drawer.config() }))
            }

            "progress_report" => {
                let eid = p.get("id").and_then(|v| v.as_str()).unwrap_or("export-1");
                let app = p.get("app").and_then(|v| v.as_str()).unwrap_or("Export");
                let label = p.get("label").and_then(|v| v.as_str()).unwrap_or("Render");
                let prog = p.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let eta = p.get("eta").and_then(|v| v.as_str()).unwrap_or("");
                let st = p.get("status").and_then(|v| v.as_str()).unwrap_or("running");
                let item = self.stream_tools.report_progress(eid, app, label, prog, eta, st);
                self.sync_stream_to_island();
                IpcResponse::ok(
                    id,
                    json!({ "export": item, "stream_tools": self.stream_tools.snapshot() }),
                )
            }

            "progress_clear" => {
                let eid = p.get("id").and_then(|v| v.as_str());
                let removed = self.stream_tools.clear_progress(eid);
                self.sync_stream_to_island();
                IpcResponse::ok(
                    id,
                    json!({ "removed": removed, "stream_tools": self.stream_tools.snapshot() }),
                )
            }

            "set_stream_tools_config" => {
                let mut cfg = self.stream_tools.config();
                if let Some(v) = p.get("obs_enabled").and_then(|v| v.as_bool()) {
                    cfg.obs_enabled = v;
                }
                if let Some(v) = p.get("obs_host").and_then(|v| v.as_str()) {
                    cfg.obs_host = v.to_string();
                }
                if let Some(v) = p.get("obs_port").and_then(|v| v.as_u64()) {
                    cfg.obs_port = v as u16;
                }
                if let Some(v) = p.get("obs_password").and_then(|v| v.as_str()) {
                    cfg.obs_password = v.to_string();
                }
                if let Some(v) = p.get("watch_exports").and_then(|v| v.as_bool()) {
                    cfg.watch_exports = v;
                }
                if let Some(v) = p.get("twitch_enabled").and_then(|v| v.as_bool()) {
                    cfg.twitch_enabled = v;
                }
                if let Some(v) = p.get("twitch_channel").and_then(|v| v.as_str()) {
                    cfg.twitch_channel = v.to_string();
                }
                self.stream_tools.apply_config(cfg.clone());
                self.sync_stream_to_island();
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({
                        "config": self.stream_tools.config(),
                        "stream_tools": self.stream_tools.snapshot(),
                    }),
                )
            }

            "obs_record_toggle" => {
                let sent = self.stream_tools.send_obs_request("ToggleRecord");
                IpcResponse::ok(id, json!({ "sent": sent }))
            }

            "obs_record_pause" => {
                let sent = self.stream_tools.send_obs_request("ToggleRecordPause");
                IpcResponse::ok(id, json!({ "sent": sent }))
            }

            "obs_stream_toggle" => {
                let sent = self.stream_tools.send_obs_request("ToggleStream");
                IpcResponse::ok(id, json!({ "sent": sent }))
            }

            "set_taskbar_config" => {
                let mut ntb = self.translucent_tb.config().clone();
                if let Some(v) = p.get("enabled").and_then(|v| v.as_bool()) {
                    ntb.enabled = v;
                }
                if let Some(v) = p.get("auto_contrast").and_then(|v| v.as_bool()) {
                    ntb.auto_contrast = v;
                }
                if let Some(v) = p.get("sync_pack_tint").and_then(|v| v.as_bool()) {
                    ntb.sync_pack_tint = v;
                }
                if let Some(v) = p.get("rounded_enabled").and_then(|v| v.as_bool()) {
                    ntb.rounded_enabled = v;
                }
                if let Some(v) = p.get("rounded_mode").and_then(|v| v.as_str()) {
                    ntb.rounded_mode = v.to_string();
                }
                if let Some(v) = p.get("round_on_maximized").and_then(|v| v.as_bool()) {
                    ntb.round_on_maximized = v;
                }
                if let Some(v) = p.get("corner_radius").and_then(|v| v.as_u64()) {
                    ntb.corner_radius = (v.clamp(2, 28)) as u16;
                }
                if let Some(v) = p.get("margin_x").and_then(|v| v.as_u64()) {
                    ntb.margin_x = (v.min(240)) as u16;
                }
                if let Some(v) = p.get("margin_top").and_then(|v| v.as_u64()) {
                    ntb.margin_top = (v.min(12)) as u16;
                }
                if let Some(v) = p.get("margin_bottom").and_then(|v| v.as_u64()) {
                    ntb.margin_bottom = (v.min(16)) as u16;
                }
                if let Some(v) = p.get("show_pill_border").and_then(|v| v.as_bool()) {
                    ntb.show_pill_border = v;
                }
                if let Some(v) = p.get("pill_border_hex").and_then(|v| v.as_str()) {
                    ntb.pill_border_hex = v.to_string();
                }
                if let Some(v) = p.get("pill_border_alpha").and_then(|v| v.as_u64()) {
                    ntb.pill_border_alpha = (v.min(255)) as u8;
                }
                if let Some(v) = p.get("desktop") {
                    patch_tb_rule(&mut ntb.desktop, v);
                }
                if let Some(v) = p.get("visible_window") {
                    patch_tb_rule(&mut ntb.visible_window, v);
                }
                if let Some(v) = p.get("maximized_window") {
                    patch_tb_rule(&mut ntb.maximized_window, v);
                }
                if let Some(v) = p.get("start_opened") {
                    patch_tb_rule(&mut ntb.start_opened, v);
                }
                if let Some(v) = p.get("battery_saver") {
                    patch_tb_rule(&mut ntb.battery_saver, v);
                }
                if let Some(arr) = p.get("ignored_apps").and_then(|v| v.as_array()) {
                    ntb.ignored_apps = arr
                        .iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect();
                }
                if let Some(ntb_val) = p.get("native_tb") {
                    if let Ok(parsed) =
                        serde_json::from_value::<TranslucentTbConfig>(ntb_val.clone())
                    {
                        ntb = parsed;
                    } else if let Some(obj) = ntb_val.as_object() {
                        if let Some(en) = obj.get("enabled").and_then(|v| v.as_bool()) {
                            ntb.enabled = en;
                        }
                        if let Some(v) = obj.get("auto_contrast").and_then(|v| v.as_bool()) {
                            ntb.auto_contrast = v;
                        }
                        if let Some(v) = obj.get("sync_pack_tint").and_then(|v| v.as_bool()) {
                            ntb.sync_pack_tint = v;
                        }
                        if let Some(v) = obj.get("desktop") {
                            patch_tb_rule(&mut ntb.desktop, v);
                        }
                        if let Some(v) = obj.get("visible_window") {
                            patch_tb_rule(&mut ntb.visible_window, v);
                        }
                        if let Some(v) = obj.get("maximized_window") {
                            patch_tb_rule(&mut ntb.maximized_window, v);
                        }
                        if let Some(v) = obj.get("start_opened") {
                            patch_tb_rule(&mut ntb.start_opened, v);
                        }
                        if let Some(v) = obj.get("battery_saver") {
                            patch_tb_rule(&mut ntb.battery_saver, v);
                        }
                        if let Some(arr) = obj.get("ignored_apps").and_then(|v| v.as_array()) {
                            ntb.ignored_apps = arr
                                .iter()
                                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                .collect();
                        }
                    }
                }
                if let Some(align) = p.get("alignment").and_then(|v| v.as_str()) {
                    let _ = set_taskbar_alignment(align);
                }
                if let Some(ah) = p.get("autohide").and_then(|v| v.as_bool()) {
                    let _ = set_native_autohide(ah);
                }
                self.apply_translucent_tb_config(ntb);
                self.sync_data_subscriptions();
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({
                        "config": self.config.taskbar,
                        "native_tb": self.translucent_tb.config(),
                        "native_tb_state": self.translucent_tb.state_label(),
                        "backend": self.translucent_tb.backend_label(),
                        "contrast_boost": self.translucent_tb.contrast_boost_active(),
                        "alignment": get_taskbar_alignment(),
                        "autohide": get_native_autohide(),
                    }),
                )
            }

            "translucent_tb_preset" => {
                let mut ntb = self.translucent_tb.config().clone();
                if let Some(en) = p.get("enabled").and_then(|v| v.as_bool()) {
                    ntb.enabled = en;
                } else {
                    ntb.enabled = true;
                }
                if let Some(ac) = p.get("auto_contrast").and_then(|v| v.as_bool()) {
                    ntb.auto_contrast = ac;
                }
                if let Some(sp) = p.get("sync_pack_tint").and_then(|v| v.as_bool()) {
                    ntb.sync_pack_tint = sp;
                }
                if let Some(re) = p.get("rounded_enabled").and_then(|v| v.as_bool()) {
                    ntb.rounded_enabled = re;
                }
                if let Some(cr) = p.get("corner_radius").and_then(|v| v.as_u64()) {
                    ntb.corner_radius = (cr.clamp(2, 28)) as u16;
                }
                if let Some(mx) = p.get("margin_x").and_then(|v| v.as_u64()) {
                    ntb.margin_x = (mx.min(240)) as u16;
                }
                if let Some(mb) = p.get("margin_bottom").and_then(|v| v.as_u64()) {
                    ntb.margin_bottom = (mb.min(16)) as u16;
                }
                if let Some(preset) = p.get("preset").and_then(|v| v.as_str()) {
                    let mut rule = rule_from_surface_preset(preset);
                    if let Some(a) = p.get("alpha").and_then(|v| v.as_u64()) {
                        rule.alpha = (a.min(255)) as u8;
                    }
                    if let Some(c) = p.get("color_hex").and_then(|v| v.as_str()) {
                        rule.color_hex = c.to_string();
                    }
                    if let Some(sl) = p.get("show_line").and_then(|v| v.as_bool()) {
                        rule.show_line = sl;
                    }
                    if let Some(target) = p.get("state").and_then(|v| v.as_str()) {
                        match target {
                            "visible_window" => ntb.visible_window = rule,
                            "maximized_window" => ntb.maximized_window = rule,
                            "start_opened" => ntb.start_opened = rule,
                            "battery_saver" => ntb.battery_saver = rule,
                            _ => ntb.desktop = rule,
                        }
                    } else {
                        ntb.desktop = rule.clone();
                        ntb.visible_window = rule.clone();
                        ntb.maximized_window = rule;
                    }
                }
                self.apply_translucent_tb_config(ntb);
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({
                        "native_tb": self.translucent_tb.config(),
                        "native_tb_state": self.translucent_tb.state_label(),
                        "backend": self.translucent_tb.backend_label(),
                        "contrast_boost": self.translucent_tb.contrast_boost_active(),
                        "alignment": get_taskbar_alignment(),
                        "autohide": get_native_autohide(),
                    }),
                )
            }

            "taskbar_set_alignment" => {
                let align = p
                    .get("alignment")
                    .and_then(|v| v.as_str())
                    .unwrap_or("center");
                let ok = set_taskbar_alignment(align);
                self.translucent_tb.force_reapply();
                self.evaluate_translucent_tb();
                IpcResponse::ok(
                    id,
                    json!({
                        "ok": ok,
                        "alignment": get_taskbar_alignment(),
                    }),
                )
            }

            "taskbar_set_autohide" => {
                let enable = p
                    .get("autohide")
                    .or_else(|| p.get("enabled"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let ok = set_native_autohide(enable);
                self.translucent_tb.force_reapply();
                self.evaluate_translucent_tb();
                IpcResponse::ok(
                    id,
                    json!({
                        "ok": ok,
                        "autohide": get_native_autohide(),
                    }),
                )
            }

            "taskbar_restore_native" => {
                ensure_native_taskbar_shown();
                let mut ntb = self.translucent_tb.config().clone();
                ntb.enabled = false;
                self.apply_translucent_tb_config(ntb);
                restore_native_tb_appearance();
                self.persist_config();
                IpcResponse::ok(
                    id,
                    json!({
                        "restored": true,
                        "config": self.config.taskbar,
                        "native_tb": self.translucent_tb.config(),
                        "native_tb_state": self.translucent_tb.state_label(),
                        "backend": self.translucent_tb.backend_label(),
                        "contrast_boost": self.translucent_tb.contrast_boost_active(),
                    }),
                )
            }

            "start_menu_toggle" => {
                let explicit = p.get("open").and_then(|v| v.as_bool());
                let mon = self.primary_monitor_rect();
                let open = match explicit {
                    Some(true) => {
                        self.start_menu.open(mon, None);
                        true
                    }
                    Some(false) => {
                        self.start_menu.close();
                        false
                    }
                    None => self.start_menu.toggle(mon, None),
                };
                self.evaluate_translucent_tb();
                IpcResponse::ok(id, json!({ "open": open }))
            }

            "start_search" => {
                let q = p.get("query").and_then(|v| v.as_str()).unwrap_or("");
                let res = self.start_menu.search(q);
                IpcResponse::ok(id, json!(res))
            }

            "start_launch" => {
                let target = p.get("target").and_then(|v| v.as_str()).unwrap_or("").trim();
                if target.is_empty() {
                    return IpcResponse::err(id, "Missing 'target'");
                }
                execute_launch_target(target);
                IpcResponse::ok(id, json!({ "launched": target }))
            }

            "power_mode_set" => {
                let mode = p.get("mode").and_then(|v| v.as_str()).unwrap_or("balanced");
                match set_power_mode(mode) {
                    Ok(canon) => {
                        self.sync_system_to_island();
                        IpcResponse::ok(id, json!({ "power_mode": canon }))
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "audio_list_devices" => {
                let (render, capture) = self.audio.list_audio_devices();
                let has_cam = has_camera_device();
                self.island
                    .set_audio_devices(render.clone(), capture.clone(), has_cam);
                IpcResponse::ok(
                    id,
                    json!({
                        "render": render,
                        "capture": capture,
                        "has_camera": has_cam,
                    }),
                )
            }

            "audio_set_default_device" => {
                let did = p.get("device_id").and_then(|v| v.as_str()).unwrap_or("");
                if did.trim().is_empty() {
                    return IpcResponse::err(id, "Missing 'device_id'");
                }
                let switched = self.audio.set_default_audio_device(did);
                self.island.set_audio_state(&self.audio);
                self.sync_audio_devices_to_island();
                IpcResponse::ok(id, json!({ "switched": switched }))
            }

            "audio_test_chime" => {
                play_test_chime();
                IpcResponse::ok(id, json!({ "played": true }))
            }

            "capture_screenshot" => match self.trigger_screenshot() {
                Ok(path) => IpcResponse::ok(
                    id,
                    json!({
                        "path": path,
                        "shelf_count": self.shelf.items().len(),
                    }),
                ),
                Err(e) => IpcResponse::err(id, e),
            },

            "capture_record_toggle" => match self.toggle_screen_recording() {
                Ok((recording, path)) => IpcResponse::ok(
                    id,
                    json!({
                        "recording": recording,
                        "path": path,
                    }),
                ),
                Err(e) => IpcResponse::err(id, e),
            },

            "island_set_quick_app" => {
                let slot = p.get("slot").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let exe_path = p
                    .get("exe_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let name = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let args = p
                    .get("args")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if slot >= 6 {
                    return IpcResponse::err(id, "Quick app slot must be 0..5");
                }
                if exe_path.is_empty() {
                    return IpcResponse::err(id, "Missing 'exe_path'");
                }
                let mut icfg = self.island.config();
                if icfg.quick_apps.len() <= slot {
                    icfg.quick_apps.resize(slot + 1, PinnedApp::default());
                }
                let derived_name = if name.is_empty() {
                    PathBuf::from(&exe_path)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("App")
                        .to_string()
                } else {
                    name
                };
                icfg.quick_apps[slot] = PinnedApp {
                    name: derived_name,
                    exe_path,
                    args,
                };
                self.island.set_config(icfg.clone());
                self.persist_config();
                IpcResponse::ok(id, json!({ "quick_apps": icfg.quick_apps }))
            }

            "island_remove_quick_app" => {
                let slot = p.get("slot").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                if slot >= 6 {
                    return IpcResponse::err(id, "Quick app slot must be 0..5");
                }
                let mut icfg = self.island.config();
                if slot < icfg.quick_apps.len() {
                    icfg.quick_apps[slot] = PinnedApp::default();
                    while icfg
                        .quick_apps
                        .last()
                        .map(|a| a.exe_path.trim().is_empty())
                        .unwrap_or(false)
                    {
                        icfg.quick_apps.pop();
                    }
                    self.island.set_config(icfg.clone());
                    self.persist_config();
                }
                IpcResponse::ok(id, json!({ "quick_apps": icfg.quick_apps }))
            }

            "clipboard_add_snippet" => {
                let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("");
                let text = p.get("text").and_then(|v| v.as_str()).unwrap_or("");
                match self.clipboard.add_snippet(title, text) {
                    Ok(item) => {
                        self.sync_clipboard_to_island();
                        IpcResponse::ok(id, json!({ "item": item }))
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "clipboard_delete_snippet" => {
                let sid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let deleted = self.clipboard.delete_snippet(sid);
                if deleted {
                    self.sync_clipboard_to_island();
                }
                IpcResponse::ok(id, json!({ "deleted": deleted }))
            }

            "bento_drag_mount" => {
                let card = p.get("card").and_then(|v| v.as_str()).unwrap_or("weather");
                let mon = self.primary_monitor_rect();
                let x = p
                    .get("x")
                    .and_then(|v| v.as_i64())
                    .map(|v| v as i32)
                    .unwrap_or(mon.left + 80);
                let y = p
                    .get("y")
                    .and_then(|v| v.as_i64())
                    .map(|v| v as i32)
                    .unwrap_or(mon.top + 120);
                match self.mount_bento_widget_at(card, x, y) {
                    Ok(wid) => IpcResponse::ok(
                        id,
                        json!({
                            "mounted_widget": wid,
                            "mounted_widgets": self.widget_runtime.mounted_ids(),
                        }),
                    ),
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "bento_toggle_todo" => {
                let tid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let mut icfg = self.island.config();
                let mut found = false;
                if let Some(t) = icfg.todo_items.iter_mut().find(|item| item.id == tid) {
                    t.done = !t.done;
                    found = true;
                }
                if found {
                    self.island.set_config(icfg.clone());
                    self.persist_config();
                }
                IpcResponse::ok(
                    id,
                    json!({ "toggled": found, "todo_items": icfg.todo_items }),
                )
            }

            "bento_add_todo" => {
                let text = p.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
                if text.is_empty() {
                    return IpcResponse::err(id, "Missing 'text'");
                }
                let mut icfg = self.island.config();
                let next_id = icfg.todo_items.iter().map(|t| t.id).max().unwrap_or(0) + 1;
                let item = BentoTodoItem {
                    id: next_id,
                    text: text.to_string(),
                    done: false,
                };
                icfg.todo_items.push(item.clone());
                self.island.set_config(icfg.clone());
                self.persist_config();
                IpcResponse::ok(id, json!({ "item": item, "todo_items": icfg.todo_items }))
            }

            "playtime_get" => {
                let locked = (self.pause_monitor.flags() & pause_flags::SESSION_LOCKED) != 0;
                let (records, total_sec) = self.playtime.snapshot(locked);
                IpcResponse::ok(
                    id,
                    json!({
                        "records": records,
                        "total_today_sec": total_sec,
                        "total_today_label": format_duration(total_sec),
                    }),
                )
            }

            "playtime_reset" => {
                self.playtime.reset();
                self.render_widgets_live(true);
                IpcResponse::ok(id, json!({ "reset": true }))
            }

            "social_update" => {
                let mut next = self.data_providers.providers_config().clone();
                if let Some(v) = p.get("platform").and_then(|v| v.as_str()) {
                    next.social_platform = v.to_string();
                }
                if let Some(v) = p.get("label").and_then(|v| v.as_str()) {
                    next.social_label = v.to_string();
                }
                if let Some(v) = p.get("handle").and_then(|v| v.as_str()) {
                    next.social_handle = v.to_string();
                }
                if let Some(v) = p.get("count").and_then(|v| v.as_u64()) {
                    next.social_count = v;
                }
                self.data_providers.set_providers_config(next);
                self.render_widgets_live(true);
                self.persist_config();
                let snap = self.data_providers.social_snapshot();
                IpcResponse::ok(
                    id,
                    json!({
                        "platform": snap.platform,
                        "label": snap.label,
                        "handle": snap.handle,
                        "count": snap.count,
                        "count_display": snap.count_display,
                    }),
                )
            }

            "set_font_family" => {
                let pref = p
                    .get("font_family")
                    .and_then(|v| v.as_str())
                    .unwrap_or("apple_auto");
                self.island.set_font_preference(pref);
                self.render_widgets_live(true);
                self.persist_config();
                let (fp, active, sf) = self.island.font_info();
                IpcResponse::ok(
                    id,
                    json!({
                        "font_family": fp,
                        "active_font_name": active,
                        "sf_pro_installed": sf,
                    }),
                )
            }

            "open_fonts_folder" => {
                let dir = crate::typography::fonts_dir();
                let _ = Command::new("explorer.exe").arg(&dir).spawn();
                IpcResponse::ok(
                    id,
                    json!({ "path": dir.to_string_lossy().to_string() }),
                )
            }

            "refresh_fonts" | "reload_typography" => {
                self.widget_runtime.reload_fonts();
                let pref = self.island.font_info().0;
                self.island.set_font_preference(&pref);
                self.render_widgets_live(true);
                let (fp, active, sf) = self.island.font_info();
                IpcResponse::ok(
                    id,
                    json!({
                        "font_family": fp,
                        "active_font_name": active,
                        "sf_pro_installed": sf,
                    }),
                )
            }

            "calendar_add_event" => {
                let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
                if title.is_empty() {
                    return IpcResponse::err(id, "Missing calendar event 'title'");
                }
                let start = p
                    .get("start_epoch_sec")
                    .and_then(|v| v.as_u64())
                    .unwrap_or_else(|| current_unix_epoch_sec() + 900);
                let dur = p
                    .get("duration_min")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(30)
                    .clamp(5, 1440) as u32;
                let url = p
                    .get("meeting_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let item = self.calendar.add_event(CalendarEventItem {
                    id: 0,
                    title: title.to_string(),
                    start_epoch_sec: start,
                    duration_min: dur,
                    meeting_url: url,
                    from_ics: false,
                });
                self.sync_calendar_to_island();
                self.arm_calendar_timer();
                self.persist_config();
                IpcResponse::ok(id, json!({ "added": item, "events": self.calendar.config().events }))
            }

            "calendar_remove_event" => {
                let eid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let removed = self.calendar.remove_event(eid);
                self.sync_calendar_to_island();
                self.arm_calendar_timer();
                self.persist_config();
                IpcResponse::ok(id, json!({ "removed": removed }))
            }

            "calendar_set_ics" => {
                let url = p.get("ics_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.calendar.set_ics_url(url, self.controller_hwnd);
                self.sync_calendar_to_island();
                self.arm_calendar_timer();
                self.persist_config();
                IpcResponse::ok(id, json!({ "ics_url": self.calendar.config().ics_url }))
            }

            "calendar_refresh" => {
                self.calendar.trigger_ics_fetch(self.controller_hwnd);
                self.sync_calendar_to_island();
                IpcResponse::ok(id, json!({ "refreshing": true }))
            }

            "camera_mirror_toggle" => {
                let active = match p.get("active").and_then(|v| v.as_bool()) {
                    Some(true) => {
                        self.camera.start(self.controller_hwnd);
                        true
                    }
                    Some(false) => {
                        self.camera.stop();
                        false
                    }
                    None => self.camera.toggle(self.controller_hwnd),
                };
                self.sync_camera_to_island();
                IpcResponse::ok(
                    id,
                    json!({ "active": active, "status": self.camera.status_text() }),
                )
            }

            "widgets_catalog" => IpcResponse::ok(id, WidgetRuntime::catalog_json()),

            "widgets_list" => {
                IpcResponse::ok(id, self.widget_runtime.list_json(self.desktop_host.monitors()))
            }

            "widget_add" => {
                match self.widget_runtime.add_instance_ipc(
                    p,
                    self.desktop_host.monitors(),
                    &mut self.data_providers,
                ) {
                    Ok(data) => {
                        self.sync_data_subscriptions();
                        self.persist_config();
                        self.sync_tray_state();
                        self.sync_island_state();
                        IpcResponse::ok(id, data)
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "widget_update" => {
                match self.widget_runtime.update_instance_ipc(
                    p,
                    self.desktop_host.monitors(),
                    &mut self.data_providers,
                ) {
                    Ok(data) => {
                        self.sync_data_subscriptions();
                        self.persist_config();
                        self.sync_tray_state();
                        self.sync_island_state();
                        IpcResponse::ok(id, data)
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "widget_remove" => {
                let iid = p
                    .get("instance_id")
                    .or_else(|| p.get("widget_id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if iid.is_empty() {
                    return IpcResponse::err(id, "Missing 'instance_id'");
                }
                let data = self.widget_runtime.remove_instance_ipc(
                    iid,
                    self.desktop_host.monitors(),
                    &mut self.data_providers,
                );
                self.sync_data_subscriptions();
                self.persist_config();
                self.sync_tray_state();
                self.sync_island_state();
                IpcResponse::ok(id, data)
            }

            "widgets_set_global" => {
                let data = self.widget_runtime.set_global_ipc(
                    p,
                    self.desktop_host.monitors(),
                    &mut self.data_providers,
                );
                self.hotkeys
                    .set_peek_hotkey(self.widget_runtime.peek_hotkey_enabled());
                self.sync_data_subscriptions();
                self.persist_config();
                self.sync_tray_state();
                self.sync_island_state();
                IpcResponse::ok(id, data)
            }

            "widgets_apply_preset" => {
                let pid = p.get("preset_id").and_then(|v| v.as_str()).unwrap_or("").trim();
                if pid.is_empty() {
                    return IpcResponse::err(id, "Missing 'preset_id'");
                }
                match self.widget_runtime.apply_preset_ipc(
                    pid,
                    self.desktop_host.monitors(),
                    &mut self.data_providers,
                ) {
                    Ok(data) => {
                        self.sync_data_subscriptions();
                        self.persist_config();
                        self.sync_tray_state();
                        self.sync_island_state();
                        IpcResponse::ok(id, data)
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "widgets_export_layout" => {
                IpcResponse::ok(id, self.widget_runtime.export_layout_json())
            }

            "widgets_import_layout" => {
                let raw = p
                    .get("bundle")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| p.get("layout").map(|v| v.to_string()))
                    .unwrap_or_default();
                if raw.trim().is_empty() {
                    return IpcResponse::err(id, "Missing 'bundle' or 'layout'");
                }
                match self.widget_runtime.import_layout_ipc(
                    &raw,
                    self.desktop_host.monitors(),
                    &mut self.data_providers,
                ) {
                    Ok(data) => {
                        self.sync_data_subscriptions();
                        self.persist_config();
                        self.sync_tray_state();
                        self.sync_island_state();
                        IpcResponse::ok(id, data)
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "widgets_data_action" => {
                let target = p.get("target").and_then(|v| v.as_str()).unwrap_or("");
                let action = p.get("action").and_then(|v| v.as_str()).unwrap_or("");
                match self.widget_runtime.data_action_ipc(
                    target,
                    action,
                    p,
                    &self.data_providers,
                ) {
                    Ok(data) => {
                        self.persist_config();
                        IpcResponse::ok(id, data)
                    }
                    Err(e) => IpcResponse::err(id, e),
                }
            }

            "widgets_toggle_peek" => {
                let active = if let Some(val) = p.get("active").and_then(|v| v.as_bool()) {
                    self.widget_runtime.set_peek(
                        val,
                        self.pause_monitor.occluded_monitors(),
                        self.desktop_host.monitors(),
                        &self.data_providers,
                    )
                } else {
                    self.widget_runtime.toggle_peek(
                        self.pause_monitor.occluded_monitors(),
                        self.desktop_host.monitors(),
                        &self.data_providers,
                    )
                };
                IpcResponse::ok(id, json!({ "desktop_peek_active": active }))
            }

            "shutdown" => {
                unsafe {
                    let _ = PostMessageW(self.controller_hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                IpcResponse::ok(id, json!({ "shutting_down": true }))
            }

            other => IpcResponse::err(id, format!("Unknown IPC command '{other}'")),
        }
    }
}

fn patch_tb_rule(rule: &mut TbStateRule, val: &serde_json::Value) {
    if let Some(v) = val.get("enabled").and_then(|v| v.as_bool()) {
        rule.enabled = v;
    }
    if let Some(v) = val.get("mode").and_then(|v| v.as_str()) {
        rule.mode = v.to_string();
    }
    if let Some(v) = val.get("color_hex").and_then(|v| v.as_str()) {
        rule.color_hex = v.to_string();
    }
    if let Some(v) = val.get("alpha").and_then(|v| v.as_u64()) {
        rule.alpha = (v.min(255)) as u8;
    }
    if let Some(v) = val.get("show_line").and_then(|v| v.as_bool()) {
        rule.show_line = v;
    }
}

fn launch_studio_or_notify(tray: &TrayIcon) {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidates = [
                dir.join("drop_studio.exe"),
                dir.join("../../../studio/src-tauri/target/release/drop_studio.exe"),
                dir.join("../../../studio/src-tauri/target/debug/drop_studio.exe"),
            ];
            for cand in candidates {
                if cand.is_file() && Command::new(&cand).spawn().is_ok() {
                    return;
                }
            }
        }
    }
    tray.show_balloon(
        "Drop Studio",
        "drop_studio.exe was not found next to drop_core.exe.",
    );
}

fn parse_cli_args() -> (bool, Option<String>) {
    let mut silent = false;
    let mut video: Option<String> = None;
    for arg in std::env::args().skip(1) {
        if arg == "--silent" {
            silent = true;
        } else if !arg.starts_with('-') && video.is_none() {
            video = Some(arg);
        }
    }
    (silent, video)
}

unsafe extern "system" fn controller_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return LRESULT(1);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;

    if app.taskbar_created_msg != 0 && msg == app.taskbar_created_msg {
        log_info("TaskbarCreated received; recreating tray & reattaching wallpaper");
        app.tray_icon.recreate();
        if app.desktop_host.reattach() {
            let mode = app.desktop_host.monitor_mode();
            app.video_engine.rebind_hosts(app.desktop_host.hosts(), mode);
        }
        app.widget_runtime.ensure_progman_owners();
        app.translucent_tb.shutdown();
        app.evaluate_translucent_tb();
        app.sync_video_pause();
        return LRESULT(0);
    }

    match msg {
        WM_IPC_DISPATCH => {
            let call = &mut *(wparam.0 as *mut PendingIpcCall);
            let req = call.req.clone();
            call.resp = Some(app.handle_ipc(req));
            LRESULT(0)
        }

        WM_MEDIA_ENGINE_EVENT => {
            app.video_engine
                .handle_media_event(wparam.0, lparam.0 as usize);
            LRESULT(0)
        }

        WM_HOST_RESIZED => {
            let host_hwnd = HWND(wparam.0 as *mut c_void);
            let new_w = (lparam.0 & 0xFFFF) as u32;
            let new_h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            app.video_engine.resize_host(host_hwnd, new_w, new_h);
            LRESULT(0)
        }

        WM_PAUSE_EVAL_REQUEST => {
            if wparam.0 != 0 {
                app.pause_monitor.on_foreground_changed_check_grace();
            }
            if app
                .pause_monitor
                .evaluate_occlusion(app.desktop_host.monitors())
            {
                app.sync_video_pause();
            } else {
                app.widget_runtime.on_occlusion_changed(
                    app.pause_monitor.occluded_monitors(),
                    app.desktop_host.monitors(),
                    &app.data_providers,
                );
            }
            app.sync_island_state();
            app.evaluate_translucent_tb();
            let locked = (app.pause_monitor.flags() & pause_flags::SESSION_LOCKED) != 0;
            app.playtime.on_foreground_changed(locked);
            if app.data_providers.has_playtime_subscribers() {
                app.render_matching_live("drop-playtime");
            }
            app.check_foreground_profile_trigger();
            LRESULT(0)
        }

        WM_PROVIDER_UPDATED => {
            app.render_widgets_live(false);
            app.sync_bento_data_to_island();
            LRESULT(0)
        }

        WM_MEDIA_STATE_UPDATED => {
            let snap = app.media_controller.snapshot();
            app.beam
                .sync_media(&snap.title, &snap.artist, &snap.status, app.audio.volume());
            app.island.set_media(snap);
            app.sync_cleartext_eq_timer();
            app.widget_runtime.sync_timers(&app.data_providers);
            app.render_widgets_live(false);
            LRESULT(0)
        }

        WM_VISUALIZER_FRAME => {
            app.render_matching_live("drop-visualizer");
            if app.widget_runtime.has_active_visualizer_edge() {
                let (bands, silent) = app.audio_visualizer.snapshot_bands();
                app.widget_runtime.on_spectrum_frame(
                    &bands,
                    silent,
                    app.desktop_host.monitors(),
                    &app.data_providers,
                );
            }
            LRESULT(0)
        }

        WM_CLIPBOARDUPDATE => {
            if let Some(alert) = app.clipboard.on_clipboard_update() {
                app.sync_clipboard_to_island();
                if app.island.config().clipboard_alerts {
                    app.island
                        .show_alert(&alert.title, &alert.subtitle, "#FFFFFF");
                }
            }
            LRESULT(0)
        }

        WM_AUDIO_EVENT => {
            match wparam.0 {
                AUDIO_EVT_SESSION_CREATED => {
                    app.audio.rescan_capture_sessions();
                }
                AUDIO_EVT_CALL => {
                    app.audio.evaluate_capture_state_only();
                }
                AUDIO_EVT_DEVICE => {
                    app.audio.rebind_endpoints();
                    app.sync_audio_devices_to_island();
                    app.island
                        .show_alert("Audio Device", "Endpoint switched", "#FFFFFF");
                }
                AUDIO_EVT_VOLUME => {
                    app.audio.sync_render_state();
                    let title = if app.audio.volume_muted() {
                        "Volume Muted"
                    } else {
                        "Volume"
                    };
                    let sub = format!("{}%", (app.audio.volume() * 100.0).round() as u32);
                    app.island.show_alert(title, &sub, "#FFFFFF");
                }
                _ => {}
            }
            app.island.set_audio_state(&app.audio);
            LRESULT(0)
        }

        WM_ISLAND_ACTION => {
            app.handle_island_actions();
            LRESULT(0)
        }

        WM_START_MENU_ACTION => {
            app.handle_start_menu_actions();
            LRESULT(0)
        }

        WM_SHELF_DRAG_EVENT => {
            match wparam.0 {
                SHELF_EVT_ENTER => app.island.expand_to_tab(IslandTab::Shelf),
                SHELF_EVT_LEAVE => {}
                SHELF_EVT_DROP => {
                    let added = app.shelf.take_pending_drops();
                    app.sync_shelf_to_island_and_beam();
                    if !added.is_empty() {
                        app.island.show_alert(
                            "Parked on Shelf",
                            &format!("{} file(s)", added.len()),
                            "#D2F345",
                        );
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }

        WM_BEAM_EVENT => {
            match wparam.0 {
                BEAM_EVT_PAIR_REQUEST => app.sync_beam_to_island(),
                BEAM_EVT_FILE_RECEIVED => {
                    let files = app.beam.take_received_files();
                    let count = files.len();
                    let mut last_name = String::new();
                    for path in files {
                        if let Ok(item) = app.shelf.add_file(&path, false) {
                            last_name = item.name;
                        }
                    }
                    app.sync_shelf_to_island_and_beam();
                    if count > 0 {
                        let sub = if count == 1 {
                            last_name
                        } else {
                            format!("{count} files")
                        };
                        app.island.show_alert("Received · Beam", &sub, "#D2F345");
                    }
                }
                BEAM_EVT_CONTROL => app.handle_beam_actions(),
                _ => {}
            }
            LRESULT(0)
        }

        WM_EYEDROPPER_RESULT => {
            app.eyedropper.clear_handle();
            if (wparam.0 & 0x0100_0000) != 0 {
                let rgb = (wparam.0 & 0x00FF_FFFF) as u32;
                let hex = format!("#{:06X}", rgb);
                app.clipboard.copy_text_silently(&hex, true);
                app.sync_clipboard_to_island();
                app.island.show_alert("Picked Color", &hex, &hex);
            }
            LRESULT(0)
        }

        WM_RADIO_STATE_REFRESH => {
            let wifi = match wparam.0 {
                2 => Some(true),
                1 => Some(false),
                _ => None,
            };
            let bt = match lparam.0 {
                2 => Some(true),
                1 => Some(false),
                _ => None,
            };
            app.island
                .set_radio_and_display_status(wifi, bt, Some(is_night_light_enabled()));
            LRESULT(0)
        }

        WM_CONTROLS_LISTS_READY => {
            if lparam.0 != 0 {
                let boxed = unsafe {
                    Box::from_raw(lparam.0 as *mut (Vec<WifiNetworkEntry>, Vec<BtDeviceEntry>))
                };
                app.island.set_controls_lists(boxed.0, boxed.1);
            }
            LRESULT(0)
        }

        WM_WIDGET_DATA_READY => {
            app.widget_runtime
                .on_bus_data_ready(lparam.0, &app.data_providers);
            LRESULT(0)
        }

        WM_WIDGET_HOVER | WM_WIDGET_CLICK | WM_WIDGET_DBLCLICK | WM_WIDGET_RCLICK
        | WM_WIDGET_SCROLL | WM_WIDGET_DRAG_BEGIN | WM_WIDGET_DRAG_MOVE | WM_WIDGET_DRAG_END
        | WM_WIDGET_MOVED | WM_WIDGET_RESIZED => {
            if let Some(action) = app.widget_runtime.handle_window_msg(
                msg,
                wparam.0,
                lparam.0,
                app.desktop_host.monitors(),
                &mut app.data_providers,
            ) {
                match action {
                    WidgetUiAction::PersistConfig => {
                        app.persist_config();
                        app.sync_tray_state();
                        app.sync_island_state();
                    }
                    WidgetUiAction::ShowAlert(title, sub, accent) => {
                        app.island.show_alert(&title, &sub, &accent);
                    }
                    WidgetUiAction::PomodoroCmd(cmd) => {
                        let act = match cmd.as_str() {
                            "toggle" => {
                                if app.focus.snapshot().pomodoro_running {
                                    "pause"
                                } else {
                                    "start"
                                }
                            }
                            other => other,
                        };
                        app.focus.timer_action(act, None, None, None);
                        app.sync_focus_to_island();
                    }
                    WidgetUiAction::MediaCmd(cmd) => match cmd.as_str() {
                        "prev" => app.media_controller.prev_track(),
                        "next" => app.media_controller.next_track(),
                        "play_pause" => app.media_controller.play_pause(),
                        _ => {}
                    },
                }
            }
            LRESULT(0)
        }

        WM_AGENT_EVENT => {
            app.sync_agents_to_island();
            if wparam.0 == AGENT_EVT_NEEDS_INPUT && !app.island.dnd_active() {
                if let Some(attn) = app
                    .agent_hub
                    .sessions()
                    .into_iter()
                    .find(|s| s.status == "needs_input")
                {
                    app.island.show_alert(
                        &format!("{} Needs Input", attn.badge),
                        &attn.task,
                        &attn.accent_hex,
                    );
                }
            }
            LRESULT(0)
        }

        WM_NOTIFY_EVENT => {
            app.sync_notifications_to_island();
            if wparam.0 == NOTIFY_EVT_NEW
                && app.notifications.config().island_toasts
                && !app.island.dnd_active()
            {
                if let Some(item) = app.notifications.latest() {
                    app.island.show_alert_ms(
                        &format!("{} · {}", item.app, item.title),
                        &item.body,
                        "#FFFFFF",
                        2600,
                    );
                }
            }
            LRESULT(0)
        }

        WM_STREAM_EVENT => {
            app.sync_stream_to_island();
            if wparam.0 == STREAM_EVT_EXPORT_DONE && !app.island.dnd_active() {
                if let Some(exp) = app.stream_tools.snapshot().active_export {
                    app.island.show_alert_ms(
                        &format!("Export Complete · {}", exp.label),
                        &exp.app,
                        "#D2F345",
                        2600,
                    );
                }
            }
            LRESULT(0)
        }

        WM_CAMERA_FRAME => {
            app.sync_camera_to_island();
            LRESULT(0)
        }

        WM_CALENDAR_ICS_LOADED => {
            if lparam.0 != 0 {
                let boxed = Box::from_raw(lparam.0 as *mut PendingIcsResult);
                app.calendar.apply_fetched_ics(*boxed);
                app.sync_calendar_to_island();
                app.arm_calendar_timer();
            }
            LRESULT(0)
        }

        WM_HOTKEY => {
            match wparam.0 as i32 {
                HOTKEY_PAUSE => {
                    let next = !app.pause_monitor.is_manual_paused();
                    app.pause_monitor.set_manual_paused(next);
                    app.sync_video_pause();
                }
                HOTKEY_LOCK => {
                    let next = !app.widget_runtime.is_locked();
                    app.widget_runtime.set_locked(next);
                    app.persist_config();
                    app.sync_tray_state();
                    app.sync_island_state();
            app.evaluate_translucent_tb();
                }
                HOTKEY_NEXT => {
                    let _ = app.step_playlist(true);
                }
                HOTKEY_ISLAND => {
                    app.island.toggle_expand(None, None);
                }
                HOTKEY_MIC_MUTE => {
                    app.audio.toggle_mic_mute(None);
                    app.island.set_audio_state(&app.audio);
                    app.island.show_alert(
                        if app.audio.mic_muted() {
                            "Mic Muted"
                        } else {
                            "Mic Live"
                        },
                        "Ctrl+Alt+M",
                        if app.audio.mic_muted() {
                            "#EF4444"
                        } else {
                            "#22C55E"
                        },
                    );
                }
                HOTKEY_GAME_STRIP => {
                    let occ = app.pause_monitor.is_primary_occluded();
                    let active = app.game_strip.toggle_manual(None, occ);
                    app.island.set_game_strip_hidden(active);
                }
                HOTKEY_RESTORE_TASKBAR => {
                    ensure_native_taskbar_shown();
                    let mut ntb = app.translucent_tb.config().clone();
                    ntb.enabled = false;
                    app.apply_translucent_tb_config(ntb);
                    restore_native_tb_appearance();
                    app.persist_config();
                    app.island
                        .show_alert("Taskbar Restored", "Ctrl+Alt+Shift+T", "#D2F345");
                }
                HOTKEY_START_MENU => {
                    let mon = app.primary_monitor_rect();
                    let _ = app.start_menu.toggle(mon, None);
                    app.evaluate_translucent_tb();
                }
                HOTKEY_PEEK_WIDGETS => {
                    let active = app.widget_runtime.toggle_peek(
                        app.pause_monitor.occluded_monitors(),
                        app.desktop_host.monitors(),
                        &app.data_providers,
                    );
                    app.island.show_alert(
                        if active { "Widgets Peek On" } else { "Widgets Peek Off" },
                        "Ctrl+Alt+W",
                        "#FFFFFF",
                    );
                }
                _ => {}
            }
            LRESULT(0)
        }

        WM_TRAY_CALLBACK => {
            if let Some(cmd) = app.tray_icon.handle_tray_message(lparam) {
                let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(cmd as usize), LPARAM(0));
            }
            LRESULT(0)
        }

        WM_COMMAND => {
            let cmd_id = (wparam.0 & 0xFFFF) as u16;
            match cmd_id {
                tray_cmd::TOGGLE_PAUSE => {
                    let next = !app.pause_monitor.is_manual_paused();
                    app.pause_monitor.set_manual_paused(next);
                    app.sync_video_pause();
                }
                tray_cmd::TOGGLE_LOCK_WIDGETS => {
                    let next = !app.widget_runtime.is_locked();
                    app.widget_runtime.set_locked(next);
                    app.persist_config();
                    app.sync_tray_state();
                }
                tray_cmd::TOGGLE_PAUSE_BATTERY => {
                    let next = !app.pause_monitor.is_pause_on_battery();
                    app.pause_monitor.set_pause_on_battery(next);
                    app.sync_video_pause();
                    app.persist_config();
                }
                tray_cmd::NEXT_WALLPAPER => {
                    let _ = app.step_playlist(true);
                }
                tray_cmd::OPEN_STUDIO => {
                    launch_studio_or_notify(&app.tray_icon);
                }
                tray_cmd::QUIT => {
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            LRESULT(0)
        }

        WM_TIMER => {
            match wparam.0 {
                OCCLUSION_TIMER_ID => {
                    if app
                        .pause_monitor
                        .evaluate_occlusion(app.desktop_host.monitors())
                    {
                        app.sync_video_pause();
                    } else {
                        app.widget_runtime.on_occlusion_changed(
                            app.pause_monitor.occluded_monitors(),
                            app.desktop_host.monitors(),
                            &app.data_providers,
                        );
                    }
                }
                COLD_PAUSE_TIMER_ID => {
                    app.video_engine.on_cold_pause_timer();
                }
                PLAYLIST_TIMER_ID => {
                    if !app.pause_monitor.is_paused() {
                        let _ = app.step_playlist(true);
                    }
                }
                SYSTEM_POLL_TIMER_ID => {
                    app.data_providers.poll_system();
                    app.render_widgets_live(false);
                }
                CLOCK_TIMER_ID => {
                    app.render_widgets_live(false);
                    app.widget_runtime.schedule_next_clock_timer(&app.data_providers);
                }
                WIDGET_SECOND_TIMER_ID => {
                    app.widget_runtime.on_second_timer(&app.data_providers);
                }
                WIDGET_SLOW_TIMER_ID => {
                    app.widget_runtime.on_slow_timer(&app.data_providers);
                }
                WIDGET_TRIM_TIMER_ID => {
                    app.widget_runtime.on_trim_timer();
                }
                WIDGET_FLIP_TIMER_ID => {
                    app.widget_runtime.on_flip_timer(&app.data_providers);
                }
                WIDGET_NOTES_COPY_TIMER_ID => {
                    app.widget_runtime.on_notes_copy_timer(&app.data_providers);
                }
                GIF_FRAME_TIMER_ID => {
                    if app.gif_player.on_timer_tick(app.pause_monitor.is_paused()) {
                        app.render_matching_live("drop-gif");
                    }
                }
                CLEARTEXT_EQ_TIMER_ID => {
                    app.eq_phase = app.eq_phase.wrapping_add(1);
                    app.render_matching_live("drop-cleartext");
                }
                WATCHDOG_TIMER_ID => {
                    if !app.desktop_host.is_valid() && app.desktop_host.reattach() {
                        let mode = app.desktop_host.monitor_mode();
                        app.video_engine.rebind_hosts(app.desktop_host.hosts(), mode);
                        app.sync_video_pause();
                    }
                    if app.screen_recorder.is_recording() {
                        let sec = app.screen_recorder.elapsed_seconds();
                        app.island.set_capture_state(true, sec);
                    }
                    app.playtime.save_if_dirty();
                    app.sync_tray_state();
                }
                BEAM_IDLE_TIMER_ID => {
                    if app.beam.check_inactivity() {
                        app.sync_beam_to_island();
                    }
                }
                REMINDER_DUE_TIMER_ID => {
                    if app.focus.on_reminder_timer().is_some() {
                        app.sync_focus_to_island();
                    }
                }
                POMODORO_TIMER_ID => {
                    if let Some((t, s)) = app.focus.on_pomodoro_tick() {
                        app.island.show_alert(t, s, "#D2F345");
                    }
                    app.sync_focus_to_island();
                }
                STOPWATCH_TIMER_ID => {
                    app.sync_focus_to_island();
                }
                HYDRATION_TIMER_ID => {
                    app.island
                        .show_alert("Hydrate", "Take a sip of water", "#D2F345");
                }
                AGENT_PROC_TIMER_ID => {
                    if app.agent_hub.poll_processes() {
                        app.sync_agents_to_island();
                    }
                }
                GAME_STRIP_TIMER_ID => {
                    app.game_strip.on_timer_tick();
                }
                WEATHER_POLL_TIMER_ID => {
                    app.data_providers.fetch_weather_async();
                }
                BATTERY_POLL_TIMER_ID => {
                    app.data_providers.poll_battery();
                    app.render_widgets_live(false);
                }
                GITHUB_POLL_TIMER_ID => {
                    app.data_providers.fetch_github_async();
                }
                SOCIAL_POLL_TIMER_ID => {
                    app.data_providers.fetch_social_async();
                }
                TICKER_POLL_TIMER_ID => {
                    app.data_providers.fetch_ticker_async();
                }
                EXPORT_WATCH_TIMER_ID => {
                    if app.stream_tools.poll_export_windows() {
                        app.sync_stream_to_island();
                    }
                }
                TB_CONTRAST_TIMER_ID => {
                    app.evaluate_translucent_tb();
                }
                WORKING_SET_TRIM_TIMER_ID => {
                    app.video_engine.trim_working_set();
                }
                CALENDAR_REFRESH_TIMER_ID => {
                    app.calendar_tick_count = app.calendar_tick_count.wrapping_add(1);
                    if app.calendar_tick_count % 15 == 0
                        && !app.calendar.config().ics_url.trim().is_empty()
                    {
                        app.calendar.trigger_ics_fetch(hwnd);
                    }
                    app.sync_calendar_to_island();
                }
                _ => {}
            }
            LRESULT(0)
        }

        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            let reattached = app.desktop_host.update_layout();
            let mode = app.desktop_host.monitor_mode();
            if reattached {
                app.video_engine.rebind_hosts(app.desktop_host.hosts(), mode);
            } else {
                app.video_engine.resize_all(app.desktop_host.hosts());
            }
            if app.pause_monitor.evaluate_all(app.desktop_host.monitors()) {
                app.sync_video_pause();
            }
            let mon_rect = app.primary_monitor_rect();
            app.island.set_monitor_rect(mon_rect);
            app.game_strip.set_monitor_rect(mon_rect);
            app.evaluate_translucent_tb();
            app.widget_runtime
                .on_display_changed(app.desktop_host.monitors(), &app.data_providers);
            let primary_hm = app
                .desktop_host
                .monitors()
                .iter()
                .find(|m| m.info.is_primary)
                .map(|m| m.hmonitor)
                .unwrap_or(0);
            app.audio.refresh_brightness(primary_hm);
            app.island.set_audio_state(&app.audio);
            LRESULT(0)
        }

        WM_WTSSESSION_CHANGE => {
            if app
                .pause_monitor
                .on_session_change(wparam, app.desktop_host.monitors())
            {
                app.sync_video_pause();
            }
            let locked = (app.pause_monitor.flags() & pause_flags::SESSION_LOCKED) != 0;
            app.playtime.on_session_lock_changed(locked);
            LRESULT(0)
        }

        WM_POWERBROADCAST => {
            if app
                .pause_monitor
                .on_power_broadcast(wparam, app.desktop_host.monitors())
            {
                app.sync_video_pause();
            }
            app.sync_system_to_island();
            app.evaluate_translucent_tb();
            let evt = wparam.0 as u32;
            if evt == PBT_APMRESUMEAUTOMATIC || evt == PBT_APMRESUMESUSPEND {
                if app.desktop_host.reattach() {
                    let mode = app.desktop_host.monitor_mode();
                    app.video_engine.rebind_hosts(app.desktop_host.hosts(), mode);
                    app.sync_video_pause();
                }
            }
            LRESULT(1)
        }

        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }

        WM_DESTROY => {
            ensure_native_taskbar_shown();
            restore_native_tb_appearance();
            let _ = KillTimer(hwnd, CALENDAR_REFRESH_TIMER_ID);
            let _ = KillTimer(hwnd, WATCHDOG_TIMER_ID);
            let _ = KillTimer(hwnd, PLAYLIST_TIMER_ID);
            let _ = KillTimer(hwnd, TB_CONTRAST_TIMER_ID);
            let _ = KillTimer(hwnd, CLEARTEXT_EQ_TIMER_ID);
            let _ = KillTimer(hwnd, WORKING_SET_TRIM_TIMER_ID);
            let _ = KillTimer(hwnd, GIF_FRAME_TIMER_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn snapshot_original_wallpaper(buf: &mut [u16; 260]) -> bool {
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            Default::default(),
        )
        .is_ok()
    }
}

fn restore_original_wallpaper(buf: &mut [u16; 260], has_original: bool) {
    if !has_original {
        return;
    }
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(buf.as_mut_ptr() as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

fn main() {
    init_logging();

    let mutex = unsafe { CreateMutexW(None, true, w!("Local\\DropCoreSingleInstance")) };
    let Ok(mutex_handle) = mutex else {
        log_error("CreateMutexW failed");
        return;
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        log_info("Another drop_core instance is already running; exiting");
        unsafe {
            let _ = CloseHandle(mutex_handle);
        }
        return;
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if OleInitialize(None).is_err() {
            log_error("OleInitialize failed");
            let _ = CloseHandle(mutex_handle);
            return;
        }
        if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_err() {
            log_error("MFStartup failed");
            OleUninitialize();
            let _ = CloseHandle(mutex_handle);
            return;
        }
    }

    let instance: HINSTANCE = unsafe {
        GetModuleHandleW(None)
            .map(|h| HINSTANCE(h.0))
            .unwrap_or_default()
    };

    let (silent_mode, cli_video) = parse_cli_args();
    let cfg = load_config();
    let taskbar_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };

    let mut original_wallpaper = [0u16; 260];
    let has_original = snapshot_original_wallpaper(&mut original_wallpaper);

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(controller_wnd_proc),
        hInstance: instance,
        lpszClassName: CONTROLLER_CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassExW(&wc) } == 0 {
        log_error("Controller RegisterClassExW failed");
        unsafe {
            let _ = MFShutdown();
            OleUninitialize();
            let _ = CloseHandle(mutex_handle);
        }
        return;
    }

    let media_controller = MediaController::new(HWND::default());
    let media_snap_arc = media_controller.snapshot_arc();
    let mut app_box = Box::new(AppState {
        controller_hwnd: HWND::default(),
        taskbar_created_msg: taskbar_msg,
        original_wallpaper,
        has_original_wallpaper: has_original,
        silent_mode,
        config: cfg.clone(),
        desktop_host: DesktopHost::new(),
        video_engine: VideoEngine::new(),
        pause_monitor: PauseMonitor::new(),
        media_controller,
        data_providers: DataProviders::new(
            HWND::default(),
            cfg.pack_context.clone(),
            media_snap_arc,
            cfg.widget_providers.clone(),
        ),
        widget_runtime: WidgetRuntime::new(),
        clipboard: ClipboardManager::new(),
        audio: AudioControls::new(),
        audio_visualizer: AudioVisualizer::new(HWND::default()),
        gif_player: GifPlayer::new(HWND::default()),
        playtime: PlayTimeTracker::new(),
        eyedropper: Eyedropper::new(),
        screen_recorder: ScreenRecorder::new(),
        shelf: FileShelf::new(),
        beam: DropBeam::new(HWND::default()),
        focus: FocusHub::new(cfg.reminders.clone(), cfg.focus.clone()),
        agent_hub: AgentHub::new(HWND::default(), cfg.agent_hub.clone()),
        game_strip: GameFpsStrip::new(cfg.game_strip.clone()),
        notifications: NotificationsMirror::new(cfg.notifications.clone()),
        web_drawer: WebDrawerManager::new(cfg.web_drawer.clone()),
        stream_tools: StreamTools::new(cfg.stream_tools.clone()),
        translucent_tb: TranslucentTbManager::new(cfg.taskbar.native_tb.clone()),
        calendar: CalendarHub::new(cfg.calendar.clone()),
        camera: CameraMirror::new(),
        start_menu: StartMenuLauncher::new(),
        island: DropIsland::new(),
        hotkeys: GlobalHotkeys::new(),
        tray_icon: TrayIcon::new(),
        eq_phase: 0,
        eq_timer_active: false,
        tb_contrast_timer_active: false,
        calendar_tick_count: 0,
        auto_matched_profile: None,
        last_fg_exe: String::new(),
    });

    let controller_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CONTROLLER_CLASS,
            w!("DropCoreController"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            instance,
            Some(&mut *app_box as *mut AppState as *const c_void),
        )
    };

    let Ok(controller_hwnd) = controller_hwnd else {
        log_error("CreateWindowExW controller failed");
        unsafe {
            let _ = UnregisterClassW(CONTROLLER_CLASS, instance);
            let _ = MFShutdown();
            OleUninitialize();
            let _ = CloseHandle(mutex_handle);
        }
        return;
    };

    app_box.controller_hwnd = controller_hwnd;
    app_box.beam = DropBeam::new(controller_hwnd);
    app_box.audio_visualizer = AudioVisualizer::new(controller_hwnd);
    app_box.gif_player = GifPlayer::new(controller_hwnd);
    app_box.media_controller = MediaController::new(controller_hwnd);
    let media_snap_arc = app_box.media_controller.snapshot_arc();
    app_box.data_providers = DataProviders::new(
        controller_hwnd,
        cfg.pack_context.clone(),
        media_snap_arc,
        cfg.widget_providers.clone(),
    );

    let monitor_mode = MonitorMode::from_str(&cfg.monitor_mode);
    if !app_box
        .desktop_host
        .initialize(instance, controller_hwnd, monitor_mode)
    {
        log_warn("DesktopHost initialization failed");
    }

    if !app_box.desktop_host.primary_hwnd().0.is_null() {
        let _ = app_box.video_engine.initialize(
            controller_hwnd,
            app_box.desktop_host.hosts(),
            monitor_mode,
            cfg.cold_pause_sec,
        );
        app_box
            .video_engine
            .set_scaling(ScalingMode::from_str(&cfg.scaling));
        app_box.video_engine.set_target_fps(cfg.fps);
        app_box.video_engine.set_playback_rate(cfg.playback_rate);
        app_box.video_engine.set_muted(cfg.muted);
        app_box
            .video_engine
            .set_monitor_wallpapers(cfg.monitor_wallpapers.clone());
    }

    crate::typography::set_font_preference(&cfg.font_family);

    app_box.pause_monitor.initialize(
        controller_hwnd,
        cfg.auto_pause_fullscreen,
        &cfg.auto_pause_mode,
        cfg.auto_pause_battery,
        app_box.desktop_host.monitors(),
    );
    app_box.sync_video_pause();

    let _ = app_box
        .widget_runtime
        .initialize(instance, controller_hwnd, cfg.widgets_locked);
    app_box.widget_runtime.set_island_theme(&cfg.island.theme);
    if let Some(rgb) = parse_pack_chromatic_rgb(&cfg.pack_context.accent_color) {
        app_box.widget_runtime.set_wallpaper_accent_rgb(rgb);
    }
    app_box.widget_runtime.restore_from_configs(
        &cfg.widgets_v2,
        &cfg.mounted_widgets,
        app_box.desktop_host.monitors(),
        &mut app_box.data_providers,
    );
    log_widget_ready();

    app_box.clipboard.initialize(controller_hwnd);
    let primary_hm = app_box
        .desktop_host
        .monitors()
        .iter()
        .find(|m| m.info.is_primary)
        .or_else(|| app_box.desktop_host.monitors().first())
        .map(|m| m.hmonitor)
        .unwrap_or(0);
    app_box.audio.initialize(controller_hwnd, primary_hm);
    app_box.eyedropper.initialize(instance, controller_hwnd);

    let (d2d_fac, wic_fac, dwrite_fac) = app_box.widget_runtime.shared_factories();
    let (gpu_d3d, gpu_dcomp) = app_box.video_engine.shared_gpu_devices();
    let mon_rect = app_box.primary_monitor_rect();
    app_box.island.initialize(
        instance,
        controller_hwnd,
        d2d_fac.clone(),
        wic_fac.clone(),
        dwrite_fac.clone(),
        gpu_d3d,
        gpu_dcomp,
        cfg.island.clone(),
        cfg.pack_context.clone(),
        mon_rect,
    );
    app_box.shelf.initialize(controller_hwnd, app_box.island.hwnd());
    app_box.focus.initialize(controller_hwnd);
    app_box.notifications.initialize(controller_hwnd);
    app_box.stream_tools.initialize(controller_hwnd);
    app_box.agent_hub.set_http_sinks(
        app_box.notifications.shared_items(),
        cfg.notifications.island_toasts,
        app_box.stream_tools.shared_exports(),
        app_box.data_providers.shared_social(),
    );
    app_box.agent_hub.initialize(controller_hwnd);
    app_box.game_strip.initialize(
        instance,
        controller_hwnd,
        d2d_fac.clone(),
        wic_fac.clone(),
        dwrite_fac.clone(),
        mon_rect,
    );
    app_box.start_menu.initialize(
        instance,
        controller_hwnd,
        d2d_fac,
        wic_fac,
        dwrite_fac,
    );
    app_box.sync_data_subscriptions();
    app_box.playtime.on_foreground_changed(false);
    app_box.render_widgets_live(false);
    app_box.sync_clipboard_to_island();
    app_box.sync_shelf_to_island_and_beam();
    app_box.sync_focus_to_island();
    app_box.sync_agents_to_island();
    app_box.sync_notifications_to_island();
    app_box.sync_stream_to_island();
    app_box.sync_beam_to_island();
    app_box.island.set_audio_state(&app_box.audio);
    app_box
        .island
        .set_web_presets(cfg.web_drawer.presets.clone());
    app_box.sync_system_to_island();
    app_box.sync_audio_devices_to_island();
    app_box.sync_bento_data_to_island();
    app_box.sync_island_state();
    app_box.sync_media_interest();
    unsafe {
        let _ = SetTimer(app_box.controller_hwnd, WORKING_SET_TRIM_TIMER_ID, 2000, None);
    }
    app_box.video_engine.trim_working_set();

    ensure_native_taskbar_shown();
    app_box.hotkeys.initialize(controller_hwnd, cfg.hotkeys_enabled);
    app_box
        .hotkeys
        .set_peek_hotkey(app_box.widget_runtime.peek_hotkey_enabled());
    app_box.apply_translucent_tb_config(cfg.taskbar.native_tb.clone());
    app_box.calendar.start(controller_hwnd);
    app_box.sync_calendar_to_island();
    app_box.arm_calendar_timer();
    app_box.tray_icon.initialize(controller_hwnd);
    app_box.sync_tray_state();
    app_box.arm_playlist_timer();

    if let Some(video_path) = cli_video {
        if PathBuf::from(&video_path).is_file() {
            if app_box.video_engine.load_wallpaper(&video_path, None) {
                app_box.sync_wallpaper_accent(&video_path);
            }
            app_box.persist_config();
        }
    } else if !cfg.active_wallpaper.is_empty() && PathBuf::from(&cfg.active_wallpaper).is_file() {
        if app_box
            .video_engine
            .load_wallpaper(&cfg.active_wallpaper, None)
        {
            app_box.sync_wallpaper_accent(&cfg.active_wallpaper);
        }
    }

    if app_box.silent_mode {
        log_info("Started drop_core in --silent mode");
    }

    let mut ipc_server = IpcServer::start(controller_hwnd);

    unsafe {
        let _ = SetTimer(controller_hwnd, WATCHDOG_TIMER_ID, 2000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    ipc_server.stop();
    app_box.playtime.flush_current(false);
    app_box.playtime.save_if_dirty();
    app_box.persist_config();
    app_box.hotkeys.shutdown();
    app_box.tray_icon.shutdown();
    app_box.beam.stop();
    app_box.start_menu.shutdown();
    app_box.translucent_tb.shutdown();
    app_box.camera.stop();
    ensure_native_taskbar_shown();
    restore_native_tb_appearance();
    app_box.web_drawer.shutdown();
    app_box.stream_tools.shutdown();
    app_box.notifications.shutdown();
    app_box.agent_hub.shutdown();
    app_box.game_strip.shutdown();
    app_box.shelf.shutdown();
    app_box.focus.shutdown();
    app_box.eyedropper.shutdown();
    app_box.screen_recorder.stop_on_shutdown();
    app_box.audio_visualizer.stop();
    app_box.gif_player.clear();
    app_box.island.shutdown();
    app_box.audio.shutdown();
    app_box.clipboard.shutdown();
    app_box.media_controller.shutdown();
    app_box.widget_runtime.shutdown();
    app_box.data_providers.shutdown();
    app_box.pause_monitor.shutdown();
    app_box.video_engine.shutdown();
    app_box.desktop_host.shutdown();

    let had_wallpaper = app_box.video_engine.has_wallpaper();
    if had_wallpaper {
        restore_original_wallpaper(
            &mut app_box.original_wallpaper,
            app_box.has_original_wallpaper,
        );
    }

    crate::island_icons::clear_round_stroke_cache();
    crate::typography::clear_cache();
    drop(app_box);

    unsafe {
        let _ = UnregisterClassW(CONTROLLER_CLASS, instance);
        let _ = MFShutdown();
        OleUninitialize();
        let _ = CloseHandle(mutex_handle);
    }
    log_info("drop_core exited cleanly");
}

fn parse_pack_chromatic_rgb(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    if max_c.saturating_sub(min_c) < 18 {
        return None;
    }
    Some([r, g, b])
}

fn wallpaper_accent_from_image(
    wic: Option<&windows::Win32::Graphics::Imaging::IWICImagingFactory>,
    path: &str,
) -> Option<[u8; 3]> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Imaging::{
        GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
        WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnLoad,
    };
    use windows::Win32::UI::WindowsAndMessaging::IMAGE_FLAGS;
    let _ = std::marker::PhantomData::<IMAGE_FLAGS>;
    let wic: &IWICImagingFactory = wic?;
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let decoder = wic
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, 16, 16, WICBitmapInterpolationModeFant)
            .ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )
        .ok()?;
        let mut buf = vec![0u8; 16 * 16 * 4];
        conv.CopyPixels(std::ptr::null(), 16 * 4, &mut buf).ok()?;
        let mut sum_r: u64 = 0;
        let mut sum_g: u64 = 0;
        let mut sum_b: u64 = 0;
        let mut weight_sum: u64 = 0;
        for px in buf.chunks_exact(4) {
            let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
            if a < 128 {
                continue;
            }
            let max_c = r.max(g).max(b) as u64;
            let min_c = r.min(g).min(b) as u64;
            let sat = max_c.saturating_sub(min_c);
            let w = 1 + (sat * sat) / 64;
            sum_r += (r as u64) * w;
            sum_g += (g as u64) * w;
            sum_b += (b as u64) * w;
            weight_sum += w;
        }
        if weight_sum == 0 {
            return None;
        }
        let r = (sum_r / weight_sum).min(255) as u8;
        let g = (sum_g / weight_sum).min(255) as u8;
        let b = (sum_b / weight_sum).min(255) as u8;
        Some([r, g, b])
    }
}
