use super::types::{HitRegion, SHADOW_PAD_L, SHADOW_PAD_T};
use std::ffi::c_void;
use windows::core::{w, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DCRenderTarget, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW, GetCursorPos,
    GetWindowLongPtrW, LoadCursorW, PostMessageW, RegisterClassExW, SendMessageW, SetCursor,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, UnregisterClassW, UpdateLayeredWindow,
    CREATESTRUCTW, CS_DBLCLKS, GWLP_HWNDPARENT, GWLP_USERDATA, HTCLIENT, HTTRANSPARENT,
    HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, IDC_HAND, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WINDOWPOS, WM_APP,
    WM_CAPTURECHANGED, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_RBUTTONUP, WM_SETCURSOR,
    WM_WINDOWPOSCHANGING, WNDCLASSEXW, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

pub const WIDGET_CLASS_NAME: PCWSTR = w!("DropWidgetWindow");

pub const WM_WIDGET_MOVED: u32 = WM_APP + 205;
pub const WM_WIDGET_RESIZED: u32 = WM_APP + 217;
pub const WM_WIDGET_CLICK: u32 = WM_APP + 260;
pub const WM_WIDGET_DBLCLICK: u32 = WM_APP + 261;
pub const WM_WIDGET_RCLICK: u32 = WM_APP + 262;
pub const WM_WIDGET_DRAG_BEGIN: u32 = WM_APP + 263;
pub const WM_WIDGET_DRAG_MOVE: u32 = WM_APP + 264;
pub const WM_WIDGET_DRAG_END: u32 = WM_APP + 265;
pub const WM_WIDGET_HOVER: u32 = WM_APP + 266;
pub const WM_WIDGET_SCROLL: u32 = WM_APP + 267;

pub fn progman_hwnd() -> Option<HWND> {
    unsafe {
        FindWindowW(w!("Progman"), None)
            .ok()
            .filter(|h| !h.0.is_null())
    }
}

pub fn register_widget_class(instance: HINSTANCE) -> bool {
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(widget_wnd_proc),
        hInstance: instance,
        lpszClassName: WIDGET_CLASS_NAME,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        ..Default::default()
    };
    unsafe { RegisterClassExW(&wc) != 0 }
}

pub fn unregister_widget_class(instance: HINSTANCE) {
    if !instance.0.is_null() {
        unsafe {
            let _ = UnregisterClassW(WIDGET_CLASS_NAME, instance);
        }
    }
}

pub struct WidgetWndUserData {
    pub controller_hwnd: HWND,
    pub locked: bool,
    pub peek_topmost: bool,
    pub scrollable: bool,
    pub dpi_scale: f32,
    pub scale: f32,
    pub card_w: f32,
    pub card_h: f32,
    pub hit_regions: Vec<HitRegion>,
    pub drag_pending: bool,
    pub drag_active: bool,
    pub drag_start_cursor: POINT,
    pub drag_start_win: POINT,
    pub tracking_leave: bool,
    pub hover_hand: bool,
}

pub struct WidgetBackingBuffer {
    mem_dc: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
    pub phys_w: i32,
    pub phys_h: i32,
}

impl WidgetBackingBuffer {
    pub fn new() -> Self {
        Self {
            mem_dc: HDC::default(),
            hbmp: HBITMAP::default(),
            old_obj: HGDIOBJ::default(),
            phys_w: 0,
            phys_h: 0,
        }
    }

