use crate::logging::{log_info, log_warn};
use drop_shared::ShelfItem;
use qrcode::{Color, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_PREFIX, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::Security::Cryptography::{
    BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, VIRTUAL_KEY,
    VK_BACK, VK_LEFT, VK_RETURN, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    KillTimer, PostMessageW, SendNotifyMessageW, SetTimer, HWND_BROADCAST, SC_MONITORPOWER,
    WM_APP, WM_SYSCOMMAND,
};

pub const WM_BEAM_EVENT: u32 = WM_APP + 215;
pub const BEAM_EVT_PAIR_REQUEST: usize = 1;
pub const BEAM_EVT_FILE_RECEIVED: usize = 2;
pub const BEAM_EVT_CONTROL: usize = 3;
pub const BEAM_IDLE_TIMER_ID: usize = 3010;

const BEAM_UI_HTML: &str = include_str!("beam_ui.html");
const INACTIVITY_TIMEOUT_SEC: u64 = 15 * 60;
const PIN_VALID_SEC: u64 = 120;
const PREFERRED_PORT: u16 = 47831;
const MAX_UPLOAD_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct PendingPairInfo {
    pub request_id: String,
    pub device: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeckCommand {
    Move { dx: i32, dy: i32 },
    Scroll { dy: i32 },
    Click { button: String },
    Text { text: String },
    Key { vk: String },
    Media { action: String },
    Volume { level: f32 },
    Drop { action: String },
    Power { action: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct BeamStatusView {
    pub active: bool,
    pub url: String,
    pub port: u16,
    pub pin: String,
    pub pending_device: Option<PendingPairInfo>,
    pub paired_count: usize,
    pub mac_address: String,
    pub lan_ip: String,
    pub qr_size: usize,
    pub qr_modules: Vec<u8>,
}

struct PairRecord {
    request_id: String,
    device: String,
    status: String, // "pending" | "approved" | "denied"
    token: Option<String>,
}

struct BeamShared {
    active: bool,
    port: u16,
    lan_ip: String,
    mac_address: String,
    pin: String,
    pin_created_unix: u64,
    qr_size: usize,
    qr_modules: Vec<u8>,

    pair_requests: Vec<PairRecord>,
    tokens: HashSet<String>,

    shelf_snapshot: Vec<ShelfItem>,
    media_status: (String, String, String, f32), // (title, artist, status, volume)

    received_files: Vec<String>,
    pending_actions: Vec<DeckCommand>,
}

pub struct DropBeam {
    controller_hwnd: HWND,
    stop_flag: Arc<AtomicBool>,
    last_activity_unix: Arc<AtomicU64>,
    shared: Arc<Mutex<BeamShared>>,
    worker: Option<JoinHandle<()>>,
}

impl DropBeam {
    pub fn new(controller_hwnd: HWND) -> Self {
        let lan_ip = detect_lan_ipv4();
        let mac_address = detect_mac_address();
        Self {
            controller_hwnd,
            stop_flag: Arc::new(AtomicBool::new(false)),
            last_activity_unix: Arc::new(AtomicU64::new(now_unix())),
            shared: Arc::new(Mutex::new(BeamShared {
                active: false,
                port: 0,
                lan_ip,
                mac_address,
                pin: String::new(),
                pin_created_unix: 0,
                qr_size: 0,
                qr_modules: Vec::new(),
                pair_requests: Vec::new(),
                tokens: HashSet::new(),
                shelf_snapshot: Vec::new(),
                media_status: (
                    "Nothing Playing".to_string(),
                    "No active session".to_string(),
                    "Idle".to_string(),
                    0.5,
                ),
                received_files: Vec::new(),
                pending_actions: Vec::new(),
            })),
            worker: None,
        }
    }

    pub fn sync_shelf(&self, items: &[ShelfItem]) {
        if let Ok(mut g) = self.shared.lock() {
            g.shelf_snapshot = items.to_vec();
        }
    }

    pub fn sync_media(&self, title: &str, artist: &str, status: &str, volume: f32) {
        if let Ok(mut g) = self.shared.lock() {
            g.media_status = (
                title.to_string(),
                artist.to_string(),
                status.to_string(),
                volume,
            );
        }
    }

    pub fn status(&self) -> BeamStatusView {
        if let Ok(g) = self.shared.lock() {
            let pending_device = g
                .pair_requests
                .iter()
                .rev()
                .find(|r| r.status == "pending")
                .map(|r| PendingPairInfo {
                    request_id: r.request_id.clone(),
                    device: r.device.clone(),
                });
            let url = if g.active {
                format!("http://{}:{}/?pin={}", g.lan_ip, g.port, g.pin)
            } else {
                String::new()
            };
            BeamStatusView {
                active: g.active,
                url,
                port: g.port,
                pin: g.pin.clone(),
                pending_device,
                paired_count: g.tokens.len(),
                mac_address: g.mac_address.clone(),
                lan_ip: g.lan_ip.clone(),
                qr_size: g.qr_size,
                qr_modules: g.qr_modules.clone(),
            }
        } else {
            BeamStatusView {
                active: false,
                url: String::new(),
                port: 0,
                pin: String::new(),
                pending_device: None,
                paired_count: 0,
                mac_address: String::new(),
                lan_ip: "127.0.0.1".to_string(),
                qr_size: 0,
                qr_modules: Vec::new(),
            }
        }
    }

    pub fn start(&mut self) -> Result<BeamStatusView, String> {
        if self.worker.is_some() {
            self.last_activity_unix.store(now_unix(), Ordering::Relaxed);
            return Ok(self.status());
        }

        let listener = TcpListener::bind(("0.0.0.0", PREFERRED_PORT))
            .or_else(|_| TcpListener::bind(("0.0.0.0", 0)))
            .map_err(|e| format!("Failed binding Drop Beam socket: {e}"))?;
        let port = listener
            .local_addr()
            .map(|a| a.port())
            .unwrap_or(PREFERRED_PORT);

        let lan_ip = detect_lan_ipv4();
        let mac = detect_mac_address();
        let pin = gen_6digit_pin();
        let url = format!("http://{lan_ip}:{port}/?pin={pin}");
        let (qr_size, qr_modules) = build_qr_matrix(&url);

        if let Ok(mut g) = self.shared.lock() {
            g.active = true;
            g.port = port;
            g.lan_ip = lan_ip.clone();
            g.mac_address = mac;
            g.pin = pin.clone();
            g.pin_created_unix = now_unix();
            g.qr_size = qr_size;
            g.qr_modules = qr_modules;
            g.pair_requests.clear();
            g.tokens.clear();
            g.received_files.clear();
            g.pending_actions.clear();
        }

        self.stop_flag.store(false, Ordering::Relaxed);
        self.last_activity_unix.store(now_unix(), Ordering::Relaxed);

        let stop_c = Arc::clone(&self.stop_flag);
        let shared_c = Arc::clone(&self.shared);
        let act_c = Arc::clone(&self.last_activity_unix);
        let hwnd_raw = self.controller_hwnd.0 as isize;

        let handle = thread::spawn(move || {
            log_info(&format!("DropBeam HTTP/WS server listening on 0.0.0.0:{port} ({lan_ip})"));
            for stream in listener.incoming() {
                if stop_c.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(conn) = stream {
                    act_c.store(now_unix(), Ordering::Relaxed);
                    let sc = Arc::clone(&shared_c);
                    let stop_inner = Arc::clone(&stop_c);
                    let act_inner = Arc::clone(&act_c);
                    thread::spawn(move || {
                        handle_client(conn, sc, stop_inner, act_inner, hwnd_raw);
                    });
                }
            }
            log_info("DropBeam HTTP/WS listener stopped");
        });

        self.worker = Some(handle);
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(self.controller_hwnd, BEAM_IDLE_TIMER_ID, 30_000, None);
            }
        }
        Ok(self.status())
    }

    pub fn stop(&mut self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, BEAM_IDLE_TIMER_ID);
            }
        }
        self.stop_flag.store(true, Ordering::Relaxed);
        let port = self.shared.lock().map(|g| g.port).unwrap_or(0);
        if port != 0 {
            let _ = TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
                Duration::from_millis(150),
            );
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        if let Ok(mut g) = self.shared.lock() {
            g.active = false;
            g.port = 0;
            g.pin.clear();
            g.pair_requests.clear();
            g.tokens.clear();
            g.qr_size = 0;
            g.qr_modules.clear();
        }
    }

    pub fn check_inactivity(&mut self) -> bool {
        if self.worker.is_none() {
            return false;
        }
        let last = self.last_activity_unix.load(Ordering::Relaxed);
        if now_unix().saturating_sub(last) >= INACTIVITY_TIMEOUT_SEC {
            log_info("DropBeam stopped due to 15m inactivity");
            self.stop();
            true
        } else {
            false
        }
    }

    pub fn approve_pair(&self, req_id: Option<&str>) -> Option<String> {
        let mut g = self.shared.lock().ok()?;
        let token = gen_256bit_token();
        let target = if let Some(rid) = req_id {
            g.pair_requests
                .iter_mut()
                .find(|r| r.request_id == rid && r.status == "pending")
        } else {
            g.pair_requests
                .iter_mut()
                .rev()
                .find(|r| r.status == "pending")
        }?;
        target.status = "approved".to_string();
        target.token = Some(token.clone());
        let dev = target.device.clone();
        g.tokens.insert(token);
        Some(dev)
    }

    pub fn deny_pair(&self, req_id: Option<&str>) -> bool {
        let Ok(mut g) = self.shared.lock() else {
            return false;
        };
        let target = if let Some(rid) = req_id {
            g.pair_requests
                .iter_mut()
                .find(|r| r.request_id == rid && r.status == "pending")
        } else {
            g.pair_requests
                .iter_mut()
                .rev()
                .find(|r| r.status == "pending")
        };
        if let Some(t) = target {
            t.status = "denied".to_string();
            t.token = None;
            true
        } else {
            false
        }
    }

    pub fn take_received_files(&self) -> Vec<String> {
        self.shared
            .lock()
            .map(|mut g| g.received_files.drain(..).collect())
            .unwrap_or_default()
    }

    pub fn take_pending_actions(&self) -> Vec<DeckCommand> {
        self.shared
            .lock()
            .map(|mut g| g.pending_actions.drain(..).collect())
            .unwrap_or_default()
    }
}

