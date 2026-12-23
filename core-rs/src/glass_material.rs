use std::time::{Duration, Instant};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_BORDER_MODE_HARD, D2D1_COLOR_F,
    D2D1_COMPOSITE_MODE_PLUS, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1ColorMatrix, CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation, CLSID_D2D1Turbulence,
    ID2D1Bitmap, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Effect, ID2D1Factory, ID2D1Geometry,
    ID2D1Image, ID2D1PathGeometry, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES,
    D2D1_BITMAP_PROPERTIES1, D2D1_COLORMATRIX_PROP_COLOR_MATRIX, D2D1_EXTEND_MODE_CLAMP,
    D2D1_GAMMA_2_2, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_COMBINE_MODE_EXCLUDE, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_LAYER_PARAMETERS1,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT,
    D2D1_PROPERTY_TYPE_MATRIX_5X4, D2D1_PROPERTY_TYPE_UINT32, D2D1_PROPERTY_TYPE_VECTOR2,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_SATURATION_PROP_SATURATION,
    D2D1_TURBULENCE_PROP_BASE_FREQUENCY, D2D1_TURBULENCE_PROP_NUM_OCTAVES,
    D2D1_TURBULENCE_PROP_SIZE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};


fn mx_scale(sx: f32, sy: f32) -> Matrix3x2 {
    Matrix3x2 {
        M11: sx,
        M12: 0.0,
        M21: 0.0,
        M22: sy,
        M31: 0.0,
        M32: 0.0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SurfaceKind {
    LiquidGlass,
    ClearGlass,
    TexturedGlass,
    Acrylic,
    Aero,
    Clear,
    Obsidian,
}

pub fn parse_surface(theme: &str) -> SurfaceKind {
    match theme {
        "liquid_glass" | "glass" => SurfaceKind::LiquidGlass,
        "clear_glass" => SurfaceKind::ClearGlass,
        "textured_glass" => SurfaceKind::TexturedGlass,
        "acrylic" => SurfaceKind::Acrylic,
        "aero" => SurfaceKind::Aero,
        "clear" => SurfaceKind::Clear,
        _ => SurfaceKind::Obsidian,
    }
}

pub fn is_glass_surface(theme: &str) -> bool {
    matches!(
        theme,
        "liquid_glass" | "clear_glass" | "textured_glass" | "glass" | "acrylic" | "aero" | "clear"
    )
}

pub fn sync_capture_affinity(hwnd: HWND, exclude: bool, tracked: &mut bool) {
    if hwnd.0.is_null() || *tracked == exclude {
        return;
    }
    unsafe {
        let affinity = if exclude {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        if SetWindowDisplayAffinity(hwnd, affinity).is_ok() {
            *tracked = exclude;
        }
    }
}

pub fn build_g2_squircle(
    factory: &ID2D1Factory,
    rect: D2D_RECT_F,
    radius: f32,
) -> Option<ID2D1PathGeometry> {
    let w = (rect.right - rect.left).max(1.0);
    let h = (rect.bottom - rect.top).max(1.0);
    let r = radius.clamp(1.0, w.min(h) * 0.5);
    // Apple G2 continuous squircle extension (~1.28 * r)
    let e = (r * 1.28).min(w * 0.5).min(h * 0.5);
    let c = r * 0.36;
    unsafe {
        let path = factory.CreatePathGeometry().ok()?;
        let sink = path.Open().ok()?;
        let l = rect.left;
        let t = rect.top;
        let r_x = rect.right;
        let b = rect.bottom;

        sink.BeginFigure(D2D_POINT_2F { x: l + e, y: t }, D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(D2D_POINT_2F { x: r_x - e, y: t });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: D2D_POINT_2F { x: r_x - c, y: t },
            point2: D2D_POINT_2F { x: r_x, y: t + c },
            point3: D2D_POINT_2F { x: r_x, y: t + e },
        });
        sink.AddLine(D2D_POINT_2F { x: r_x, y: b - e });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: D2D_POINT_2F { x: r_x, y: b - c },
            point2: D2D_POINT_2F { x: r_x - c, y: b },
            point3: D2D_POINT_2F { x: r_x - e, y: b },
        });
        sink.AddLine(D2D_POINT_2F { x: l + e, y: b });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: D2D_POINT_2F { x: l + c, y: b },
            point2: D2D_POINT_2F { x: l, y: b - c },
            point3: D2D_POINT_2F { x: l, y: b - e },
        });
        sink.AddLine(D2D_POINT_2F { x: l, y: t + e });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: D2D_POINT_2F { x: l, y: t + c },
            point2: D2D_POINT_2F { x: l + c, y: t },
            point3: D2D_POINT_2F { x: l + e, y: t },
        });
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = sink.Close();
        Some(path)
    }
}