    pub fn ensure(&mut self, phys_w: i32, phys_h: i32) -> bool {
        let pw = phys_w.max(8);
        let ph = phys_h.max(8);
        if self.phys_w == pw && self.phys_h == ph && !self.mem_dc.0.is_null() {
            return true;
        }
        self.release();
        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.0.is_null() {
                let _ = ReleaseDC(None, screen_dc);
                return false;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pw,
                    biHeight: -ph,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let ok = if let Ok(hbmp) =
                CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                self.old_obj = SelectObject(mem_dc, hbmp);
                self.mem_dc = mem_dc;
                self.hbmp = hbmp;
                self.phys_w = pw;
                self.phys_h = ph;
                true
            } else {
                let _ = DeleteDC(mem_dc);
                false
            };
            let _ = ReleaseDC(None, screen_dc);
            ok
        }
    }

    pub fn release(&mut self) {
        unsafe {
            if !self.mem_dc.0.is_null() {
                if !self.old_obj.0.is_null() {
                    let _ = SelectObject(self.mem_dc, self.old_obj);
                    self.old_obj = HGDIOBJ::default();
                }
                if !self.hbmp.0.is_null() {
                    let _ = DeleteObject(self.hbmp);
                    self.hbmp = HBITMAP::default();
                }
                let _ = DeleteDC(self.mem_dc);
                self.mem_dc = HDC::default();
            }
        }
        self.phys_w = 0;
        self.phys_h = 0;
    }

    pub fn paint_and_commit<F>(
        &mut self,
        hwnd: HWND,
        dc_rt: &ID2D1DCRenderTarget,
        phys_x: i32,
        phys_y: i32,
        phys_w: i32,
        phys_h: i32,
        dpi_scale: f32,
        draw_fn: F,
    ) -> bool
    where
        F: FnOnce(&ID2D1RenderTarget),
    {
        if hwnd.0.is_null() || !self.ensure(phys_w, phys_h) {
            return false;
        }
        let rect = RECT {
            left: 0,
            top: 0,
            right: self.phys_w,
            bottom: self.phys_h,
        };
        unsafe {
            if dc_rt.BindDC(self.mem_dc, &rect).is_err() {
                return false;
            }
            dc_rt.BeginDraw();
            dc_rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc_rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc_rt.SetTransform(&Matrix3x2 {
                M11: dpi_scale,
                M12: 0.0,
                M21: 0.0,
                M22: dpi_scale,
                M31: 0.0,
                M32: 0.0,
            });
            dc_rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            let rt_base: &ID2D1RenderTarget = dc_rt;
            draw_fn(rt_base);
            if dc_rt.EndDraw(None, None).is_err() {
                return false;
            }

            let screen_dc = GetDC(None);
            let pt_dst = POINT {
                x: phys_x,
                y: phys_y,
            };
            let size = SIZE {
                cx: self.phys_w,
                cy: self.phys_h,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ok = UpdateLayeredWindow(
                hwnd,
                screen_dc,
                Some(&pt_dst),
                Some(&size),
                self.mem_dc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .is_ok();
            let _ = ReleaseDC(None, screen_dc);
            let _ = DXGI_FORMAT_B8G8R8A8_UNORM;
            let _ = D2D1_ALPHA_MODE_PREMULTIPLIED;
            let _ = D2D1_PIXEL_FORMAT::default();
            ok
        }
    }
}

impl Drop for WidgetBackingBuffer {
    fn drop(&mut self) {
        self.release();
    }
}

pub fn create_widget_hwnd(
    instance: HINSTANCE,
    controller_hwnd: HWND,
    phys_x: i32,
    phys_y: i32,
    phys_w: i32,
    phys_h: i32,
    dpi_scale: f32,
    scale: f32,
    card_w: f32,
    card_h: f32,
    locked: bool,
    peek_topmost: bool,
    scrollable: bool,
) -> Result<HWND, String> {
    let ud = Box::new(WidgetWndUserData {
        controller_hwnd,
        locked,
        peek_topmost,
        scrollable,
        dpi_scale,
        scale,
        card_w,
        card_h,
        hit_regions: Vec::new(),
        drag_pending: false,
        drag_active: false,
        drag_start_cursor: POINT::default(),
        drag_start_win: POINT::default(),
        tracking_leave: false,
        hover_hand: false,
    });
    let ptr = Box::into_raw(ud);

    let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            WIDGET_CLASS_NAME,
            w!("DropWidget"),
            WS_POPUP | WS_CLIPSIBLINGS | WS_VISIBLE,
            phys_x,
            phys_y,
            phys_w,
            phys_h,
            None,
            None,
            instance,
            Some(ptr as *const c_void),
        )
    }
    .map_err(|e| {
        unsafe {
            drop(Box::from_raw(ptr));
        }
        format!("CreateWindowExW widget failed: {e}")
    })?;

    unsafe {
        if !peek_topmost {
            if let Some(owner) = progman_hwnd() {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner.0 as isize);
            }
        }
        let z_after = if peek_topmost { HWND_TOPMOST } else { HWND_BOTTOM };
        let _ = SetWindowPos(
            hwnd,
            z_after,
            phys_x,
            phys_y,
            phys_w,
            phys_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    Ok(hwnd)
}

