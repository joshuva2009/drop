use crate::data_providers::{format_compact_count, SocialSnapshot, WM_PROVIDER_UPDATED};
use crate::logging::{log_info, log_warn};
use crate::notifications::{push_notification_shared, NotificationItem};
use crate::stream_tools::{upsert_progress_shared, ProgressWebhookBody, ExportProgressItem};
use drop_shared::AgentHubConfig;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, KillTimer, PostMessageW, SetForegroundWindow, SetTimer, ShowWindow, ASFW_ANY,
    SW_RESTORE, WM_APP,
};

pub const WM_AGENT_EVENT: u32 = WM_APP + 216;
pub const AGENT_EVT_UPDATED: usize = 1;
pub const AGENT_EVT_NEEDS_INPUT: usize = 2;
pub const AGENT_PROC_TIMER_ID: usize = 3020;

const AGENT_HOOK_PORT: u16 = 47832;
const STALE_EXPIRE_SEC: u64 = 10 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSession {
    pub session_id: String,
    pub agent: String,
    pub badge: String,
    pub accent_hex: String,
    pub status: String, // "running" | "needs_input" | "done" | "error"
    pub task: String,
    pub progress: f32,
    pub tokens_used: u64,
    pub pid: u32,
    pub hwnd: isize,
    pub last_seen_unix: u64,
    #[serde(default)]
    pub from_process_watch: bool,
}

#[derive(Debug, Deserialize)]
struct AgentEventBody {
    session_id: String,
    #[serde(default = "default_agent")]
    agent: String,
    #[serde(default = "default_status")]
    status: String,
    #[serde(default)]
    task: String,
    #[serde(default)]
    progress: f32,
    #[serde(default)]
    tokens_used: u64,
    #[serde(default)]
    pid: u32,
    #[serde(default)]
    hwnd: isize,
}

fn default_agent() -> String {
    "custom".to_string()
}
fn default_status() -> String {
    "running".to_string()
}

pub fn agent_badge_and_color(agent: &str) -> (&'static str, &'static str) {
    match agent.to_ascii_lowercase().as_str() {
        "claude-code" | "claude" => ("Claude", "#D97757"),
        "codex" => ("Codex", "#10A37F"),
        "antigravity" => ("Antigravity", "#FFFFFF"),
        "gemini-cli" | "gemini" => ("Gemini", "#60A5FA"),
        "hermes" => ("Hermes", "#F59E0B"),
        "opencode" => ("OpenCode", "#A1A1AA"),
        _ => ("Agent", "#D2F345"),
    }
}

#[derive(Debug, Deserialize)]
struct NotifyWebhookBody {
    #[serde(default)]
    app: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: String,
}

#[derive(Debug, Deserialize)]
struct SocialWebhookBody {
    #[serde(default)]
    platform: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    handle: String,
    #[serde(default)]
    count: u64,
}

pub struct AgentHub {
    controller_hwnd: HWND,
    config: AgentHubConfig,
    sessions: Arc<Mutex<Vec<AgentSession>>>,
    notify_items: Option<Arc<Mutex<Vec<NotificationItem>>>>,
    notify_toast_flag: Arc<AtomicBool>,
    progress_items: Option<Arc<Mutex<Vec<ExportProgressItem>>>>,
    social_snap: Option<Arc<Mutex<SocialSnapshot>>>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    bound_port: u16,
}

impl AgentHub {
    pub fn new(controller_hwnd: HWND, config: AgentHubConfig) -> Self {
        Self {
            controller_hwnd,
            config,
            sessions: Arc::new(Mutex::new(Vec::new())),
            notify_items: None,
            notify_toast_flag: Arc::new(AtomicBool::new(true)),
            progress_items: None,
            social_snap: None,
            stop_flag: Arc::new(AtomicBool::new(false)),
            worker: None,
            bound_port: 0,
        }
    }

    pub fn set_http_sinks(
        &mut self,
        notify: Arc<Mutex<Vec<NotificationItem>>>,
        toast_flag: bool,
        exports: Arc<Mutex<Vec<ExportProgressItem>>>,
        social: Arc<Mutex<SocialSnapshot>>,
    ) {
        self.notify_items = Some(notify);
        self.notify_toast_flag.store(toast_flag, Ordering::Relaxed);
        self.progress_items = Some(exports);
        self.social_snap = Some(social);
    }

