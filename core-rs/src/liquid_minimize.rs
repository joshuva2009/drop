use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
    SelectObject, SetStretchBltMode, StretchBlt, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HALFTONE, HDC, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, GetWindowRect,
    KillTimer, RegisterClassExW, SetTimer, SetWindowLongPtrW, ShowWindow, UpdateLayeredWindow,
    CREATESTRUCTW, GWLP_USERDATA, SW_MINIMIZE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_NCCREATE,
    WM_NCDESTROY, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const GENIE_CLASS: PCWSTR = w!("DropLiquidMinimizeOverlay");
const TIMER_GENIE: usize = 5501;
const TOTAL_FRAMES: u32 = 14;
static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

#[link(name = "user32")]
extern "system" {
    fn PrintWindow(hwnd: HWND, hdcblt: HDC, nflags: u32) -> BOOL;
}

struct GenieState {
    src_w: i32,
    src_h: i32,
    src_bgra: Vec<u8>,
    from_rect: RECT,
    to_rect: RECT,
    box_left: i32,
    box_top: i32,
    box_w: i32,
    box_h: i32,
    frame: u32,
    scratch: Vec<u8>,
}

/// Captures a snapshot of `target`, minimizes it natively, and plays a 220ms cubic
/// horizontal funnel ("genie") minimize animation straight into `dock_icon_rect`.
pub fn play_liquid_minimize(instance: HINSTANCE, target: HWND, dock_icon_rect: RECT) {
    if target.0.is_null() {
        return;
    }

    let mut rc = RECT::default();
    if unsafe { GetWindowRect(target, &mut rc) }.is_err() {
        unsafe {
            let _ = ShowWindow(target, SW_MINIMIZE);
        }
        return;
    }

    let win_w = (rc.right - rc.left).max(16);
    let win_h = (rc.bottom - rc.top).max(16);
    let Some((src_w, src_h, src_bgra)) = capture_scaled_window(target, win_w, win_h) else {
        unsafe {
            let _ = ShowWindow(target, SW_MINIMIZE);
        }
        return;
    };

    unsafe {
        let _ = ShowWindow(target, SW_MINIMIZE);
    }

    if !CLASS_REGISTERED.load(Ordering::Acquire) {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(genie_wnd_proc),
            hInstance: instance,
            lpszClassName: GENIE_CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassExW(&wc) } != 0 {
            CLASS_REGISTERED.store(true, Ordering::Release);
        }
    }

    let box_left = rc.left.min(dock_icon_rect.left);
    let box_top = rc.top.min(dock_icon_rect.top);
    let box_right = rc.right.max(dock_icon_rect.right);
    let box_bottom = rc.bottom.max(dock_icon_rect.bottom);
    let box_w = (box_right - box_left).clamp(16, 4096);
    let box_h = (box_bottom - box_top).clamp(16, 4096);

    let state = Box::new(GenieState {
        src_w,
        src_h,
        src_bgra,
        from_rect: rc,
        to_rect: dock_icon_rect,
        box_left,
        box_top,
        box_w,
        box_h,
        frame: 0,
        scratch: vec![0u8; (box_w * box_h * 4) as usize],
    });
    let ptr = Box::into_raw(state);

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            GENIE_CLASS,
            w!("DropGenie"),
            WS_POPUP,
            box_left,
            box_top,
            box_w,
            box_h,
            None,
            None,
            instance,
            Some(ptr as *const c_void),
        )
    };

    let Ok(hwnd) = hwnd else {
        unsafe {
            drop(Box::from_raw(ptr));
        }
        return;
    };

    unsafe {
        render_genie_frame(hwnd, &mut *ptr);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetTimer(hwnd, TIMER_GENIE, 16, None);
    }
}

fn capture_scaled_window(target: HWND, win_w: i32, win_h: i32) -> Option<(i32, i32, Vec<u8>)> {
    let scale = (360.0 / (win_w.max(win_h) as f32)).min(1.0);
    let sw = ((win_w as f32) * scale).round().max(16.0) as i32;
    let sh = ((win_h as f32) * scale).round().max(16.0) as i32;

    unsafe {
        let screen_dc = GetDC(None);
        let full_dc = CreateCompatibleDC(screen_dc);
        let scaled_dc = CreateCompatibleDC(screen_dc);

        let full_bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: win_w,
                biHeight: -win_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut full_bits: *mut c_void = std::ptr::null_mut();
        let Ok(full_bmp) = CreateDIBSection(screen_dc, &full_bmi, DIB_RGB_COLORS, &mut full_bits, None, 0) else {
            let _ = DeleteDC(full_dc);
            let _ = DeleteDC(scaled_dc);
            let _ = ReleaseDC(None, screen_dc);
            return None;
        };

        let scaled_bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: sw,
                biHeight: -sh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut scaled_bits: *mut c_void = std::ptr::null_mut();
        let Ok(scaled_bmp) =
            CreateDIBSection(screen_dc, &scaled_bmi, DIB_RGB_COLORS, &mut scaled_bits, None, 0)
        else {
            let _ = DeleteObject(full_bmp);
            let _ = DeleteDC(full_dc);
            let _ = DeleteDC(scaled_dc);
            let _ = ReleaseDC(None, screen_dc);
            return None;
        };

        let old_f = SelectObject(full_dc, full_bmp);
        let old_s = SelectObject(scaled_dc, scaled_bmp);

        // PW_RENDERFULLCONTENT = 2 captures GPU/DWM-composited windows cleanly
        let ok = PrintWindow(target, full_dc, 2).as_bool() || PrintWindow(target, full_dc, 0).as_bool();
        if ok {
            let _ = SetStretchBltMode(scaled_dc, HALFTONE);
            let _ = StretchBlt(
                scaled_dc, 0, 0, sw, sh, full_dc, 0, 0, win_w, win_h, SRCCOPY,
            );
        }

        let mut buf = vec![0u8; (sw * sh * 4) as usize];
        let mut final_ok = ok;
        if final_ok {
            let copied = GetDIBits(
                scaled_dc,
                scaled_bmp,
                0,
                sh as u32,
                Some(buf.as_mut_ptr() as *mut c_void),
                &mut { scaled_bmi },
                DIB_RGB_COLORS,
            );
            if copied == 0 {
                final_ok = false;
            } else {
                // Force opaque alpha for captured GDI frame
                for px in buf.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }
        }

        let _ = SelectObject(full_dc, old_f);
        let _ = SelectObject(scaled_dc, old_s);
        let _ = DeleteObject(full_bmp);
        let _ = DeleteObject(scaled_bmp);
        let _ = DeleteDC(full_dc);
        let _ = DeleteDC(scaled_dc);
        let _ = ReleaseDC(None, screen_dc);

        if final_ok {
            Some((sw, sh, buf))
        } else {
            None
        }
    }
}

