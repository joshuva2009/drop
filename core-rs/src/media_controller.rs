use crate::logging::{log_info, log_warn};
use serde::Deserialize;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;
use windows::core::HSTRING;
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_MEDIA_STATE_UPDATED: u32 = WM_APP + 210;

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_sec: f64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub status: String,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub recorded_at: Instant,
    pub artwork_bytes: Vec<u8>,
    pub artwork_gen: u64,
    pub lyrics_status: String,
    pub synced_lyrics: Vec<LyricLine>,
    pub plain_lyrics: String,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            title: "Nothing Playing".to_string(),
            artist: "No active session".to_string(),
            album: String::new(),
            status: "Idle".to_string(),
            position_sec: 0.0,
            duration_sec: 0.0,
            recorded_at: Instant::now(),
            artwork_bytes: Vec::new(),
            artwork_gen: 0,
            lyrics_status: "Off".to_string(),
            synced_lyrics: Vec::new(),
            plain_lyrics: String::new(),
        }
    }
}

impl MediaSnapshot {
    pub fn effective_position_sec(&self) -> f64 {
        let pos = if self.status == "Playing" {
            self.position_sec + self.recorded_at.elapsed().as_secs_f64()
        } else {
            self.position_sec
        };
        if self.duration_sec > 0.0 {
            pos.clamp(0.0, self.duration_sec)
        } else {
            pos.max(0.0)
        }
    }

    pub fn current_lyric_line(&self) -> Option<(Option<&str>, &str, Option<&str>)> {
        if self.synced_lyrics.is_empty() {
            return None;
        }
        let pos = self.effective_position_sec() + 0.15;
        let mut idx = 0usize;
        for (i, line) in self.synced_lyrics.iter().enumerate() {
            if line.time_sec <= pos {
                idx = i;
            } else {
                break;
            }
        }
        let prev = if idx > 0 {
            Some(self.synced_lyrics[idx - 1].text.as_str())
        } else {
            None
        };
        let cur = self.synced_lyrics[idx].text.as_str();
        let next = self
            .synced_lyrics
            .get(idx + 1)
            .map(|l| l.text.as_str());
        Some((prev, cur, next))
    }
}

enum WorkerCmd {
    Refresh,
    PlayPause,
    Next,
    Prev,
    Seek(f64),
    SetLyricsEnabled(bool),
    Stop,
}

#[derive(Deserialize)]
struct LrcLibResponse {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

pub struct MediaController {
    controller_hwnd: HWND,
    snapshot: Arc<Mutex<MediaSnapshot>>,
    tx: Option<Sender<WorkerCmd>>,
    worker: Option<JoinHandle<()>>,
    island_active: bool,
    widget_subscribed: bool,
    lyrics_enabled: bool,
}

impl MediaController {
    pub fn new(controller_hwnd: HWND) -> Self {
        Self {
            controller_hwnd,
            snapshot: Arc::new(Mutex::new(MediaSnapshot::default())),
            tx: None,
            worker: None,
            island_active: false,
            widget_subscribed: false,
            lyrics_enabled: false,
        }
    }

    pub fn snapshot_arc(&self) -> Arc<Mutex<MediaSnapshot>> {
        Arc::clone(&self.snapshot)
    }

    pub fn snapshot(&self) -> MediaSnapshot {
        self.snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn set_interest(&mut self, island_active: bool, widget_subscribed: bool, lyrics_enabled: bool) {
        self.island_active = island_active;
        self.widget_subscribed = widget_subscribed;
        let lyrics_changed = self.lyrics_enabled != lyrics_enabled;
        self.lyrics_enabled = lyrics_enabled;

        let needed = self.island_active || self.widget_subscribed;
        if needed && self.worker.is_none() {
            self.start_worker();
        } else if !needed && self.worker.is_some() {
            self.stop_worker();
        } else if lyrics_changed {
            if let Some(ref tx) = self.tx {
                let _ = tx.send(WorkerCmd::SetLyricsEnabled(lyrics_enabled));
            }
        }
    }

    pub fn set_lyrics_enabled(&mut self, enabled: bool) {
        self.lyrics_enabled = enabled;
        if let Some(ref tx) = self.tx {
            let _ = tx.send(WorkerCmd::SetLyricsEnabled(enabled));
        }
    }

    pub fn play_pause(&self) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(WorkerCmd::PlayPause);
        }
    }

