use crate::logging::log_info;
use drop_shared::StreamToolsConfig;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, IsWindowVisible, KillTimer, PostMessageW, SetTimer, WM_APP,
};

pub const WM_STREAM_EVENT: u32 = WM_APP + 219;
pub const STREAM_EVT_UPDATED: usize = 1;
pub const STREAM_EVT_EXPORT_DONE: usize = 2;
pub const EXPORT_WATCH_TIMER_ID: usize = 3025;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportProgressItem {
    pub id: String,
    pub app: String,
    pub label: String,
    pub progress: f32,
    pub eta: String,
    pub status: String, // "running" | "done" | "error"
    #[serde(default)]
    pub from_window_watch: bool,
    #[serde(default)]
    pub updated_unix: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TwitchChatMessage {
    pub user: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ObsStatusState {
    pub obs_connected: bool,
    pub obs_status: String, // "disabled" | "standby" | "connected"
    pub recording: bool,
    pub record_paused: bool,
    pub record_timecode: String,
    pub streaming: bool,
    pub stream_timecode: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StreamToolsSnapshot {
    pub obs_enabled: bool,
    pub obs_connected: bool,
    pub obs_status: String,
    pub recording: bool,
    pub record_paused: bool,
    pub record_timecode: String,
    pub streaming: bool,
    pub stream_timecode: String,
    pub watch_exports: bool,
    pub active_export: Option<ExportProgressItem>,
    pub exports: Vec<ExportProgressItem>,
    pub twitch_enabled: bool,
    pub twitch_connected: bool,
    pub twitch_channel: String,
    pub twitch_messages: Vec<TwitchChatMessage>,
}

#[derive(Debug, Deserialize)]
pub struct ProgressWebhookBody {
    pub id: String,
    #[serde(default = "default_export_app")]
    pub app: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub progress: f32,
    #[serde(default)]
    pub eta: String,
    #[serde(default = "default_export_status")]
    pub status: String,
}

fn default_export_app() -> String {
    "Export".to_string()
}
fn default_export_status() -> String {
    "running".to_string()
}

pub struct StreamTools {
    controller_hwnd: HWND,
    config: StreamToolsConfig,

    obs_state: Arc<Mutex<ObsStatusState>>,
    obs_cmds: Arc<Mutex<VecDeque<String>>>,
    obs_stop: Arc<AtomicBool>,
    obs_thread: Option<JoinHandle<()>>,

    exports: Arc<Mutex<Vec<ExportProgressItem>>>,

    twitch_connected: Arc<AtomicBool>,
    twitch_msgs: Arc<Mutex<VecDeque<TwitchChatMessage>>>,
    twitch_stop: Arc<AtomicBool>,
    twitch_thread: Option<JoinHandle<()>>,
    running_twitch_channel: String,
}

impl StreamTools {
    pub fn new(config: StreamToolsConfig) -> Self {
        Self {
            controller_hwnd: HWND::default(),
            config,
            obs_state: Arc::new(Mutex::new(ObsStatusState {
                obs_connected: false,
                obs_status: "disabled".to_string(),
                ..Default::default()
            })),
            obs_cmds: Arc::new(Mutex::new(VecDeque::new())),
            obs_stop: Arc::new(AtomicBool::new(false)),
            obs_thread: None,
            exports: Arc::new(Mutex::new(Vec::new())),
            twitch_connected: Arc::new(AtomicBool::new(false)),
            twitch_msgs: Arc::new(Mutex::new(VecDeque::with_capacity(25))),
            twitch_stop: Arc::new(AtomicBool::new(false)),
            twitch_thread: None,
            running_twitch_channel: String::new(),
        }
    }

    pub fn initialize(&mut self, controller_hwnd: HWND) {
        self.controller_hwnd = controller_hwnd;
        self.apply_config(self.config.clone());
    }

    pub fn config(&self) -> StreamToolsConfig {
        self.config.clone()
    }

    pub fn shared_exports(&self) -> Arc<Mutex<Vec<ExportProgressItem>>> {
        Arc::clone(&self.exports)
    }

    pub fn apply_config(&mut self, cfg: StreamToolsConfig) {
        let obs_params_changed = self.config.obs_host != cfg.obs_host
            || self.config.obs_port != cfg.obs_port
            || self.config.obs_password != cfg.obs_password;
        let twitch_chan_clean = cfg.twitch_channel.trim().trim_start_matches('#').to_ascii_lowercase();
        let twitch_changed = self.running_twitch_channel != twitch_chan_clean;

        self.config = cfg;

        if self.config.obs_enabled {
            if obs_params_changed {
                self.stop_obs();
            }
            self.start_obs();
        } else {
            self.stop_obs();
        }

        if self.config.twitch_enabled && !twitch_chan_clean.is_empty() {
            if twitch_changed {
                self.stop_twitch();
            }
            self.start_twitch(twitch_chan_clean);
        } else {
            self.stop_twitch();
        }

        self.sync_export_timer();
    }

    pub fn report_progress(
        &self,
        id: &str,
        app: &str,
        label: &str,
        progress: f32,
        eta: &str,
        status: &str,
    ) -> ExportProgressItem {
        let body = ProgressWebhookBody {
            id: id.to_string(),
            app: app.to_string(),
            label: label.to_string(),
            progress,
            eta: eta.to_string(),
            status: status.to_string(),
        };
        upsert_progress_shared(&self.exports, self.controller_hwnd.0 as isize, body, false)
    }

    pub fn clear_progress(&self, id: Option<&str>) -> usize {
        let Ok(mut g) = self.exports.lock() else {
            return 0;
        };
        let before = g.len();
        if let Some(target) = id.filter(|s| !s.trim().is_empty()) {
            g.retain(|e| e.id != target);
        } else {
            g.clear();
        }
        post_stream_evt(self.controller_hwnd.0 as isize, STREAM_EVT_UPDATED);
        before - g.len()
    }

    pub fn send_obs_request(&self, request_type: &str) -> bool {
        let connected = self
            .obs_state
            .lock()
            .map(|s| s.obs_connected)
            .unwrap_or(false);
        if !connected {
            return false;
        }
        let req_id = format!("drop-{}", now_unix());
        let payload = json!({
            "op": 6,
            "d": {
                "requestType": request_type,
                "requestId": req_id,
            }
        })
        .to_string();
        if let Ok(mut q) = self.obs_cmds.lock() {
            q.push_back(payload);
            return true;
        }
        false
    }

    pub fn poll_export_windows(&self) -> bool {
        if !self.config.watch_exports {
            return false;
        }
        let detected = scan_export_windows();
        let now = now_unix();
        let Ok(mut g) = self.exports.lock() else {
            return false;
        };
        let before = g.len();
        g.retain(|e| !e.from_window_watch || detected.iter().any(|(id, _, _, _)| id == &e.id));
        let mut changed = g.len() != before;
        for (id, app, label, pct) in detected {
            let frac = (pct as f32 / 100.0).clamp(0.0, 1.0);
            if let Some(ex) = g.iter_mut().find(|e| e.id == id) {
                if (ex.progress - frac).abs() > 0.005 || ex.label != label {
                    ex.progress = frac;
                    ex.label = label;
                    ex.updated_unix = now;
                    changed = true;
                }
            } else {
                g.insert(
                    0,
                    ExportProgressItem {
                        id,
                        app,
                        label,
                        progress: frac,
                        eta: String::new(),
                        status: "running".to_string(),
                        from_window_watch: true,
                        updated_unix: now,
                    },
                );
                changed = true;
            }
        }
        changed
    }

    pub fn snapshot(&self) -> StreamToolsSnapshot {
        let obs = self
            .obs_state
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let exports = self
            .exports
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let active_export = exports
            .iter()
            .find(|e| e.status == "running")
            .cloned()
            .or_else(|| exports.first().cloned());
        let msgs = self
            .twitch_msgs
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default();

        StreamToolsSnapshot {
            obs_enabled: self.config.obs_enabled,
            obs_connected: obs.obs_connected,
            obs_status: if self.config.obs_enabled {
                if obs.obs_status.is_empty() {
                    "standby".to_string()
                } else {
                    obs.obs_status
                }
            } else {
                "disabled".to_string()
            },
            recording: obs.recording,
            record_paused: obs.record_paused,
            record_timecode: obs.record_timecode,
            streaming: obs.streaming,
            stream_timecode: obs.stream_timecode,
            watch_exports: self.config.watch_exports,
            active_export,
            exports,
            twitch_enabled: self.config.twitch_enabled,
            twitch_connected: self.twitch_connected.load(Ordering::Relaxed),
            twitch_channel: self.config.twitch_channel.clone(),
            twitch_messages: msgs,
        }
    }

    pub fn shutdown(&mut self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, EXPORT_WATCH_TIMER_ID);
            }
        }
        self.stop_obs();
        self.stop_twitch();
        self.controller_hwnd = HWND::default();
    }

    fn sync_export_timer(&self) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, EXPORT_WATCH_TIMER_ID);
            if self.config.watch_exports {
                let _ = SetTimer(self.controller_hwnd, EXPORT_WATCH_TIMER_ID, 2000, None);
            }
        }
    }

    fn start_obs(&mut self) {
        if self.obs_thread.is_some() {
            return;
        }
        if let Ok(mut st) = self.obs_state.lock() {
            st.obs_status = "standby".to_string();
        }
        self.obs_stop.store(false, Ordering::Relaxed);
        let host = if self.config.obs_host.trim().is_empty() {
            "127.0.0.1".to_string()
        } else {
            self.config.obs_host.trim().to_string()
        };
        let port = if self.config.obs_port == 0 {
            4455
        } else {
            self.config.obs_port
        };
        let password = self.config.obs_password.clone();
        let state_c = Arc::clone(&self.obs_state);
        let cmds_c = Arc::clone(&self.obs_cmds);
        let stop_c = Arc::clone(&self.obs_stop);
        let hwnd_raw = self.controller_hwnd.0 as isize;

        let handle = thread::spawn(move || {
            obs_ws_loop(&host, port, &password, &state_c, &cmds_c, &stop_c, hwnd_raw);
        });
        self.obs_thread = Some(handle);
        log_info("StreamTools: OBS WebSocket v5 standby worker started");
    }

    fn stop_obs(&mut self) {
        self.obs_stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.obs_thread.take() {
            let _ = h.join();
        }
        if let Ok(mut st) = self.obs_state.lock() {
            *st = ObsStatusState {
                obs_connected: false,
                obs_status: "disabled".to_string(),
                ..Default::default()
            };
        }
        if let Ok(mut q) = self.obs_cmds.lock() {
            q.clear();
        }
    }

    fn start_twitch(&mut self, channel: String) {
        if self.twitch_thread.is_some() {
            return;
        }
        self.running_twitch_channel = channel.clone();
        self.twitch_stop.store(false, Ordering::Relaxed);
        let conn_c = Arc::clone(&self.twitch_connected);
        let msgs_c = Arc::clone(&self.twitch_msgs);
        let stop_c = Arc::clone(&self.twitch_stop);
        let hwnd_raw = self.controller_hwnd.0 as isize;

        let handle = thread::spawn(move || {
            twitch_irc_loop(&channel, &conn_c, &msgs_c, &stop_c, hwnd_raw);
        });
        self.twitch_thread = Some(handle);
    }

    fn stop_twitch(&mut self) {
        self.twitch_stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.twitch_thread.take() {
            let _ = h.join();
        }
        self.twitch_connected.store(false, Ordering::Relaxed);
        self.running_twitch_channel.clear();
    }
}