pub fn build_bevel_ring(
    factory: &ID2D1Factory,
    outer: &ID2D1Geometry,
    rect: D2D_RECT_F,
    radius: f32,
    bevel_thickness: f32,
) -> Option<ID2D1PathGeometry> {
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w <= bevel_thickness * 2.5 || h <= bevel_thickness * 2.5 {
        return None;
    }
    let inner_rect = D2D_RECT_F {
        left: rect.left + bevel_thickness,
        top: rect.top + bevel_thickness,
        right: rect.right - bevel_thickness,
        bottom: rect.bottom - bevel_thickness,
    };
    let inner_r = (radius - bevel_thickness).max(2.0);
    let inner_path = build_g2_squircle(factory, inner_rect, inner_r)?;
    let inner_geo: ID2D1Geometry = inner_path.into();
    unsafe {
        let combined = factory.CreatePathGeometry().ok()?;
        let sink = combined.Open().ok()?;
        let ok = outer
            .CombineWithGeometry(&inner_geo, D2D1_COMBINE_MODE_EXCLUDE, None, 0.25, &sink)
            .is_ok();
        let _ = sink.Close();
        if ok {
            Some(combined)
        } else {
            None
        }
    }
}

pub struct BackdropCache {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub screen_rect: (i32, i32, i32, i32),
    pub avg_luminance: f32,
    last_capture: Option<Instant>,
    gpu_bmp: Option<ID2D1Bitmap1>,
    gpu_size: (u32, u32),
    gpu_dirty: bool,
}

impl Default for BackdropCache {
    fn default() -> Self {
        Self::new()
    }
}

impl BackdropCache {
    pub fn new() -> Self {
        Self {
            pixels: Vec::new(),
            width: 0,
            height: 0,
            screen_rect: (0, 0, 0, 0),
            avg_luminance: 0.15,
            last_capture: None,
            gpu_bmp: None,
            gpu_size: (0, 0),
            gpu_dirty: false,
        }
    }

    pub fn clear(&mut self) {
        self.pixels.clear();
        self.pixels.shrink_to_fit();
        self.width = 0;
        self.height = 0;
        self.screen_rect = (0, 0, 0, 0);
        self.avg_luminance = 0.15;
        self.last_capture = None;
        self.gpu_bmp = None;
        self.gpu_size = (0, 0);
        self.gpu_dirty = false;
    }

    #[allow(dead_code)]
    pub fn release_gpu_only(&mut self) {
        self.gpu_bmp = None;
        self.gpu_size = (0, 0);
        self.gpu_dirty = !self.pixels.is_empty();
    }

    pub fn maybe_capture(
        &mut self,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        animating: bool,
        interactive: bool,
    ) -> bool {
        if sw <= 2 || sh <= 2 {
            return false;
        }
        let min_interval = if animating {
            Duration::from_millis(50) // <= 20 Hz while animating
        } else if interactive {
            Duration::from_millis(1500) // every 1.5s while hovered / expanded
        } else {
            Duration::from_millis(4000)
        };
        let rect = (sx, sy, sw, sh);
        let rect_changed = self.screen_rect != rect;
        if !rect_changed {
            if let Some(prev) = self.last_capture {
                if prev.elapsed() < min_interval {
                    return false;
                }
            }
        }

        let w = sw as u32;
        let h = sh as u32;
        let byte_len = (w as usize) * (h as usize) * 4;
        unsafe {
            let screen_dc = GetDC(None);
            if screen_dc.0.is_null() {
                return false;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.0.is_null() {
                let _ = ReleaseDC(None, screen_dc);
                return false;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: sw,
                    biHeight: -sh, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let Ok(hbmp) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return false;
            };
            if bits.is_null() {
                let _ = DeleteObject(hbmp);
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return false;
            }
            let old = SelectObject(mem_dc, hbmp);
            let copied = BitBlt(mem_dc, 0, 0, sw, sh, screen_dc, sx, sy, SRCCOPY).is_ok();
            if copied {
                self.pixels.resize(byte_len, 255);
                let src_slice = std::slice::from_raw_parts(bits as *const u8, byte_len);
                self.pixels.copy_from_slice(src_slice);
                for px in self.pixels.chunks_exact_mut(4) {
                    px[3] = 255;
                }
                // Sample average Rec.709 perceived luminance (step 16px) for adaptive glass contrast
                let mut lum_sum = 0.0f64;
                let mut lum_cnt = 0u64;
                for px in self.pixels.chunks_exact(4).step_by(16) {
                    let b = px[0] as f64;
                    let g = px[1] as f64;
                    let r = px[2] as f64;
                    lum_sum += (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
                    lum_cnt += 1;
                }
                self.avg_luminance = if lum_cnt > 0 {
                    (lum_sum / lum_cnt as f64).clamp(0.0, 1.0) as f32
                } else {
                    0.15
                };
                self.width = w;
                self.height = h;
                self.screen_rect = rect;
                self.last_capture = Some(Instant::now());
                self.gpu_dirty = true;
            }
            let _ = SelectObject(mem_dc, old);
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            copied
        }
    }

    pub unsafe fn ensure_gpu_bitmap(&mut self, dc: &ID2D1DeviceContext) -> Option<ID2D1Bitmap1> {
        if self.pixels.is_empty() || self.width == 0 || self.height == 0 {
            return None;
        }
        let need_create = self.gpu_bmp.is_none() || self.gpu_size != (self.width, self.height);
        if need_create {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bmp = dc
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: self.width,
                        height: self.height,
                    },
                    Some(self.pixels.as_ptr() as *const std::ffi::c_void),
                    self.width * 4,
                    &props,
                )
                .ok()?;
            self.gpu_bmp = Some(bmp);
            self.gpu_size = (self.width, self.height);
            self.gpu_dirty = false;
        } else if self.gpu_dirty {
            if let Some(ref bmp) = self.gpu_bmp {
                let _ = bmp.CopyFromMemory(
                    None,
                    self.pixels.as_ptr() as *const std::ffi::c_void,
                    self.width * 4,
                );
            }
            self.gpu_dirty = false;
        }
        self.gpu_bmp.clone()
    }

