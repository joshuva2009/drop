use super::surface::draw_text;
use super::types::{
    WIDGET_GUTTER_LOGICAL, WIDGET_MARGIN_LOGICAL, WIDGET_TOP_ISLAND_CLEARANCE,
};
use std::ffi::c_void;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1StrokeStyle, D2D1_DASH_STYLE_DASH,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteFactory, DWRITE_TEXT_ALIGNMENT_CENTER};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, SetWindowPos,
    ShowWindow, UnregisterClassW, UpdateLayeredWindow, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, ULW_ALPHA, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const SNAP_GUIDE_CLASS: &windows::core::PCWSTR = &w!("DropWidgetSnapGuide");
const SNAP_THRESH: i32 = 8;

#[derive(Debug, Clone)]
pub struct LogicalRect {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone)]
pub struct GuideLine {
    pub vertical: bool,
    pub coord: f32,
    pub start: f32,
    pub end: f32,
    pub is_center: bool,
    pub badge: Option<(f32, f32, String)>,
}

#[derive(Debug, Clone)]
pub struct SnapResult {
    pub x: i32,
    pub y: i32,
    pub guides: Vec<GuideLine>,
}

pub fn compute_snap(
    moving_id: &str,
    raw_x: i32,
    raw_y: i32,
    w: i32,
    h: i32,
    work_w: i32,
    work_h: i32,
    is_primary: bool,
    siblings: &[LogicalRect],
    bypass_snap: bool,
) -> SnapResult {
    let top_margin = if is_primary {
        WIDGET_TOP_ISLAND_CLEARANCE
    } else {
        WIDGET_MARGIN_LOGICAL
    };
    let min_x = 0;
    let max_x = (work_w - w).max(0);
    let min_y = 0;
    let max_y = (work_h - h).max(0);

    if bypass_snap {
        return SnapResult {
            x: raw_x.clamp(min_x, max_x),
            y: raw_y.clamp(min_y, max_y),
            guides: Vec::new(),
        };
    }

    let mut best_dx: Option<(i32, GuideLine)> = None;
    let mut best_dy: Option<(i32, GuideLine)> = None;

    let mut consider_x = |cand_x: i32, guide: GuideLine| {
        let dist = (raw_x - cand_x).abs();
        if dist <= SNAP_THRESH {
            let replace = best_dx
                .as_ref()
                .map(|(cur_x, _)| dist < (raw_x - *cur_x).abs())
                .unwrap_or(true);
            if replace {
                best_dx = Some((cand_x, guide));
            }
        }
    };
    let mut consider_y = |cand_y: i32, guide: GuideLine| {
        let dist = (raw_y - cand_y).abs();
        if dist <= SNAP_THRESH {
            let replace = best_dy
                .as_ref()
                .map(|(cur_y, _)| dist < (raw_y - *cur_y).abs())
                .unwrap_or(true);
            if replace {
                best_dy = Some((cand_y, guide));
            }
        }
    };

    // Monitor edges & center
    consider_x(
        WIDGET_MARGIN_LOGICAL,
        GuideLine {
            vertical: true,
            coord: WIDGET_MARGIN_LOGICAL as f32,
            start: 0.0,
            end: work_h as f32,
            is_center: false,
            badge: None,
        },
    );
    consider_x(
        work_w - WIDGET_MARGIN_LOGICAL - w,
        GuideLine {
            vertical: true,
            coord: (work_w - WIDGET_MARGIN_LOGICAL) as f32,
            start: 0.0,
            end: work_h as f32,
            is_center: false,
            badge: None,
        },
    );
    consider_x(
        (work_w - w) / 2,
        GuideLine {
            vertical: true,
            coord: (work_w as f32) * 0.5,
            start: 0.0,
            end: work_h as f32,
            is_center: true,
            badge: None,
        },
    );

    consider_y(
        top_margin,
        GuideLine {
            vertical: false,
            coord: top_margin as f32,
            start: 0.0,
            end: work_w as f32,
            is_center: false,
            badge: None,
        },
    );
    consider_y(
        work_h - WIDGET_MARGIN_LOGICAL - h,
        GuideLine {
            vertical: false,
            coord: (work_h - WIDGET_MARGIN_LOGICAL) as f32,
            start: 0.0,
            end: work_w as f32,
            is_center: false,
            badge: None,
        },
    );
    consider_y(
        (work_h - h) / 2,
        GuideLine {
            vertical: false,
            coord: (work_h as f32) * 0.5,
            start: 0.0,
            end: work_w as f32,
            is_center: true,
            badge: None,
        },
    );

    // Sibling edges, centers & 16px Apple gutters
    for s in siblings {
        if s.id == moving_id {
            continue;
        }
        let min_y_span = raw_y.min(s.y) as f32;
        let max_y_span = (raw_y + h).max(s.y + s.h) as f32;
        let min_x_span = raw_x.min(s.x) as f32;
        let max_x_span = (raw_x + w).max(s.x + s.w) as f32;

        // Left-Left, Right-Right, Center-Center
        consider_x(
            s.x,
            GuideLine {
                vertical: true,
                coord: s.x as f32,
                start: min_y_span,
                end: max_y_span,
                is_center: false,
                badge: None,
            },
        );
        consider_x(
            s.x + s.w - w,
            GuideLine {
                vertical: true,
                coord: (s.x + s.w) as f32,
                start: min_y_span,
                end: max_y_span,
                is_center: false,
                badge: None,
            },
        );
        consider_x(
            s.x + (s.w - w) / 2,
            GuideLine {
                vertical: true,
                coord: s.x as f32 + (s.w as f32) * 0.5,
                start: min_y_span,
                end: max_y_span,
                is_center: false,
                badge: None,
            },
        );
        // 16px horizontal gutter
        let gap = WIDGET_GUTTER_LOGICAL;
        let overlap_y = (raw_y.max(s.y) + (raw_y + h).min(s.y + s.h)) as f32 * 0.5;
        consider_x(
            s.x + s.w + gap,
            GuideLine {
                vertical: true,
                coord: (s.x + s.w + gap) as f32,
                start: min_y_span,
                end: max_y_span,
                is_center: false,
                badge: Some((
                    (s.x + s.w) as f32 + gap as f32 * 0.5,
                    overlap_y,
                    "16px".to_string(),
                )),
            },
        );
        consider_x(
            s.x - gap - w,
            GuideLine {
                vertical: true,
                coord: (s.x - gap) as f32,
                start: min_y_span,
                end: max_y_span,
                is_center: false,
                badge: Some((
                    (s.x - gap) as f32 + gap as f32 * 0.5,
                    overlap_y,
                    "16px".to_string(),
                )),
            },
        );

        // Top-Top, Bottom-Bottom, Center-Center
        consider_y(
            s.y,
            GuideLine {
                vertical: false,
                coord: s.y as f32,
                start: min_x_span,
                end: max_x_span,
                is_center: false,
                badge: None,
            },
        );
        consider_y(
            s.y + s.h - h,
            GuideLine {
                vertical: false,
                coord: (s.y + s.h) as f32,
                start: min_x_span,
                end: max_x_span,
                is_center: false,
                badge: None,
            },
        );
        consider_y(
            s.y + (s.h - h) / 2,
            GuideLine {
                vertical: false,
                coord: s.y as f32 + (s.h as f32) * 0.5,
                start: min_x_span,
                end: max_x_span,
                is_center: false,
                badge: None,
            },
        );
        // 16px vertical gutter
        let overlap_x = (raw_x.max(s.x) + (raw_x + w).min(s.x + s.w)) as f32 * 0.5;
        consider_y(
            s.y + s.h + gap,
            GuideLine {
                vertical: false,
                coord: (s.y + s.h + gap) as f32,
                start: min_x_span,
                end: max_x_span,
                is_center: false,
                badge: Some((
                    overlap_x,
                    (s.y + s.h) as f32 + gap as f32 * 0.5,
                    "16px".to_string(),
                )),
            },
        );
        consider_y(
            s.y - gap - h,
            GuideLine {
                vertical: false,
                coord: (s.y - gap) as f32,
                start: min_x_span,
                end: max_x_span,
                is_center: false,
                badge: Some((
                    overlap_x,
                    (s.y - gap) as f32 + gap as f32 * 0.5,
                    "16px".to_string(),
                )),
            },
        );
    }

    let mut guides = Vec::new();
    let fx = match best_dx {
        Some((cx, g)) => {
            guides.push(g);
            cx
        }
        None => raw_x,
    };
    let fy = match best_dy {
        Some((cy, g)) => {
            guides.push(g);
            cy
        }
        None => raw_y,
    };

    SnapResult {
        x: fx.clamp(min_x, max_x),
        y: fy.clamp(min_y, max_y),
        guides,
    }
}