pub fn update_hwnd_state(
    hwnd: HWND,
    locked: bool,
    peek_topmost: bool,
    visible: bool,
    scrollable: bool,
    dpi_scale: f32,
    scale: f32,
    card_w: f32,
    card_h: f32,
    hit_regions: Vec<HitRegion>,
) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WidgetWndUserData;
        if !ptr.is_null() {
            let ud = &mut *ptr;
            ud.locked = locked;
            ud.peek_topmost = peek_topmost;
            ud.scrollable = scrollable;
            ud.dpi_scale = dpi_scale;
            ud.scale = scale;
            ud.card_w = card_w;
            ud.card_h = card_h;
            ud.hit_regions = hit_regions;
        }
        if peek_topmost {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        } else {
            if let Some(owner) = progman_hwnd() {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner.0 as isize);
            }
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        let _ = ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}

pub fn destroy_widget_hwnd(hwnd: HWND) {
    if !hwnd.0.is_null() {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

fn screen_to_card_logical(hwnd: HWND, ud: &WidgetWndUserData, sx: i32, sy: i32) -> (f32, f32) {
    let mut rc = windows::Win32::Foundation::RECT::default();
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rc) };
    let lx = ((sx - rc.left) as f32 / ud.dpi_scale.max(1.0)) - SHADOW_PAD_L;
    let ly = ((sy - rc.top) as f32 / ud.dpi_scale.max(1.0)) - SHADOW_PAD_T;
    (lx, ly)
}

fn client_to_card_logical(ud: &WidgetWndUserData, lparam: LPARAM) -> (f32, f32) {
    let cx = (lparam.0 & 0xFFFF) as i16 as f32;
    let cy = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let lx = (cx / ud.dpi_scale.max(1.0)) - SHADOW_PAD_L;
    let ly = (cy / ud.dpi_scale.max(1.0)) - SHADOW_PAD_T;
    (lx, ly)
}

fn pack_coords(x: i32, y: i32) -> isize {
    let ux = (x as i16 as u16) as usize;
    let uy = (y as i16 as u16) as usize;
    ((uy << 16) | ux) as isize
}