fn post_beam_evt(hwnd_raw: isize, evt: usize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut c_void),
                WM_BEAM_EVENT,
                WPARAM(evt),
                LPARAM(0),
            );
        }
    }
}

fn handle_client(
    mut stream: TcpStream,
    shared: Arc<Mutex<BeamShared>>,
    stop_flag: Arc<AtomicBool>,
    last_activity: Arc<AtomicU64>,
    hwnd_raw: isize,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];

    let header_end;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => return,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_bytes(&buf, b"\r\n\r\n") {
                    header_end = pos + 4;
                    break;
                }
                if buf.len() > 32 * 1024 {
                    write_http(&mut stream, "431 Request Header Fields Too Large", "text/plain", b"Header too large");
                    return;
                }
            }
            Err(_) => return,
        }
    }

    let hdr_str = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = hdr_str.split("\r\n");
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let full_target = parts.next().unwrap_or("/");
    let (path, query) = full_target.split_once('?').unwrap_or((full_target, ""));

    let mut headers: HashMap<String, String> = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    if path == "/ws" {
        let tok = extract_token(&headers, query);
        let authed = shared
            .lock()
            .map(|g| g.active && tok.as_deref().map(|t| g.tokens.contains(t)).unwrap_or(false))
            .unwrap_or(false);
        if !authed {
            write_http(&mut stream, "401 Unauthorized", "application/json", br#"{"error":"Unauthorized"}"#);
            return;
        }
        if let Some(ws_key) = headers.get("sec-websocket-key") {
            upgrade_websocket(stream, ws_key, shared, stop_flag, last_activity, hwnd_raw);
        }
        return;
    }

    let content_len = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    if content_len > MAX_UPLOAD_BYTES {
        write_http(&mut stream, "413 Payload Too Large", "application/json", br#"{"error":"Too large"}"#);
        return;
    }

    let mut body = buf[header_end..].to_vec();
    while body.len() < content_len {
        let remaining = content_len - body.len();
        let to_read = remaining.min(tmp.len());
        match stream.read(&mut tmp[..to_read]) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&tmp[..n]),
        }
    }
    if body.len() > content_len && content_len > 0 {
        body.truncate(content_len);
    }

    last_activity.store(now_unix(), Ordering::Relaxed);

    if method == "GET" && (path == "/" || path == "/index.html") {
        write_http(&mut stream, "200 OK", "text/html; charset=utf-8", BEAM_UI_HTML.as_bytes());
        return;
    }

    if method == "POST" && path == "/api/pair" {
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        let pin = v.get("pin").and_then(|x| x.as_str()).unwrap_or("").trim();
        let device = v
            .get("device")
            .and_then(|x| x.as_str())
            .unwrap_or("Mobile Device")
            .chars()
            .take(40)
            .collect::<String>();

        let mut g = match shared.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if !g.active || now_unix().saturating_sub(g.pin_created_unix) > PIN_VALID_SEC {
            write_http(&mut stream, "403 Forbidden", "application/json", br#"{"error":"PIN expired"}"#);
            return;
        }
        if pin != g.pin {
            write_http(&mut stream, "401 Unauthorized", "application/json", br#"{"error":"Invalid PIN"}"#);
            return;
        }

        let req_id = gen_hex_id(8);
        g.pair_requests.push(PairRecord {
            request_id: req_id.clone(),
            device,
            status: "pending".to_string(),
            token: None,
        });
        drop(g);

        post_beam_evt(hwnd_raw, BEAM_EVT_PAIR_REQUEST);
        let resp = json!({ "request_id": req_id, "status": "pending" }).to_string();
        write_http(&mut stream, "200 OK", "application/json", resp.as_bytes());
        return;
    }

    if method == "GET" && path == "/api/pair/status" {
        let req_id = query_param(query, "id").unwrap_or_default();
        let g = match shared.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if let Some(rec) = g.pair_requests.iter().find(|r| r.request_id == req_id) {
            let resp = json!({
                "status": rec.status,
                "token": rec.token,
            })
            .to_string();
            write_http(&mut stream, "200 OK", "application/json", resp.as_bytes());
        } else {
            write_http(&mut stream, "404 Not Found", "application/json", br#"{"status":"expired"}"#);
        }
        return;
    }

    // Strict authentication guard for every remaining endpoint
    let tok = extract_token(&headers, query);
    let authed = shared
        .lock()
        .map(|g| g.active && tok.as_deref().map(|t| g.tokens.contains(t)).unwrap_or(false))
        .unwrap_or(false);
    if !authed {
        write_http(&mut stream, "401 Unauthorized", "application/json", br#"{"error":"Unauthorized"}"#);
        return;
    }

    if method == "GET" && path == "/api/status" {
        let (title, artist, status, vol) = shared
            .lock()
            .map(|g| g.media_status.clone())
            .unwrap_or_default();
        let resp = json!({
            "media": { "title": title, "artist": artist, "status": status },
            "volume": vol
        })
        .to_string();
        write_http(&mut stream, "200 OK", "application/json", resp.as_bytes());
        return;
    }

    if method == "GET" && path == "/api/shelf" {
        let items = shared
            .lock()
            .map(|g| g.shelf_snapshot.clone())
            .unwrap_or_default();
        let resp = json!({ "items": items }).to_string();
        write_http(&mut stream, "200 OK", "application/json", resp.as_bytes());
        return;
    }

    if method == "GET" && path.starts_with("/api/download/") {
        let id_str = path.trim_start_matches("/api/download/");
        let id = id_str.parse::<u64>().unwrap_or(0);
        let item_opt = shared
            .lock()
            .ok()
            .and_then(|g| g.shelf_snapshot.iter().find(|i| i.id == id).cloned());
        let Some(item) = item_opt else {
            write_http(&mut stream, "404 Not Found", "application/json", br#"{"error":"Not found"}"#);
            return;
        };
        let Ok(bytes) = fs::read(&item.path) else {
            write_http(&mut stream, "404 Not Found", "application/json", br#"{"error":"File unreadable"}"#);
            return;
        };
        let safe_name = sanitize_filename(&item.name);
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{safe_name}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        );
        let _ = stream.write_all(hdr.as_bytes());
        let _ = stream.write_all(&bytes);
        let _ = stream.flush();
        return;
    }

    if method == "POST" && path == "/api/upload" {
        let ctype = headers.get("content-type").map(|s| s.as_str()).unwrap_or("");
        let (raw_name, file_bytes) = if ctype.to_ascii_lowercase().contains("multipart/form-data") {
            if let Some((fname, data)) = parse_multipart_first_file(ctype, &body) {
                (fname, data)
            } else {
                write_http(&mut stream, "400 Bad Request", "application/json", br#"{"error":"Invalid multipart upload"}"#);
                return;
            }
        } else {
            let hname = headers
                .get("x-drop-filename")
                .map(|s| percent_decode(s))
                .or_else(|| query_param(query, "filename").map(|s| percent_decode(&s)))
                .unwrap_or_else(|| "beam_upload.bin".to_string());
            (hname, body.as_slice())
        };

        match save_beam_upload(&raw_name, file_bytes) {
            Ok(saved_path) => {
                let s = saved_path.to_string_lossy().into_owned();
                if let Ok(mut g) = shared.lock() {
                    g.received_files.push(s.clone());
                }
                post_beam_evt(hwnd_raw, BEAM_EVT_FILE_RECEIVED);
                let resp = json!({ "ok": true, "path": s }).to_string();
                write_http(&mut stream, "200 OK", "application/json", resp.as_bytes());
            }
            Err(e) => {
                let resp = json!({ "error": e }).to_string();
                write_http(&mut stream, "400 Bad Request", "application/json", resp.as_bytes());
            }
        }
        return;
    }

    if method == "POST" && path == "/api/control" {
        if let Ok(cmd) = serde_json::from_slice::<DeckCommand>(&body) {
            execute_or_queue_deck_command(cmd, &shared, hwnd_raw);
            write_http(&mut stream, "200 OK", "application/json", br#"{"ok":true}"#);
        } else {
            write_http(&mut stream, "400 Bad Request", "application/json", br#"{"error":"Invalid command"}"#);
        }
        return;
    }

    write_http(&mut stream, "404 Not Found", "application/json", br#"{"error":"Not found"}"#);
}

fn execute_or_queue_deck_command(cmd: DeckCommand, shared: &Arc<Mutex<BeamShared>>, hwnd_raw: isize) {
    match cmd {
        DeckCommand::Move { dx, dy } => unsafe {
            let inp = [INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx,
                        dy,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_MOVE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }];
            let _ = SendInput(&inp, std::mem::size_of::<INPUT>() as i32);
        },
        DeckCommand::Scroll { dy } => unsafe {
            let inp = [INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: (dy * -24) as u32,
                        dwFlags: MOUSEEVENTF_WHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }];
            let _ = SendInput(&inp, std::mem::size_of::<INPUT>() as i32);
        },
        DeckCommand::Click { button } => unsafe {
            let (down, up) = if button == "right" {
                (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
            } else {
                (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
            };
            let inp = [
                INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dwFlags: down,
                            ..Default::default()
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dwFlags: up,
                            ..Default::default()
                        },
                    },
                },
            ];
            let _ = SendInput(&inp, std::mem::size_of::<INPUT>() as i32);
        },
        DeckCommand::Text { text } => unsafe {
            let mut inputs = Vec::new();
            for unit in text.encode_utf16() {
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(0),
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE,
                            ..Default::default()
                        },
                    },
                });
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(0),
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                            ..Default::default()
                        },
                    },
                });
            }
            if !inputs.is_empty() {
                let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
            }
        },
        DeckCommand::Key { vk } => unsafe {
            let key = match vk.as_str() {
                "left" => VK_LEFT,
                "right" => VK_RIGHT,
                "enter" => VK_RETURN,
                "back" => VK_BACK,
                _ => return,
            };
            let inp = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: key,
                            ..Default::default()
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: key,
                            dwFlags: KEYEVENTF_KEYUP,
                            ..Default::default()
                        },
                    },
                },
            ];
            let _ = SendInput(&inp, std::mem::size_of::<INPUT>() as i32);
        },
        DeckCommand::Power { ref action } if action == "sleep_display" => unsafe {
            let _ = SendNotifyMessageW(
                HWND_BROADCAST,
                WM_SYSCOMMAND,
                WPARAM(SC_MONITORPOWER as usize),
                LPARAM(2),
            );
        },
        DeckCommand::Power { ref action } if action == "lock_pc" => unsafe {
            let _ = LockWorkStation();
        },
        other => {
            if let Ok(mut g) = shared.lock() {
                g.pending_actions.push(other);
            }
            post_beam_evt(hwnd_raw, BEAM_EVT_CONTROL);
        }
    }
}