    pub fn next_track(&self) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(WorkerCmd::Next);
        }
    }

    pub fn prev_track(&self) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(WorkerCmd::Prev);
        }
    }

    pub fn seek_seconds(&self, sec: f64) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(WorkerCmd::Seek(sec.max(0.0)));
        }
    }

    pub fn shutdown(&mut self) {
        self.island_active = false;
        self.widget_subscribed = false;
        self.stop_worker();
    }

    fn start_worker(&mut self) {
        if self.worker.is_some() {
            return;
        }
        let (tx, rx): (Sender<WorkerCmd>, Receiver<WorkerCmd>) = mpsc::channel();
        let snap = Arc::clone(&self.snapshot);
        let hwnd_raw = self.controller_hwnd.0 as isize;
        let initial_lyrics = self.lyrics_enabled;
        let event_tx = tx.clone();

        log_info("MediaController: starting event-driven WinRT SMTC worker");
        let handle = thread::spawn(move || {
            run_media_worker(rx, event_tx, snap, hwnd_raw, initial_lyrics);
        });

        let _ = tx.send(WorkerCmd::Refresh);
        self.tx = Some(tx);
        self.worker = Some(handle);
    }

    fn stop_worker(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(WorkerCmd::Stop);
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
            log_info("MediaController: stopped WinRT SMTC worker");
        }
    }
}

fn post_media_updated(hwnd_raw: isize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut c_void),
                WM_MEDIA_STATE_UPDATED,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

struct SessionSub {
    session: GlobalSystemMediaTransportControlsSession,
    media_token: EventRegistrationToken,
    playback_token: EventRegistrationToken,
    timeline_token: EventRegistrationToken,
}

impl SessionSub {
    fn detach(self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.media_token);
        let _ = self.session.RemovePlaybackInfoChanged(self.playback_token);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.timeline_token);
    }
}

fn attach_session_handlers(
    session: GlobalSystemMediaTransportControlsSession,
    tx: &Sender<WorkerCmd>,
) -> Option<SessionSub> {
    let tx_m = tx.clone();
    let media_token = session
        .MediaPropertiesChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            MediaPropertiesChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx_m.send(WorkerCmd::Refresh);
            Ok(())
        }))
        .ok()?;

    let tx_p = tx.clone();
    let playback_token = session
        .PlaybackInfoChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            PlaybackInfoChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx_p.send(WorkerCmd::Refresh);
            Ok(())
        }))
        .ok()?;

    let tx_t = tx.clone();
    let timeline_token = session
        .TimelinePropertiesChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            TimelinePropertiesChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx_t.send(WorkerCmd::Refresh);
            Ok(())
        }))
        .ok()?;

    Some(SessionSub {
        session,
        media_token,
        playback_token,
        timeline_token,
    })
}