pub fn upsert_progress_shared(
    exports: &Arc<Mutex<Vec<ExportProgressItem>>>,
    hwnd_raw: isize,
    body: ProgressWebhookBody,
    from_watch: bool,
) -> ExportProgressItem {
    let now = now_unix();
    let norm_status = match body.status.to_ascii_lowercase().as_str() {
        "done" | "complete" | "completed" => "done",
        "error" | "failed" => "error",
        _ => {
            if body.progress >= 0.999 {
                "done"
            } else {
                "running"
            }
        }
    }
    .to_string();

    let item = ExportProgressItem {
        id: body.id,
        app: if body.app.trim().is_empty() {
            "Export".to_string()
        } else {
            body.app
        },
        label: if body.label.trim().is_empty() {
            "Rendering…".to_string()
        } else {
            body.label
        },
        progress: if norm_status == "done" {
            1.0
        } else {
            body.progress.clamp(0.0, 1.0)
        },
        eta: body.eta,
        status: norm_status.clone(),
        from_window_watch: from_watch,
        updated_unix: now,
    };

    let mut became_done = false;
    if let Ok(mut g) = exports.lock() {
        if let Some(ex) = g.iter_mut().find(|e| e.id == item.id) {
            became_done = ex.status != "done" && item.status == "done";
            *ex = item.clone();
        } else {
            became_done = item.status == "done";
            g.insert(0, item.clone());
            if g.len() > 10 {
                g.truncate(10);
            }
        }
    }

    post_stream_evt(
        hwnd_raw,
        if became_done {
            STREAM_EVT_EXPORT_DONE
        } else {
            STREAM_EVT_UPDATED
        },
    );
    item
}