    pub unsafe fn build_soft_blurred_bitmap(
        &self,
        rt: &ID2D1RenderTarget,
        downsample: u32,
        blur_passes: usize,
    ) -> Option<ID2D1Bitmap> {
        if self.pixels.is_empty() || self.width < 4 || self.height < 4 {
            return None;
        }
        let step = downsample.max(1);
        let dw = (self.width / step).max(2);
        let dh = (self.height / step).max(2);
        let mut buf = vec![0u8; (dw as usize) * (dh as usize) * 4];
        for y in 0..dh {
            let sy = (y * step).min(self.height - 1);
            for x in 0..dw {
                let sx = (x * step).min(self.width - 1);
                let si = ((sy * self.width + sx) * 4) as usize;
                let di = ((y * dw + x) * 4) as usize;
                buf[di] = self.pixels[si];
                buf[di + 1] = self.pixels[si + 1];
                buf[di + 2] = self.pixels[si + 2];
                buf[di + 3] = 255;
            }
        }
        let mut tmp = vec![0u8; buf.len()];
        let w = dw as i32;
        let h = dh as i32;
        for _ in 0..blur_passes {
            // Horizontal 3-tap box blur
            for y in 0..h {
                for x in 0..w {
                    let x0 = (x - 1).max(0);
                    let x2 = (x + 1).min(w - 1);
                    let i0 = ((y * w + x0) * 4) as usize;
                    let i1 = ((y * w + x) * 4) as usize;
                    let i2 = ((y * w + x2) * 4) as usize;
                    tmp[i1] = ((buf[i0] as u16 + buf[i1] as u16 * 2 + buf[i2] as u16) >> 2) as u8;
                    tmp[i1 + 1] =
                        ((buf[i0 + 1] as u16 + buf[i1 + 1] as u16 * 2 + buf[i2 + 1] as u16) >> 2)
                            as u8;
                    tmp[i1 + 2] =
                        ((buf[i0 + 2] as u16 + buf[i1 + 2] as u16 * 2 + buf[i2 + 2] as u16) >> 2)
                            as u8;
                    tmp[i1 + 3] = 255;
                }
            }
            // Vertical 3-tap box blur
            for y in 0..h {
                let y0 = (y - 1).max(0);
                let y2 = (y + 1).min(h - 1);
                for x in 0..w {
                    let i0 = ((y0 * w + x) * 4) as usize;
                    let i1 = ((y * w + x) * 4) as usize;
                    let i2 = ((y2 * w + x) * 4) as usize;
                    buf[i1] = ((tmp[i0] as u16 + tmp[i1] as u16 * 2 + tmp[i2] as u16) >> 2) as u8;
                    buf[i1 + 1] =
                        ((tmp[i0 + 1] as u16 + tmp[i1 + 1] as u16 * 2 + tmp[i2 + 1] as u16) >> 2)
                            as u8;
                    buf[i1 + 2] =
                        ((tmp[i0 + 2] as u16 + tmp[i1 + 2] as u16 * 2 + tmp[i2 + 2] as u16) >> 2)
                            as u8;
                    buf[i1 + 3] = 255;
                }
            }
        }
        let bp = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        rt.CreateBitmap(
            D2D_SIZE_U {
                width: dw,
                height: dh,
            },
            Some(buf.as_ptr() as *const std::ffi::c_void),
            dw * 4,
            &bp,
        )
        .ok()
    }
}

pub struct GlassEffects {
    blur_center: std::cell::RefCell<Option<ID2D1Effect>>,
    saturation: std::cell::RefCell<Option<ID2D1Effect>>,
    color_r: std::cell::RefCell<Option<ID2D1Effect>>,
    color_b: std::cell::RefCell<Option<ID2D1Effect>>,
    blur_rim: std::cell::RefCell<Option<ID2D1Effect>>,
    turbulence: std::cell::RefCell<Option<ID2D1Effect>>,
    grain_bmp: Option<ID2D1Bitmap1>,
}

fn mat_bytes(m: &[f32; 20]) -> [u8; 80] {
    let mut out = [0u8; 80];
    for (idx, val) in m.iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&val.to_ne_bytes());
    }
    out
}

impl GlassEffects {
    pub fn new() -> Self {
        // Strictly lazy: 0 GPU shader effect allocations until a glass surface actually renders.
        Self {
            blur_center: std::cell::RefCell::new(None),
            saturation: std::cell::RefCell::new(None),
            color_r: std::cell::RefCell::new(None),
            color_b: std::cell::RefCell::new(None),
            blur_rim: std::cell::RefCell::new(None),
            turbulence: std::cell::RefCell::new(None),
            grain_bmp: None,
        }
    }