    pub fn set_notify_toast_flag(&self, v: bool) {
        self.notify_toast_flag.store(v, Ordering::Relaxed);
    }

    pub fn initialize(&mut self, controller_hwnd: HWND) {
        self.controller_hwnd = controller_hwnd;
        self.apply_config(self.config.clone());
    }

    pub fn config(&self) -> AgentHubConfig {
        self.config.clone()
    }

    pub fn hook_url(&self) -> String {
        if self.worker.is_some() && self.bound_port > 0 {
            format!("http://127.0.0.1:{}/v1/agent/event", self.bound_port)
        } else {
            String::new()
        }
    }

    pub fn apply_config(&mut self, cfg: AgentHubConfig) {
        self.config = cfg;
        if self.config.enabled {
            self.start_listener();
            self.sync_process_timer();
        } else {
            self.stop_process_timer();
            self.stop_listener();
        }
    }

    pub fn shutdown(&mut self) {
        self.stop_process_timer();
        self.stop_listener();
        self.controller_hwnd = HWND::default();
    }

    pub fn sessions(&self) -> Vec<AgentSession> {
        let now = now_unix();
        let Ok(mut g) = self.sessions.lock() else {
            return Vec::new();
        };
        g.retain(|s| now.saturating_sub(s.last_seen_unix) < STALE_EXPIRE_SEC);
        g.clone()
    }

    pub fn report_event(
        &self,
        session_id: &str,
        agent: &str,
        status: &str,
        task: &str,
        progress: f32,
        tokens_used: u64,
        pid: u32,
        hwnd: isize,
    ) -> AgentSession {
        let evt = AgentEventBody {
            session_id: session_id.to_string(),
            agent: agent.to_string(),
            status: status.to_string(),
            task: task.to_string(),
            progress,
            tokens_used,
            pid,
            hwnd,
        };
        let (session, needs_input) = upsert_agent_session(&self.sessions, evt, false);
        if needs_input {
            post_agent_evt(self.controller_hwnd.0 as isize, AGENT_EVT_NEEDS_INPUT);
        } else {
            post_agent_evt(self.controller_hwnd.0 as isize, AGENT_EVT_UPDATED);
        }
        session
    }

    pub fn clear(&self, session_id: Option<&str>) -> usize {
        let Ok(mut g) = self.sessions.lock() else {
            return 0;
        };
        let before = g.len();
        if let Some(sid) = session_id.filter(|s| !s.trim().is_empty()) {
            g.retain(|s| s.session_id != sid);
        } else {
            g.clear();
        }
        before - g.len()
    }

    pub fn poll_processes(&self) -> bool {
        if !self.config.enabled || !self.config.watch_processes {
            return false;
        }
        let detected = scan_agent_processes();
        let now = now_unix();
        let Ok(mut g) = self.sessions.lock() else {
            return false;
        };

        let mut changed = false;
        let hook_pids: HashMap<u32, ()> = g
            .iter()
            .filter(|s| !s.from_process_watch && s.pid != 0)
            .map(|s| (s.pid, ()))
            .collect();

        let detected_pids: HashMap<u32, (&str, &str)> =
            detected.iter().map(|(pid, ag, exe)| (*pid, (*ag, *exe))).collect();

        let prev_len = g.len();
        g.retain(|s| !s.from_process_watch || detected_pids.contains_key(&s.pid));
        if g.len() != prev_len {
            changed = true;
        }

        for (pid, agent, exe) in detected {
            if hook_pids.contains_key(&pid) {
                continue;
            }
            let sid = format!("proc:{pid}");
            if let Some(ex) = g.iter_mut().find(|s| s.session_id == sid) {
                ex.last_seen_unix = now;
            } else {
                let (badge, accent) = agent_badge_and_color(agent);
                g.push(AgentSession {
                    session_id: sid,
                    agent: agent.to_string(),
                    badge: badge.to_string(),
                    accent_hex: accent.to_string(),
                    status: "running".to_string(),
                    task: format!("{exe} (PID {pid})"),
                    progress: 0.0,
                    tokens_used: 0,
                    pid,
                    hwnd: 0,
                    last_seen_unix: now,
                    from_process_watch: true,
                });
                changed = true;
            }
        }
        changed
    }

