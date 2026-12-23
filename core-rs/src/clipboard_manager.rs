use crate::logging::{drop_data_root, log_warn};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, LocalFree, HANDLE, HGLOBAL, HLOCAL, HWND};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, StretchDIBits,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, SetStretchBltMode, SRCCOPY,
};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Shell::{DragQueryFileW, DROPFILES, HDROP};

const MAX_PERSISTED_UNPINNED: usize = 100;
const MAX_IMAGES_IN_MEMORY: usize = 10;
const MAX_TEXT_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: u64,
    pub kind: String, // "text" | "links" | "images" | "files"
    pub title: String,
    pub preview: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub files: Vec<String>,
    pub pinned: bool,
    pub timestamp_unix: u64,
    #[serde(default)]
    pub image_width: u32,
    #[serde(default)]
    pub image_height: u32,
    #[serde(skip)]
    pub thumb_bgra: Vec<u8>,
    #[serde(skip)]
    pub thumb_w: u32,
    #[serde(skip)]
    pub thumb_h: u32,
    #[serde(skip)]
    pub dib_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClipboardItemView {
    pub id: u64,
    pub kind: String,
    pub title: String,
    pub preview: String,
    pub pinned: bool,
    pub timestamp_unix: u64,
    pub image_width: u32,
    pub image_height: u32,
}

pub struct ClipboardCaptureAlert {
    pub title: String,
    pub subtitle: String,
}

pub struct ClipboardManager {
    controller_hwnd: HWND,
    listening: bool,
    fmt_exclude: u32,
    fmt_can_history: u32,
    next_id: u64,
    ignore_seq: u32,
    entries: Vec<ClipboardEntry>,
}

impl ClipboardManager {
    pub fn new() -> Self {
        Self {
            controller_hwnd: HWND::default(),
            listening: false,
            fmt_exclude: 0,
            fmt_can_history: 0,
            next_id: 1,
            ignore_seq: 0,
            entries: Vec::new(),
        }
    }

    pub fn initialize(&mut self, controller_hwnd: HWND) {
        self.controller_hwnd = controller_hwnd;
        unsafe {
            self.fmt_exclude =
                RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
            self.fmt_can_history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        }

        self.load_encrypted();
        if let Some(max_id) = self.entries.iter().map(|e| e.id).max() {
            self.next_id = max_id.saturating_add(1);
        }

        if !controller_hwnd.0.is_null() {
            unsafe {
                if AddClipboardFormatListener(controller_hwnd).is_ok() {
                    self.listening = true;
                } else {
                    log_warn("AddClipboardFormatListener failed");
                }
            }
        }
    }