    pub fn release_all(&mut self) {
        *self.blur_center.borrow_mut() = None;
        *self.saturation.borrow_mut() = None;
        *self.color_r.borrow_mut() = None;
        *self.color_b.borrow_mut() = None;
        *self.blur_rim.borrow_mut() = None;
        *self.turbulence.borrow_mut() = None;
        self.grain_bmp = None;
    }

    pub fn release_unused(&mut self, active: SurfaceKind) {
        if active == SurfaceKind::Obsidian {
            self.release_all();
            return;
        }
        if active != SurfaceKind::LiquidGlass {
            *self.color_r.borrow_mut() = None;
            *self.color_b.borrow_mut() = None;
            *self.blur_rim.borrow_mut() = None;
        }
        if active != SurfaceKind::TexturedGlass {
            *self.turbulence.borrow_mut() = None;
            self.grain_bmp = None;
        }
    }

    unsafe fn ensure_blur_center(&self, dc: &ID2D1DeviceContext) -> Option<ID2D1Effect> {
        let mut slot = self.blur_center.borrow_mut();
        if slot.is_none() {
            if let Ok(b) = dc.CreateEffect(&CLSID_D2D1GaussianBlur) {
                let bm: u32 = D2D1_BORDER_MODE_HARD.0 as u32;
                let _ = b.SetValue(
                    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                    D2D1_PROPERTY_TYPE_ENUM,
                    &bm.to_ne_bytes(),
                );
                *slot = Some(b);
            }
        }
        slot.clone()
    }

    unsafe fn ensure_saturation(&self, dc: &ID2D1DeviceContext) -> Option<ID2D1Effect> {
        let mut slot = self.saturation.borrow_mut();
        if slot.is_none() {
            *slot = dc.CreateEffect(&CLSID_D2D1Saturation).ok();
        }
        slot.clone()
    }

    unsafe fn ensure_prism_effects(
        &self,
        dc: &ID2D1DeviceContext,
    ) -> Option<(ID2D1Effect, ID2D1Effect, ID2D1Effect)> {
        let mut r_slot = self.color_r.borrow_mut();
        if r_slot.is_none() {
            if let Ok(cr) = dc.CreateEffect(&CLSID_D2D1ColorMatrix) {
                let m: [f32; 20] = [
                    0.42, 0.14, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                    0.22, 0.0, 0.0, 0.0, 0.0,
                ];
                let bytes = mat_bytes(&m);
                let _ = cr.SetValue(
                    D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32,
                    D2D1_PROPERTY_TYPE_MATRIX_5X4,
                    &bytes,
                );
                *r_slot = Some(cr);
            }
        }
        let mut b_slot = self.color_b.borrow_mut();
        if b_slot.is_none() {
            if let Ok(cb) = dc.CreateEffect(&CLSID_D2D1ColorMatrix) {
                let m: [f32; 20] = [
                    0.0, 0.0, 0.0, 0.0, 0.0, 0.16, 0.08, 0.0, 0.0, 0.12, 0.48, 0.0, 0.0, 0.0, 0.0,
                    0.22, 0.0, 0.0, 0.0, 0.0,
                ];
                let bytes = mat_bytes(&m);
                let _ = cb.SetValue(
                    D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32,
                    D2D1_PROPERTY_TYPE_MATRIX_5X4,
                    &bytes,
                );
                *b_slot = Some(cb);
            }
        }
        let mut rim_slot = self.blur_rim.borrow_mut();
        if rim_slot.is_none() {
            if let Ok(b) = dc.CreateEffect(&CLSID_D2D1GaussianBlur) {
                let bm: u32 = D2D1_BORDER_MODE_HARD.0 as u32;
                let _ = b.SetValue(
                    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                    D2D1_PROPERTY_TYPE_ENUM,
                    &bm.to_ne_bytes(),
                );
                let sd: f32 = 2.0;
                let _ = b.SetValue(
                    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                    D2D1_PROPERTY_TYPE_FLOAT,
                    &sd.to_ne_bytes(),
                );
                *rim_slot = Some(b);
            }
        }
        Some((r_slot.clone()?, b_slot.clone()?, rim_slot.clone()?))
    }

