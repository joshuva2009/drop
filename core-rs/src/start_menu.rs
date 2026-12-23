use crate::logging::log_warn;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad,
};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, VK_BACK, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW,
    GetWindowRect, LoadCursorW, PostMessageW, RegisterClassExW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, UnregisterClassW, UpdateLayeredWindow, ASFW_ANY,
    CREATESTRUCTW, GWLP_USERDATA, HWND_TOPMOST, IDC_HAND, SWP_NOSIZE, SW_HIDE, SW_SHOW,
    SW_SHOWNORMAL, ULW_ALPHA, WM_ACTIVATE, WM_APP, WM_CHAR, WM_KEYDOWN, WM_LBUTTONUP,
    WM_NCCREATE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

pub const WM_START_MENU_ACTION: u32 = WM_APP + 222;
const START_CLASS: PCWSTR = w!("DropStartLauncherWindow");
const MENU_W: i32 = 560;
const MENU_H: i32 = 460;

#[derive(Debug, Clone, Serialize)]
pub struct SearchEntry {
    pub category: String, // "app" | "setting" | "file" | "action"
    pub title: String,
    pub subtitle: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StartSearchResults {
    pub query: String,
    pub apps: Vec<SearchEntry>,
    pub settings: Vec<SearchEntry>,
    pub files: Vec<SearchEntry>,
    pub actions: Vec<SearchEntry>,
}

#[derive(Debug, Clone)]
pub enum StartAction {
    LaunchEntry(SearchEntry),
    PowerLock,
    PowerSleep,
    OpenStudio,
    DropAction(String),
}

#[derive(Debug, Clone)]
enum HitId {
    Row(usize),
    PowerLock,
    PowerSleep,
    PowerStudio,
}

struct HitRect {
    rect: D2D_RECT_F,
    id: HitId,
}

struct StartInner {
    hwnd: HWND,
    controller_hwnd: HWND,
    d2d: Option<ID2D1Factory>,
    wic: Option<IWICImagingFactory>,
    dwrite: Option<IDWriteFactory>,

