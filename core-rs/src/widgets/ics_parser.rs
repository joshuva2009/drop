use super::http_client::http_get;
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpcomingEvent {
    pub title: String,
    pub start_epoch: u64,
    pub end_epoch: u64,
    pub is_all_day: bool,
    pub time_label: String,
    pub location: String,
    pub meeting_url: String,
}

pub fn now_unix_epoch_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load_ics_events(ics_path: &str, ics_url: &str) -> Result<Vec<UpcomingEvent>, String> {
    let raw = if !ics_path.trim().is_empty() {
        fs::read_to_string(ics_path.trim()).map_err(|e| format!("Read ICS file: {e}"))?
    } else if !ics_url.trim().is_empty() {
        let (st, body) = http_get(ics_url.trim(), 512 * 1024)?;
        if !(200..300).contains(&st) {
            return Err(format!("ICS HTTP {st}"));
        }
        body
    } else {
        return Ok(Vec::new());
    };
    Ok(parse_ics_text(&raw))
}

pub fn parse_ics_text(raw: &str) -> Vec<UpcomingEvent> {
    let normalized = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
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

    let now = now_unix_epoch_sec();
    let cutoff_past = now.saturating_sub(3600);
    let cutoff_future = now.saturating_add(30 * 86_400);

    let mut out = Vec::new();
    let mut in_event = false;
    let mut title = String::new();
    let mut location = String::new();
    let mut meeting_url = String::new();
    let mut dtstart: Option<(u64, bool, String)> = None;
    let mut dtend: Option<u64> = None;

    for line in unfolded {
        let tr = line.trim();
        if tr.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            title.clear();
            location.clear();
            meeting_url.clear();
            dtstart = None;
            dtend = None;
            continue;
        }
        if tr.eq_ignore_ascii_case("END:VEVENT") {
            if in_event {
                if let Some((start_ep, is_all_day, time_label)) = dtstart.take() {
                    let end_ep = dtend
                        .unwrap_or_else(|| {
                            if is_all_day {
                                start_ep.saturating_add(86_400)
                            } else {
                                start_ep.saturating_add(1800)
                            }
                        })
                        .max(start_ep);
                    if end_ep >= cutoff_past && start_ep <= cutoff_future {
                        out.push(UpcomingEvent {
                            title: if title.trim().is_empty() {
                                "Calendar Event".to_string()
                            } else {
                                unescape_ics(&title)
                            },
                            start_epoch: start_ep,
                            end_epoch: end_ep,
                            is_all_day,
                            time_label,
                            location: unescape_ics(&location),
                            meeting_url: meeting_url.clone(),
                        });
                    }
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }

        let Some((key_raw, val)) = tr.split_once(':') else {
            continue;
        };
        let key = key_raw.split(';').next().unwrap_or(key_raw).trim();
        if key.eq_ignore_ascii_case("SUMMARY") {
            title = val.trim().to_string();
        } else if key.eq_ignore_ascii_case("LOCATION") {
            location = val.trim().to_string();
            if meeting_url.is_empty() {
                if let Some(u) = extract_meeting_url(val) {
                    meeting_url = u;
                }
            }
        } else if key.eq_ignore_ascii_case("URL") {
            if let Some(u) = extract_meeting_url(val) {
                meeting_url = u;
            }
        } else if key.eq_ignore_ascii_case("DESCRIPTION") && meeting_url.is_empty() {
            if let Some(u) = extract_meeting_url(val) {
                meeting_url = u;
            }
        } else if key.eq_ignore_ascii_case("DTSTART") {
            dtstart = parse_ics_datetime(val.trim());
        } else if key.eq_ignore_ascii_case("DTEND") {
            dtend = parse_ics_datetime(val.trim()).map(|x| x.0);
        }
    }

    out.sort_by_key(|e| e.start_epoch);
    out.truncate(32);
    out
}

fn unescape_ics(s: &str) -> String {
    s.replace("\\n", " ")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

fn extract_meeting_url(text: &str) -> Option<String> {
    for tok in text.split_whitespace() {
        let cleaned = tok.trim_matches(|c: char| matches!(c, '<' | '>' | '"' | ',' | ')'));
        if cleaned.starts_with("https://") || cleaned.starts_with("http://") {
            return Some(cleaned.to_string());
        }
    }
    None
}

fn parse_ics_datetime(raw: &str) -> Option<(u64, bool, String)> {
    let clean = raw.trim();
    if clean.len() == 8 && clean.chars().all(|c| c.is_ascii_digit()) {
        let st = SYSTEMTIME {
            wYear: clean[0..4].parse().ok()?,
            wMonth: clean[4..6].parse().ok()?,
            wDay: clean[6..8].parse().ok()?,
            wHour: 9,
            wMinute: 0,
            wSecond: 0,
            ..Default::default()
        };
        let utc_ep = local_systime_to_unix(&st)?;
        return Some((utc_ep, true, "All Day".to_string()));
    }

    let is_utc = clean.ends_with('Z');
    let body = clean.trim_end_matches('Z');
    let (dpart, tpart) = body.split_once('T')?;
    if dpart.len() < 8 || tpart.len() < 4 {
        return None;
    }
    let y: u16 = dpart[0..4].parse().ok()?;
    let mo: u16 = dpart[4..6].parse().ok()?;
    let da: u16 = dpart[6..8].parse().ok()?;
    let hh: u16 = tpart[0..2].parse().ok()?;
    let mm: u16 = tpart[2..4].parse().ok()?;
    let ss: u16 = tpart.get(4..6).and_then(|x| x.parse().ok()).unwrap_or(0);

    let st = SYSTEMTIME {
        wYear: y,
        wMonth: mo,
        wDay: da,
        wHour: hh,
        wMinute: mm,
        wSecond: ss,
        ..Default::default()
    };

    if is_utc {
        let ep = systime_utc_to_unix(&st)?;
        let label = format!("{:02}:{:02}Z", hh, mm);
        Some((ep, false, label))
    } else {
        let ep = local_systime_to_unix(&st)?;
        let label = format!("{:02}:{:02}", hh, mm);
        Some((ep, false, label))
    }
}

fn systime_utc_to_unix(st: &SYSTEMTIME) -> Option<u64> {
    unsafe {
        let mut ft = FILETIME::default();
        SystemTimeToFileTime(st, &mut ft).ok()?;
        Some(filetime_to_unix(&ft))
    }
}

fn local_systime_to_unix(local: &SYSTEMTIME) -> Option<u64> {
    unsafe {
        let mut utc = SYSTEMTIME::default();
        let mut ft = FILETIME::default();
        if TzSpecificLocalTimeToSystemTime(None, local, &mut utc).is_err() {
            return systime_utc_to_unix(local);
        }
        SystemTimeToFileTime(&utc, &mut ft).ok()?;
        Some(filetime_to_unix(&ft))
    }
}

fn filetime_to_unix(ft: &FILETIME) -> u64 {
    let ticks = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    const EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;
    ticks.saturating_sub(EPOCH_DIFF_100NS) / 10_000_000
}
