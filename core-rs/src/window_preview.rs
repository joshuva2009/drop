use crate::logging::log_warn;
use std::ffi::c_void;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmRegisterThumbnail, DwmSetWindowAttribute, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWMWCP_ROUND, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, RoundRect, SelectObject, SetBkMode, SetTextColor, DT_END_ELLIPSIS, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, FW_MEDIUM, HBRUSH, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW,
    IsIconic, IsWindow, LoadCursorW, PostMessageW, RegisterClassExW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, UnregisterClassW, ASFW_ANY, CREATESTRUCTW,
    GWLP_USERDATA, HWND_TOPMOST, IDC_HAND, SWP_NOACTIVATE, SW_HIDE, SW_RESTORE, SW_SHOWNOACTIVATE,
    WM_CLOSE, WM_LBUTTONUP, WM_MBUTTONUP, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WNDCLASSEXW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const PREVIEW_HOST_CLASS: PCWSTR = w!("DropWindowPreviewHost");

#[derive(Clone)]
pub struct PreviewSlot {
    pub target_hwnd: isize,
    pub title: String,
    pub card_rect: RECT,
    pub thumb_handle: isize,
}

struct PreviewHostData {
    slots: Vec<PreviewSlot>,
    #[allow(dead_code)]
    controller_hwnd: HWND,
}

pub struct WindowPreviewHost {
    instance: HINSTANCE,
    controller_hwnd: HWND,
    class_registered: bool,
    hwnd: HWND,
    data_ptr: *mut PreviewHostData,
    visible: bool,
}

impl WindowPreviewHost {
    pub fn new(instance: HINSTANCE, controller_hwnd: HWND) -> Self {
        Self {
            instance,
            controller_hwnd,
            class_registered: false,
            hwnd: HWND::default(),
            data_ptr: std::ptr::null_mut(),
            visible: false,
        }
    }