    visible: bool,
    query: String,
    selected_idx: usize,
    index_built: bool,
    apps_index: Vec<SearchEntry>,
    settings_index: Vec<SearchEntry>,
    files_index: Vec<SearchEntry>,
    actions_index: Vec<SearchEntry>,
    flat_results: Vec<SearchEntry>,
    hits: Vec<HitRect>,
    actions_queue: VecDeque<StartAction>,
}

impl StartInner {
    fn queue_action(&mut self, act: StartAction) {
        self.actions_queue.push_back(act);
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(self.controller_hwnd, WM_START_MENU_ACTION, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn ensure_index(&mut self) {
        if self.index_built {
            return;
        }
        self.index_built = true;

        self.apps_index = scan_start_menu_apps();
        self.settings_index = curated_settings();
        self.files_index = scan_quick_files();
        self.actions_index = curated_drop_actions();
    }

    fn compute_search(&mut self, q: &str) -> StartSearchResults {
        self.ensure_index();
        let needle = q.trim().to_ascii_lowercase();

        let filter = |items: &[SearchEntry], limit: usize| -> Vec<SearchEntry> {
            let mut exact = Vec::new();
            let mut partial = Vec::new();
            for item in items {
                if needle.is_empty() {
                    exact.push(item.clone());
                } else {
                    let t = item.title.to_ascii_lowercase();
                    let s = item.subtitle.to_ascii_lowercase();
                    if t.starts_with(&needle) {
                        exact.push(item.clone());
                    } else if t.contains(&needle) || s.contains(&needle) {
                        partial.push(item.clone());
                    }
                }
                if exact.len() + partial.len() >= limit * 2 {
                    break;
                }
            }
            exact.extend(partial);
            exact.truncate(limit);
            exact
        };

        let apps = filter(&self.apps_index, 6);
        let settings = filter(&self.settings_index, 5);
        let files = filter(&self.files_index, 5);
        let actions = filter(&self.actions_index, 6);

        let mut flat = Vec::new();
        if needle.is_empty() {
            flat.extend(actions.iter().take(3).cloned());
            flat.extend(apps.iter().take(4).cloned());
        } else {
            flat.extend(actions.iter().take(3).cloned());
            flat.extend(apps.iter().take(4).cloned());
            flat.extend(settings.iter().take(3).cloned());
            flat.extend(files.iter().take(3).cloned());
        }
        flat.truncate(7);
        self.flat_results = flat;
        if self.selected_idx >= self.flat_results.len() {
            self.selected_idx = 0;
        }

        StartSearchResults {
            query: q.to_string(),
            apps,
            settings,
            files,
            actions,
        }
    }

    fn launch_selected(&mut self) {
        if let Some(item) = self.flat_results.get(self.selected_idx).cloned() {
            self.visible = false;
            if !self.hwnd.0.is_null() {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
            }
            if item.category == "action" {
                self.queue_action(StartAction::DropAction(item.target));
            } else {
                self.queue_action(StartAction::LaunchEntry(item));
            }
        }
    }

    fn render(&mut self) {
        if !self.visible || self.hwnd.0.is_null() {
            return;
        }
        let (Some(d2d), Some(wic), Some(dwrite)) =
            (self.d2d.clone(), self.wic.clone(), self.dwrite.clone())
        else {
            return;
        };

        let _ = self.compute_search(&self.query.clone());

        let w = MENU_W as u32;
        let h = MENU_H as u32;
        unsafe {
            let Ok(wic_bmp) = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad) else {
                return;
            };
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let Ok(rt) = d2d.CreateWicBitmapRenderTarget(&wic_bmp, &rt_props) else {
                return;
            };

            rt.BeginDraw();
            rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let bg = hex_c("#0A0A0D", 0.97);
            let border = hex_c("#FFFFFF", 0.14);
            let fg = hex_c("#FFFFFF", 1.0);
            let muted = hex_c("#A1A1AA", 1.0);
            let accent = hex_c("#D2F345", 1.0);
            let card = hex_c("#FFFFFF", 0.07);
            let sel_bg = hex_c("#FFFFFF", 0.16);

            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 1.0,
                    top: 1.0,
                    right: (w as f32) - 1.0,
                    bottom: (h as f32) - 1.0,
                },
                radiusX: 18.0,
                radiusY: 18.0,
            };
            if let Ok(br) = rt.CreateSolidColorBrush(&bg, None) {
                rt.FillRoundedRectangle(&rr, &br);
            }
            if let Ok(sb) = rt.CreateSolidColorBrush(&border, None) {
                rt.DrawRoundedRectangle(&rr, &sb, 1.0, None);
            }

            // Search Input Box
            let sbox = D2D_RECT_F {
                left: 18.0,
                top: 16.0,
                right: (w as f32) - 18.0,
                bottom: 58.0,
            };
            fill_rr(&rt, sbox, 12.0, card);
            let q_disp = if self.query.is_empty() {
                "Type to search apps, settings, files, Drop actions…".to_string()
            } else {
                format!("{}|", self.query)
            };
            draw_txt(
                &rt,
                &dwrite,
                &q_disp,
                D2D_RECT_F {
                    left: 32.0,
                    top: 16.0,
                    right: (w as f32) - 32.0,
                    bottom: 58.0,
                },
                "Inter",
                13.5,
                if self.query.is_empty() { 400 } else { 500 },
                if self.query.is_empty() { muted } else { fg },
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );

            self.hits.clear();
            let mut ry = 72.0;
            for (idx, item) in self.flat_results.iter().enumerate() {
                let row_r = D2D_RECT_F {
                    left: 18.0,
                    top: ry,
                    right: (w as f32) - 18.0,
                    bottom: ry + 42.0,
                };
                if idx == self.selected_idx {
                    fill_rr(&rt, row_r, 10.0, sel_bg);
                }
                let badge = item.category.to_ascii_uppercase();
                draw_txt(
                    &rt,
                    &dwrite,
                    &badge,
                    D2D_RECT_F {
                        left: 30.0,
                        top: ry,
                        right: 92.0,
                        bottom: ry + 42.0,
                    },
                    "JetBrains Mono",
                    9.0,
                    600,
                    if idx == self.selected_idx { accent } else { muted },
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
                draw_txt(
                    &rt,
                    &dwrite,
                    &item.title,
                    D2D_RECT_F {
                        left: 98.0,
                        top: ry + 4.0,
                        right: (w as f32) - 30.0,
                        bottom: ry + 24.0,
                    },
                    "Inter",
                    12.5,
                    500,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
                draw_txt(
                    &rt,
                    &dwrite,
                    &item.subtitle,
                    D2D_RECT_F {
                        left: 98.0,
                        top: ry + 22.0,
                        right: (w as f32) - 30.0,
                        bottom: ry + 38.0,
                    },
                    "JetBrains Mono",
                    9.0,
                    400,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
                self.hits.push(HitRect {
                    rect: row_r,
                    id: HitId::Row(idx),
                });
                ry += 46.0;
            }

            if self.flat_results.is_empty() {
                draw_txt(
                    &rt,
                    &dwrite,
                    "No matching items found",
                    D2D_RECT_F {
                        left: 24.0,
                        top: 150.0,
                        right: (w as f32) - 24.0,
                        bottom: 200.0,
                    },
                    "Inter",
                    12.0,
                    400,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
            }

            // Bottom Power Row
            let div_y = (h as f32) - 54.0;
            fill_rr(
                &rt,
                D2D_RECT_F {
                    left: 18.0,
                    top: div_y,
                    right: (w as f32) - 18.0,
                    bottom: div_y + 1.0,
                },
                0.0,
                hex_c("#FFFFFF", 0.08),
            );
            draw_txt(
                &rt,
                &dwrite,
                "DROP LAUNCHER · ESC TO CLOSE",
                D2D_RECT_F {
                    left: 22.0,
                    top: div_y + 10.0,
                    right: 260.0,
                    bottom: (h as f32) - 12.0,
                },
                "JetBrains Mono",
                9.0,
                500,
                muted,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );

            let p_btns = [
                ((w as f32) - 238.0, "LOCK", HitId::PowerLock, 64.0),
                ((w as f32) - 166.0, "SLEEP", HitId::PowerSleep, 68.0),
                ((w as f32) - 90.0, "STUDIO", HitId::PowerStudio, 72.0),
            ];
            for (bx, lbl, hid, bw) in p_btns {
                let r = D2D_RECT_F {
                    left: bx,
                    top: div_y + 10.0,
                    right: bx + bw,
                    bottom: (h as f32) - 12.0,
                };
                fill_rr(&rt, r, 10.0, card);
                draw_txt(
                    &rt,
                    &dwrite,
                    lbl,
                    r,
                    "JetBrains Mono",
                    9.0,
                    600,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
                self.hits.push(HitRect { rect: r, id: hid });
            }

            if rt.EndDraw(None, None).is_err() {
                return;
            }
            let stride = w * 4;
            let mut pixels = vec![0u8; (stride * h) as usize];
            if wic_bmp.CopyPixels(std::ptr::null(), stride, &mut pixels).is_err() {
                return;
            }
            commit_ulw(self.hwnd, w, h, &pixels);
        }
    }
}

pub struct StartMenuLauncher {
    instance: HINSTANCE,
    class_registered: bool,
    hwnd: HWND,
    inner: Rc<RefCell<StartInner>>,
}

impl StartMenuLauncher {
    pub fn new() -> Self {
        Self {
            instance: HINSTANCE::default(),
            class_registered: false,
            hwnd: HWND::default(),
            inner: Rc::new(RefCell::new(StartInner {
                hwnd: HWND::default(),
                controller_hwnd: HWND::default(),
                d2d: None,
                wic: None,
                dwrite: None,
                visible: false,
                query: String::new(),
                selected_idx: 0,
                index_built: false,
                apps_index: Vec::new(),
                settings_index: Vec::new(),
                files_index: Vec::new(),
                actions_index: Vec::new(),
                flat_results: Vec::new(),
                hits: Vec::new(),
                actions_queue: VecDeque::new(),
            })),
        }
    }

    pub fn initialize(
        &mut self,
        instance: HINSTANCE,
        controller_hwnd: HWND,
        d2d: Option<ID2D1Factory>,
        wic: Option<IWICImagingFactory>,
        dwrite: Option<IDWriteFactory>,
    ) {
        self.instance = instance;
        {
            let mut inner = self.inner.borrow_mut();
            inner.controller_hwnd = controller_hwnd;
            inner.d2d = d2d;
            inner.wic = wic;
            inner.dwrite = dwrite;
        }

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(Self::wnd_proc),
            hInstance: instance,
            hCursor: unsafe { LoadCursorW(None, IDC_HAND).unwrap_or_default() },
            lpszClassName: START_CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassExW(&wc) } == 0 {
            log_warn("StartMenuLauncher RegisterClassExW failed");
            return;
        }
        self.class_registered = true;

        let rc_ptr = Rc::as_ptr(&self.inner) as *const c_void;
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                START_CLASS,
                w!("DropStartLauncher"),
                WS_POPUP,
                0,
                0,
                MENU_W,
                MENU_H,
                None,
                None,
                instance,
                Some(rc_ptr),
            )
        };
        if let Ok(h) = hwnd {
            self.hwnd = h;
            self.inner.borrow_mut().hwnd = h;
        }
    }

    pub fn is_open(&self) -> bool {
        self.inner.borrow().visible
    }

    pub fn toggle(&self, monitor_rect: RECT, anchor: Option<RECT>) -> bool {
        let currently_open = self.inner.borrow().visible;
        if currently_open {
            self.close();
            false
        } else {
            self.open(monitor_rect, anchor);
            true
        }
    }

    pub fn open(&self, monitor_rect: RECT, anchor: Option<RECT>) {
        if self.hwnd.0.is_null() {
            return;
        }
        let mon_w = (monitor_rect.right - monitor_rect.left).max(MENU_W + 40);
        let mon_h = (monitor_rect.bottom - monitor_rect.top).max(MENU_H + 40);
        let (x, y) = if let Some(a) = anchor {
            let x = (a.left).clamp(monitor_rect.left + 12, monitor_rect.right - MENU_W - 12);
            let y = if a.top - MENU_H - 14 >= monitor_rect.top + 12 {
                a.top - MENU_H - 14
            } else {
                (monitor_rect.top + (mon_h - MENU_H) / 2).max(monitor_rect.top + 12)
            };
            (x, y)
        } else {
            (
                monitor_rect.left + (mon_w - MENU_W) / 2,
                monitor_rect.top + (mon_h - MENU_H) / 2,
            )
        };

        {
            let mut inner = self.inner.borrow_mut();
            inner.visible = true;
            inner.query.clear();
            inner.selected_idx = 0;
        }

        unsafe {
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE);
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(self.hwnd);
        }
        self.inner.borrow_mut().render();
    }

