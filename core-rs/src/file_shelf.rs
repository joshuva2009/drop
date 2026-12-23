use crate::logging::{drop_data_root, log_warn};
use drop_shared::ShelfItem;
use std::cell::Cell;
use std::ffi::c_void;
use std::fs;
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{implement, w, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    GlobalFree, BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS,
    DV_E_FORMATETC, E_NOTIMPL, HGLOBAL, HWND, LPARAM, POINTL, S_FALSE, S_OK, WPARAM,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
use windows::Win32::System::Com::{
    CoCreateInstance, IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC,
    IEnumFORMATETC_Impl, IEnumSTATDATA, CLSCTX_INPROC_SERVER, DVASPECT_CONTENT, FORMATETC,
    STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, RegisterDragDrop,
    ReleaseStgMedium, RevokeDragDrop, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{DragQueryFileW, ShellExecuteW, DROPFILES, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL, WM_APP};

pub const WM_SHELF_DRAG_EVENT: u32 = WM_APP + 214;
pub const SHELF_EVT_ENTER: usize = 1;
pub const SHELF_EVT_LEAVE: usize = 2;
pub const SHELF_EVT_DROP: usize = 3;

#[derive(Default)]
pub struct PendingDragDrops {
    pub paths: Mutex<Vec<String>>,
}

#[implement(IDropTarget)]
struct IslandDropTarget {
    controller_hwnd_raw: isize,
    pending: Arc<PendingDragDrops>,
    allow_drop: Cell<bool>,
}

impl IslandDropTarget {
    unsafe fn supports_hdrop(pdataobj: Option<&IDataObject>) -> bool {
        let Some(obj) = pdataobj else {
            return false;
        };
        let fmt = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        obj.QueryGetData(&fmt) == S_OK
    }

    fn post_evt(&self, evt: usize) {
        if self.controller_hwnd_raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(self.controller_hwnd_raw as *mut c_void),
                    WM_SHELF_DRAG_EVENT,
                    WPARAM(evt),
                    LPARAM(0),
                );
            }
        }
    }
}