fn upgrade_websocket(
    mut stream: TcpStream,
    ws_key: &str,
    shared: Arc<Mutex<BeamShared>>,
    stop_flag: Arc<AtomicBool>,
    last_activity: Arc<AtomicU64>,
    hwnd_raw: isize,
) {
    let accept_raw = format!("{ws_key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let accept_b64 = base64_encode(&sha1_digest(accept_raw.as_bytes()));
    let resp = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept_b64}\r\n\r\n"
    );
    if stream.write_all(resp.as_bytes()).is_err() {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));

    while !stop_flag.load(Ordering::Relaxed) {
        let mut hdr = [0u8; 2];
        match stream.read_exact(&mut hdr) {
            Ok(()) => {}
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }

        let opcode = hdr[0] & 0x0F;
        let masked = (hdr[1] & 0x80) != 0;
        let mut len = (hdr[1] & 0x7F) as u64;
        if len == 126 {
            let mut ext = [0u8; 2];
            if stream.read_exact(&mut ext).is_err() {
                break;
            }
            len = u16::from_be_bytes(ext) as u64;
        } else if len == 127 {
            let mut ext = [0u8; 8];
            if stream.read_exact(&mut ext).is_err() {
                break;
            }
            len = u64::from_be_bytes(ext);
        }
        if len > 256 * 1024 {
            break;
        }
        let mut mask = [0u8; 4];
        if masked && stream.read_exact(&mut mask).is_err() {
            break;
        }
        let mut payload = vec![0u8; len as usize];
        if stream.read_exact(&mut payload).is_err() {
            break;
        }
        if masked {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= mask[i % 4];
            }
        }
        last_activity.store(now_unix(), Ordering::Relaxed);

        match opcode {
            0x8 => break, // Close
            0x9 => {
                // Ping -> Pong
                let mut pong = vec![0x8A, payload.len().min(125) as u8];
                pong.extend_from_slice(&payload[..payload.len().min(125)]);
                let _ = stream.write_all(&pong);
            }
            0x1 => {
                if let Ok(cmd) = serde_json::from_slice::<DeckCommand>(&payload) {
                    execute_or_queue_deck_command(cmd, &shared, hwnd_raw);
                }
            }
            _ => {}
        }
    }
}