pub struct SnapGuideOverlay {
    instance: HINSTANCE,
    class_registered: bool,
    hwnd: HWND,
    work_rect: RECT,
    dpi_scale: f32,
    dc_rt: Option<ID2D1DCRenderTarget>,
    dashed_stroke: Option<ID2D1StrokeStyle>,
    mem_dc: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,
}

impl SnapGuideOverlay {
    pub fn new(instance: HINSTANCE) -> Self {
        Self {
            instance,
            class_registered: false,
            hwnd: HWND::default(),
            work_rect: RECT::default(),
            dpi_scale: 1.0,
            dc_rt: None,
            dashed_stroke: None,
            mem_dc: HDC::default(),
            hbmp: HBITMAP::default(),
            old_obj: HGDIOBJ::default(),
            buf_w: 0,
            buf_h: 0,
        }
    }

    pub fn begin(
        &mut self,
        d2d: &ID2D1Factory,
        work_rect: RECT,
        dpi_scale: f32,
    ) {
        self.work_rect = work_rect;
        self.dpi_scale = dpi_scale.max(1.0);
        let phys_w = (work_rect.right - work_rect.left).max(16);
        let phys_h = (work_rect.bottom - work_rect.top).max(16);

        unsafe {
            if !self.class_registered {
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(Self::wnd_proc),
                    hInstance: self.instance,
                    lpszClassName: *SNAP_GUIDE_CLASS,
                    ..Default::default()
                };
                if RegisterClassExW(&wc) != 0 {
                    self.class_registered = true;
                }
            }

            if self.hwnd.0.is_null() {
                if let Ok(hw) = CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    *SNAP_GUIDE_CLASS,
                    w!("DropSnapGuide"),
                    WS_POPUP,
                    work_rect.left,
                    work_rect.top,
                    phys_w,
                    phys_h,
                    None,
                    None,
                    self.instance,
                    None,
                ) {
                    self.hwnd = hw;
                }
            }