impl IDropTarget_Impl for IslandDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let ok = unsafe { IslandDropTarget::supports_hdrop(pdataobj) };
        self.allow_drop.set(ok);
        if !pdweffect.is_null() {
            unsafe {
                *pdweffect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
        }
        if ok {
            self.post_evt(SHELF_EVT_ENTER);
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        if !pdweffect.is_null() {
            unsafe {
                *pdweffect = if self.allow_drop.get() {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                };
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.allow_drop.set(false);
        self.post_evt(SHELF_EVT_LEAVE);
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let ok = unsafe { IslandDropTarget::supports_hdrop(pdataobj) };
        if !pdweffect.is_null() {
            unsafe {
                *pdweffect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
        }
        self.allow_drop.set(false);
        if !ok {
            return Ok(());
        }

        if let Some(obj) = pdataobj {
            let fmt = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            unsafe {
                if let Ok(mut med) = obj.GetData(&fmt) {
                    if med.tymed == TYMED_HGLOBAL.0 as u32 {
                        let hdrop = HDROP(med.u.hGlobal.0);
                        let count = DragQueryFileW(hdrop, u32::MAX, None);
                        let mut dropped = Vec::new();
                        for i in 0..count.min(32) {
                            let len = DragQueryFileW(hdrop, i, None);
                            if len > 0 {
                                let mut buf = vec![0u16; len as usize + 1];
                                let n = DragQueryFileW(hdrop, i, Some(&mut buf));
                                if n > 0 {
                                    dropped.push(String::from_utf16_lossy(&buf[..n as usize]));
                                }
                            }
                        }
                        if !dropped.is_empty() {
                            if let Ok(mut g) = self.pending.paths.lock() {
                                g.extend(dropped);
                            }
                            self.post_evt(SHELF_EVT_DROP);
                        }
                    }
                    ReleaseStgMedium(&mut med);
                }
            }
        }
        Ok(())
    }
}

#[implement(IEnumFORMATETC)]
struct SingleFormatEnum {
    fmt: FORMATETC,
    index: Cell<u32>,
}

impl IEnumFORMATETC_Impl for SingleFormatEnum_Impl {
    fn Next(&self, celt: u32, rgelt: *mut FORMATETC, pceltfetched: *mut u32) -> HRESULT {
        if celt == 0 || rgelt.is_null() {
            return S_FALSE;
        }
        if self.index.get() == 0 {
            unsafe {
                *rgelt = self.fmt;
                if !pceltfetched.is_null() {
                    *pceltfetched = 1;
                }
            }
            self.index.set(1);
            S_OK
        } else {
            if !pceltfetched.is_null() {
                unsafe {
                    *pceltfetched = 0;
                }
            }
            S_FALSE
        }
    }

    fn Skip(&self, celt: u32) -> windows::core::Result<()> {
        let next = self.index.get().saturating_add(celt);
        self.index.set(next);
        if next <= 1 {
            Ok(())
        } else {
            Err(windows::core::Error::from(S_FALSE))
        }
    }

    fn Reset(&self) -> windows::core::Result<()> {
        self.index.set(0);
        Ok(())
    }

    fn Clone(&self) -> windows::core::Result<IEnumFORMATETC> {
        Ok(SingleFormatEnum {
            fmt: self.fmt,
            index: Cell::new(self.index.get()),
        }
        .into())
    }
}

#[implement(IDataObject)]
struct HdropDataObject {
    paths: Vec<String>,
    fmt: FORMATETC,
}

impl HdropDataObject {
    fn new(paths: Vec<String>) -> Self {
        Self {
            paths,
            fmt: FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            },
        }
    }

    fn matches(&self, pf: *const FORMATETC) -> bool {
        if pf.is_null() {
            return false;
        }
        let f = unsafe { &*pf };
        f.cfFormat == self.fmt.cfFormat
            && (f.tymed & (TYMED_HGLOBAL.0 as u32)) != 0
            && (f.dwAspect == DVASPECT_CONTENT.0 || f.dwAspect == 0)
    }

    fn alloc_hdrop(&self) -> Option<HGLOBAL> {
        let mut wide_list: Vec<u16> = Vec::new();
        for p in &self.paths {
            wide_list.extend(p.encode_utf16());
            wide_list.push(0);
        }
        wide_list.push(0);
        let hdr_sz = std::mem::size_of::<DROPFILES>();
        let total = hdr_sz + wide_list.len() * std::mem::size_of::<u16>();
        unsafe {
            let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total) else {
                return None;
            };
            let ptr = GlobalLock(hg) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(hg);
                return None;
            }
            let df = &mut *(ptr as *mut DROPFILES);
            df.pFiles = hdr_sz as u32;
            df.fWide = true.into();
            std::ptr::copy_nonoverlapping(
                wide_list.as_ptr() as *const u8,
                ptr.add(hdr_sz),
                wide_list.len() * std::mem::size_of::<u16>(),
            );
            let _ = GlobalUnlock(hg);
            Some(hg)
        }
    }
}