    pub unsafe fn prepare_grain_offscreen(&mut self, dc: &ID2D1DeviceContext) {
        if self.grain_bmp.is_some() {
            return;
        }
        let tb = {
            let mut slot = self.turbulence.borrow_mut();
            if slot.is_none() {
                if let Ok(t) = dc.CreateEffect(&CLSID_D2D1Turbulence) {
                    let mut bf = [0u8; 8];
                    bf[0..4].copy_from_slice(&0.72f32.to_ne_bytes());
                    bf[4..8].copy_from_slice(&0.72f32.to_ne_bytes());
                    let _ = t.SetValue(
                        D2D1_TURBULENCE_PROP_BASE_FREQUENCY.0 as u32,
                        D2D1_PROPERTY_TYPE_VECTOR2,
                        &bf,
                    );
                    let oct: u32 = 2;
                    let _ = t.SetValue(
                        D2D1_TURBULENCE_PROP_NUM_OCTAVES.0 as u32,
                        D2D1_PROPERTY_TYPE_UINT32,
                        &oct.to_ne_bytes(),
                    );
                    let mut sz = [0u8; 8];
                    sz[0..4].copy_from_slice(&256.0f32.to_ne_bytes());
                    sz[4..8].copy_from_slice(&256.0f32.to_ne_bytes());
                    let _ = t.SetValue(
                        D2D1_TURBULENCE_PROP_SIZE.0 as u32,
                        D2D1_PROPERTY_TYPE_VECTOR2,
                        &sz,
                    );
                    *slot = Some(t);
                }
            }
            slot.clone()
        };
        let Some(tb) = tb else {
            return;
        };
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let Ok(bmp) = dc.CreateBitmap(D2D_SIZE_U { width: 256, height: 256 }, None, 0, &props)
        else {
            return;
        };
        dc.SetTarget(&bmp);
        dc.SetDpi(96.0, 96.0);
        dc.BeginDraw();
        dc.SetTransform(&Matrix3x2::identity());
        dc.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));
        if let Ok(out) = tb.GetOutput() {
            let lp = D2D1_LAYER_PARAMETERS1 {
                contentBounds: D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: 256.0,
                    bottom: 256.0,
                },
                geometricMask: std::mem::ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 0.05,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            let _ = dc.PushLayer(&lp, None);
            dc.DrawImage(
                &out,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            dc.PopLayer();
        }
        let ok = dc.EndDraw(None, None).is_ok();
        dc.SetTarget(None);
        if ok {
            self.grain_bmp = Some(bmp);
            // Drop turbulence shader once static 256x256 grain texture is baked.
            *self.turbulence.borrow_mut() = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw_gpu_surface(
        &self,
        dc: &ID2D1DeviceContext,
        rt: &ID2D1RenderTarget,
        d2d_factory: &ID2D1Factory,
        kind: SurfaceKind,
        card_rect: D2D_RECT_F,
        corner_r: f32,
        clip_geo: &ID2D1Geometry,
        scale: f32,
        backdrop_bmp: Option<&ID2D1Bitmap1>,
        backdrop_screen_rect: (i32, i32, i32, i32),
        backdrop_luminance: f32,
        card_screen_x: f32,
        card_screen_y: f32,
        cursor_local: Option<(f32, f32)>,
        solid_fill: D2D1_COLOR_F,
        solid_rim: D2D1_COLOR_F,
        rim_width: f32,
    ) {
        if kind == SurfaceKind::Obsidian {
            if let Ok(br) = rt.CreateSolidColorBrush(&solid_fill, None) {
                rt.FillGeometry(clip_geo, &br, None);
            }
            if rim_width > 0.0 {
                if let Ok(rb) = rt.CreateSolidColorBrush(&solid_rim, None) {
                    rt.DrawGeometry(clip_geo, &rb, rim_width, None);
                }
            }
            return;
        }

        // Glass surface with adaptive bright-backdrop legibility veil
        let (blur_std, sat_val, base_top, base_bot, rim_top_a, rim_bot_a) = match kind {
            SurfaceKind::LiquidGlass => (5.5f32, 1.28f32, 0.22f32, 0.28f32, 0.40f32, 0.20f32),
            SurfaceKind::ClearGlass => (2.5f32, 1.14f32, 0.14f32, 0.18f32, 0.34f32, 0.16f32),
            SurfaceKind::Clear => (1.2f32, 1.22f32, 0.08f32, 0.12f32, 0.50f32, 0.24f32),
            SurfaceKind::TexturedGlass => (22.0f32, 1.04f32, 0.38f32, 0.46f32, 0.26f32, 0.14f32),
            SurfaceKind::Acrylic => (18.0f32, 1.18f32, 0.30f32, 0.38f32, 0.32f32, 0.18f32),
            SurfaceKind::Aero => (11.0f32, 1.25f32, 0.20f32, 0.26f32, 0.54f32, 0.28f32),
            SurfaceKind::Obsidian => unreachable!(),
        };
        let bright_t = ((backdrop_luminance - 0.30) / 0.65).clamp(0.0, 1.0);
        let veil_top = (base_top + bright_t * 0.44).min(0.72);
        let veil_bot = (base_bot + bright_t * 0.46).min(0.78);

        let mut prev_tx = Matrix3x2::default();
        rt.GetTransform(&mut prev_tx);

        let lp = D2D1_LAYER_PARAMETERS {
            contentBounds: card_rect,
            geometricMask: std::mem::ManuallyDrop::new(Some(clip_geo.clone())),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        rt.PushLayer(&lp, None);
        let _ = std::mem::ManuallyDrop::into_inner(lp.geometricMask);

        let mut drew_backdrop = false;
        if let Some(bg_bmp) = backdrop_bmp {
            let (bx, by, bw, bh) = backdrop_screen_rect;
            let card_w_px = (card_rect.right - card_rect.left) * scale;
            let card_h_px = (card_rect.bottom - card_rect.top) * scale;
            if bw > 2 && bh > 2 && card_w_px >= 2.0 && card_h_px >= 2.0 {
                let src_l = (card_screen_x - bx as f32).clamp(0.0, (bw - 2) as f32);
                let src_t = (card_screen_y - by as f32).clamp(0.0, (bh - 2) as f32);
                let src_r = (src_l + card_w_px).min(bw as f32);
                let src_b = (src_t + card_h_px).min(bh as f32);

                let src_rect = D2D_RECT_F {
                    left: src_l,
                    top: src_t,
                    right: src_r.max(src_l + 1.0),
                    bottom: src_b.max(src_t + 1.0),
                };

                // Map 1:1 physical pixels into DIP card_rect using 1/scale around prev_tx
                let inv_s = 1.0 / scale.max(0.5);
                let px_tx = mx_scale(inv_s, inv_s)
                    * Matrix3x2::translation(card_rect.left, card_rect.top)
                    * prev_tx;
                dc.SetTransform(&px_tx);

                if let (Some(blur), Some(sat)) = (
                    self.ensure_blur_center(dc),
                    self.ensure_saturation(dc),
                ) {
                    blur.SetInput(0, bg_bmp, true);
                    let sd_px = blur_std * scale;
                    let _ = blur.SetValue(
                        D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                        D2D1_PROPERTY_TYPE_FLOAT,
                        &sd_px.to_ne_bytes(),
                    );
                    let blur_out_img: Option<ID2D1Image> = blur.GetOutput().ok();
                    if let Some(ref blur_img) = blur_out_img {
                        sat.SetInput(0, blur_img, true);
                    }
                    let _ = sat.SetValue(
                        D2D1_SATURATION_PROP_SATURATION.0 as u32,
                        D2D1_PROPERTY_TYPE_FLOAT,
                        &sat_val.to_ne_bytes(),
                    );
                    if let Ok(out) = sat.GetOutput() {
                        dc.DrawImage(
                            &out,
                            Some(&D2D_POINT_2F { x: 0.0, y: 0.0 }),
                            Some(&src_rect),
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                        drew_backdrop = true;
                    }
                } else {
                    dc.DrawImage(
                        bg_bmp,
                        Some(&D2D_POINT_2F { x: 0.0, y: 0.0 }),
                        Some(&src_rect),
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    );
                    drew_backdrop = true;
                }

                // Restore DIP transform before drawing UI veils
                dc.SetTransform(&prev_tx);

                // Dark legibility gradient veil
                draw_vertical_veil(rt, card_rect, veil_top, veil_bot);

                // Prismatic RGB dispersion bevel along outer 10px G2 perimeter ring (LiquidGlass)
                if kind == SurfaceKind::LiquidGlass {
                    if let (Some(ring), Some((cr, cb, br_rim))) = (
                        build_bevel_ring(d2d_factory, clip_geo, card_rect, corner_r, 10.0),
                        self.ensure_prism_effects(dc),
                    ) {
                        let ring_geo: ID2D1Geometry = ring.into();
                        let rlp = D2D1_LAYER_PARAMETERS {
                            contentBounds: card_rect,
                            geometricMask: std::mem::ManuallyDrop::new(Some(ring_geo)),
                            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                            maskTransform: Matrix3x2::identity(),
                            opacity: 0.85,
                            opacityBrush: std::mem::ManuallyDrop::new(None),
                            layerOptions: D2D1_LAYER_OPTIONS_NONE,
                        };
                        rt.PushLayer(&rlp, None);
                        let _ = std::mem::ManuallyDrop::into_inner(rlp.geometricMask);

                        // Subtle 1.08x zoom + +/- 1.8px R/B dispersion centered in card
                        let cx_px = card_w_px * 0.5;
                        let cy_px = card_h_px * 0.5;
                        let zoom = Matrix3x2::translation(-cx_px, -cy_px)
                            * mx_scale(1.08, 1.08)
                            * Matrix3x2::translation(cx_px, cy_px);

                        br_rim.SetInput(0, bg_bmp, true);

                        let rim_out_img: Option<ID2D1Image> = br_rim.GetOutput().ok();
                        if let Some(ref rim_img) = rim_out_img {
                            cr.SetInput(0, rim_img, true);
                            cb.SetInput(0, rim_img, true);
                        }
                        // Warm R +1.8px
                        if rim_out_img.is_some() {
                            if let Ok(r_out) = cr.GetOutput() {
                            let r_tx = zoom
                                * mx_scale(inv_s, inv_s)
                                * Matrix3x2::translation(
                                    card_rect.left + 1.8,
                                    card_rect.top + 0.6,
                                )
                                * prev_tx;
                            dc.SetTransform(&r_tx);
                            dc.DrawImage(
                                &r_out,
                                Some(&D2D_POINT_2F { x: 0.0, y: 0.0 }),
                                Some(&src_rect),
                                D2D1_INTERPOLATION_MODE_LINEAR,
                                D2D1_COMPOSITE_MODE_PLUS,
                            );
                            }
                        }

                        // Cool B/Cyan -1.8px
                        if rim_out_img.is_some() {
                        if let Ok(b_out) = cb.GetOutput() {
                            let b_tx = zoom
                                * mx_scale(inv_s, inv_s)
                                * Matrix3x2::translation(
                                    card_rect.left - 1.8,
                                    card_rect.top - 0.6,
                                )
                                * prev_tx;
                            dc.SetTransform(&b_tx);
                            dc.DrawImage(
                                &b_out,
                                Some(&D2D_POINT_2F { x: 0.0, y: 0.0 }),
                                Some(&src_rect),
                                D2D1_INTERPOLATION_MODE_LINEAR,
                                D2D1_COMPOSITE_MODE_PLUS,
                            );
                        }
                        }
                        dc.SetTransform(&prev_tx);
                        rt.PopLayer();
                    }
                } else if matches!(kind, SurfaceKind::TexturedGlass | SurfaceKind::Acrylic) {
                    if let Some(ref gbmp) = self.grain_bmp {
                        let grain_a = if kind == SurfaceKind::Acrylic {
                            0.38
                        } else {
                            1.0
                        };
                        let gx = ((card_rect.right - card_rect.left) / 256.0).ceil() as i32;
                        let gy = ((card_rect.bottom - card_rect.top) / 256.0).ceil() as i32;
                        for ty in 0..gy.max(1) {
                            for tx in 0..gx.max(1) {
                                let dest = D2D_RECT_F {
                                    left: card_rect.left + (tx as f32) * 256.0,
                                    top: card_rect.top + (ty as f32) * 256.0,
                                    right: card_rect.left + ((tx + 1) as f32) * 256.0,
                                    bottom: card_rect.top + ((ty + 1) as f32) * 256.0,
                                };
                                rt.DrawBitmap(
                                    gbmp,
                                    Some(&dest),
                                    grain_a,
                                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                    None,
                                );
                            }
                        }
                    }
                }
            }
        }

        if kind == SurfaceKind::Aero {
            // Classic Win7 Aero icy top reflection band inside the glass lens
            let icy_col = D2D1_COLOR_F {
                r: 0.75,
                g: 0.88,
                b: 1.0,
                a: 0.14,
            };
            if let Ok(br) = rt.CreateSolidColorBrush(&icy_col, None) {
                let top_band = D2D_RECT_F {
                    bottom: card_rect.top + (card_rect.bottom - card_rect.top) * 0.44,
                    ..card_rect
                };
                rt.FillRectangle(&top_band, &br);
            }
        }

        if !drew_backdrop {
            // Fallback translucent fill when no desktop capture is ready yet
            let fb_col = D2D1_COLOR_F {
                r: if kind == SurfaceKind::Aero { 0.12 } else { 0.08 },
                g: if kind == SurfaceKind::Aero { 0.17 } else { 0.08 },
                b: if kind == SurfaceKind::Aero { 0.24 } else { 0.10 },
                a: match kind {
                    SurfaceKind::Clear => 0.28,
                    SurfaceKind::ClearGlass => 0.42,
                    SurfaceKind::Aero => 0.56,
                    SurfaceKind::Acrylic => 0.74,
                    SurfaceKind::TexturedGlass => 0.78,
                    _ => 0.62,
                },
            };
            if let Ok(br) = rt.CreateSolidColorBrush(&fb_col, None) {
                rt.FillRectangle(&card_rect, &br);
            }
        }

        // Top diagonal specular sheen + pointer-tracking radial specular highlight
        if let Some((mx, my)) = cursor_local {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.14,
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.0,
                    },
                },
            ];
            if let Ok(col_stops) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                if let Ok(rbr) = rt.CreateRadialGradientBrush(
                    &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: D2D_POINT_2F { x: mx, y: my },
                        gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                        radiusX: 120.0,
                        radiusY: 120.0,
                    },
                    None,
                    &col_stops,
                ) {
                    rt.FillRectangle(&card_rect, &rbr);
                }
            }
        } else {
            draw_vertical_sheen(rt, card_rect, 0.10);
        }

        rt.PopLayer();

        // Crisp 1px specular glass rim gradient
        let rim_stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: rim_top_a,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 0.45,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.09,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: rim_bot_a,
                },
            },
        ];
        if let Ok(sc) = rt.CreateGradientStopCollection(&rim_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
            if let Ok(lg) = rt.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F {
                        x: card_rect.left,
                        y: card_rect.top,
                    },
                    endPoint: D2D_POINT_2F {
                        x: card_rect.right,
                        y: card_rect.bottom,
                    },
                },
                None,
                &sc,
            ) {
                rt.DrawGeometry(clip_geo, &lg, 1.0, None);
            }
        }
        // Subtle dark outer edge definition on bright/white backgrounds so the glass lens pops cleanly
        if bright_t > 0.12 {
            let edge = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.22 * bright_t,
            };
            if let Ok(eb) = rt.CreateSolidColorBrush(&edge, None) {
                rt.DrawGeometry(clip_geo, &eb, 0.75, None);
            }
        }
    }
}

