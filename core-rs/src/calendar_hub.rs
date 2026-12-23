use crate::logging::{log_info, log_warn};
use drop_shared::{CalendarConfig, CalendarEventItem};
use std::ffi::c_void;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL, WM_APP};

pub const WM_CALENDAR_ICS_LOADED: u32 = WM_APP + 248;
pub const CALENDAR_REFRESH_TIMER_ID: usize = 948;

pub struct PendingIcsResult {
    pub ics_url: String,
    pub events: Vec<CalendarEventItem>,
}

#[derive(Debug, Clone)]
pub struct CalendarNextView {
    pub id: u64,
    pub title: String,
    pub start_epoch_sec: u64,
    pub duration_min: u32,
    pub meeting_url: String,
    pub countdown_label: String,
    pub is_live: bool,
    pub is_soon: bool,
}

#[derive(Debug, Clone)]
pub struct CalendarSnapshot {
    pub ics_url: String,
    pub events_count: usize,
    pub next_event: Option<CalendarNextView>,
    pub upcoming: Vec<CalendarEventItem>,
}

pub fn current_unix_epoch_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct CalendarHub {
    config: CalendarConfig,
    ics_events: Vec<CalendarEventItem>,
    last_fetched_url: String,
    fetch_gen: u64,
}

impl CalendarHub {
    pub fn new(config: CalendarConfig) -> Self {
        Self {
            config,
            ics_events: Vec::new(),
            last_fetched_url: String::new(),
            fetch_gen: 0,
        }
    }

    pub fn config(&self) -> &CalendarConfig {
        &self.config
    }

    pub fn start(&mut self, notify_hwnd: HWND) {
        let url = self.config.ics_url.trim().to_string();
        if !url.is_empty() {
            self.trigger_ics_fetch(notify_hwnd);
        }
    }

    pub fn add_event(&mut self, mut item: CalendarEventItem) -> CalendarEventItem {
        if item.id == 0 {
            let now = current_unix_epoch_sec();
            item.id = now.saturating_mul(1000).wrapping_add(
                (self.config.events.len() as u64).wrapping_add(1),
            );
        }
        if item.duration_min == 0 {
            item.duration_min = 30;
        }
        item.from_ics = false;
        self.config.events.push(item.clone());
        self.config.events.sort_by_key(|e| e.start_epoch_sec);
        if self.config.events.len() > 64 {
            self.config.events.truncate(64);
        }
        item
    }

    pub fn remove_event(&mut self, id: u64) -> bool {
        let before = self.config.events.len();
        self.config.events.retain(|e| e.id != id);
        self.ics_events.retain(|e| e.id != id);
        self.config.events.len() != before
    }

    pub fn set_ics_url(&mut self, url: String, notify_hwnd: HWND) {
        let trimmed = url.trim().to_string();
        self.config.ics_url = trimmed.clone();
        if trimmed.is_empty() {
            self.ics_events.clear();
            self.last_fetched_url.clear();
        } else {
            self.trigger_ics_fetch(notify_hwnd);
        }
    }

    pub fn trigger_ics_fetch(&mut self, notify_hwnd: HWND) {
        let raw_url = self.config.ics_url.trim().to_string();
        if raw_url.is_empty() || notify_hwnd.0.is_null() {
            return;
        }
        self.fetch_gen = self.fetch_gen.wrapping_add(1);
        let hwnd_raw = notify_hwnd.0 as isize;
        let expected_url = raw_url.clone();
        std::thread::spawn(move || {
            match fetch_ics_text(&raw_url) {
                Ok(text) => {
                    let parsed = parse_ics_events(&text);
                    let boxed = Box::new(PendingIcsResult {
                        ics_url: expected_url,
                        events: parsed,
                    });
                    let ptr = Box::into_raw(boxed);
                    unsafe {
                        if PostMessageW(
                            HWND(hwnd_raw as *mut c_void),
                            WM_CALENDAR_ICS_LOADED,
                            WPARAM(0),
                            LPARAM(ptr as isize),
                        )
                        .is_err()
                        {
                            drop(Box::from_raw(ptr));
                        }
                    }
                }
                Err(reason) => {
                    log_warn(&format!("CalendarHub ICS fetch failed ({raw_url}): {reason}"));
                }
            }
        });
    }

    pub fn apply_fetched_ics(&mut self, res: PendingIcsResult) {
        if res.ics_url != self.config.ics_url.trim() {
            return;
        }
        self.last_fetched_url = res.ics_url;
        let count = res.events.len();
        self.ics_events = res.events;
        log_info(&format!("CalendarHub loaded {count} ICS events"));
    }