fn read_thumbnail_bytes(
    thumb: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<Vec<u8>> {
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 2 * 1024 * 1024 {
        return None;
    }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let _ = reader.SetInputStreamOptions(InputStreamOptions::ReadAhead);
    let loaded = reader.LoadAsync(size as u32).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let _ = reader.Close();
    Some(buf)
}

fn run_media_worker(
    rx: Receiver<WorkerCmd>,
    event_tx: Sender<WorkerCmd>,
    snapshot: Arc<Mutex<MediaSnapshot>>,
    hwnd_raw: isize,
    initial_lyrics: bool,
) {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()
        .and_then(|op| op.get().ok());

    let mut mgr_token: Option<EventRegistrationToken> = None;
    if let Some(ref mgr) = manager {
        let tx_mgr = event_tx.clone();
        mgr_token = mgr
            .CurrentSessionChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSessionManager,
                CurrentSessionChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx_mgr.send(WorkerCmd::Refresh);
                Ok(())
            }))
            .ok();
    }

    let mut current_sub: Option<SessionSub> = None;
    let mut last_track_key = String::new();
    let mut last_artwork_gen: u64 = 0;
    let mut lyrics_enabled = initial_lyrics;
    let mut lyrics_cache: HashMap<String, (String, Vec<LyricLine>, String)> = HashMap::new();

    while let Ok(cmd) = rx.recv() {
        match cmd {
            WorkerCmd::Stop => break,
            WorkerCmd::SetLyricsEnabled(enabled) => {
                lyrics_enabled = enabled;
                if !enabled {
                    if let Ok(mut g) = snapshot.lock() {
                        g.lyrics_status = "Off".to_string();
                        g.synced_lyrics.clear();
                        g.plain_lyrics.clear();
                    }
                    post_media_updated(hwnd_raw);
                    continue;
                }
            }
            WorkerCmd::PlayPause => {
                if let Some(ref mgr) = manager {
                    if let Ok(s) = mgr.GetCurrentSession() {
                        if let Ok(op) = s.TryTogglePlayPauseAsync() {
                            let _ = op.get();
                        }
                    }
                }
            }
            WorkerCmd::Next => {
                if let Some(ref mgr) = manager {
                    if let Ok(s) = mgr.GetCurrentSession() {
                        if let Ok(op) = s.TrySkipNextAsync() {
                            let _ = op.get();
                        }
                    }
                }
            }
            WorkerCmd::Prev => {
                if let Some(ref mgr) = manager {
                    if let Ok(s) = mgr.GetCurrentSession() {
                        if let Ok(op) = s.TrySkipPreviousAsync() {
                            let _ = op.get();
                        }
                    }
                }
            }
            WorkerCmd::Seek(pos_sec) => {
                if let Some(ref mgr) = manager {
                    if let Ok(s) = mgr.GetCurrentSession() {
                        let start_ticks = s
                            .GetTimelineProperties()
                            .and_then(|tl| tl.StartTime())
                            .map(|ts| ts.Duration)
                            .unwrap_or(0);
                        let target = start_ticks + (pos_sec * 10_000_000.0) as i64;
                        if let Ok(op) = s.TryChangePlaybackPositionAsync(target) {
                            let _ = op.get();
                        }
                    }
                }
            }
            WorkerCmd::Refresh => {}
        }

        // Coalesce queued Refreshes cleanly
        let mut stop_now = false;
        while let Ok(next_cmd) = rx.try_recv() {
            match next_cmd {
                WorkerCmd::Stop => {
                    stop_now = true;
                    break;
                }
                WorkerCmd::SetLyricsEnabled(en) => lyrics_enabled = en,
                WorkerCmd::Refresh => {}
                WorkerCmd::PlayPause => {
                    if let Some(ref mgr) = manager {
                        if let Ok(s) = mgr.GetCurrentSession() {
                            if let Ok(op) = s.TryTogglePlayPauseAsync() {
                                let _ = op.get();
                            }
                        }
                    }
                }
                WorkerCmd::Next => {
                    if let Some(ref mgr) = manager {
                        if let Ok(s) = mgr.GetCurrentSession() {
                            if let Ok(op) = s.TrySkipNextAsync() {
                                let _ = op.get();
                            }
                        }
                    }
                }
                WorkerCmd::Prev => {
                    if let Some(ref mgr) = manager {
                        if let Ok(s) = mgr.GetCurrentSession() {
                            if let Ok(op) = s.TrySkipPreviousAsync() {
                                let _ = op.get();
                            }
                        }
                    }
                }
                WorkerCmd::Seek(sec) => {
                    if let Some(ref mgr) = manager {
                        if let Ok(s) = mgr.GetCurrentSession() {
                            if let Ok(op) =
                                s.TryChangePlaybackPositionAsync((sec * 10_000_000.0) as i64)
                            {
                                let _ = op.get();
                            }
                        }
                    }
                }
            }
        }
        if stop_now {
            break;
        }

        let Some(ref mgr) = manager else {
            continue;
        };

        let session_opt = mgr.GetCurrentSession().ok();
        let need_reattach = match (&current_sub, &session_opt) {
            (None, Some(_)) | (Some(_), None) => true,
            (Some(sub), Some(cur)) => {
                let a = sub.session.SourceAppUserModelId().unwrap_or_default();
                let b = cur.SourceAppUserModelId().unwrap_or_default();
                a != b
            }
            (None, None) => false,
        };

        if need_reattach {
            if let Some(old) = current_sub.take() {
                old.detach();
            }
            if let Some(ref cur) = session_opt {
                current_sub = attach_session_handlers(cur.clone(), &event_tx);
            }
        }

        let Some(session) = session_opt else {
            last_track_key.clear();
            if let Ok(mut g) = snapshot.lock() {
                if g.status != "Idle" || g.title != "Nothing Playing" {
                    *g = MediaSnapshot::default();
                    if lyrics_enabled {
                        g.lyrics_status = "Waiting".to_string();
                    }
                    post_media_updated(hwnd_raw);
                }
            }
            continue;
        };

        let mut next_title = "Nothing Playing".to_string();
        let mut next_artist = "No active session".to_string();
        let mut next_album = String::new();
        let mut next_status = "Idle".to_string();
        let mut pos_sec = 0.0f64;
        let mut dur_sec = 0.0f64;

        if let Ok(pb) = session.GetPlaybackInfo() {
            if let Ok(st) = pb.PlaybackStatus() {
                next_status = match st {
                    GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => "Playing",
                    GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => "Paused",
                    _ => "Idle",
                }
                .to_string();
            }
        }

        if let Ok(tl) = session.GetTimelineProperties() {
            let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
            let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
            dur_sec = ((end - start).max(0)) as f64 / 10_000_000.0;
            pos_sec = ((pos - start).max(0)) as f64 / 10_000_000.0;
        }

        let props = session
            .TryGetMediaPropertiesAsync()
            .ok()
            .and_then(|op| op.get().ok());

        if let Some(ref p) = props {
            if let Ok(t) = p.Title() {
                let s = t.to_string();
                if !s.is_empty() {
                    next_title = s;
                }
            }
            if let Ok(a) = p.Artist() {
                let s = a.to_string();
                if !s.is_empty() {
                    next_artist = s;
                }
            }
            if let Ok(al) = p.AlbumTitle() {
                next_album = al.to_string();
            }
        }

        let track_key = format!("{next_artist}::{next_title}::{next_album}");
        let track_changed = track_key != last_track_key;
        if track_changed {
            last_track_key = track_key.clone();
        }

        let mut new_art: Option<Vec<u8>> = None;
        if track_changed {
            if let Some(ref p) = props {
                if let Ok(thumb) = p.Thumbnail() {
                    new_art = read_thumbnail_bytes(&thumb);
                }
            }
        }

        if let Ok(mut g) = snapshot.lock() {
            g.title = next_title.clone();
            g.artist = next_artist.clone();
            g.album = next_album.clone();
            g.status = next_status;
            g.position_sec = pos_sec;
            g.duration_sec = dur_sec;
            g.recorded_at = Instant::now();
            if track_changed {
                last_artwork_gen = last_artwork_gen.wrapping_add(1);
                g.artwork_gen = last_artwork_gen;
                g.artwork_bytes = new_art.unwrap_or_default();
            }
            if !lyrics_enabled {
                g.lyrics_status = "Off".to_string();
                g.synced_lyrics.clear();
                g.plain_lyrics.clear();
            } else if let Some((st, lines, plain)) = lyrics_cache.get(&track_key) {
                g.lyrics_status = st.clone();
                g.synced_lyrics = lines.clone();
                g.plain_lyrics = plain.clone();
            } else if next_title != "Nothing Playing" {
                g.lyrics_status = "Loading...".to_string();
                g.synced_lyrics.clear();
                g.plain_lyrics.clear();
            }
        }
        post_media_updated(hwnd_raw);

        if lyrics_enabled && next_title != "Nothing Playing" && !lyrics_cache.contains_key(&track_key)
        {
            let fetched = fetch_lrclib_lyrics(&next_title, &next_artist);
            if lyrics_cache.len() >= 32 {
                if let Some(k) = lyrics_cache.keys().next().cloned() {
                    lyrics_cache.remove(&k);
                }
            }
            lyrics_cache.insert(track_key.clone(), fetched.clone());
            if let Ok(mut g) = snapshot.lock() {
                let current_key = format!("{}::{}::{}", g.artist, g.title, g.album);
                if current_key == track_key {
                    g.lyrics_status = fetched.0;
                    g.synced_lyrics = fetched.1;
                    g.plain_lyrics = fetched.2;
                }
            }
            post_media_updated(hwnd_raw);
        }
    }

    if let Some(sub) = current_sub.take() {
        sub.detach();
    }
    if let (Some(ref mgr), Some(tok)) = (&manager, mgr_token) {
        let _ = mgr.RemoveCurrentSessionChanged(tok);
    }

    unsafe {
        RoUninitialize();
    }
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn fetch_lrclib_lyrics(title: &str, artist: &str) -> (String, Vec<LyricLine>, String) {
    let query = format!(
        "/api/get?track_name={}&artist_name={}",
        url_encode_component(title),
        url_encode_component(artist)
    );
    match winhttp_get_https("lrclib.net", &query) {
        Ok((200, body)) => match serde_json::from_str::<LrcLibResponse>(&body) {
            Ok(parsed) => {
                if let Some(ref synced) = parsed.synced_lyrics {
                    let lines = parse_lrc(synced);
                    if !lines.is_empty() {
                        return ("Synced".to_string(), lines, String::new());
                    }
                }
                if let Some(plain) = parsed.plain_lyrics {
                    if !plain.trim().is_empty() {
                        return ("Unsynced lyrics".to_string(), Vec::new(), plain);
                    }
                }
                ("No lyrics found".to_string(), Vec::new(), String::new())
            }
            Err(_) => ("No lyrics found".to_string(), Vec::new(), String::new()),
        },
        Ok((404, _)) => ("No lyrics found".to_string(), Vec::new(), String::new()),
        Ok((code, _)) => {
            log_warn(&format!("lrclib.net returned HTTP {code}"));
            ("No lyrics found".to_string(), Vec::new(), String::new())
        }
        Err(_) => ("No lyrics found".to_string(), Vec::new(), String::new()),
    }
}