    fn ensure_window(&mut self) -> bool {
        if !self.hwnd.0.is_null() {
            return true;
        }
        if !self.class_registered {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(Self::wnd_proc),
                hInstance: self.instance,
                hCursor: unsafe { LoadCursorW(None, IDC_HAND).unwrap_or_default() },
                lpszClassName: PREVIEW_HOST_CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&wc) } == 0 {
                log_warn("WindowPreviewHost: RegisterClassExW failed");
                return false;
            }
            self.class_registered = true;
        }

        let boxed = Box::new(PreviewHostData {
            slots: Vec::new(),
            controller_hwnd: self.controller_hwnd,
        });
        let ptr = Box::into_raw(boxed);

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PREVIEW_HOST_CLASS,
                w!("DropWindowPreview"),
                WS_POPUP,
                0,
                0,
                180,
                118,
                None,
                None,
                self.instance,
                Some(ptr as *const c_void),
            )
        };

        let Ok(hwnd) = hwnd else {
            unsafe {
                drop(Box::from_raw(ptr));
            }
            return false;
        };

        unsafe {
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const c_void,
                std::mem::size_of_val(&corner) as u32,
            );
        }

        self.hwnd = hwnd;
        self.data_ptr = ptr;
        true
    }

    pub fn show_single(
        &mut self,
        target_hwnd: isize,
        title: &str,
        anchor_cx: i32,
        anchor_top: i32,
        mon_rect: RECT,
    ) {
        if target_hwnd == 0 || !unsafe { IsWindow(HWND(target_hwnd as *mut c_void)) }.as_bool() {
            self.hide();
            return;
        }
        if !self.ensure_window() {
            return;
        }
        self.clear_thumbnails();

        let w = 188;
        let h = 122;
        let x = (anchor_cx - w / 2).clamp(mon_rect.left + 8, mon_rect.right - w - 8);
        let y = (anchor_top - h - 10).max(mon_rect.top + 8);

        let dest_rc = RECT {
            left: 8,
            top: 26,
            right: w - 8,
            bottom: h - 8,
        };
        let th = register_thumb(self.hwnd, HWND(target_hwnd as *mut c_void), dest_rc);

        unsafe {
            (*self.data_ptr).slots = vec![PreviewSlot {
                target_hwnd,
                title: title.to_string(),
                card_rect: RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                },
                thumb_handle: th,
            }];
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        self.visible = true;
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, true);
        }
    }

    pub fn show_strip(
        &mut self,
        windows: &[(isize, String)],
        mon_rect: RECT,
        anchor_x: i32,
        anchor_top: i32,
    ) {
        let valid: Vec<(isize, String)> = windows
            .iter()
            .filter(|(h, _)| *h != 0 && unsafe { IsWindow(HWND(*h as *mut c_void)) }.as_bool())
            .take(5)
            .cloned()
            .collect();
        if valid.is_empty() {
            self.hide();
            return;
        }
        if !self.ensure_window() {
            return;
        }
        self.clear_thumbnails();

        let card_w = 164;
        let card_h = 108;
        let gap = 8;
        let pad = 10;
        let total_w = pad * 2 + (valid.len() as i32) * card_w + ((valid.len() as i32 - 1) * gap);
        let total_h = pad * 2 + card_h;
        let mw = mon_rect.right - mon_rect.left;
        let x = (mon_rect.left + (mw - total_w) / 2 + anchor_x)
            .clamp(mon_rect.left + 8, mon_rect.right - total_w - 8);
        let y = (mon_rect.top + anchor_top).max(mon_rect.top + 8);

        let mut slots = Vec::with_capacity(valid.len());
        for (idx, (thwnd, title)) in valid.into_iter().enumerate() {
            let cx = pad + (idx as i32) * (card_w + gap);
            let cy = pad;
            let thumb_rc = RECT {
                left: cx + 6,
                top: cy + 24,
                right: cx + card_w - 6,
                bottom: cy + card_h - 6,
            };
            let th = register_thumb(self.hwnd, HWND(thwnd as *mut c_void), thumb_rc);
            slots.push(PreviewSlot {
                target_hwnd: thwnd,
                title,
                card_rect: RECT {
                    left: cx,
                    top: cy,
                    right: cx + card_w,
                    bottom: cy + card_h,
                },
                thumb_handle: th,
            });
        }

        unsafe {
            (*self.data_ptr).slots = slots;
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, total_w, total_h, SWP_NOACTIVATE);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, true);
        }
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.clear_thumbnails();
        if self.visible && !self.hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        self.visible = false;
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    fn clear_thumbnails(&mut self) {
        if self.data_ptr.is_null() {
            return;
        }
        unsafe {
            for slot in (*self.data_ptr).slots.drain(..) {
                if slot.thumb_handle != 0 {
                    let _ = DwmUnregisterThumbnail(slot.thumb_handle);
                }
            }
        }
    }

    pub fn shutdown(&mut self) {
        self.hide();
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            self.hwnd = HWND::default();
            self.data_ptr = std::ptr::null_mut();
        }
        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(PREVIEW_HOST_CLASS, self.instance);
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

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PreviewHostData;
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let bg = CreateSolidBrush(COLORREF(0x0F0D0D));
                let _ = FillRect(hdc, &ps.rcPaint, bg);
                let _ = DeleteObject(bg);

                if !ptr.is_null() {
                    let card_br = CreateSolidBrush(COLORREF(0x181515));
                    let pen = CreatePen(PS_SOLID, 1, COLORREF(0x2E2A2A));
                    let old_br = SelectObject(hdc, card_br);
                    let old_pen = SelectObject(hdc, pen);
                    let font = CreateFontW(
                        13,
                        0,
                        0,
                        0,
                        FW_MEDIUM.0 as i32,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        w!("Segoe UI"),
                    );
                    let old_f = SelectObject(hdc, font);
                    let _ = SetBkMode(hdc, TRANSPARENT);
                    let _ = SetTextColor(hdc, COLORREF(0xF4F4F5));

                    for slot in &(*ptr).slots {
                        let c = slot.card_rect;
                        let _ = RoundRect(hdc, c.left, c.top, c.right, c.bottom, 12, 12);
                        let mut tr = RECT {
                            left: c.left + 8,
                            top: c.top + 4,
                            right: c.right - 8,
                            bottom: c.top + 22,
                        };
                        let mut tw: Vec<u16> = slot.title.encode_utf16().collect();
                        let _ = DrawTextW(
                            hdc,
                            &mut tw,
                            &mut tr,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }

                    SelectObject(hdc, old_f);
                    let _ = DeleteObject(font);
                    SelectObject(hdc, old_br);
                    SelectObject(hdc, old_pen);
                    let _ = DeleteObject(card_br);
                    let _ = DeleteObject(pen);
                }

                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                if !ptr.is_null() {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let target = (*ptr)
                        .slots
                        .iter()
                        .find(|s| {
                            x >= s.card_rect.left
                                && x <= s.card_rect.right
                                && y >= s.card_rect.top
                                && y <= s.card_rect.bottom
                        })
                        .map(|s| s.target_hwnd)
                        .unwrap_or(0);
                    if target != 0 {
                        let th = HWND(target as *mut c_void);
                        if msg == WM_MBUTTONUP {
                            let _ = PostMessageW(th, WM_CLOSE, WPARAM(0), LPARAM(0));
                        } else {
                            let _ = AllowSetForegroundWindow(ASFW_ANY);
                            if IsIconic(th).as_bool() {
                                let _ = ShowWindow(th, SW_RESTORE);
                            }
                            let _ = SetForegroundWindow(th);
                        }
                        for s in (*ptr).slots.drain(..) {
                            if s.thumb_handle != 0 {
                                let _ = DwmUnregisterThumbnail(s.thumb_handle);
                            }
                        }
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                }
                LRESULT(0)
            }
            WM_NCDESTROY => {
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    for s in (*ptr).slots.drain(..) {
                        if s.thumb_handle != 0 {
                            let _ = DwmUnregisterThumbnail(s.thumb_handle);
                        }
                    }
                    drop(Box::from_raw(ptr));
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

impl Drop for WindowPreviewHost {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn register_thumb(host: HWND, src: HWND, dest: RECT) -> isize {
    unsafe {
        let Ok(th) = DwmRegisterThumbnail(host, src) else {
            return 0;
        };
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
            rcDestination: dest,
            opacity: 255,
            fVisible: true.into(),
            ..Default::default()
        };
        if DwmUpdateThumbnailProperties(th, &props).is_err() {
            let _ = DwmUnregisterThumbnail(th);
            return 0;
        }
        th
    }
}

#[allow(dead_code)]
fn _brush_unused(_b: HBRUSH) {}