unsafe extern "system" fn widget_wnd_proc(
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

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WidgetWndUserData;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ud = &mut *ptr;

    match msg {
        WM_WINDOWPOSCHANGING => {
            let wp = &mut *(lparam.0 as *mut WINDOWPOS);
            if !ud.peek_topmost && (wp.flags.0 & SWP_NOZORDER.0) == 0 {
                wp.hwndInsertAfter = HWND_BOTTOM;
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let (lx, ly) = screen_to_card_logical(hwnd, ud, sx, sy);
            let inside_card = lx >= 0.0 && lx <= ud.card_w && ly >= 0.0 && ly <= ud.card_h;
            let over_hit = ud.hit_regions.iter().any(|r| r.contains(lx, ly));
            if !inside_card && !over_hit {
                return LRESULT(HTTRANSPARENT as isize);
            }
            if ud.locked && !over_hit {
                return LRESULT(HTTRANSPARENT as isize);
            }
            LRESULT(HTCLIENT as isize)
        }
        WM_SETCURSOR => {
            let cur = LoadCursorW(None, if ud.hover_hand { IDC_HAND } else { IDC_ARROW }).unwrap_or_default();
            SetCursor(cur);
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            if !ud.tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                if TrackMouseEvent(&mut tme).is_ok() {
                    ud.tracking_leave = true;
                }
            }
            let (lx, ly) = client_to_card_logical(ud, lparam);
            if ud.drag_pending && !ud.locked {
                let mut cur = POINT::default();
                let _ = GetCursorPos(&mut cur);
                let dx = cur.x - ud.drag_start_cursor.x;
                let dy = cur.y - ud.drag_start_cursor.y;
                if !ud.drag_active && (dx.abs() >= 4 || dy.abs() >= 4) {
                    ud.drag_active = true;
                    if !ud.controller_hwnd.0.is_null() {
                        let _ = SendMessageW(
                            ud.controller_hwnd,
                            WM_WIDGET_DRAG_BEGIN,
                            WPARAM(hwnd.0 as usize),
                            LPARAM(pack_coords(ud.drag_start_win.x, ud.drag_start_win.y)),
                        );
                    }
                }
                if ud.drag_active && !ud.controller_hwnd.0.is_null() {
                    let nx = ud.drag_start_win.x + dx;
                    let ny = ud.drag_start_win.y + dy;
                    let _ = SendMessageW(
                        ud.controller_hwnd,
                        WM_WIDGET_DRAG_MOVE,
                        WPARAM(hwnd.0 as usize),
                        LPARAM(pack_coords(nx, ny)),
                    );
                }
                return LRESULT(0);
            }
            let hand = ud
                .hit_regions
                .iter()
                .find(|r| r.contains(lx, ly))
                .map(|r| r.cursor_hand)
                .unwrap_or(false);
            ud.hover_hand = hand;
            if !ud.controller_hwnd.0.is_null() {
                let _ = PostMessageW(
                    ud.controller_hwnd,
                    WM_WIDGET_HOVER,
                    WPARAM(hwnd.0 as usize),
                    LPARAM(pack_coords(lx.round() as i32, ly.round() as i32)),
                );
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            ud.tracking_leave = false;
            ud.hover_hand = false;
            if !ud.controller_hwnd.0.is_null() {
                let _ = PostMessageW(
                    ud.controller_hwnd,
                    WM_WIDGET_HOVER,
                    WPARAM(hwnd.0 as usize),
                    LPARAM(pack_coords(-9999, -9999)),
                );
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let mut cur = POINT::default();
            let _ = GetCursorPos(&mut cur);
            let mut rc = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rc);
            let (lx, ly) = client_to_card_logical(ud, lparam);
            let over_hit = ud.hit_regions.iter().any(|r| r.contains(lx, ly));
            ud.drag_active = false;
            ud.drag_pending = !ud.locked && !over_hit;
            ud.drag_start_cursor = cur;
            ud.drag_start_win = POINT {
                x: rc.left,
                y: rc.top,
            };
            SetCapture(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let was_dragging = ud.drag_active;
            ud.drag_pending = false;
            ud.drag_active = false;
            if GetCapture() == hwnd {
                let _ = ReleaseCapture();
            }
            if was_dragging {
                if !ud.controller_hwnd.0.is_null() {
                    let _ = SendMessageW(
                        ud.controller_hwnd,
                        WM_WIDGET_DRAG_END,
                        WPARAM(hwnd.0 as usize),
                        LPARAM(0),
                    );
                }
            } else {
                let (lx, ly) = client_to_card_logical(ud, lparam);
                if !ud.controller_hwnd.0.is_null() {
                    let _ = PostMessageW(
                        ud.controller_hwnd,
                        WM_WIDGET_CLICK,
                        WPARAM(hwnd.0 as usize),
                        LPARAM(pack_coords(lx.round() as i32, ly.round() as i32)),
                    );
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (lx, ly) = client_to_card_logical(ud, lparam);
            if !ud.controller_hwnd.0.is_null() {
                let _ = PostMessageW(
                    ud.controller_hwnd,
                    WM_WIDGET_DBLCLICK,
                    WPARAM(hwnd.0 as usize),
                    LPARAM(pack_coords(lx.round() as i32, ly.round() as i32)),
                );
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if ud.drag_active && !ud.controller_hwnd.0.is_null() {
                let _ = PostMessageW(
                    ud.controller_hwnd,
                    WM_WIDGET_DRAG_END,
                    WPARAM(hwnd.0 as usize),
                    LPARAM(0),
                );
            }
            ud.drag_pending = false;
            ud.drag_active = false;
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if !ud.controller_hwnd.0.is_null() {
                let mut cur = POINT::default();
                let _ = GetCursorPos(&mut cur);
                let _ = PostMessageW(
                    ud.controller_hwnd,
                    WM_WIDGET_RCLICK,
                    WPARAM(hwnd.0 as usize),
                    LPARAM(pack_coords(cur.x, cur.y)),
                );
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            if ud.scrollable && !ud.controller_hwnd.0.is_null() {
                let _ = PostMessageW(
                    ud.controller_hwnd,
                    WM_WIDGET_SCROLL,
                    WPARAM(hwnd.0 as usize),
                    LPARAM(delta as isize),
                );
                return LRESULT(0);
            }
            if !ud.locked {
                let steps = if delta > 0 { 1.0_f32 } else if delta < 0 { -1.0_f32 } else { 0.0 };
                if steps != 0.0 && !ud.controller_hwnd.0.is_null() {
                    let next = (((ud.scale + steps * 0.05) * 20.0).round() / 20.0).clamp(0.75, 1.50);
                    if (next - ud.scale).abs() > 0.001 {
                        ud.scale = next;
                        let packed = (next * 1000.0).round() as isize;
                        let _ = PostMessageW(
                            ud.controller_hwnd,
                            WM_WIDGET_RESIZED,
                            WPARAM(hwnd.0 as usize),
                            LPARAM(packed),
                        );
                    }
                }
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