fn post_stream_evt(hwnd_raw: isize, evt: usize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut c_void),
                WM_STREAM_EVENT,
                WPARAM(evt),
                LPARAM(0),
            );
        }
    }
}

fn sleep_check_stop(stop: &AtomicBool, total_ms: u64) -> bool {
    let mut elapsed = 0u64;
    while elapsed < total_ms {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        let step = (total_ms - elapsed).min(200);
        thread::sleep(Duration::from_millis(step));
        elapsed += step;
    }
    stop.load(Ordering::Relaxed)
}

fn obs_ws_loop(
    host: &str,
    port: u16,
    password: &str,
    state: &Arc<Mutex<ObsStatusState>>,
    cmds: &Arc<Mutex<VecDeque<String>>>,
    stop: &AtomicBool,
    hwnd_raw: isize,
) {
    let mut backoff_ms = 5_000u64;
    while !stop.load(Ordering::Relaxed) {
        let addr_str = format!("{host}:{port}");
        let mut connected_ok = false;

        if let Ok(addrs) = std::net::ToSocketAddrs::to_socket_addrs(&addr_str.as_str()) {
            for addr in addrs {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(800)) {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(350)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                    if obs_ws_session(&mut stream, host, port, password, state, cmds, stop, hwnd_raw) {
                        connected_ok = true;
                        backoff_ms = 5_000;
                    }
                    break;
                }
            }
        }

        if let Ok(mut st) = state.lock() {
            st.obs_connected = false;
            st.obs_status = "standby".to_string();
            st.recording = false;
            st.streaming = false;
        }
        post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);

        if !connected_ok {
            if sleep_check_stop(stop, backoff_ms) {
                return;
            }
            backoff_ms = (backoff_ms * 2).min(30_000);
        } else if sleep_check_stop(stop, 2000) {
            return;
        }
    }
}