unsafe fn render_genie_frame(hwnd: HWND, st: &mut GenieState) {
    let t = (st.frame as f32 / (TOTAL_FRAMES as f32)).clamp(0.0, 1.0);
    let ease = t * t * (3.0 - 2.0 * t);

    let from_cx = ((st.from_rect.left + st.from_rect.right) as f32) * 0.5 - (st.box_left as f32);
    let from_top = (st.from_rect.top - st.box_top) as f32;
    let from_bot = (st.from_rect.bottom - st.box_top) as f32;
    let from_w = (st.from_rect.right - st.from_rect.left).max(16) as f32;

    let to_cx = ((st.to_rect.left + st.to_rect.right) as f32) * 0.5 - (st.box_left as f32);
    let to_top = (st.to_rect.top - st.box_top) as f32;
    let to_bot = (st.to_rect.bottom - st.box_top) as f32;
    let to_w = (st.to_rect.right - st.to_rect.left).max(12) as f32;

    let cur_top = (from_top + (to_top - from_top) * ease * 0.85).round() as i32;
    let cur_bot = (from_bot + (to_bot - from_bot) * ease).round() as i32;
    let out_h = (cur_bot - cur_top).max(2);

    st.scratch.fill(0);
    let alpha_mul = ((1.0 - t * 0.55) * 255.0).round().clamp(30.0, 255.0) as u32;

    for row in cur_top.max(0)..cur_bot.min(st.box_h) {
        let v = ((row - cur_top) as f32 / (out_h as f32)).clamp(0.0, 1.0);
        // Genie curve: bottom pinches earlier and harder toward the dock icon
        let funnel = ease * (0.25 + 0.75 * v * v);
        let row_cx = from_cx + (to_cx - from_cx) * funnel;
        let row_w = (from_w + (to_w - from_w) * funnel).max(4.0);
        let left_x = ((row_cx - row_w * 0.5).round() as i32).max(0);
        let right_x = ((row_cx + row_w * 0.5).round() as i32).min(st.box_w);
        if right_x <= left_x {
            continue;
        }
        let span = (right_x - left_x) as f32;
        let sy = ((v * (st.src_h as f32 - 1.0)).round() as i32).clamp(0, st.src_h - 1);

        for x in left_x..right_x {
            let u = ((x - left_x) as f32) / span;
            let sx = ((u * (st.src_w as f32 - 1.0)).round() as i32).clamp(0, st.src_w - 1);
            let si = ((sy * st.src_w + sx) * 4) as usize;
            let di = ((row * st.box_w + x) * 4) as usize;
            let a = alpha_mul;
            st.scratch[di] = ((st.src_bgra[si] as u32 * a) / 255) as u8;
            st.scratch[di + 1] = ((st.src_bgra[si + 1] as u32 * a) / 255) as u8;
            st.scratch[di + 2] = ((st.src_bgra[si + 2] as u32 * a) / 255) as u8;
            st.scratch[di + 3] = a as u8;
        }
    }

    let screen_dc = GetDC(None);
    let mem_dc = CreateCompatibleDC(screen_dc);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: st.box_w,
            biHeight: -st.box_h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    if let Ok(bmp) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(st.scratch.as_ptr(), bits as *mut u8, st.scratch.len());
        }
        let old = SelectObject(mem_dc, bmp);
        let pt_dst = POINT {
            x: st.box_left,
            y: st.box_top,
        };
        let sz = SIZE {
            cx: st.box_w,
            cy: st.box_h,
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
            Some(&sz),
            mem_dc,
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
    }
    let _ = DeleteDC(mem_dc);
    let _ = ReleaseDC(None, screen_dc);
}

unsafe extern "system" fn genie_wnd_proc(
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
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GenieState;
    match msg {
        WM_TIMER => {
            if wparam.0 == TIMER_GENIE && !ptr.is_null() {
                let st = &mut *ptr;
                st.frame += 1;
                if st.frame >= TOTAL_FRAMES {
                    let _ = KillTimer(hwnd, TIMER_GENIE);
                    let _ = DestroyWindow(hwnd);
                } else {
                    render_genie_frame(hwnd, st);
                }
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if !ptr.is_null() {
                let _ = KillTimer(hwnd, TIMER_GENIE);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