fn save_beam_upload(raw_name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let clean_name = sanitize_filename(raw_name);
    let downloads = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloads")
        .join("Drop Beam");
    fs::create_dir_all(&downloads).map_err(|e| format!("Failed creating Drop Beam dir: {e}"))?;

    let stem = Path::new(&clean_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = Path::new(&clean_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    let mut target = downloads.join(&clean_name);
    let mut counter = 1u32;
    while target.exists() {
        let candidate = if ext.is_empty() {
            format!("{stem} ({counter})")
        } else {
            format!("{stem} ({counter}).{ext}")
        };
        target = downloads.join(candidate);
        counter += 1;
    }

    fs::write(&target, bytes).map_err(|e| format!("Failed writing upload: {e}"))?;
    Ok(target)
}

fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("file").trim();
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "drop_file.bin".to_string()
    } else {
        trimmed.chars().take(180).collect()
    }
}

fn parse_multipart_first_file<'a>(ctype: &str, body: &'a [u8]) -> Option<(String, &'a [u8])> {
    let boundary = ctype
        .split(';')
        .find_map(|p| p.trim().strip_prefix("boundary="))?
        .trim_matches('"');
    let marker = format!("--{boundary}").into_bytes();
    let start_pos = find_bytes(body, &marker)?;
    let part_start = start_pos + marker.len();
    let after = if body.get(part_start..part_start + 2) == Some(b"\r\n") {
        &body[part_start + 2..]
    } else {
        &body[part_start..]
    };
    let hdr_end = find_bytes(after, b"\r\n\r\n")?;
    let hdr = String::from_utf8_lossy(&after[..hdr_end]);
    let fname = hdr
        .split("filename=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .unwrap_or("upload.bin")
        .to_string();
    let data_start = hdr_end + 4;
    let rest = &after[data_start..];
    let end_marker = format!("\r\n--{boundary}").into_bytes();
    let data_end = find_bytes(rest, &end_marker).unwrap_or(rest.len());
    Some((fname, &rest[..data_end]))
}

fn write_http(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn extract_token(headers: &HashMap<String, String>, query: &str) -> Option<String> {
    if let Some(auth) = headers.get("authorization") {
        if let Some(tok) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) {
            let t = tok.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    query_param(query, "token")
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(percent_decode(v));
            }
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn build_qr_matrix(url: &str) -> (usize, Vec<u8>) {
    let Ok(code) = QrCode::new(url.as_bytes()) else {
        return (0, Vec::new());
    };
    let w = code.width();
    let modules = code
        .into_colors()
        .into_iter()
        .map(|c| if c == Color::Dark { 1u8 } else { 0u8 })
        .collect();
    (w, modules)
}

fn gen_6digit_pin() -> String {
    let mut bytes = [0u8; 4];
    fill_random(&mut bytes);
    let n = u32::from_le_bytes(bytes) % 1_000_000;
    format!("{n:06}")
}

fn gen_256bit_token() -> String {
    let mut bytes = [0u8; 32];
    fill_random(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn gen_hex_id(bytes_len: usize) -> String {
    let mut bytes = vec![0u8; bytes_len];
    fill_random(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn fill_random(buf: &mut [u8]) {
    unsafe {
        if BCryptGenRandom(None, buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG).is_err() {
            log_warn("BCryptGenRandom failed; falling back to timestamp PRNG");
            let mut s = now_unix() ^ 0x517c_c1b7_2722_0a95;
            for b in buf.iter_mut() {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                *b = (s >> 24) as u8;
            }
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn detect_lan_ipv4() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                if let IpAddr::V4(ip) = addr.ip() {
                    if !ip.is_loopback() {
                        return ip.to_string();
                    }
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

pub fn detect_mac_address() -> String {
    unsafe {
        let mut sz: u32 = 16 * 1024;
        let mut buf = vec![0u8; sz as usize];
        let ret = GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            GAA_FLAG_INCLUDE_PREFIX,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut sz,
        );
        if ret != 0 {
            if sz > buf.len() as u32 {
                buf.resize(sz as usize, 0);
                if GetAdaptersAddresses(
                    AF_UNSPEC.0 as u32,
                    GAA_FLAG_INCLUDE_PREFIX,
                    None,
                    Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                    &mut sz,
                ) != 0
                {
                    return String::new();
                }
            } else {
                return String::new();
            }
        }

        let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !cur.is_null() {
            let a = &*cur;
            if a.OperStatus == IfOperStatusUp
                && a.PhysicalAddressLength == 6
                && a.IfType != 24
            {
                let p = &a.PhysicalAddress[..6];
                if p.iter().any(|&b| b != 0) {
                    return format!(
                        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                        p[0], p[1], p[2], p[3], p[4], p[5]
                    );
                }
            }
            cur = a.Next;
        }
    }
    String::new()
}

fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