fn obs_ws_session(
    stream: &mut TcpStream,
    host: &str,
    port: u16,
    password: &str,
    state: &Arc<Mutex<ObsStatusState>>,
    cmds: &Arc<Mutex<VecDeque<String>>>,
    stop: &AtomicBool,
    hwnd_raw: isize,
) -> bool {
    let key_b64 = base64_encode(b"DropStudioObsWs5!");
    let req = format!(
        "GET / HTTP/1.1\r\nHost: {host}:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key_b64}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }

    let mut hdr_buf = Vec::with_capacity(512);
    let mut b = [0u8; 1];
    while hdr_buf.len() < 4096 {
        match stream.read(&mut b) {
            Ok(1) => {
                hdr_buf.push(b[0]);
                if hdr_buf.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            _ => return false,
        }
    }
    let hdr_str = String::from_utf8_lossy(&hdr_buf);
    if !hdr_str.contains("101") {
        return false;
    }

    let mut identified = false;
    while !stop.load(Ordering::Relaxed) {
        if identified {
            loop {
                let next_cmd = cmds.lock().ok().and_then(|mut q| q.pop_front());
                let Some(txt) = next_cmd else { break };
                if ws_send_client_text(stream, &txt).is_err() {
                    return true;
                }
            }
        }

        match ws_read_server_frame(stream) {
            Ok(Some((opcode, payload))) => {
                if opcode == 0x8 {
                    return true;
                }
                if opcode == 0x9 {
                    let _ = ws_send_client_frame(stream, 0xA, &payload);
                    continue;
                }
                if opcode == 0x1 {
                    if let Ok(val) = serde_json::from_slice::<Value>(&payload) {
                        let op = val.get("op").and_then(|v| v.as_u64()).unwrap_or(99);
                        match op {
                            0 => {
                                // Hello -> Identify
                                let mut auth_str = None;
                                if let Some(auth) = val.pointer("/d/authentication") {
                                    let salt = auth.get("salt").and_then(|v| v.as_str()).unwrap_or("");
                                    let challenge = auth.get("challenge").and_then(|v| v.as_str()).unwrap_or("");
                                    if !salt.is_empty() && !challenge.is_empty() {
                                        let secret = base64_encode(&sha256_digest(
                                            format!("{password}{salt}").as_bytes(),
                                        ));
                                        auth_str = Some(base64_encode(&sha256_digest(
                                            format!("{secret}{challenge}").as_bytes(),
                                        )));
                                    }
                                }
                                let mut d = json!({
                                    "rpcVersion": 1,
                                    "eventSubscriptions": 64
                                });
                                if let Some(a) = auth_str {
                                    if let Some(obj) = d.as_object_mut() {
                                        obj.insert("authentication".to_string(), Value::String(a));
                                    }
                                }
                                let id_msg = json!({ "op": 1, "d": d }).to_string();
                                if ws_send_client_text(stream, &id_msg).is_err() {
                                    return true;
                                }
                            }
                            2 => {
                                // Identified
                                identified = true;
                                if let Ok(mut st) = state.lock() {
                                    st.obs_connected = true;
                                    st.obs_status = "connected".to_string();
                                }
                                post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);
                                let _ = ws_send_client_text(
                                    stream,
                                    &json!({"op":6,"d":{"requestType":"GetRecordStatus","requestId":"init-rec"}}).to_string(),
                                );
                                let _ = ws_send_client_text(
                                    stream,
                                    &json!({"op":6,"d":{"requestType":"GetStreamStatus","requestId":"init-str"}}).to_string(),
                                );
                            }
                            5 => {
                                // Event
                                let et = val.pointer("/d/eventType").and_then(|v| v.as_str()).unwrap_or("");
                                let ed = val.pointer("/d/eventData");
                                if et == "RecordStateChanged" {
                                    let active = ed.and_then(|d| d.get("outputActive")).and_then(|v| v.as_bool()).unwrap_or(false);
                                    let os = ed.and_then(|d| d.get("outputState")).and_then(|v| v.as_str()).unwrap_or("");
                                    if let Ok(mut st) = state.lock() {
                                        st.recording = active;
                                        st.record_paused = os.contains("PAUSED");
                                    }
                                    post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);
                                } else if et == "StreamStateChanged" {
                                    let active = ed.and_then(|d| d.get("outputActive")).and_then(|v| v.as_bool()).unwrap_or(false);
                                    if let Ok(mut st) = state.lock() {
                                        st.streaming = active;
                                    }
                                    post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);
                                }
                            }
                            7 => {
                                // RequestResponse
                                let rtype = val.pointer("/d/requestType").and_then(|v| v.as_str()).unwrap_or("");
                                let rd = val.pointer("/d/responseData");
                                if rtype == "GetRecordStatus" {
                                    if let Some(rd) = rd {
                                        if let Ok(mut st) = state.lock() {
                                            st.recording = rd.get("outputActive").and_then(|v| v.as_bool()).unwrap_or(false);
                                            st.record_paused = rd.get("outputPaused").and_then(|v| v.as_bool()).unwrap_or(false);
                                            st.record_timecode = rd.get("outputTimecode").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        }
                                        post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);
                                    }
                                } else if rtype == "GetStreamStatus" {
                                    if let Some(rd) = rd {
                                        if let Ok(mut st) = state.lock() {
                                            st.streaming = rd.get("outputActive").and_then(|v| v.as_bool()).unwrap_or(false);
                                            st.stream_timecode = rd.get("outputTimecode").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        }
                                        post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Ok(None) => continue,
            Err(_) => return true,
        }
    }
    true
}

fn ws_read_server_frame(stream: &mut TcpStream) -> std::io::Result<Option<(u8, Vec<u8>)>> {
    let mut hdr = [0u8; 2];
    match stream.read_exact(&mut hdr) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock => {
            return Ok(None);
        }
        Err(e) => return Err(e),
    }
    let opcode = hdr[0] & 0x0F;
    let masked = (hdr[1] & 0x80) != 0;
    let mut len = (hdr[1] & 0x7F) as u64;
    if len == 126 {
        let mut ext = [0u8; 2];
        stream.read_exact(&mut ext)?;
        len = u16::from_be_bytes(ext) as u64;
    } else if len == 127 {
        let mut ext = [0u8; 8];
        stream.read_exact(&mut ext)?;
        len = u64::from_be_bytes(ext);
    }
    if len > 256 * 1024 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "WS frame too large"));
    }
    let mut mask = [0u8; 4];
    if masked {
        stream.read_exact(&mut mask)?;
    }
    let mut payload = vec![0u8; len as usize];
    if len > 0 {
        stream.read_exact(&mut payload)?;
    }
    if masked {
        for (i, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[i % 4];
        }
    }
    Ok(Some((opcode, payload)))
}

fn ws_send_client_text(stream: &mut TcpStream, text: &str) -> std::io::Result<()> {
    ws_send_client_frame(stream, 0x1, text.as_bytes())
}

fn ws_send_client_frame(stream: &mut TcpStream, opcode: u8, data: &[u8]) -> std::io::Result<()> {
    let mut frame = Vec::with_capacity(data.len() + 14);
    frame.push(0x80 | opcode);
    let len = data.len();
    if len < 126 {
        frame.push(0x80 | (len as u8));
    } else if len <= 65535 {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        frame.push(0x80 | 127);
        frame.extend_from_slice(&(len as u64).to_be_bytes());
    }
    let mask = [0x44u8, 0x52, 0x4F, 0x50];
    frame.extend_from_slice(&mask);
    for (i, &b) in data.iter().enumerate() {
        frame.push(b ^ mask[i % 4]);
    }
    stream.write_all(&frame)?;
    stream.flush()
}

fn twitch_irc_loop(
    channel: &str,
    connected: &Arc<AtomicBool>,
    msgs: &Arc<Mutex<VecDeque<TwitchChatMessage>>>,
    stop: &AtomicBool,
    hwnd_raw: isize,
) {
    while !stop.load(Ordering::Relaxed) {
        if let Ok(mut stream) = TcpStream::connect("irc.chat.twitch.tv:6667") {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let nick = format!("justinfan{}", (now_unix() % 89999) + 10000);
            let init = format!("NICK {nick}\r\nJOIN #{channel}\r\n");
            if stream.write_all(init.as_bytes()).is_ok() {
                connected.store(true, Ordering::Relaxed);
                post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);

                let Ok(clone) = stream.try_clone() else { break };
                let mut reader = BufReader::new(clone);
                let mut line = String::new();
                while !stop.load(Ordering::Relaxed) {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) => break,
                        Ok(_) => {
                            let trim = line.trim_end();
                            if trim.starts_with("PING ") {
                                let pong = format!("PONG {}\r\n", &trim[5..]);
                                if stream.write_all(pong.as_bytes()).is_err() {
                                    break;
                                }
                            } else if let Some((user, text)) = parse_twitch_privmsg(trim) {
                                if let Ok(mut q) = msgs.lock() {
                                    q.push_back(TwitchChatMessage { user, text });
                                    while q.len() > 25 {
                                        q.pop_front();
                                    }
                                }
                                post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);
                            }
                        }
                        Err(e)
                            if e.kind() == std::io::ErrorKind::TimedOut
                                || e.kind() == std::io::ErrorKind::WouldBlock =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    }
                }
            }
        }
        connected.store(false, Ordering::Relaxed);
        post_stream_evt(hwnd_raw, STREAM_EVT_UPDATED);
        if sleep_check_stop(stop, 5000) {
            return;
        }
    }
}