    pub fn shutdown(&mut self) {
        if self.listening && !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = RemoveClipboardFormatListener(self.controller_hwnd);
            }
            self.listening = false;
        }
        self.save_encrypted();
        self.controller_hwnd = HWND::default();
    }

    pub fn total_count(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[ClipboardEntry] {
        &self.entries
    }

    pub fn list_filtered(&self, filter: &str) -> Vec<ClipboardItemView> {
        let f = filter.to_ascii_lowercase();
        let mut out: Vec<&ClipboardEntry> = self
            .entries
            .iter()
            .filter(|e| f.is_empty() || f == "all" || e.kind == f)
            .collect();
        out.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.id.cmp(&a.id)));
        out.into_iter()
            .map(|e| ClipboardItemView {
                id: e.id,
                kind: e.kind.clone(),
                title: e.title.clone(),
                preview: e.preview.clone(),
                pinned: e.pinned,
                timestamp_unix: e.timestamp_unix,
                image_width: e.image_width,
                image_height: e.image_height,
            })
            .collect()
    }

    pub fn on_clipboard_update(&mut self) -> Option<ClipboardCaptureAlert> {
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq != 0 && seq == self.ignore_seq {
            self.ignore_seq = 0;
            return None;
        }

        if self.fmt_exclude != 0
            && unsafe { IsClipboardFormatAvailable(self.fmt_exclude).is_ok() }
        {
            return None;
        }

        let hwnd = self.controller_hwnd;
        let mut opened = false;
        for _ in 0..3 {
            if unsafe { OpenClipboard(hwnd).is_ok() } {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if !opened {
            return None;
        }

        let result = unsafe { self.read_open_clipboard() };
        unsafe {
            let _ = CloseClipboard();
        }

        let entry = result?;
        let alert = ClipboardCaptureAlert {
            title: match entry.kind.as_str() {
                "links" => "Copied · Link".to_string(),
                "images" => "Copied · Image".to_string(),
                "files" => format!(
                    "Copied · {} {}",
                    entry.files.len(),
                    if entry.files.len() == 1 { "file" } else { "files" }
                ),
                _ => "Copied · Text".to_string(),
            },
            subtitle: entry.preview.clone(),
        };

        self.insert_entry(entry);
        self.save_encrypted();
        Some(alert)
    }

    unsafe fn read_open_clipboard(&mut self) -> Option<ClipboardEntry> {
        if self.fmt_can_history != 0 && IsClipboardFormatAvailable(self.fmt_can_history).is_ok() {
            if let Ok(h) = GetClipboardData(self.fmt_can_history) {
                let hg = HGLOBAL(h.0);
                let sz = GlobalSize(hg);
                let ptr = GlobalLock(hg) as *const u32;
                let blocked = if !ptr.is_null() && sz >= 4 {
                    *ptr == 0
                } else {
                    false
                };
                if !ptr.is_null() {
                    let _ = GlobalUnlock(hg);
                }
                if blocked {
                    return None;
                }
            }
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() {
            if let Ok(h) = GetClipboardData(CF_HDROP.0 as u32) {
                let hdrop = HDROP(h.0);
                let count = DragQueryFileW(hdrop, u32::MAX, None);
                if count > 0 {
                    let mut files = Vec::with_capacity(count.min(32) as usize);
                    for i in 0..count.min(32) {
                        let len = DragQueryFileW(hdrop, i, None);
                        if len > 0 {
                            let mut buf = vec![0u16; len as usize + 1];
                            let n = DragQueryFileW(hdrop, i, Some(&mut buf));
                            if n > 0 {
                                files.push(String::from_utf16_lossy(&buf[..n as usize]));
                            }
                        }
                    }
                    if !files.is_empty() {
                        let first_name = PathBuf::from(&files[0])
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&files[0])
                            .to_string();
                        let preview = if files.len() == 1 {
                            first_name.clone()
                        } else {
                            format!("{first_name} (+{})", files.len() - 1)
                        };
                        let id = self.alloc_id();
                        return Some(ClipboardEntry {
                            id,
                            kind: "files".to_string(),
                            title: format!("{} {}", files.len(), if files.len() == 1 { "File" } else { "Files" }),
                            preview,
                            text: files.join("\n"),
                            files,
                            pinned: false,
                            timestamp_unix: now,
                            image_width: 0,
                            image_height: 0,
                            thumb_bgra: Vec::new(),
                            thumb_w: 0,
                            thumb_h: 0,
                            dib_bytes: Vec::new(),
                        });
                    }
                }
            }
        }

        if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_ok() {
            if let Ok(h) = GetClipboardData(CF_UNICODETEXT.0 as u32) {
                let hg = HGLOBAL(h.0);
                let ptr = GlobalLock(hg) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    let max_chars = MAX_TEXT_BYTES / 2;
                    while len < max_chars && *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                    let _ = GlobalUnlock(hg);

                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        let is_link = !trimmed.contains(char::is_whitespace)
                            && (trimmed.starts_with("https://") || trimmed.starts_with("http://"));
                        let kind = if is_link { "links" } else { "text" };
                        let preview = collapse_preview(trimmed, 76);
                        let id = self.alloc_id();
                        return Some(ClipboardEntry {
                            id,
                            kind: kind.to_string(),
                            title: if is_link { "Link" } else { "Text" }.to_string(),
                            preview,
                            text,
                            files: Vec::new(),
                            pinned: false,
                            timestamp_unix: now,
                            image_width: 0,
                            image_height: 0,
                            thumb_bgra: Vec::new(),
                            thumb_w: 0,
                            thumb_h: 0,
                            dib_bytes: Vec::new(),
                        });
                    }
                }
            }
        }

        if IsClipboardFormatAvailable(CF_DIB.0 as u32).is_ok() {
            if let Ok(h) = GetClipboardData(CF_DIB.0 as u32) {
                let hg = HGLOBAL(h.0);
                let sz = GlobalSize(hg);
                let ptr = GlobalLock(hg) as *const u8;
                let mut dib = Vec::new();
                if !ptr.is_null() && sz >= std::mem::size_of::<BITMAPINFOHEADER>() && sz <= 8 * 1024 * 1024 {
                    dib = std::slice::from_raw_parts(ptr, sz).to_vec();
                }
                if !ptr.is_null() {
                    let _ = GlobalUnlock(hg);
                }

                if let Some((img_w, img_h, thumb_w, thumb_h, thumb_bgra)) = build_dib_thumbnail(&dib) {
                    let id = self.alloc_id();
                    return Some(ClipboardEntry {
                        id,
                        kind: "images".to_string(),
                        title: format!("Image {}×{}", img_w, img_h),
                        preview: format!("{}×{} bitmap", img_w, img_h),
                        text: String::new(),
                        files: Vec::new(),
                        pinned: false,
                        timestamp_unix: now,
                        image_width: img_w,
                        image_height: img_h,
                        thumb_bgra,
                        thumb_w,
                        thumb_h,
                        dib_bytes: dib,
                    });
                }
            }
        }

        None
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    fn insert_entry(&mut self, entry: ClipboardEntry) {
        if entry.kind != "images" {
            if let Some(pos) = self
                .entries
                .iter()
                .position(|e| e.kind == entry.kind && e.text == entry.text && !e.pinned)
            {
                self.entries.remove(pos);
            }
        }

        self.entries.insert(0, entry);

        // Enforce max 10 images in memory
        let mut img_seen = 0usize;
        self.entries.retain(|e| {
            if e.kind == "images" && !e.pinned {
                img_seen += 1;
                img_seen <= MAX_IMAGES_IN_MEMORY
            } else {
                true
            }
        });

        // Enforce max 100 unpinned persisted items
        let mut unpinned_seen = 0usize;
        self.entries.retain(|e| {
            if !e.pinned && e.kind != "images" {
                unpinned_seen += 1;
                unpinned_seen <= MAX_PERSISTED_UNPINNED
            } else {
                true
            }
        });
    }

    pub fn set_pinned(&mut self, id: u64, pinned: bool) -> bool {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.pinned = pinned;
            self.save_encrypted();
            true
        } else {
            false
        }
    }

    pub fn delete_entry(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        if self.entries.len() != before {
            self.save_encrypted();
            true
        } else {
            false
        }
    }

    pub fn add_snippet(&mut self, title: &str, text: &str) -> Result<ClipboardItemView, String> {
        let clean_text = text.trim();
        if clean_text.is_empty() {
            return Err("Snippet text cannot be empty".to_string());
        }
        let clean_title = if title.trim().is_empty() {
            collapse_preview(clean_text, 28)
        } else {
            title.trim().to_string()
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let id = self.alloc_id();
        let entry = ClipboardEntry {
            id,
            kind: "snippets".to_string(),
            title: clean_title,
            preview: collapse_preview(clean_text, 76),
            text: text.to_string(),
            files: Vec::new(),
            pinned: true,
            timestamp_unix: now,
            image_width: 0,
            image_height: 0,
            thumb_bgra: Vec::new(),
            thumb_w: 0,
            thumb_h: 0,
            dib_bytes: Vec::new(),
        };
        let view = ClipboardItemView {
            id: entry.id,
            kind: entry.kind.clone(),
            title: entry.title.clone(),
            preview: entry.preview.clone(),
            pinned: entry.pinned,
            timestamp_unix: entry.timestamp_unix,
            image_width: 0,
            image_height: 0,
        };
        self.entries.insert(0, entry);
        self.save_encrypted();
        Ok(view)
    }

    pub fn delete_snippet(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|e| !(e.id == id && e.kind == "snippets"));
        if self.entries.len() != before {
            self.save_encrypted();
            true
        } else {
            false
        }
    }

    pub fn copy_dib_silently(&mut self, dib: &[u8]) -> bool {
        let ok = self.write_dib_to_clipboard(dib);
        if ok {
            self.ignore_seq = unsafe { GetClipboardSequenceNumber() };
        }
        ok
    }

    pub fn clear_unpinned(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| e.pinned || e.kind == "snippets");
        let removed = before - self.entries.len();
        if removed > 0 {
            self.save_encrypted();
        }
        removed
    }

    pub fn recopy_entry(&mut self, id: u64) -> Result<(), String> {
        let Some(entry) = self.entries.iter().find(|e| e.id == id).cloned() else {
            return Err(format!("Clipboard entry {id} not found"));
        };

        let ok = match entry.kind.as_str() {
            "images" => {
                if entry.dib_bytes.is_empty() {
                    return Err("Image data is no longer in memory".to_string());
                }
                self.write_dib_to_clipboard(&entry.dib_bytes)
            }
            "files" => self.write_hdrop_to_clipboard(&entry.files),
            _ => self.write_text_to_clipboard(&entry.text),
        };

        if ok {
            self.ignore_seq = unsafe { GetClipboardSequenceNumber() };
            Ok(())
        } else {
            Err("Failed writing to Windows clipboard".to_string())
        }
    }

    pub fn copy_text_silently(&mut self, text: &str, capture_entry: bool) -> bool {
        let ok = self.write_text_to_clipboard(text);
        if ok {
            self.ignore_seq = unsafe { GetClipboardSequenceNumber() };
            if capture_entry {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let id = self.alloc_id();
                self.insert_entry(ClipboardEntry {
                    id,
                    kind: "text".to_string(),
                    title: "Color".to_string(),
                    preview: text.to_string(),
                    text: text.to_string(),
                    files: Vec::new(),
                    pinned: false,
                    timestamp_unix: now,
                    image_width: 0,
                    image_height: 0,
                    thumb_bgra: Vec::new(),
                    thumb_w: 0,
                    thumb_h: 0,
                    dib_bytes: Vec::new(),
                });
                self.save_encrypted();
            }
        }
        ok
    }

    fn write_text_to_clipboard(&self, text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * std::mem::size_of::<u16>();
        unsafe {
            if OpenClipboard(self.controller_hwnd).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes) else {
                let _ = CloseClipboard();
                return false;
            };
            let ptr = GlobalLock(hg) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(hg);
                let _ = CloseClipboard();
                return false;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(hg);
            let res = SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hg.0)).is_ok();
            if !res {
                let _ = GlobalFree(hg);
            }
            let _ = CloseClipboard();
            res
        }
    }

    fn write_dib_to_clipboard(&self, dib: &[u8]) -> bool {
        unsafe {
            if OpenClipboard(self.controller_hwnd).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, dib.len()) else {
                let _ = CloseClipboard();
                return false;
            };
            let ptr = GlobalLock(hg) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(hg);
                let _ = CloseClipboard();
                return false;
            }
            std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr, dib.len());
            let _ = GlobalUnlock(hg);
            let res = SetClipboardData(CF_DIB.0 as u32, HANDLE(hg.0)).is_ok();
            if !res {
                let _ = GlobalFree(hg);
            }
            let _ = CloseClipboard();
            res
        }
    }

    fn write_hdrop_to_clipboard(&self, files: &[String]) -> bool {
        let mut wide_list: Vec<u16> = Vec::new();
        for f in files {
            wide_list.extend(f.encode_utf16());
            wide_list.push(0);
        }
        wide_list.push(0);
        let header_sz = std::mem::size_of::<DROPFILES>();
        let total = header_sz + wide_list.len() * std::mem::size_of::<u16>();

        unsafe {
            if OpenClipboard(self.controller_hwnd).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total) else {
                let _ = CloseClipboard();
                return false;
            };
            let ptr = GlobalLock(hg) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(hg);
                let _ = CloseClipboard();
                return false;
            }
            let df = &mut *(ptr as *mut DROPFILES);
            df.pFiles = header_sz as u32;
            df.fWide = true.into();
            std::ptr::copy_nonoverlapping(
                wide_list.as_ptr() as *const u8,
                ptr.add(header_sz),
                wide_list.len() * std::mem::size_of::<u16>(),
            );
            let _ = GlobalUnlock(hg);
            let res = SetClipboardData(CF_HDROP.0 as u32, HANDLE(hg.0)).is_ok();
            if !res {
                let _ = GlobalFree(hg);
            }
            let _ = CloseClipboard();
            res
        }
    }

    fn store_path() -> PathBuf {
        drop_data_root().join("clipboard.dat")
    }

    fn save_encrypted(&self) {
        let persistable: Vec<&ClipboardEntry> = self
            .entries
            .iter()
            .filter(|e| e.kind != "images")
            .collect();
        let Ok(json_bytes) = serde_json::to_vec(&persistable) else {
            return;
        };
        let Some(encrypted) = dpapi_protect(&json_bytes) else {
            return;
        };

        let path = Self::store_path();
        let tmp = drop_data_root().join("clipboard.dat.tmp");
        if fs::write(&tmp, &encrypted).is_err() {
            return;
        }
        let tmp_w: Vec<u16> = tmp
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let dst_w: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let _ = MoveFileExW(
                PCWSTR(tmp_w.as_ptr()),
                PCWSTR(dst_w.as_ptr()),
                MOVEFILE_REPLACE_EXISTING,
            );
        }
    }

    fn load_encrypted(&mut self) {
        let path = Self::store_path();
        let Ok(enc) = fs::read(&path) else {
            return;
        };
        let Some(plain) = dpapi_unprotect(&enc) else {
            log_warn("DPAPI CryptUnprotectData failed on clipboard.dat; starting fresh");
            return;
        };
        if let Ok(parsed) = serde_json::from_slice::<Vec<ClipboardEntry>>(&plain) {
            self.entries = parsed;
        }
    }
}