    pub fn close(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.visible = false;
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn search(&self, query: &str) -> StartSearchResults {
        self.inner.borrow_mut().compute_search(query)
    }

    pub fn drain_actions(&self) -> Vec<StartAction> {
        self.inner.borrow_mut().actions_queue.drain(..).collect()
    }

    pub fn shutdown(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            self.hwnd = HWND::default();
        }
        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(START_CLASS, self.instance);
            }
            self.class_registered = false;
        }
    }

    unsafe extern "system" fn wnd_proc(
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
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<StartInner>;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let cell = &*ptr;

        match msg {
            WM_ACTIVATE => {
                if (wparam.0 & 0xFFFF) == 0 {
                    let mut inner = cell.borrow_mut();
                    inner.visible = false;
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let vk = wparam.0 as u16;
                let mut inner = cell.borrow_mut();
                if vk == VK_ESCAPE.0 {
                    inner.visible = false;
                    let _ = ShowWindow(hwnd, SW_HIDE);
                } else if vk == VK_RETURN.0 {
                    inner.launch_selected();
                } else if vk == VK_DOWN.0 {
                    if !inner.flat_results.is_empty() {
                        inner.selected_idx = (inner.selected_idx + 1) % inner.flat_results.len();
                        inner.render();
                    }
                } else if vk == VK_UP.0 {
                    if !inner.flat_results.is_empty() {
                        inner.selected_idx = if inner.selected_idx == 0 {
                            inner.flat_results.len() - 1
                        } else {
                            inner.selected_idx - 1
                        };
                        inner.render();
                    }
                } else if vk == VK_BACK.0 {
                    inner.query.pop();
                    inner.selected_idx = 0;
                    inner.render();
                }
                LRESULT(0)
            }
            WM_CHAR => {
                let ch_u = wparam.0 as u32;
                if let Some(ch) = char::from_u32(ch_u) {
                    if !ch.is_control() {
                        let mut inner = cell.borrow_mut();
                        if inner.query.len() < 64 {
                            inner.query.push(ch);
                            inner.selected_idx = 0;
                            inner.render();
                        }
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                let mut inner = cell.borrow_mut();
                let hit = inner.hits.iter().find_map(|hr| {
                    if x >= hr.rect.left && x <= hr.rect.right && y >= hr.rect.top && y <= hr.rect.bottom {
                        Some(hr.id.clone())
                    } else {
                        None
                    }
                });
                match hit {
                    Some(HitId::Row(idx)) => {
                        inner.selected_idx = idx;
                        inner.launch_selected();
                    }
                    Some(HitId::PowerLock) => {
                        inner.visible = false;
                        let _ = ShowWindow(hwnd, SW_HIDE);
                        inner.queue_action(StartAction::PowerLock);
                    }
                    Some(HitId::PowerSleep) => {
                        inner.visible = false;
                        let _ = ShowWindow(hwnd, SW_HIDE);
                        inner.queue_action(StartAction::PowerSleep);
                    }
                    Some(HitId::PowerStudio) => {
                        inner.visible = false;
                        let _ = ShowWindow(hwnd, SW_HIDE);
                        inner.queue_action(StartAction::OpenStudio);
                    }
                    None => {}
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub fn execute_launch_target(target: &str) {
    let t_w: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(t_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn system_lock() {
    unsafe {
        let _ = LockWorkStation();
    }
}

pub fn system_sleep() {
    unsafe {
        let _ = SetSuspendState(false, false, false);
    }
}

fn scan_start_menu_apps() -> Vec<SearchEntry> {
    let mut apps = Vec::new();
    let mut roots = Vec::new();
    if let Some(pd) = std::env::var_os("ProgramData") {
        roots.push(PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    for r in roots {
        walk_lnk(&r, 0, &mut apps, 400);
    }
    for (title, exe) in [
        ("Notepad", "notepad.exe"),
        ("Calculator", "calc.exe"),
        ("Command Prompt", "cmd.exe"),
        ("File Explorer", "explorer.exe"),
    ] {
        if !apps.iter().any(|a| a.title.eq_ignore_ascii_case(title)) {
            apps.push(SearchEntry {
                category: "app".to_string(),
                title: title.to_string(),
                subtitle: exe.to_string(),
                target: exe.to_string(),
            });
        }
    }
    apps.sort_by(|a, b| a.title.cmp(&b.title));
    apps
}

fn walk_lnk(dir: &Path, depth: u32, out: &mut Vec<SearchEntry>, cap: usize) {
    if depth > 3 || out.len() >= cap {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if out.len() >= cap {
            break;
        }
        let p = entry.path();
        if p.is_dir() {
            walk_lnk(&p, depth + 1, out, cap);
        } else if p
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("App")
                .to_string();
            if name.to_ascii_lowercase().contains("uninstall") {
                continue;
            }
            out.push(SearchEntry {
                category: "app".to_string(),
                title: name,
                subtitle: "Start Menu App".to_string(),
                target: p.to_string_lossy().to_string(),
            });
        }
    }
}

fn scan_quick_files() -> Vec<SearchEntry> {
    let mut files = Vec::new();
    let Some(home) = std::env::var_os("USERPROFILE") else {
        return files;
    };
    let h = PathBuf::from(home);
    for sub in ["Desktop", "Documents", "Downloads"] {
        walk_files(&h.join(sub), 0, &mut files, 150);
    }
    files
}

fn walk_files(dir: &Path, depth: u32, out: &mut Vec<SearchEntry>, cap: usize) {
    if depth > 2 || out.len() >= cap {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if out.len() >= cap {
            break;
        }
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            walk_files(&p, depth + 1, out, cap);
        } else if p.is_file() {
            out.push(SearchEntry {
                category: "file".to_string(),
                title: name,
                subtitle: dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("File")
                    .to_string(),
                target: p.to_string_lossy().to_string(),
            });
        }
    }
}

fn curated_settings() -> Vec<SearchEntry> {
    [
        ("Display Settings", "Windows Settings · Display", "ms-settings:display"),
        ("Sound Settings", "Windows Settings · Audio", "ms-settings:sound"),
        ("Bluetooth & Devices", "Windows Settings · Devices", "ms-settings:bluetooth"),
        ("Wi-Fi & Network", "Windows Settings · Network", "ms-settings:network-wifi"),
        ("Windows Update", "Windows Settings · Update", "ms-settings:windowsupdate"),
        ("Control Panel", "System Control Panel", "control.exe"),
        ("Task Manager", "Windows Task Manager", "taskmgr.exe"),
        ("Windows Terminal", "PowerShell / Command Shell", "wt.exe"),
        ("Device Manager", "Hardware Device Tree", "devmgmt.msc"),
    ]
    .into_iter()
    .map(|(t, sub, tgt)| SearchEntry {
        category: "setting".to_string(),
        title: t.to_string(),
        subtitle: sub.to_string(),
        target: tgt.to_string(),
    })
    .collect()
}

fn curated_drop_actions() -> Vec<SearchEntry> {
    [
        ("Pause / Resume Wallpaper", "Drop Engine", "drop:toggle_pause"),
        ("Next Wallpaper", "Drop Playlist", "drop:next_wallpaper"),
        ("Toggle Drop Island", "Drop Island", "drop:toggle_island"),
        ("Start / Stop Drop Beam", "Wi-Fi Bridge", "drop:toggle_beam"),
        ("Toggle Mic Mute", "Audio Controls", "drop:toggle_mic"),
        ("Open Drop Studio", "Drop Studio UI", "drop:open_studio"),
        ("Restore Windows Taskbar", "Fail-Safe Recovery", "drop:restore_taskbar"),
    ]
    .into_iter()
    .map(|(t, sub, tgt)| SearchEntry {
        category: "action".to_string(),
        title: t.to_string(),
        subtitle: sub.to_string(),
        target: tgt.to_string(),
    })
    .collect()
}

fn hex_c(hex: &str, a: f32) -> D2D1_COLOR_F {
    let s = hex.trim().trim_start_matches('#');
    let r = u8::from_str_radix(s.get(0..2).unwrap_or("FF"), 16).unwrap_or(255) as f32 / 255.0;
    let g = u8::from_str_radix(s.get(2..4).unwrap_or("FF"), 16).unwrap_or(255) as f32 / 255.0;
    let b = u8::from_str_radix(s.get(4..6).unwrap_or("FF"), 16).unwrap_or(255) as f32 / 255.0;
    D2D1_COLOR_F { r, g, b, a }
}

unsafe fn fill_rr(rt: &ID2D1RenderTarget, rect: D2D_RECT_F, r: f32, color: D2D1_COLOR_F) {
    if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: r,
            radiusY: r,
        };
        rt.FillRoundedRectangle(&rr, &br);
    }
}

unsafe fn draw_txt(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: D2D_RECT_F,
    family: &str,
    size: f32,
    weight: u32,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) {
    let fam_w: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
    let Ok(fmt) = dwrite.CreateTextFormat(
        PCWSTR(fam_w.as_ptr()),
        None,
        DWRITE_FONT_WEIGHT(weight as i32),
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        w!("en-US"),
    ) else {
        return;
    };
    let _ = fmt.SetTextAlignment(align);
    let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    let Ok(br) = rt.CreateSolidColorBrush(&color, None) else {
        return;
    };
    let utf16: Vec<u16> = text.encode_utf16().collect();
    rt.DrawText(
        &utf16,
        &fmt,
        &rect,
        &br,
        D2D1_DRAW_TEXT_OPTIONS_CLIP,
        DWRITE_MEASURING_MODE_NATURAL,
    );
}

unsafe fn commit_ulw(hwnd: HWND, w: u32, h: u32, pixels: &[u8]) {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let screen_dc = GetDC(None);
    let mem_dc = CreateCompatibleDC(screen_dc);
    let mut dib_bits: *mut c_void = std::ptr::null_mut();
    let Ok(hbmp) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut dib_bits, None, 0) else {
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        return;
    };
    if !dib_bits.is_null() {
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), dib_bits as *mut u8, pixels.len());
    }
    let old = SelectObject(mem_dc, hbmp);
    let mut rc = RECT::default();
    let _ = GetWindowRect(hwnd, &mut rc);
    let pt_dst = POINT { x: rc.left, y: rc.top };
    let size = SIZE {
        cx: w as i32,
        cy: h as i32,
    };
    let pt_src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let _ = UpdateLayeredWindow(
        hwnd,
        screen_dc,
        Some(&pt_dst),
        Some(&size),
        mem_dc,
        Some(&pt_src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
    let _ = SelectObject(mem_dc, old);
    let _ = DeleteObject(hbmp);
    let _ = DeleteDC(mem_dc);
    let _ = ReleaseDC(None, screen_dc);
}