fn parse_twitch_privmsg(line: &str) -> Option<(String, String)> {
    let bang = line.strip_prefix(':')?;
    let (prefix, rest) = bang.split_once(' ')?;
    let user = prefix.split('!').next()?.to_string();
    let (_, msg_part) = rest.split_once("PRIVMSG ")?;
    let (_, text) = msg_part.split_once(" :")?;
    Some((user, text.to_string()))
}

fn scan_export_windows() -> Vec<(String, String, String, u32)> {
    let mut found: Vec<(String, String, String, u32)> = Vec::new();
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf) as usize;
        if len == 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buf[..len]);
        let lower = title.to_ascii_lowercase();
        let app = if lower.contains("blender") {
            "Blender"
        } else if lower.contains("resolve") {
            "Resolve"
        } else if lower.contains("handbrake") {
            "HandBrake"
        } else if lower.contains("premiere") {
            "Premiere"
        } else {
            return BOOL(1);
        };
        if let Some(pct) = extract_pct(&title) {
            let vec = &mut *(lparam.0 as *mut Vec<(String, String, String, u32)>);
            vec.push((format!("win-{}", hwnd.0 as usize), app.to_string(), title, pct));
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM(&mut found as *mut Vec<(String, String, String, u32)> as isize),
        );
    }
    found
}

fn extract_pct(text: &str) -> Option<u32> {
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'%' && i > 0 {
            let mut start = i;
            while start > 0 && bytes[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start < i {
                if let Ok(v) = text[start..i].parse::<u32>() {
                    if v <= 100 {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_digest(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let vals = [a, b, c, d, e, f, g, hh];
        for (idx, v) in vals.into_iter().enumerate() {
            h[idx] = h[idx].wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 63) as usize] as char);
        out.push(TBL[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TBL[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TBL[(n & 63) as usize] as char } else { '=' });
    }
    out
}