    pub fn snapshot(&self, now_sec: u64) -> CalendarSnapshot {
        let mut combined: Vec<CalendarEventItem> = Vec::with_capacity(
            self.config.events.len() + self.ics_events.len(),
        );
        combined.extend(self.config.events.iter().cloned());
        combined.extend(self.ics_events.iter().cloned());
        combined.sort_by_key(|e| e.start_epoch_sec);

        // Keep upcoming events or events currently live (within duration)
        let upcoming: Vec<CalendarEventItem> = combined
            .into_iter()
            .filter(|e| {
                let end = e.start_epoch_sec.saturating_add((e.duration_min.max(5) as u64) * 60);
                end > now_sec
            })
            .take(8)
            .collect();

        let next_event = upcoming.first().map(|ev| {
            let start = ev.start_epoch_sec as i64;
            let now = now_sec as i64;
            let diff = start - now;
            let dur_sec = (ev.duration_min.max(5) as i64) * 60;
            let is_live = diff <= 0 && (now - start) < dur_sec;
            let is_soon = diff > 0 && diff <= 15 * 60;
            let countdown_label = if is_live {
                let left_m = ((dur_sec - (now - start)) / 60).max(1);
                format!("NOW · {left_m}m left")
            } else if diff < 60 {
                "Starting soon".to_string()
            } else if diff < 3600 {
                format!("in {}m", (diff + 59) / 60)
            } else if diff < 86400 {
                let h = diff / 3600;
                let m = (diff % 3600) / 60;
                if m > 0 {
                    format!("in {h}h {m:02}m")
                } else {
                    format!("in {h}h")
                }
            } else {
                let d = diff / 86400;
                format!("in {d}d")
            };
            CalendarNextView {
                id: ev.id,
                title: if ev.title.trim().is_empty() {
                    "Untitled Event".to_string()
                } else {
                    ev.title.clone()
                },
                start_epoch_sec: ev.start_epoch_sec,
                duration_min: ev.duration_min,
                meeting_url: ev.meeting_url.clone(),
                countdown_label,
                is_live,
                is_soon,
            }
        });

        let total = self.config.events.len() + self.ics_events.len();
        CalendarSnapshot {
            ics_url: self.config.ics_url.clone(),
            events_count: total,
            next_event,
            upcoming,
        }
    }
}

pub fn open_meeting_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return false;
    }
    let w_verb = HSTRING::from("open");
    let w_url = HSTRING::from(trimmed);
    unsafe {
        let res = ShellExecuteW(
            HWND::default(),
            &w_verb,
            &w_url,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        (res.0 as isize) > 32
    }
}

fn fetch_ics_text(raw_url: &str) -> Result<String, String> {
    let normalized = if let Some(rest) = raw_url.strip_prefix("webcal://") {
        format!("https://{rest}")
    } else {
        raw_url.to_string()
    };

    if let Some(local) = normalized.strip_prefix("file:///") {
        return std::fs::read_to_string(local).map_err(|e| format!("read local file: {e}"));
    }
    if PathCheck::looks_like_local(&normalized) {
        return std::fs::read_to_string(&normalized).map_err(|e| format!("read local file: {e}"));
    }

    let (secure, after_scheme) = if let Some(rest) = normalized.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = normalized.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err("unsupported URL scheme (expected https:// or .ics file)".to_string());
    };

    let (host_port, path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (
            h,
            p.parse::<u16>()
                .unwrap_or(if secure { 443 } else { 80 }),
        ),
        None => (host_port, if secure { 443 } else { 80 }),
    };

    if host.is_empty() {
        return Err("empty host".to_string());
    }

    unsafe {
        let ua = HSTRING::from("DropCoreCalendar/1.0");
        let h_session = WinHttpOpen(&ua, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, None, None, 0);
        if h_session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let host_w = HSTRING::from(host);
        let h_connect = WinHttpConnect(h_session, &host_w, port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpConnect failed".to_string());
        }
        let verb_w = HSTRING::from("GET");
        let path_w = HSTRING::from(path);
        let flags = if secure { WINHTTP_FLAG_SECURE } else { Default::default() };
        let h_req = WinHttpOpenRequest(
            h_connect,
            &verb_w,
            &path_w,
            None,
            None,
            std::ptr::null(),
            flags,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let ok = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();
        if !ok {
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpSendRequest/ReceiveResponse failed".to_string());
        }

        let mut status: u32 = 0;
        let mut slen = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            h_req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some(&mut status as *mut u32 as *mut c_void),
            &mut slen,
            std::ptr::null_mut(),
        );

        let mut body = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk = avail.min(64 * 1024) as usize;
            let mut buf = vec![0u8; chunk];
            let mut read = 0u32;
            if WinHttpReadData(
                h_req,
                buf.as_mut_ptr() as *mut c_void,
                chunk as u32,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > 1024 * 1024 {
                break;
            }
        }
        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}"));
        }
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}