            if self.dc_rt.is_none() {
                let props = D2D1_RENDER_TARGET_PROPERTIES {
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
                self.dc_rt = d2d.CreateDCRenderTarget(&props).ok();
            }
            if self.dashed_stroke.is_none() {
                let sp = D2D1_STROKE_STYLE_PROPERTIES {
                    dashStyle: D2D1_DASH_STYLE_DASH,
                    ..Default::default()
                };
                self.dashed_stroke = d2d.CreateStrokeStyle(&sp, Some(&[4.0, 4.0])).ok();
            }
            self.ensure_buffer(phys_w, phys_h);
            if !self.hwnd.0.is_null() {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    work_rect.left,
                    work_rect.top,
                    phys_w,
                    phys_h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }

    pub fn draw_guides(&mut self, dwrite: &IDWriteFactory, guides: &[GuideLine]) {
        if self.hwnd.0.is_null() || self.mem_dc.0.is_null() {
            return;
        }
        let Some(ref rt) = self.dc_rt else {
            return;
        };
        let rect = RECT {
            left: 0,
            top: 0,
            right: self.buf_w,
            bottom: self.buf_h,
        };
        unsafe {
            if rt.BindDC(self.mem_dc, &rect).is_err() {
                return;
            }
            rt.BeginDraw();
            rt.SetTransform(&windows::Foundation::Numerics::Matrix3x2 {
                M11: self.dpi_scale,
                M12: 0.0,
                M21: 0.0,
                M22: self.dpi_scale,
                M31: 0.0,
                M32: 0.0,
            });
            rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let center_col = D2D1_COLOR_F {
                r: 10.0 / 255.0,
                g: 132.0 / 255.0,
                b: 1.0,
                a: 0.85,
            };
            let edge_col = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.65,
            };
            let pill_bg = D2D1_COLOR_F {
                r: 10.0 / 255.0,
                g: 132.0 / 255.0,
                b: 1.0,
                a: 0.92,
            };

            let c_br = rt.CreateSolidColorBrush(&center_col, None).ok();
            let e_br = rt.CreateSolidColorBrush(&edge_col, None).ok();
            let p_br = rt.CreateSolidColorBrush(&pill_bg, None).ok();

            for g in guides {
                let brush = if g.is_center { c_br.as_ref() } else { e_br.as_ref() };
                if let Some(br) = brush {
                    let (p0, p1) = if g.vertical {
                        (
                            D2D_POINT_2F { x: g.coord, y: g.start },
                            D2D_POINT_2F { x: g.coord, y: g.end },
                        )
                    } else {
                        (
                            D2D_POINT_2F { x: g.start, y: g.coord },
                            D2D_POINT_2F { x: g.end, y: g.coord },
                        )
                    };
                    let st = if g.is_center { None } else { self.dashed_stroke.as_ref() };
                    rt.DrawLine(p0, p1, br, 1.0, st);
                }
                if let (Some((bx, by, label)), Some(pb)) = (&g.badge, &p_br) {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: bx - 18.0,
                            top: by - 9.0,
                            right: bx + 18.0,
                            bottom: by + 9.0,
                        },
                        radiusX: 6.0,
                        radiusY: 6.0,
                    };
                    rt.FillRoundedRectangle(&rr, pb);
                    let rt_base: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = rt;
                    draw_text(
                        dwrite,
                        rt_base,
                        label,
                        rr.rect,
                        10.0,
                        600,
                        D2D1_COLOR_F {
                            r: 1.0,
                            g: 1.0,
                            b: 1.0,
                            a: 1.0,
                        },
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        true,
                        true,
                        false,
                        None,
                        false,
                    );
                }
            }
            let _ = rt.EndDraw(None, None);