pub fn winhttp_get_https(host: &str, path_and_query: &str) -> Result<(u32, String), ()> {
    unsafe {
        let ua = HSTRING::from("DropCore/1.0");
        let h_session = WinHttpOpen(&ua, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, None, None, 0);
        if h_session.is_null() {
            return Err(());
        }

        let host_w = HSTRING::from(host);
        let h_connect = WinHttpConnect(h_session, &host_w, 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err(());
        }

        let verb_w = HSTRING::from("GET");
        let obj_w = HSTRING::from(path_and_query);
        let h_req = WinHttpOpenRequest(
            h_connect,
            &verb_w,
            &obj_w,
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(());
        }

        let sent = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();
        if !sent {
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(());
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            h_req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some(&mut status_code as *mut u32 as *mut c_void),
            &mut status_len,
            std::ptr::null_mut(),
        );

        let mut body = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_size = avail.min(64 * 1024) as usize;
            let mut buf = vec![0u8; chunk_size];
            let mut read: u32 = 0;
            if WinHttpReadData(h_req, buf.as_mut_ptr() as *mut c_void, chunk_size as u32, &mut read)
                .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > 256 * 1024 {
                break;
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        Ok((status_code, String::from_utf8_lossy(&body).into_owned()))
    }
}

fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for row in raw.lines() {
        let row = row.trim();
        if !row.starts_with('[') {
            continue;
        }
        let Some(end_bracket) = row.find(']') else {
            continue;
        };
        let tag = &row[1..end_bracket];
        let text = row[end_bracket + 1..].trim();
        if text.is_empty() {
            continue;
        }
        let Some((mm_s, ss_s)) = tag.split_once(':') else {
            continue;
        };
        let Ok(mm) = mm_s.parse::<f64>() else {
            continue;
        };
        let Ok(ss) = ss_s.parse::<f64>() else {
            continue;
        };
        lines.push(LyricLine {
            time_sec: mm * 60.0 + ss,
            text: text.to_string(),
        });
    }
    lines.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    lines
}