struct PathCheck;
impl PathCheck {
    fn looks_like_local(s: &str) -> bool {
        let b = s.as_bytes();
        (b.len() >= 3 && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
            || s.starts_with("\\\\")
    }
}

fn parse_ics_events(raw: &str) -> Vec<CalendarEventItem> {
    // Unfold RFC 5545 folded lines (CRLF + space/tab)
    let normalized = raw.replace("\r\n", "\n");
    let mut unfolded = Vec::<String>::new();
    for line in normalized.lines() {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = unfolded.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        unfolded.push(line.to_string());
    }

    let now = current_unix_epoch_sec();
    let cutoff_past = now.saturating_sub(4 * 3600);
    let cutoff_future = now.saturating_add(14 * 86400);

    let mut out = Vec::new();
    let mut in_ev = false;
    let mut title = String::new();
    let mut dtstart: Option<u64> = None;
    let mut dtend: Option<u64> = None;
    let mut url = String::new();
    let mut seq_id = 90_000u64;

    for line in unfolded {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_ev = true;
            title.clear();
            dtstart = None;
            dtend = None;
            url.clear();
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if in_ev {
                if let Some(start) = dtstart {
                    let dur_min = dtend
                        .and_then(|e| e.checked_sub(start))
                        .map(|sec| ((sec + 59) / 60).clamp(5, 1440) as u32)
                        .unwrap_or(30);
                    let end = start.saturating_add((dur_min as u64) * 60);
                    if end >= cutoff_past && start <= cutoff_future {
                        seq_id += 1;
                        out.push(CalendarEventItem {
                            id: seq_id,
                            title: if title.is_empty() {
                                "Calendar Event".to_string()
                            } else {
                                title.clone()
                            },
                            start_epoch_sec: start,
                            duration_min: dur_min,
                            meeting_url: url.clone(),
                            from_ics: true,
                        });
                    }
                }
            }
            in_ev = false;
            continue;
        }
        if !in_ev {
            continue;
        }
        let Some((key_part, val_raw)) = trimmed.split_once(':') else {
            continue;
        };
        let prop = key_part.split(';').next().unwrap_or("").to_ascii_uppercase();
        let val = val_raw
            .replace("\\n", " ")
            .replace("\\,", ",")
            .replace("\\;", ";")
            .trim()
            .to_string();
        match prop.as_str() {
            "SUMMARY" => title = val,
            "DTSTART" => dtstart = parse_ics_timestamp(&val),
            "DTEND" => dtend = parse_ics_timestamp(&val),
            "URL" | "X-GOOGLE-CONFERENCE" => {
                if url.is_empty() && (val.starts_with("https://") || val.starts_with("http://")) {
                    url = val;
                }
            }
            "LOCATION" | "DESCRIPTION" => {
                if url.is_empty() {
                    if let Some(found) = extract_meeting_url(&val) {
                        url = found;
                    }
                }
            }
            _ => {}
        }
    }

    out.sort_by_key(|e| e.start_epoch_sec);
    out.truncate(32);
    out
}

fn extract_meeting_url(text: &str) -> Option<String> {
    for tok in text.split_whitespace() {
        let cleaned = tok.trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | ')' | '(' | ',' | ';'));
        if cleaned.starts_with("https://") || cleaned.starts_with("http://") {
            let low = cleaned.to_ascii_lowercase();
            if low.contains("meet.google.com")
                || low.contains("zoom.us")
                || low.contains("teams.microsoft.com")
                || low.contains("webex.com")
                || low.contains("discord.com")
                || low.contains("whereby.com")
                || low.contains("cal.com")
            {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

fn parse_ics_timestamp(val: &str) -> Option<u64> {
    let is_utc = val.ends_with('Z') || val.ends_with('z');
    let digits: String = val.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 8 {
        return None;
    }
    let y: i32 = digits[0..4].parse().ok()?;
    let m: u32 = digits[4..6].parse().ok()?;
    let d: u32 = digits[6..8].parse().ok()?;
    let (hh, mm, ss) = if digits.len() >= 14 {
        (
            digits[8..10].parse::<u32>().ok()?,
            digits[10..12].parse::<u32>().ok()?,
            digits[12..14].parse::<u32>().ok()?,
        )
    } else {
        (9, 0, 0)
    };

    if is_utc {
        Some(civil_to_unix_sec(y, m, d, hh, mm, ss))
    } else {
        // Convert Windows local wall time -> UTC SYSTEMTIME -> FILETIME -> Unix epoch
        unsafe {
            let local_st = SYSTEMTIME {
                wYear: y as u16,
                wMonth: m as u16,
                wDayOfWeek: 0,
                wDay: d as u16,
                wHour: hh as u16,
                wMinute: mm as u16,
                wSecond: ss as u16,
                wMilliseconds: 0,
            };
            let mut utc_st = SYSTEMTIME::default();
            if TzSpecificLocalTimeToSystemTime(None, &local_st, &mut utc_st).is_ok() {
                let mut ft = Default::default();
                if SystemTimeToFileTime(&utc_st, &mut ft).is_ok() {
                    let ticks = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
                    // Windows FILETIME epoch (1601-01-01) -> Unix epoch (1970-01-01)
                    const EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;
                    if ticks >= EPOCH_DIFF_100NS {
                        return Some((ticks - EPOCH_DIFF_100NS) / 10_000_000);
                    }
                }
            }
        }
        Some(civil_to_unix_sec(y, m, d, hh, mm, ss))
    }
}

fn civil_to_unix_sec(year: i32, month: u32, day: u32, hh: u32, mm: u32, ss: u32) -> u64 {
    let m = month as i64;
    let d = day as i64;
    let y = year as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let sec = days * 86400 + (hh as i64) * 3600 + (mm as i64) * 60 + (ss as i64);
    sec.max(0) as u64
}