    pub fn focus_session(&self, session_id: &str) -> bool {
        let sess_opt = self
            .sessions()
            .into_iter()
            .find(|s| s.session_id == session_id);
        let Some(sess) = sess_opt else {
            return false;
        };

        unsafe {
            let mut target = HWND(sess.hwnd as *mut c_void);
            if target.0.is_null() || !IsWindow(target).as_bool() {
                if sess.pid != 0 {
                    target = find_window_for_pid(sess.pid);
                }
            }
            if target.0.is_null() {
                return false;
            }
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            if IsIconic(target).as_bool() {
                let _ = ShowWindow(target, SW_RESTORE);
            }
            SetForegroundWindow(target).as_bool()
        }
    }

    fn start_listener(&mut self) {
        if self.worker.is_some() {
            return;
        }
        let listener = match TcpListener::bind(("127.0.0.1", AGENT_HOOK_PORT)) {
            Ok(l) => l,
            Err(e) => {
                log_warn(&format!(
                    "AgentHub failed binding 127.0.0.1:{AGENT_HOOK_PORT}: {e}"
                ));
                return;
            }
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(AGENT_HOOK_PORT);
        self.bound_port = port;
        self.stop_flag.store(false, Ordering::Relaxed);

        let stop_c = Arc::clone(&self.stop_flag);
        let sess_c = Arc::clone(&self.sessions);
        let notify_c = self.notify_items.clone();
        let toast_c = Arc::clone(&self.notify_toast_flag);
        let prog_c = self.progress_items.clone();
        let soc_c = self.social_snap.clone();
        let hwnd_raw = self.controller_hwnd.0 as isize;

        let handle = thread::spawn(move || {
            log_info(&format!("AgentHub localhost hook listening on 127.0.0.1:{port}"));
            for stream in listener.incoming() {
                if stop_c.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(conn) = stream {
                    let sc = Arc::clone(&sess_c);
                    let nc = notify_c.clone();
                    let tc = Arc::clone(&toast_c);
                    let pc = prog_c.clone();
                    let soc = soc_c.clone();
                    thread::spawn(move || {
                        handle_agent_http(
                            conn,
                            &sc,
                            nc.as_ref(),
                            &tc,
                            pc.as_ref(),
                            soc.as_ref(),
                            hwnd_raw,
                        );
                    });
                }
            }
            log_info("AgentHub localhost hook stopped");
        });
        self.worker = Some(handle);
    }

    fn stop_listener(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if self.bound_port != 0 {
            let _ = TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], self.bound_port)),
                Duration::from_millis(120),
            );
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        self.bound_port = 0;
    }

    fn sync_process_timer(&self) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, AGENT_PROC_TIMER_ID);
            if self.config.enabled && self.config.watch_processes {
                let _ = SetTimer(self.controller_hwnd, AGENT_PROC_TIMER_ID, 3000, None);
            }
        }
    }

    fn stop_process_timer(&self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, AGENT_PROC_TIMER_ID);
            }
        }
    }
}

fn post_agent_evt(hwnd_raw: isize, evt: usize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut c_void),
                WM_AGENT_EVENT,
                WPARAM(evt),
                LPARAM(0),
            );
        }
    }
}

fn upsert_agent_session(
    sessions: &Arc<Mutex<Vec<AgentSession>>>,
    evt: AgentEventBody,
    from_proc: bool,
) -> (AgentSession, bool) {
    let now = now_unix();
    let (badge, accent) = agent_badge_and_color(&evt.agent);
    let status_norm = match evt.status.to_ascii_lowercase().as_str() {
        "needs_input" | "attention" | "waiting" => "needs_input",
        "done" | "completed" => "done",
        "error" | "failed" => "error",
        _ => "running",
    }
    .to_string();
    let needs_input = status_norm == "needs_input";

    let item = AgentSession {
        session_id: evt.session_id,
        agent: evt.agent,
        badge: badge.to_string(),
        accent_hex: accent.to_string(),
        status: status_norm,
        task: if evt.task.is_empty() {
            "Working…".to_string()
        } else {
            evt.task
        },
        progress: evt.progress.clamp(0.0, 1.0),
        tokens_used: evt.tokens_used,
        pid: evt.pid,
        hwnd: evt.hwnd,
        last_seen_unix: now,
        from_process_watch: from_proc,
    };

    if let Ok(mut g) = sessions.lock() {
        g.retain(|s| now.saturating_sub(s.last_seen_unix) < STALE_EXPIRE_SEC);
        if item.pid != 0 && !from_proc {
            let proc_sid = format!("proc:{}", item.pid);
            g.retain(|s| s.session_id != proc_sid);
        }
        if let Some(ex) = g.iter_mut().find(|s| s.session_id == item.session_id) {
            *ex = item.clone();
        } else {
            g.insert(0, item.clone());
            if g.len() > 24 {
                g.truncate(24);
            }
        }
    }
    (item, needs_input)
}