use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;

unsafe fn draw_vertical_veil(rt: &ID2D1RenderTarget, rect: D2D_RECT_F, top_a: f32, bot_a: f32) {
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: D2D1_COLOR_F {
                r: 0.05,
                g: 0.05,
                b: 0.07,
                a: top_a,
            },
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: D2D1_COLOR_F {
                r: 0.03,
                g: 0.03,
                b: 0.05,
                a: bot_a,
            },
        },
    ];
    if let Ok(sc) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
        if let Ok(lg) = rt.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F {
                    x: rect.left,
                    y: rect.top,
                },
                endPoint: D2D_POINT_2F {
                    x: rect.left,
                    y: rect.bottom,
                },
            },
            None,
            &sc,
        ) {
            rt.FillRectangle(&rect, &lg);
        }
    }
}

unsafe fn draw_vertical_sheen(rt: &ID2D1RenderTarget, rect: D2D_RECT_F, top_a: f32) {
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: top_a,
            },
        },
        D2D1_GRADIENT_STOP {
            position: 0.35,
            color: D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.0,
            },
        },
    ];
    if let Ok(sc) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
        if let Ok(lg) = rt.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F {
                    x: rect.left,
                    y: rect.top,
                },
                endPoint: D2D_POINT_2F {
                    x: rect.left + (rect.right - rect.left) * 0.4,
                    y: rect.bottom,
                },
            },
            None,
            &sc,
        ) {
            rt.FillRectangle(&rect, &lg);
        }
    }
}