impl IDataObject_Impl for HdropDataObject_Impl {
    fn GetData(&self, pformatetcin: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        if !self.matches(pformatetcin) {
            return Err(windows::core::Error::from(DV_E_FORMATETC));
        }
        let Some(hg) = self.alloc_hdrop() else {
            return Err(windows::core::Error::from(DV_E_FORMATETC));
        };
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: hg },
            pUnkForRelease: ManuallyDrop::new(None),
        })
    }

    fn GetDataHere(
        &self,
        _pformatetc: *const FORMATETC,
        _pmedium: *mut STGMEDIUM,
    ) -> windows::core::Result<()> {
        Err(windows::core::Error::from(E_NOTIMPL))
    }

    fn QueryGetData(&self, pformatetc: *const FORMATETC) -> HRESULT {
        if self.matches(pformatetc) {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }

    fn GetCanonicalFormatEtc(
        &self,
        pformatectin: *const FORMATETC,
        pformatetcout: *mut FORMATETC,
    ) -> HRESULT {
        if !pformatetcout.is_null() && !pformatectin.is_null() {
            unsafe {
                *pformatetcout = *pformatectin;
                (*pformatetcout).ptd = std::ptr::null_mut();
            }
        }
        S_OK
    }

    fn SetData(
        &self,
        _pformatetc: *const FORMATETC,
        _pmedium: *const STGMEDIUM,
        _frelease: BOOL,
    ) -> windows::core::Result<()> {
        Err(windows::core::Error::from(E_NOTIMPL))
    }

    fn EnumFormatEtc(&self, _dwdirection: u32) -> windows::core::Result<IEnumFORMATETC> {
        Ok(SingleFormatEnum {
            fmt: self.fmt,
            index: Cell::new(0),
        }
        .into())
    }

    fn DAdvise(
        &self,
        _pformatetc: *const FORMATETC,
        _advf: u32,
        _padvsink: Option<&IAdviseSink>,
    ) -> windows::core::Result<u32> {
        Err(windows::core::Error::from(E_NOTIMPL))
    }

    fn DUnadvise(&self, _dwconnection: u32) -> windows::core::Result<()> {
        Err(windows::core::Error::from(E_NOTIMPL))
    }

    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(windows::core::Error::from(E_NOTIMPL))
    }
}

#[implement(IDropSource)]
struct ShelfDropSource;

impl IDropSource_Impl for ShelfDropSource_Impl {
    fn QueryContinueDrag(&self, fescapepressed: BOOL, grfkeystate: MODIFIERKEYS_FLAGS) -> HRESULT {
        if fescapepressed.as_bool() {
            DRAGDROP_S_CANCEL
        } else if (grfkeystate.0 & MK_LBUTTON.0) == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

pub struct FileShelf {
    items: Vec<ShelfItem>,
    next_id: u64,
    registered_hwnd: HWND,
    drop_target: Option<IDropTarget>,
    pending_drops: Arc<PendingDragDrops>,
}

impl FileShelf {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            next_id: 1,
            registered_hwnd: HWND::default(),
            drop_target: None,
            pending_drops: Arc::new(PendingDragDrops::default()),
        }
    }

    pub fn initialize(&mut self, controller_hwnd: HWND, island_hwnd: HWND) {
        self.load();
        if let Some(m) = self.items.iter().map(|i| i.id).max() {
            self.next_id = m.saturating_add(1);
        }

        if !island_hwnd.0.is_null() {
            let target: IDropTarget = IslandDropTarget {
                controller_hwnd_raw: controller_hwnd.0 as isize,
                pending: Arc::clone(&self.pending_drops),
                allow_drop: Cell::new(false),
            }
            .into();
            unsafe {
                if RegisterDragDrop(island_hwnd, &target).is_ok() {
                    self.registered_hwnd = island_hwnd;
                    self.drop_target = Some(target);
                } else {
                    log_warn("RegisterDragDrop failed on Island HWND");
                }
            }
        }
    }

    pub fn shutdown(&mut self) {
        if !self.registered_hwnd.0.is_null() {
            unsafe {
                let _ = RevokeDragDrop(self.registered_hwnd);
            }
            self.registered_hwnd = HWND::default();
        }
        self.drop_target = None;
        self.save();
    }

    pub fn take_pending_drops(&mut self) -> Vec<ShelfItem> {
        let paths: Vec<String> = if let Ok(mut g) = self.pending_drops.paths.lock() {
            g.drain(..).collect()
        } else {
            Vec::new()
        };
        let mut added = Vec::new();
        for p in paths {
            if let Ok(item) = self.add_file(&p, false) {
                added.push(item);
            }
        }
        added
    }

    pub fn items(&self) -> &[ShelfItem] {
        &self.items
    }