fn handle_agent_http(
    mut stream: TcpStream,
    sessions: &Arc<Mutex<Vec<AgentSession>>>,
    notify_items: Option<&Arc<Mutex<Vec<NotificationItem>>>>,
    toast_flag: &Arc<AtomicBool>,
    progress_items: Option<&Arc<Mutex<Vec<ExportProgressItem>>>>,
    social_snap: Option<&Arc<Mutex<SocialSnapshot>>>,
    hwnd_raw: isize,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 2048];
    let hdr_end;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    hdr_end = pos + 4;
                    break;
                }
                if buf.len() > 16 * 1024 {
                    return;
                }
            }
        }
    }

    let hdr = String::from_utf8_lossy(&buf[..hdr_end]);
    let mut lines = hdr.split("\r\n");
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts
        .next()
        .unwrap_or("/")
        .split('?')
        .next()
        .unwrap_or("/");

    let mut content_len = 0usize;
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    if content_len > 256 * 1024 {
        return;
    }

    let mut body = buf[hdr_end..].to_vec();
    while body.len() < content_len {
        match stream.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => body.extend_from_slice(&tmp[..n]),
        }
    }
    if body.len() > content_len && content_len > 0 {
        body.truncate(content_len);
    }

    match (method, path) {
        ("POST", "/v1/agent/event") => {
            if let Ok(evt) = serde_json::from_slice::<AgentEventBody>(&body) {
                let (sess, needs_input) = upsert_agent_session(sessions, evt, false);
                post_agent_evt(
                    hwnd_raw,
                    if needs_input {
                        AGENT_EVT_NEEDS_INPUT
                    } else {
                        AGENT_EVT_UPDATED
                    },
                );
                let resp = json!({ "ok": true, "session": sess }).to_string();
                write_json(&mut stream, "200 OK", resp.as_bytes());
            } else {
                write_json(&mut stream, "400 Bad Request", br#"{"ok":false,"error":"Invalid JSON"}"#);
            }
        }
        ("POST", "/v1/agent/clear") => {
            let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let sid = v.get("session_id").and_then(|s| s.as_str());
            if let Ok(mut g) = sessions.lock() {
                if let Some(id) = sid.filter(|s| !s.is_empty()) {
                    g.retain(|s| s.session_id != id);
                } else {
                    g.clear();
                }
            }
            post_agent_evt(hwnd_raw, AGENT_EVT_UPDATED);
            write_json(&mut stream, "200 OK", br#"{"ok":true}"#);
        }
        ("GET", "/v1/agent/list") => {
            let list = sessions.lock().map(|g| g.clone()).unwrap_or_default();
            let resp = json!({ "ok": true, "sessions": list }).to_string();
            write_json(&mut stream, "200 OK", resp.as_bytes());
        }
        ("POST", "/v1/notify") => {
            if let Ok(nb) = serde_json::from_slice::<NotifyWebhookBody>(&body) {
                if let Some(items) = notify_items {
                    let item = push_notification_shared(
                        items,
                        hwnd_raw,
                        &nb.app,
                        &nb.title,
                        &nb.body,
                        toast_flag.load(Ordering::Relaxed),
                    );
                    let resp = json!({ "ok": true, "notification": item }).to_string();
                    write_json(&mut stream, "200 OK", resp.as_bytes());
                } else {
                    write_json(&mut stream, "503 Service Unavailable", br#"{"ok":false,"error":"Notifications unavailable"}"#);
                }
            } else {
                write_json(&mut stream, "400 Bad Request", br#"{"ok":false,"error":"Invalid JSON"}"#);
            }
        }
        ("POST", "/v1/progress") => {
            if let Ok(pb) = serde_json::from_slice::<ProgressWebhookBody>(&body) {
                if let Some(exports) = progress_items {
                    let item = upsert_progress_shared(exports, hwnd_raw, pb, false);
                    let resp = json!({ "ok": true, "export": item }).to_string();
                    write_json(&mut stream, "200 OK", resp.as_bytes());
                } else {
                    write_json(&mut stream, "503 Service Unavailable", br#"{"ok":false,"error":"Stream tools unavailable"}"#);
                }
            } else {
                write_json(&mut stream, "400 Bad Request", br#"{"ok":false,"error":"Invalid JSON"}"#);
            }
        }
        ("POST", "/v1/social") => {
            if let Ok(sb) = serde_json::from_slice::<SocialWebhookBody>(&body) {
                if let Some(soc) = social_snap {
                    let display = format_compact_count(sb.count);
                    let plat = if sb.platform.trim().is_empty() {
                        "custom".to_string()
                    } else {
                        sb.platform.trim().to_string()
                    };
                    let lbl = if sb.label.trim().is_empty() {
                        "FOLLOWERS".to_string()
                    } else {
                        sb.label.trim().to_uppercase()
                    };
                    let hdl = if sb.handle.trim().is_empty() {
                        "@drop".to_string()
                    } else {
                        format!("@{}", sb.handle.trim().trim_start_matches('@'))
                    };
                    if let Ok(mut g) = soc.lock() {
                        g.platform = plat.clone();
                        g.label = lbl.clone();
                        g.handle = hdl.clone();
                        g.count = sb.count;
                        g.count_display = display.clone();
                    }
                    if hwnd_raw != 0 {
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut c_void),
                                WM_PROVIDER_UPDATED,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                    let resp = json!({
                        "ok": true,
                        "social": {
                            "platform": plat,
                            "label": lbl,
                            "handle": hdl,
                            "count": sb.count,
                            "count_display": display,
                        }
                    })
                    .to_string();
                    write_json(&mut stream, "200 OK", resp.as_bytes());
                } else {
                    write_json(&mut stream, "503 Service Unavailable", br#"{"ok":false,"error":"Social provider unavailable"}"#);
                }
            } else {
                write_json(&mut stream, "400 Bad Request", br#"{"ok":false,"error":"Invalid JSON"}"#);
            }
        }
        _ => write_json(&mut stream, "404 Not Found", br#"{"ok":false,"error":"Not found"}"#),
    }
}

fn write_json(stream: &mut TcpStream, status: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn scan_agent_processes() -> Vec<(u32, &'static str, &'static str)> {
    let mut found = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                let exe = String::from_utf16_lossy(&pe.szExeFile[..len]);
                let lower = exe.to_ascii_lowercase();
                let match_agent = match lower.as_str() {
                    "claude.exe" => Some(("claude-code", "claude.exe")),
                    "codex.exe" => Some(("codex", "codex.exe")),
                    "gemini.exe" => Some(("gemini-cli", "gemini.exe")),
                    "antigravity.exe" => Some(("antigravity", "antigravity.exe")),
                    "hermes.exe" => Some(("hermes", "hermes.exe")),
                    "opencode.exe" => Some(("opencode", "opencode.exe")),
                    _ => None,
                };
                if let Some((agent, name)) = match_agent {
                    found.push((pe.th32ProcessID, agent, name));
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    found
}

struct FindWinCtx {
    target_pid: u32,
    found: HWND,
}

unsafe extern "system" fn enum_win_pid_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut FindWinCtx);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.target_pid {
        ctx.found = hwnd;
        return BOOL(0);
    }
    BOOL(1)
}

unsafe fn find_window_for_pid(pid: u32) -> HWND {
    let mut ctx = FindWinCtx {
        target_pid: pid,
        found: HWND::default(),
    };
    let _ = EnumWindows(
        Some(enum_win_pid_proc),
        LPARAM(&mut ctx as *mut FindWinCtx as isize),
    );
    ctx.found
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