fn collapse_preview(s: &str, max_chars: usize) -> String {
    let clean: String = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = String::new();
    for (i, ch) in clean.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn dpapi_protect(data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() {
        return Some(Vec::new());
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptProtectData(
            &in_blob,
            w!("DropClipboard"),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_ok()
        {
            let res = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut c_void));
            Some(res)
        } else {
            None
        }
    }
}

fn dpapi_unprotect(data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() {
        return Some(Vec::new());
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_ok()
        {
            let res = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut c_void));
            Some(res)
        } else {
            None
        }
    }
}

fn build_dib_thumbnail(dib: &[u8]) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
    if dib.len() < std::mem::size_of::<BITMAPINFOHEADER>() {
        return None;
    }
    unsafe {
        let bmi = &*(dib.as_ptr() as *const BITMAPINFO);
        let hdr = &bmi.bmiHeader;
        let src_w = hdr.biWidth.unsigned_abs();
        let src_h = hdr.biHeight.unsigned_abs();
        if src_w == 0 || src_h == 0 || src_w > 16384 || src_h > 16384 {
            return None;
        }

        let palette_entries = if hdr.biClrUsed > 0 {
            hdr.biClrUsed as usize
        } else if hdr.biBitCount <= 8 {
            1usize << hdr.biBitCount
        } else {
            0
        };
        let extra_masks = if hdr.biCompression == 3 && hdr.biSize == 40 {
            12usize
        } else {
            0
        };
        let pixel_offset = hdr.biSize as usize + extra_masks + palette_entries * 4;
        if pixel_offset >= dib.len() {
            return None;
        }

        let max_w = 72.0f32;
        let max_h = 44.0f32;
        let scale = (max_w / src_w as f32).min(max_h / src_h as f32).min(1.0);
        let tw = ((src_w as f32 * scale).round() as i32).max(16);
        let th = ((src_h as f32 * scale).round() as i32).max(16);

        let dst_bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: tw,
                biHeight: -th,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let dc = CreateCompatibleDC(None);
        if dc.0.is_null() {
            return None;
        }

        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(dc, &dst_bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, bmp);
        let _ = SetStretchBltMode(dc, HALFTONE);
        let _ = StretchDIBits(
            dc,
            0,
            0,
            tw,
            th,
            0,
            0,
            src_w as i32,
            src_h as i32,
            Some(dib.as_ptr().add(pixel_offset) as *const c_void),
            bmi,
            DIB_RGB_COLORS,
            SRCCOPY,
        );

        let len = (tw * th * 4) as usize;
        let mut pixels = vec![0u8; len];
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), len);
            // Force opaque alpha for DIB RGB previews
            for px in pixels.chunks_exact_mut(4) {
                px[3] = 255;
            }
        }

        SelectObject(dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(dc);

        Some((src_w, src_h, tw as u32, th as u32, pixels))
    }
}