/// CPU / software surface drawing helper shared by ULW fallback & Taskbar dock.
pub unsafe fn draw_software_glass_surface(
    rt: &ID2D1RenderTarget,
    d2d_factory: &ID2D1Factory,
    backdrop: Option<&BackdropCache>,
    kind: SurfaceKind,
    card_rect: D2D_RECT_F,
    corner_r: f32,
    screen_x: i32,
    screen_y: i32,
    scale: f32,
    solid_fill: D2D1_COLOR_F,
    solid_rim: D2D1_COLOR_F,
    rim_width: f32,
) {
    let Some(geo) = build_g2_squircle(d2d_factory, card_rect, corner_r) else {
        return;
    };
    let geo_base: ID2D1Geometry = geo.into();
    if kind == SurfaceKind::Obsidian {
        if let Ok(br) = rt.CreateSolidColorBrush(&solid_fill, None) {
            rt.FillGeometry(&geo_base, &br, None);
        }
        if rim_width > 0.0 {
            if let Ok(rb) = rt.CreateSolidColorBrush(&solid_rim, None) {
                rt.DrawGeometry(&geo_base, &rb, rim_width, None);
            }
        }
        return;
    }

    let (downsample, passes, base_top, base_bot, rim_a) = match kind {
        SurfaceKind::LiquidGlass => (4u32, 3usize, 0.22f32, 0.28f32, 0.36f32),
        SurfaceKind::ClearGlass => (2u32, 2usize, 0.14f32, 0.18f32, 0.30f32),
        SurfaceKind::Clear => (2u32, 1usize, 0.08f32, 0.12f32, 0.48f32),
        SurfaceKind::TexturedGlass => (8u32, 5usize, 0.38f32, 0.46f32, 0.24f32),
        SurfaceKind::Acrylic => (6u32, 4usize, 0.30f32, 0.38f32, 0.30f32),
        SurfaceKind::Aero => (4u32, 3usize, 0.20f32, 0.26f32, 0.50f32),
        SurfaceKind::Obsidian => unreachable!(),
    };
    let lum = backdrop.map(|b| b.avg_luminance).unwrap_or(0.15);
    let bright_t = ((lum - 0.30) / 0.65).clamp(0.0, 1.0);
    let veil_top = (base_top + bright_t * 0.44).min(0.72);
    let veil_bot = (base_bot + bright_t * 0.46).min(0.78);

    let lp = D2D1_LAYER_PARAMETERS {
        contentBounds: card_rect,
        geometricMask: std::mem::ManuallyDrop::new(Some(geo_base.clone())),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity: 1.0,
        opacityBrush: std::mem::ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS_NONE,
    };
    rt.PushLayer(&lp, None);
    let _ = std::mem::ManuallyDrop::into_inner(lp.geometricMask);

    let mut drew_bg = false;
    if let Some(bc) = backdrop {
        if let Some(soft_bmp) = bc.build_soft_blurred_bitmap(rt, downsample, passes) {
            let sz = soft_bmp.GetSize();
            let (bx, by, bw, bh) = bc.screen_rect;
            if bw > 2 && bh > 2 {
                let fx = sz.width / bw as f32;
                let fy = sz.height / bh as f32;
                let card_w_px = (card_rect.right - card_rect.left) * scale;
                let card_h_px = (card_rect.bottom - card_rect.top) * scale;
                let sl = ((screen_x - bx) as f32 * fx).clamp(0.0, (sz.width - 1.0).max(0.0));
                let st = ((screen_y - by) as f32 * fy).clamp(0.0, (sz.height - 1.0).max(0.0));
                let sr = (sl + card_w_px * fx).min(sz.width);
                let sb = (st + card_h_px * fy).min(sz.height);
                if sr > sl + 0.5 && sb > st + 0.5 {
                    rt.DrawBitmap(
                        &soft_bmp,
                        Some(&card_rect),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        Some(&D2D_RECT_F {
                            left: sl,
                            top: st,
                            right: sr,
                            bottom: sb,
                        }),
                    );
                    drew_bg = true;
                }
            }
        }
    }
    if !drew_bg {
        let fb = D2D1_COLOR_F {
            r: 0.08,
            g: 0.08,
            b: 0.10,
            a: 0.72,
        };
        if let Ok(br) = rt.CreateSolidColorBrush(&fb, None) {
            rt.FillRectangle(&card_rect, &br);
        }
    }
    draw_vertical_veil(rt, card_rect, veil_top, veil_bot);
    draw_vertical_sheen(rt, card_rect, 0.09);
    rt.PopLayer();

    let rim = D2D1_COLOR_F {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: rim_a,
    };
    if let Ok(rb) = rt.CreateSolidColorBrush(&rim, None) {
        rt.DrawGeometry(&geo_base, &rb, 1.0, None);
    }
}