            let screen_dc = GetDC(None);
            let pt_dst = POINT {
                x: self.work_rect.left,
                y: self.work_rect.top,
            };
            let size = SIZE {
                cx: self.buf_w,
                cy: self.buf_h,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                screen_dc,
                Some(&pt_dst),
                Some(&size),
                self.mem_dc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            let _ = ReleaseDC(None, screen_dc);
        }
    }

    pub fn end(&mut self) {
        unsafe {
            if !self.hwnd.0.is_null() {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                let _ = DestroyWindow(self.hwnd);
                self.hwnd = HWND::default();
            }
            self.release_buffer();
            self.dc_rt = None;
            self.dashed_stroke = None;
        }
    }

    pub fn shutdown(&mut self) {
        self.end();
        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(*SNAP_GUIDE_CLASS, self.instance);
            }
            self.class_registered = false;
        }
    }

    unsafe fn ensure_buffer(&mut self, w: i32, h: i32) {
        if self.buf_w == w && self.buf_h == h && !self.mem_dc.0.is_null() {
            return;
        }
        self.release_buffer();
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        if let Ok(hbmp) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            self.old_obj = SelectObject(mem_dc, hbmp);
            self.mem_dc = mem_dc;
            self.hbmp = hbmp;
            self.buf_w = w;
            self.buf_h = h;
        } else {
            let _ = DeleteDC(mem_dc);
        }
        let _ = ReleaseDC(None, screen_dc);
    }

    unsafe fn release_buffer(&mut self) {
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
        self.buf_w = 0;
        self.buf_h = 0;
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