    pub fn get(&self, id: u64) -> Option<&ShelfItem> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn add_file(&mut self, path_str: &str, is_temp: bool) -> Result<ShelfItem, String> {
        let p = PathBuf::from(path_str);
        if !p.exists() {
            return Err(format!("Path does not exist: {path_str}"));
        }
        let abs = fs::canonicalize(&p).unwrap_or(p);
        let clean_path = abs
            .to_string_lossy()
            .strip_prefix(r"\\?\")
            .unwrap_or(&abs.to_string_lossy())
            .to_string();

        self.items.retain(|i| !i.path.eq_ignore_ascii_case(&clean_path));

        let name = Path::new(&clean_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let ext = Path::new(&clean_path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let size_bytes = fs::metadata(&clean_path).map(|m| m.len()).unwrap_or(0);
        let added_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let item = ShelfItem {
            id,
            name,
            path: clean_path,
            size_bytes,
            ext,
            added_at,
            is_temp,
        };
        self.items.insert(0, item.clone());
        if self.items.len() > 50 {
            self.items.truncate(50);
        }
        self.save();
        Ok(item)
    }

    pub fn pin_dib_as_temp_png(&mut self, dib: &[u8]) -> Result<ShelfItem, String> {
        let tmp_dir = drop_data_root().join("shelf_tmp");
        let _ = fs::create_dir_all(&tmp_dir);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let png_path = tmp_dir.join(format!("clip_{ts}.png"));
        if write_dib_to_png_via_wic(dib, &png_path).is_ok() {
            return self.add_file(&png_path.to_string_lossy(), true);
        }
        // Clean BMP fallback
        let bmp_path = tmp_dir.join(format!("clip_{ts}.bmp"));
        write_dib_as_bmp(dib, &bmp_path)?;
        self.add_file(&bmp_path.to_string_lossy(), true)
    }

    pub fn pin_text_as_temp_file(&mut self, text: &str, name_hint: &str) -> Result<ShelfItem, String> {
        let tmp_dir = drop_data_root().join("shelf_tmp");
        let _ = fs::create_dir_all(&tmp_dir);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let path = tmp_dir.join(format!("{name_hint}_{ts}.txt"));
        fs::write(&path, text.as_bytes()).map_err(|e| format!("Failed writing temp snippet: {e}"))?;
        self.add_file(&path.to_string_lossy(), true)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        if let Some(pos) = self.items.iter().position(|i| i.id == id) {
            let removed = self.items.remove(pos);
            if removed.is_temp {
                let _ = fs::remove_file(&removed.path);
            }
            self.save();
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) -> usize {
        let n = self.items.len();
        for item in self.items.drain(..) {
            if item.is_temp {
                let _ = fs::remove_file(&item.path);
            }
        }
        if n > 0 {
            self.save();
        }
        n
    }

    pub fn open_item(&self, id: u64) {
        if let Some(item) = self.get(id) {
            let wpath: Vec<u16> = item.path.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = ShellExecuteW(
                    None,
                    w!("open"),
                    PCWSTR(wpath.as_ptr()),
                    None,
                    None,
                    SW_SHOWNORMAL,
                );
            }
        }
    }

    pub fn reveal_item(&self, id: u64) {
        if let Some(item) = self.get(id) {
            let arg = format!("/select,\"{}\"", item.path);
            let warg: Vec<u16> = arg.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = ShellExecuteW(
                    None,
                    w!("open"),
                    w!("explorer.exe"),
                    PCWSTR(warg.as_ptr()),
                    None,
                    SW_SHOWNORMAL,
                );
            }
        }
    }

    pub fn start_drag_out(&self, id: u64) {
        let Some(item) = self.get(id) else {
            return;
        };
        if !Path::new(&item.path).exists() {
            return;
        }
        let data_obj: IDataObject = HdropDataObject::new(vec![item.path.clone()]).into();
        let drop_src: IDropSource = ShelfDropSource.into();
        let mut effect = DROPEFFECT_NONE;
        unsafe {
            let _ = DoDragDrop(&data_obj, &drop_src, DROPEFFECT_COPY, &mut effect);
        }
    }

    fn store_path() -> PathBuf {
        drop_data_root().join("shelf.json")
    }

    fn load(&mut self) {
        let Ok(raw) = fs::read_to_string(Self::store_path()) else {
            return;
        };
        if let Ok(mut parsed) = serde_json::from_str::<Vec<ShelfItem>>(&raw) {
            parsed.retain(|i| Path::new(&i.path).exists());
            self.items = parsed;
        }
    }

    fn save(&self) {
        let Ok(pretty) = serde_json::to_string_pretty(&self.items) else {
            return;
        };
        let path = Self::store_path();
        let tmp = drop_data_root().join("shelf.json.tmp");
        if fs::write(&tmp, pretty.as_bytes()).is_err() {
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
}

fn write_dib_as_bmp(dib: &[u8], out_path: &Path) -> Result<(), String> {
    if dib.len() < 40 {
        return Err("Invalid DIB buffer".to_string());
    }
    let bi_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]);
    let bit_count = u16::from_le_bytes([dib[14], dib[15]]);
    let clr_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]);
    let palette_entries = if clr_used > 0 {
        clr_used
    } else if bit_count <= 8 {
        1u32 << bit_count
    } else {
        0
    };
    let off_bits = 14u32 + bi_size + palette_entries * 4;
    let file_size = 14u32 + dib.len() as u32;

    let mut bmp = Vec::with_capacity(file_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&off_bits.to_le_bytes());
    bmp.extend_from_slice(dib);
    fs::write(out_path, &bmp).map_err(|e| format!("Failed writing BMP: {e}"))
}

pub fn write_dib_to_png_via_wic(dib: &[u8], out_path: &Path) -> Result<(), String> {
    let mut bmp_bytes = Vec::new();
    if dib.len() < 40 {
        return Err("Invalid DIB".to_string());
    }
    let bi_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]);
    let bit_count = u16::from_le_bytes([dib[14], dib[15]]);
    let clr_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]);
    let palette_entries = if clr_used > 0 {
        clr_used
    } else if bit_count <= 8 {
        1u32 << bit_count
    } else {
        0
    };
    let off_bits = 14u32 + bi_size + palette_entries * 4;
    let file_size = 14u32 + dib.len() as u32;
    bmp_bytes.extend_from_slice(b"BM");
    bmp_bytes.extend_from_slice(&file_size.to_le_bytes());
    bmp_bytes.extend_from_slice(&0u32.to_le_bytes());
    bmp_bytes.extend_from_slice(&off_bits.to_le_bytes());
    bmp_bytes.extend_from_slice(dib);

    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("WIC init failed: {e}"))?;
        let in_stream = wic.CreateStream().map_err(|e| e.to_string())?;
        in_stream
            .InitializeFromMemory(&bmp_bytes)
            .map_err(|e| e.to_string())?;
        let dec = wic
            .CreateDecoderFromStream(
                &in_stream,
                std::ptr::null(),
                windows::Win32::Graphics::Imaging::WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|e| e.to_string())?;
        let frame = dec.GetFrame(0).map_err(|e| e.to_string())?;

        let out_stream = wic.CreateStream().map_err(|e| e.to_string())?;
        let wp: Vec<u16> = out_path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // GENERIC_WRITE = 0x40000000
        out_stream
            .InitializeFromFilename(PCWSTR(wp.as_ptr()), 0x4000_0000)
            .map_err(|e| e.to_string())?;

        let encoder = wic
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
            .map_err(|e| e.to_string())?;
        encoder
            .Initialize(&out_stream, WICBitmapEncoderNoCache)
            .map_err(|e| e.to_string())?;

        let mut enc_frame = None;
        encoder
            .CreateNewFrame(&mut enc_frame, std::ptr::null_mut())
            .map_err(|e| e.to_string())?;
        let enc_frame = enc_frame.ok_or_else(|| "Missing WIC encoder frame".to_string())?;
        enc_frame
            .Initialize(None)
            .map_err(|e| e.to_string())?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        let _ = enc_frame.SetPixelFormat(&mut fmt);
        enc_frame
            .WriteSource(&frame, std::ptr::null())
            .map_err(|e| e.to_string())?;
        enc_frame.Commit().map_err(|e| e.to_string())?;
        encoder.Commit().map_err(|e| e.to_string())?;
    }
    Ok(())
}
