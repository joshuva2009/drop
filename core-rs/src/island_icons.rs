use std::cell::RefCell;
use std::ffi::c_void;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1Factory, ID2D1PathGeometry, ID2D1RenderTarget, ID2D1StrokeStyle,
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID, D2D1_ELLIPSE,
    D2D1_LINE_JOIN_ROUND, D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut,
    WICDecodeMetadataCacheOnDemand,
};

thread_local! {
    static ROUND_STROKE_CACHE: RefCell<Option<ID2D1StrokeStyle>> = const { RefCell::new(None) };
}

pub fn clear_round_stroke_cache() {
    ROUND_STROKE_CACHE.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

pub unsafe fn get_round_stroke(d2d: &ID2D1Factory) -> Option<ID2D1StrokeStyle> {
    ROUND_STROKE_CACHE.with(|cell| {
        if let Some(ref st) = *cell.borrow() {
            return Some(st.clone());
        }
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 2.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        if let Ok(st) = d2d.CreateStrokeStyle(&props, None) {
            *cell.borrow_mut() = Some(st.clone());
            Some(st)
        } else {
            None
        }
    })
}

unsafe fn with_24x24<F>(rt: &ID2D1RenderTarget, cx: f32, cy: f32, size: f32, draw_fn: F)
where
    F: FnOnce(),
{
    let mut prev = Matrix3x2::default();
    rt.GetTransform(&mut prev);
    let s = (size / 24.0).max(0.1);
    let tx = cx - size * 0.5;
    let ty = cy - size * 0.5;
    let icon_xf = Matrix3x2 {
        M11: s,
        M12: 0.0,
        M21: 0.0,
        M22: s,
        M31: tx,
        M32: ty,
    };
    // Multiply icon_xf * prev cleanly
    let combined = Matrix3x2 {
        M11: icon_xf.M11 * prev.M11 + icon_xf.M12 * prev.M21,
        M12: icon_xf.M11 * prev.M12 + icon_xf.M12 * prev.M22,
        M21: icon_xf.M21 * prev.M11 + icon_xf.M22 * prev.M21,
        M22: icon_xf.M21 * prev.M12 + icon_xf.M22 * prev.M22,
        M31: icon_xf.M31 * prev.M11 + icon_xf.M32 * prev.M21 + prev.M31,
        M32: icon_xf.M31 * prev.M12 + icon_xf.M32 * prev.M22 + prev.M32,
    };
    rt.SetTransform(&combined);
    draw_fn();
    rt.SetTransform(&prev);
}

pub fn decode_image_bytes_to_bgra(
    wic: &IWICImagingFactory,
    bytes: &[u8],
    target_w: u32,
    target_h: u32,
) -> Option<DecodedThumb> {
    unsafe {
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;

        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, target_w, target_h, WICBitmapInterpolationModeFant)
            .ok()?;

        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )
        .ok()?;

        let stride = target_w * 4;
        let mut bgra = vec![0u8; (stride * target_h) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut bgra).ok()?;
        Some(DecodedThumb {
            w: target_w,
            h: target_h,
            bgra,
        })
    }
}

#[derive(Debug, Clone)]
pub struct DecodedThumb {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

/// Samples an average muted accent color from a decoded BGRA artwork thumbnail.
pub fn sample_dominant_bgra(thumb: &DecodedThumb) -> D2D1_COLOR_F {
    if thumb.bgra.len() < 4 {
        return D2D1_COLOR_F {
            r: 0.25,
            g: 0.25,
            b: 0.30,
            a: 1.0,
        };
    }
    let mut r_sum = 0f64;
    let mut g_sum = 0f64;
    let mut b_sum = 0f64;
    let mut n = 0f64;
    for px in thumb.bgra.chunks_exact(4).step_by(3) {
        let b = px[0] as f64 / 255.0;
        let g = px[1] as f64 / 255.0;
        let r = px[2] as f64 / 255.0;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        if luma > 0.08 && luma < 0.92 {
            r_sum += r;
            g_sum += g;
            b_sum += b;
            n += 1.0;
        }
    }
    if n < 1.0 {
        return D2D1_COLOR_F {
            r: 0.28,
            g: 0.28,
            b: 0.35,
            a: 1.0,
        };
    }
    D2D1_COLOR_F {
        r: (r_sum / n) as f32,
        g: (g_sum / n) as f32,
        b: (b_sum / n) as f32,
        a: 1.0,
    }
}

pub unsafe fn build_squircle_geometry(
    d2d: &ID2D1Factory,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) -> Option<ID2D1PathGeometry> {
    if w <= 0.5 || h <= 0.5 {
        return None;
    }
    let geo = d2d.CreatePathGeometry().ok()?;
    let sink = geo.Open().ok()?;
    let rad = r.max(0.0).min(w * 0.5).min(h * 0.5);
    let ext = (rad * 1.28).min(w * 0.5).min(h * 0.5);
    let h_off = (rad * 0.38).min(ext * 0.72);
    let right = x + w;
    let bot = y + h;

    sink.BeginFigure(D2D_POINT_2F { x: x + ext, y }, D2D1_FIGURE_BEGIN_FILLED);
    // Top edge -> Top-right G2 squircle
    sink.AddLine(D2D_POINT_2F { x: right - ext, y });
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: right - h_off, y },
        point2: D2D_POINT_2F { x: right, y: y + h_off },
        point3: D2D_POINT_2F { x: right, y: y + ext },
    });
    // Right edge -> Bottom-right G2 squircle
    sink.AddLine(D2D_POINT_2F { x: right, y: bot - ext });
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: right, y: bot - h_off },
        point2: D2D_POINT_2F { x: right - h_off, y: bot },
        point3: D2D_POINT_2F { x: right - ext, y: bot },
    });
    // Bottom edge -> Bottom-left G2 squircle
    sink.AddLine(D2D_POINT_2F { x: x + ext, y: bot });
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: x + h_off, y: bot },
        point2: D2D_POINT_2F { x, y: bot - h_off },
        point3: D2D_POINT_2F { x, y: bot - ext },
    });
    // Left edge -> Top-left G2 squircle
    sink.AddLine(D2D_POINT_2F { x, y: y + ext });
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x, y: y + h_off },
        point2: D2D_POINT_2F { x: x + h_off, y },
        point3: D2D_POINT_2F { x: x + ext, y },
    });
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    let _ = sink.Close();
    Some(geo)
}

pub unsafe fn fill_squircle_rect(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if let Some(geo) = build_squircle_geometry(d2d, x, y, w, h, r) {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
            rt.FillGeometry(&geo, &brush, None);
        }
    } else {
        fill_rounded_rect(rt, x, y, w, h, r, color);
    }
}

pub unsafe fn stroke_squircle_rect(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    width: f32,
    color: D2D1_COLOR_F,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if let Some(geo) = build_squircle_geometry(d2d, x, y, w, h, r) {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
            rt.DrawGeometry(&geo, &brush, width, None);
        }
    } else {
        stroke_rounded_rect(rt, x, y, w, h, r, width, color);
    }
}

pub unsafe fn fill_rounded_rect(
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: r,
            radiusY: r,
        };
        rt.FillRoundedRectangle(&rr, &brush);
    }
}

pub unsafe fn stroke_rounded_rect(
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    width: f32,
    color: D2D1_COLOR_F,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: r,
            radiusY: r,
        };
        rt.DrawRoundedRectangle(&rr, &brush, width, None);
    }
}

pub unsafe fn fill_circle(
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
        let ell = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        rt.FillEllipse(&ell, &brush);
    }
}

pub unsafe fn stroke_circle(
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    width: f32,
    color: D2D1_COLOR_F,
) {
    if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
        let ell = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        rt.DrawEllipse(&ell, &brush, width, None);
    }
}

pub unsafe fn stroke_arc_ring(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    width: f32,
    progress: f32,
    track_col: D2D1_COLOR_F,
    arc_col: D2D1_COLOR_F,
) {
    stroke_circle(rt, cx, cy, r, width, track_col);
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.005 {
        return;
    }
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    if p >= 0.995 {
        stroke_circle(rt, cx, cy, r, width, arc_col);
        return;
    }
    let start_ang = -std::f32::consts::FRAC_PI_2;
    let end_ang = start_ang + p * std::f32::consts::TAU;
    let sx = cx + r * start_ang.cos();
    let sy = cy + r * start_ang.sin();
    let ex = cx + r * end_ang.cos();
    let ey = cy + r * end_ang.sin();
    let large = if p > 0.5 {
        windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_LARGE
    } else {
        D2D1_ARC_SIZE_SMALL
    };
    if let (Ok(geo), Ok(brush)) = (d2d.CreatePathGeometry(), rt.CreateSolidColorBrush(&arc_col, None)) {
        if let Ok(sink) = geo.Open() {
            sink.BeginFigure(D2D_POINT_2F { x: sx, y: sy }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: ex, y: ey },
                size: D2D_SIZE_F { width: r, height: r },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: large,
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            rt.DrawGeometry(&geo, &brush, width, st_ref);
        }
    }
}

pub unsafe fn draw_airplay_audio_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    with_24x24(rt, cx, cy, size, || {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        for r in [8.4f32, 5.2f32] {
            if let Ok(geo) = d2d.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    let start_a = 215.0f32.to_radians();
                    let end_a = 325.0f32.to_radians();
                    let sx = 12.0 + r * start_a.cos();
                    let sy = 12.0 + r * start_a.sin();
                    let ex = 12.0 + r * end_a.cos();
                    let ey = 12.0 + r * end_a.sin();
                    sink.BeginFigure(D2D_POINT_2F { x: sx, y: sy }, D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: D2D_POINT_2F { x: ex, y: ey },
                        size: D2D_SIZE_F { width: r, height: r },
                        rotationAngle: 0.0,
                        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                        arcSize: windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_LARGE,
                    });
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    rt.DrawGeometry(&geo, &brush, 1.9, st_ref);
                }
            }
        }
        draw_filleted_triangle(
            d2d,
            rt,
            D2D_POINT_2F { x: 12.0, y: 13.0 },
            D2D_POINT_2F { x: 16.5, y: 19.5 },
            D2D_POINT_2F { x: 7.5, y: 19.5 },
            1.1,
            color,
        );
    });
}

pub unsafe fn draw_line(
    rt: &ID2D1RenderTarget,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    color: D2D1_COLOR_F,
) {
    if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
        rt.DrawLine(
            D2D_POINT_2F { x: x1, y: y1 },
            D2D_POINT_2F { x: x2, y: y2 },
            &brush,
            width,
            None,
        );
    }
}

unsafe fn draw_line_styled(
    rt: &ID2D1RenderTarget,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    color: D2D1_COLOR_F,
    style: Option<&ID2D1StrokeStyle>,
) {
    if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
        rt.DrawLine(
            D2D_POINT_2F { x: x1, y: y1 },
            D2D_POINT_2F { x: x2, y: y2 },
            &brush,
            width,
            style,
        );
    }
}

pub unsafe fn draw_bgra_thumb_rounded(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    thumb: &DecodedThumb,
    dst: D2D_RECT_F,
    radius: f32,
) {
    if thumb.w == 0 || thumb.h == 0 || thumb.bgra.is_empty() {
        return;
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let sz = D2D_SIZE_U {
        width: thumb.w,
        height: thumb.h,
    };
    let Ok(bmp): Result<ID2D1Bitmap, _> =
        rt.CreateBitmap(sz, Some(thumb.bgra.as_ptr() as *const c_void), thumb.w * 4, &props)
    else {
        return;
    };

    if radius > 0.5 {
        let sq = build_squircle_geometry(
            d2d,
            dst.left,
            dst.top,
            (dst.right - dst.left).max(1.0),
            (dst.bottom - dst.top).max(1.0),
            radius,
        );
        if let Some(geo) = sq {
            let lp = windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS {
                contentBounds: dst,
                geometricMask: std::mem::ManuallyDrop::new(Some(geo.into())),
                maskAntialiasMode:
                    windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: windows::Win32::Graphics::Direct2D::D2D1_LAYER_OPTIONS_NONE,
            };
            rt.PushLayer(&lp, None);
            let _ = std::mem::ManuallyDrop::into_inner(lp.geometricMask);
            rt.DrawBitmap(
                &bmp,
                Some(&dst),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
            rt.PopLayer();
            return;
        }
    }

    rt.DrawBitmap(
        &bmp,
        Some(&dst),
        1.0,
        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        None,
    );
}

/// High-craft normalized 24x24 SF-Symbols / Lucide-grade navigation icons.
#[allow(dead_code)]
pub unsafe fn draw_nav_icon(
    rt: &ID2D1RenderTarget,
    d2d: &ID2D1Factory,
    index: u8,
    cx: f32,
    cy: f32,
    color: D2D1_COLOR_F,
    active: bool,
) {
    draw_nav_icon_sized(rt, d2d, index, cx, cy, 15.0, color, active);
}

#[allow(dead_code)]
pub unsafe fn draw_nav_icon_sized_legacy(
    rt: &ID2D1RenderTarget,
    d2d: &ID2D1Factory,
    index: u8,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
    active: bool,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    let duo = D2D1_COLOR_F {
        a: color.a * 0.22,
        ..color
    };

    with_24x24(rt, cx, cy, size, || {
        // 2.32 in 24x24 viewbox at 15px render scale = crisp 1.45px logical stroke
        let sw = 2.32f32;
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        let Ok(duo_brush) = rt.CreateSolidColorBrush(&duo, None) else {
            return;
        };

        match index {
            0 => {
                // Music: beamed eighth notes with rounded beam & oval heads
                if active {
                    let e1 = D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: 6.5, y: 17.5 },
                        radiusX: 3.1,
                        radiusY: 2.3,
                    };
                    let e2 = D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: 16.5, y: 15.8 },
                        radiusX: 3.1,
                        radiusY: 2.3,
                    };
                    rt.FillEllipse(&e1, &brush);
                    rt.FillEllipse(&e2, &brush);
                } else {
                    let e1 = D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: 6.5, y: 17.5 },
                        radiusX: 2.8,
                        radiusY: 2.1,
                    };
                    let e2 = D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: 16.5, y: 15.8 },
                        radiusX: 2.8,
                        radiusY: 2.1,
                    };
                    rt.FillEllipse(&e1, &duo_brush);
                    rt.FillEllipse(&e2, &duo_brush);
                    rt.DrawEllipse(&e1, &brush, sw, st_ref);
                    rt.DrawEllipse(&e2, &brush, sw, st_ref);
                }
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 9.3, y: 17.2 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(D2D_POINT_2F { x: 9.3, y: 6.4 });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 9.3, y: 5.2 },
                            point2: D2D_POINT_2F { x: 10.5, y: 4.9 },
                        });
                        sink.AddLine(D2D_POINT_2F { x: 18.1, y: 3.5 });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 19.3, y: 3.3 },
                            point2: D2D_POINT_2F { x: 19.3, y: 4.5 },
                        });
                        sink.AddLine(D2D_POINT_2F { x: 19.3, y: 15.5 });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
            }
            1 => {
                // Web Globe with smooth Bezier meridians
                let outer = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 12.0, y: 12.0 },
                    radiusX: 8.5,
                    radiusY: 8.5,
                };
                if active {
                    rt.FillEllipse(&outer, &duo_brush);
                }
                rt.DrawEllipse(&outer, &brush, sw, st_ref);
                draw_line_styled(rt, 3.8, 12.0, 20.2, 12.0, 1.5, color, st_ref);
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 12.0, y: 3.5 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 15.8, y: 7.0 },
                            point2: D2D_POINT_2F { x: 15.8, y: 17.0 },
                            point3: D2D_POINT_2F { x: 12.0, y: 20.5 },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        sink.BeginFigure(D2D_POINT_2F { x: 12.0, y: 3.5 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 8.2, y: 7.0 },
                            point2: D2D_POINT_2F { x: 8.2, y: 17.0 },
                            point3: D2D_POINT_2F { x: 12.0, y: 20.5 },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &brush, 1.5, st_ref);
                    }
                }
            }
            2 => {
                // Curved Notifications Bell with clapper arc
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 5.0, y: 16.5 }, D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 6.4, y: 15.0 },
                            point2: D2D_POINT_2F { x: 6.6, y: 11.5 },
                            point3: D2D_POINT_2F { x: 6.6, y: 9.8 },
                        });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 6.6, y: 6.4 },
                            point2: D2D_POINT_2F { x: 9.0, y: 4.2 },
                            point3: D2D_POINT_2F { x: 12.0, y: 4.2 },
                        });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 15.0, y: 4.2 },
                            point2: D2D_POINT_2F { x: 17.4, y: 6.4 },
                            point3: D2D_POINT_2F { x: 17.4, y: 9.8 },
                        });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 17.4, y: 11.5 },
                            point2: D2D_POINT_2F { x: 17.6, y: 15.0 },
                            point3: D2D_POINT_2F { x: 19.0, y: 16.5 },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        if active {
                            rt.FillGeometry(&geo, &duo_brush, None);
                        }
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 10.2, y: 18.8 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: D2D_POINT_2F { x: 13.8, y: 18.8 },
                            size: D2D_SIZE_F { width: 2.0, height: 2.0 },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                            arcSize: D2D1_ARC_SIZE_SMALL,
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
            }
            3 => {
                // Terminal >_ for AI Agents & Stream
                let rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: 3.5,
                        top: 4.5,
                        right: 20.5,
                        bottom: 19.5,
                    },
                    radiusX: 3.6,
                    radiusY: 3.6,
                };
                if active {
                    rt.FillRoundedRectangle(&rr, &duo_brush);
                }
                rt.DrawRoundedRectangle(&rr, &brush, sw, st_ref);
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 7.4, y: 9.4 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(D2D_POINT_2F { x: 10.4, y: 12.0 });
                        sink.AddLine(D2D_POINT_2F { x: 7.4, y: 14.6 });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        sink.BeginFigure(D2D_POINT_2F { x: 12.5, y: 14.8 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(D2D_POINT_2F { x: 16.5, y: 14.8 });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
            }
            4 => {
                // Inbox / File Shelf tray
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 4.0, y: 13.5 }, D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(D2D_POINT_2F { x: 8.2, y: 13.5 });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 9.4, y: 16.0 },
                            point2: D2D_POINT_2F { x: 12.0, y: 16.0 },
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 14.6, y: 16.0 },
                            point2: D2D_POINT_2F { x: 15.8, y: 13.5 },
                        });
                        sink.AddLine(D2D_POINT_2F { x: 20.0, y: 13.5 });
                        sink.AddLine(D2D_POINT_2F { x: 19.6, y: 17.8 });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 19.4, y: 19.6 },
                            point2: D2D_POINT_2F { x: 17.4, y: 19.6 },
                        });
                        sink.AddLine(D2D_POINT_2F { x: 6.6, y: 19.6 });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 4.6, y: 19.6 },
                            point2: D2D_POINT_2F { x: 4.4, y: 17.8 },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        if active {
                            rt.FillGeometry(&geo, &duo_brush, None);
                        }
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 12.0, y: 4.4 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(D2D_POINT_2F { x: 12.0, y: 11.4 });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        sink.BeginFigure(D2D_POINT_2F { x: 9.0, y: 8.8 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(D2D_POINT_2F { x: 12.0, y: 11.8 });
                        sink.AddLine(D2D_POINT_2F { x: 15.0, y: 8.8 });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
            }
            5 => {
                // Clipboard with rounded top clasp
                let board = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: 5.5,
                        top: 5.2,
                        right: 18.5,
                        bottom: 20.4,
                    },
                    radiusX: 2.8,
                    radiusY: 2.8,
                };
                if active {
                    rt.FillRoundedRectangle(&board, &duo_brush);
                }
                rt.DrawRoundedRectangle(&board, &brush, sw, st_ref);
                fill_rounded_rect(rt, 9.0, 3.2, 6.0, 3.2, 1.5, color);
                draw_line_styled(rt, 9.0, 11.2, 15.0, 11.2, 1.6, color, st_ref);
                draw_line_styled(rt, 9.0, 14.8, 13.6, 14.8, 1.6, color, st_ref);
            }
            6 => {
                // Bento 2x2 squircles
                let rects = [
                    (4.4, 4.4, 6.4, 6.4),
                    (13.2, 4.4, 6.4, 6.4),
                    (4.4, 13.2, 6.4, 6.4),
                    (13.2, 13.2, 6.4, 6.4),
                ];
                for (rx, ry, rw, rh) in rects {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: rx,
                            top: ry,
                            right: rx + rw,
                            bottom: ry + rh,
                        },
                        radiusX: 2.0,
                        radiusY: 2.0,
                    };
                    if active {
                        rt.FillRoundedRectangle(&rr, &duo_brush);
                    }
                    rt.DrawRoundedRectangle(&rr, &brush, sw, st_ref);
                }
            }
            7 => {
                // Control Center balanced slider tracks + circular knobs
                draw_line_styled(rt, 4.2, 8.2, 19.8, 8.2, sw, color, st_ref);
                draw_line_styled(rt, 4.2, 15.8, 19.8, 15.8, sw, color, st_ref);
                let k1 = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 9.2, y: 8.2 },
                    radiusX: 2.6,
                    radiusY: 2.6,
                };
                let k2 = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 15.0, y: 15.8 },
                    radiusX: 2.6,
                    radiusY: 2.6,
                };
                rt.FillEllipse(&k1, &brush);
                rt.FillEllipse(&k2, &brush);
            }
            8 => {
                // Capture & Quick Apps 3x2 rounded dots
                for r in 0..2 {
                    for c in 0..3 {
                        let ell = D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: 6.0 + (c as f32) * 6.0,
                                y: 9.0 + (r as f32) * 6.0,
                            },
                            radiusX: 2.0,
                            radiusY: 2.0,
                        };
                        if active {
                            rt.FillEllipse(&ell, &brush);
                        } else {
                            rt.FillEllipse(&ell, &duo_brush);
                            rt.DrawEllipse(&ell, &brush, 1.5, st_ref);
                        }
                    }
                }
            }
            9 => {
                // Over-ear Headset with arched headband & rounded earcups
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 4.5, y: 14.0 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: D2D_POINT_2F { x: 19.5, y: 14.0 },
                            size: D2D_SIZE_F { width: 7.5, height: 8.2 },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: D2D1_ARC_SIZE_SMALL,
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
                for cx_cup in [4.5f32, 16.5f32] {
                    let cup = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: cx_cup,
                            top: 12.6,
                            right: cx_cup + 3.0,
                            bottom: 18.8,
                        },
                        radiusX: 1.5,
                        radiusY: 1.5,
                    };
                    if active {
                        rt.FillRoundedRectangle(&cup, &duo_brush);
                    }
                    rt.DrawRoundedRectangle(&cup, &brush, sw, st_ref);
                }
            }
            10 => {
                // Crisp 6-tooth curved Studio Gear
                let core = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 12.0, y: 12.0 },
                    radiusX: 3.1,
                    radiusY: 3.1,
                };
                let body = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 12.0, y: 12.0 },
                    radiusX: 6.1,
                    radiusY: 6.1,
                };
                rt.DrawEllipse(&body, &brush, sw, st_ref);
                rt.DrawEllipse(&core, &brush, 1.5, st_ref);
                for i in 0..6 {
                    let a = (i as f32) * std::f32::consts::FRAC_PI_3;
                    draw_line_styled(
                        rt,
                        12.0 + a.cos() * 6.4,
                        12.0 + a.sin() * 6.4,
                        12.0 + a.cos() * 9.0,
                        12.0 + a.sin() * 9.0,
                        2.1,
                        color,
                        st_ref,
                    );
                }
            }
            11 => {
                // Pin / Lock concentric precision ring
                let outer = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 12.0, y: 12.0 },
                    radiusX: 6.2,
                    radiusY: 6.2,
                };
                let inner = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 12.0, y: 12.0 },
                    radiusX: 2.5,
                    radiusY: 2.5,
                };
                if active {
                    rt.FillEllipse(&outer, &duo_brush);
                }
                rt.DrawEllipse(&outer, &brush, sw, st_ref);
                rt.FillEllipse(&inner, &brush);
            }
            _ => {}
        }
    });
}

/// Filleted rounded-corner triangle pointing right (offset_dir = +1.0) or left (-1.0).
unsafe fn draw_filleted_triangle(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    p0: D2D_POINT_2F,
    p1: D2D_POINT_2F,
    p2: D2D_POINT_2F,
    fillet: f32,
    color: D2D1_COLOR_F,
) {
    let pts = [p0, p1, p2];
    let Ok(geo) = d2d.CreatePathGeometry() else {
        return;
    };
    let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
        return;
    };
    let Ok(sink) = geo.Open() else {
        return;
    };

    let lerp_towards = |a: D2D_POINT_2F, b: D2D_POINT_2F, d: f32| -> D2D_POINT_2F {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let t = (d / len).clamp(0.0, 0.42);
        D2D_POINT_2F {
            x: a.x + dx * t,
            y: a.y + dy * t,
        }
    };

    let start = lerp_towards(pts[0], pts[2], fillet);
    sink.BeginFigure(start, D2D1_FIGURE_BEGIN_FILLED);
    for i in 0..3 {
        let cur = pts[i];
        let nxt = pts[(i + 1) % 3];
        let prv = pts[(i + 2) % 3];
        let a = lerp_towards(cur, prv, fillet);
        let b = lerp_towards(cur, nxt, fillet);
        sink.AddLine(a);
        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
            point1: cur,
            point2: b,
        });
    }
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    let _ = sink.Close();
    rt.FillGeometry(&geo, &brush, None);
}

pub unsafe fn draw_play_triangle(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
) {
    // Bold filleted solid Play triangle (~size x size, optical center shift)
    let hs = size * 0.5;
    draw_filleted_triangle(
        d2d,
        rt,
        D2D_POINT_2F {
            x: cx - hs * 0.78,
            y: cy - hs,
        },
        D2D_POINT_2F {
            x: cx + hs * 0.98,
            y: cy,
        },
        D2D_POINT_2F {
            x: cx - hs * 0.78,
            y: cy + hs,
        },
        size * 0.16,
        color,
    );
}

pub unsafe fn draw_pause_bars(
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    h: f32,
    color: D2D1_COLOR_F,
) {
    // Twin rounded-capsule Pause bars (5 x h, r = 2.0)
    fill_rounded_rect(rt, cx - 5.6, cy - h * 0.5, 5.0, h, 2.0, color);
    fill_rounded_rect(rt, cx + 0.6, cy - h * 0.5, 5.0, h, 2.0, color);
}

pub unsafe fn draw_prev_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    color: D2D1_COLOR_F,
) {
    // Apple-style paired filled backward triangles (~20 x 14, bold filleted corners)
    for off in [-5.0f32, 5.0f32] {
        draw_filleted_triangle(
            d2d,
            rt,
            D2D_POINT_2F {
                x: cx + off - 5.0,
                y: cy,
            },
            D2D_POINT_2F {
                x: cx + off + 5.0,
                y: cy - 7.0,
            },
            D2D_POINT_2F {
                x: cx + off + 5.0,
                y: cy + 7.0,
            },
            2.4,
            color,
        );
    }
}

pub unsafe fn draw_next_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    color: D2D1_COLOR_F,
) {
    // Apple-style paired filled forward triangles (~20 x 14, bold filleted corners)
    for off in [-5.0f32, 5.0f32] {
        draw_filleted_triangle(
            d2d,
            rt,
            D2D_POINT_2F {
                x: cx + off + 5.0,
                y: cy,
            },
            D2D_POINT_2F {
                x: cx + off - 5.0,
                y: cy - 7.0,
            },
            D2D_POINT_2F {
                x: cx + off - 5.0,
                y: cy + 7.0,
            },
            2.4,
            color,
        );
    }
}

pub unsafe fn draw_sun_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    fill_circle(rt, cx, cy, 2.7, color);
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        draw_line_styled(
            rt,
            cx + a.cos() * 4.4,
            cy + a.sin() * 4.4,
            cx + a.cos() * 6.0,
            cy + a.sin() * 6.0,
            1.4,
            color,
            st_ref,
        );
    }
}

pub unsafe fn draw_speaker_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    level: f32,
    muted: bool,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
        return;
    };

    // Smooth curved speaker body
    if let Ok(geo) = d2d.CreatePathGeometry() {
        if let Ok(sink) = geo.Open() {
            sink.BeginFigure(D2D_POINT_2F { x: cx - 5.6, y: cy - 2.3 }, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(D2D_POINT_2F { x: cx - 2.8, y: cy - 2.3 });
            sink.AddLine(D2D_POINT_2F { x: cx + 0.6, y: cy - 5.0 });
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: cx + 1.2, y: cy - 5.2 },
                point2: D2D_POINT_2F { x: cx + 1.2, y: cy - 4.4 },
            });
            sink.AddLine(D2D_POINT_2F { x: cx + 1.2, y: cy + 4.4 });
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: cx + 1.2, y: cy + 5.2 },
                point2: D2D_POINT_2F { x: cx + 0.6, y: cy + 5.0 },
            });
            sink.AddLine(D2D_POINT_2F { x: cx - 2.8, y: cy + 2.3 });
            sink.AddLine(D2D_POINT_2F { x: cx - 5.6, y: cy + 2.3 });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
            rt.FillGeometry(&geo, &brush, None);
        }
    }

    if muted {
        draw_line_styled(rt, cx + 2.6, cy - 2.4, cx + 6.4, cy + 2.4, 1.45, color, st_ref);
        draw_line_styled(rt, cx + 6.4, cy - 2.4, cx + 2.6, cy + 2.4, 1.45, color, st_ref);
        return;
    }

    // Progressive SF-Symbol volume waves based on level (0..=1)
    let wave_count = if level <= 0.02 {
        0
    } else if level < 0.35 {
        1
    } else if level < 0.72 {
        2
    } else {
        3
    };
    for idx in 0..wave_count {
        let r = 2.6 + (idx as f32) * 2.1;
        let dy = r * 0.74;
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(
                    D2D_POINT_2F { x: cx + 1.2 + r * 0.45, y: cy - dy },
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F { x: cx + 1.2 + r * 0.45, y: cy + dy },
                    size: D2D_SIZE_F { width: r, height: r },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                rt.DrawGeometry(&geo, &brush, 1.25, st_ref);
            }
        }
    }
}

pub unsafe fn draw_wifi_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    with_24x24(rt, cx, cy, size, || {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        for r in [11.2f32, 7.6f32, 4.1f32] {
            let dx = r * 0.78;
            let y = 18.2 - r * 0.62;
            if let Ok(geo) = d2d.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    sink.BeginFigure(D2D_POINT_2F { x: 12.0 - dx, y }, D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: D2D_POINT_2F { x: 12.0 + dx, y },
                        size: D2D_SIZE_F { width: r, height: r },
                        rotationAngle: 0.0,
                        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                        arcSize: D2D1_ARC_SIZE_SMALL,
                    });
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    rt.DrawGeometry(&geo, &brush, 1.9, st_ref);
                }
            }
        }
        let dot = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: 12.0, y: 18.8 },
            radiusX: 1.55,
            radiusY: 1.55,
        };
        rt.FillEllipse(&dot, &brush);
    });
}

pub unsafe fn draw_bluetooth_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    with_24x24(rt, cx, cy, size, || {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(D2D_POINT_2F { x: 7.5, y: 7.8 }, D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddLine(D2D_POINT_2F { x: 16.5, y: 15.6 });
                sink.AddLine(D2D_POINT_2F { x: 12.0, y: 19.8 });
                sink.AddLine(D2D_POINT_2F { x: 12.0, y: 4.2 });
                sink.AddLine(D2D_POINT_2F { x: 16.5, y: 8.4 });
                sink.AddLine(D2D_POINT_2F { x: 7.5, y: 16.2 });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                rt.DrawGeometry(&geo, &brush, 1.9, st_ref);
            }
        }
    });
}

pub unsafe fn draw_moon_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
) {
    with_24x24(rt, cx, cy, size, || {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(D2D_POINT_2F { x: 13.8, y: 4.6 }, D2D1_FIGURE_BEGIN_FILLED);
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F { x: 19.4, y: 14.6 },
                    size: D2D_SIZE_F { width: 6.8, height: 6.8 },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F { x: 13.8, y: 4.6 },
                    size: D2D_SIZE_F { width: 7.6, height: 7.6 },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                let _ = sink.Close();
                rt.FillGeometry(&geo, &brush, None);
            }
        }
    });
}

pub unsafe fn draw_mic_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    muted: bool,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    with_24x24(rt, cx, cy, size, || {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        let cap = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 9.2,
                top: 3.6,
                right: 14.8,
                bottom: 13.4,
            },
            radiusX: 2.8,
            radiusY: 2.8,
        };
        rt.FillRoundedRectangle(&cap, &brush);
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(D2D_POINT_2F { x: 6.4, y: 11.2 }, D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F { x: 17.6, y: 11.2 },
                    size: D2D_SIZE_F { width: 5.6, height: 5.6 },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.BeginFigure(D2D_POINT_2F { x: 12.0, y: 16.8 }, D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddLine(D2D_POINT_2F { x: 12.0, y: 20.4 });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.BeginFigure(D2D_POINT_2F { x: 8.6, y: 20.4 }, D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddLine(D2D_POINT_2F { x: 15.4, y: 20.4 });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                rt.DrawGeometry(&geo, &brush, 2.0, st_ref);
            }
        }
        if muted {
            draw_line_styled(rt, 5.2, 5.2, 18.8, 18.8, 2.2, color, st_ref);
        }
    });
}

#[allow(dead_code)]
pub unsafe fn draw_battery_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    pct: u32,
    charging: bool,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    with_24x24(rt, cx, cy, size, || {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        let body = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 3.5,
                top: 7.0,
                right: 18.8,
                bottom: 17.0,
            },
            radiusX: 2.6,
            radiusY: 2.6,
        };
        rt.DrawRoundedRectangle(&body, &brush, 1.8, st_ref);
        fill_rounded_rect(rt, 19.6, 10.0, 1.8, 4.0, 0.9, color);

        let fill_col = if charging {
            D2D1_COLOR_F {
                r: 0.13,
                g: 0.77,
                b: 0.37,
                a: 1.0,
            }
        } else if pct <= 20 {
            D2D1_COLOR_F {
                r: 0.94,
                g: 0.27,
                b: 0.27,
                a: 1.0,
            }
        } else {
            color
        };
        let frac = (pct.min(100) as f32) / 100.0;
        let inner_w = (11.8 * frac).max(if pct > 0 { 2.0 } else { 0.0 });
        if inner_w > 0.1 {
            fill_rounded_rect(rt, 5.2, 8.8, inner_w, 6.4, 1.2, fill_col);
        }
    });
}

/// Apple-style spinning metallic vinyl disc with concentric grooves and specular gleam.
pub unsafe fn draw_vinyl_disc(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    radius: f32,
    angle_deg: f32,
    tint: D2D1_COLOR_F,
) {
    let mut prev = Matrix3x2::default();
    rt.GetTransform(&mut prev);
    let rot = Matrix3x2::rotation(angle_deg, cx, cy) * prev;
    rt.SetTransform(&rot);

    // Outer silver rim
    fill_circle(
        rt,
        cx,
        cy,
        radius,
        D2D1_COLOR_F {
            r: 0.72,
            g: 0.74,
            b: 0.78,
            a: 0.88,
        },
    );
    // Dark metallic platter
    fill_circle(
        rt,
        cx,
        cy,
        (radius - 0.9).max(2.0),
        D2D1_COLOR_F {
            r: 0.08,
            g: 0.08,
            b: 0.10,
            a: 1.0,
        },
    );
    // Concentric vinyl grooves
    for ring_f in [0.80f32, 0.64, 0.48] {
        stroke_circle(
            rt,
            cx,
            cy,
            radius * ring_f,
            0.55,
            D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.12,
            },
        );
    }

    // Rotating specular light wedge arcs (opposite corners for authentic turntable rotation cue)
    let round = get_round_stroke(d2d);
    let gleam_col = D2D1_COLOR_F {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.36,
    };
    if let Ok(br) = rt.CreateSolidColorBrush(&gleam_col, None) {
        let r_mid = radius * 0.66;
        for base_a in [0.35f32, std::f32::consts::PI + 0.35] {
            let a0 = base_a;
            let a1 = base_a + 0.85;
            if let Ok(pg) = d2d.CreatePathGeometry() {
                if let Ok(sink) = pg.Open() {
                    let p0 = D2D_POINT_2F {
                        x: cx + r_mid * a0.cos(),
                        y: cy + r_mid * a0.sin(),
                    };
                    let p1 = D2D_POINT_2F {
                        x: cx + r_mid * a1.cos(),
                        y: cy + r_mid * a1.sin(),
                    };
                    sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: p1,
                        size: D2D_SIZE_F {
                            width: r_mid,
                            height: r_mid,
                        },
                        rotationAngle: 0.0,
                        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                        arcSize: D2D1_ARC_SIZE_SMALL,
                    });
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    rt.DrawGeometry(&pg, &br, 2.2, round.as_ref());
                }
            }
        }
    }

    // Center label (album-tinted dot + silver spindle ring)
    fill_circle(
        rt,
        cx,
        cy,
        (radius * 0.33).max(2.5),
        D2D1_COLOR_F {
            a: 0.92,
            ..tint
        },
    );
    stroke_circle(
        rt,
        cx,
        cy,
        (radius * 0.33).max(2.5),
        0.7,
        D2D1_COLOR_F {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.5,
        },
    );
    fill_circle(
        rt,
        cx,
        cy,
        (radius * 0.13).max(1.2),
        D2D1_COLOR_F {
            r: 0.06,
            g: 0.06,
            b: 0.08,
            a: 1.0,
        },
    );

    rt.SetTransform(&prev);
}

/// AirDrop / Drop Beam concentric rings icon.
pub unsafe fn draw_airdrop_rings(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    with_24x24(rt, cx, cy, size, || {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        for r in [9.2f32, 6.0, 2.8] {
            let p0 = D2D_POINT_2F {
                x: 12.0 - r * 0.72,
                y: 12.5 + r * 0.68,
            };
            let p1 = D2D_POINT_2F {
                x: 12.0 + r * 0.72,
                y: 12.5 + r * 0.68,
            };
            if let Ok(pg) = d2d.CreatePathGeometry() {
                if let Ok(sink) = pg.Open() {
                    sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: p1,
                        size: D2D_SIZE_F {
                            width: r,
                            height: r,
                        },
                        rotationAngle: 0.0,
                        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                        arcSize: windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_LARGE,
                    });
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    rt.DrawGeometry(&pg, &brush, 1.9, st_ref);
                }
            }
        }
        fill_circle(rt, 12.0, 12.5, 1.5, color);
    });
}


/// Hierarchical two-tone SF-Symbol-style nav icons (filled silhouettes, 1.75px rounded strokes).
pub unsafe fn draw_nav_icon_sized(
    rt: &ID2D1RenderTarget,
    d2d: &ID2D1Factory,
    index: u8,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
    active: bool,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    let duo = D2D1_COLOR_F {
        a: color.a * 0.35,
        ..color
    };

    with_24x24(rt, cx, cy, size, || {
        // 2.8 in 24x24 viewbox at 15px = crisp 1.75px logical rounded stroke
        let sw = 2.8f32;
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        let Ok(duo_brush) = rt.CreateSolidColorBrush(&duo, None) else {
            return;
        };

        match index {
            0 => {
                // Music: bold filled double-beam eighth note
                if active {
                    fill_circle(rt, 6.6, 17.2, 4.0, duo);
                    fill_circle(rt, 16.0, 15.4, 4.0, duo);
                }
                let e1 = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 6.6, y: 17.2 },
                    radiusX: 3.1,
                    radiusY: 2.4,
                };
                let e2 = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 16.0, y: 15.4 },
                    radiusX: 3.1,
                    radiusY: 2.4,
                };
                rt.FillEllipse(&e1, &brush);
                rt.FillEllipse(&e2, &duo_brush);
                draw_line_styled(rt, 9.4, 17.2, 9.4, 6.2, 2.4, color, st_ref);
                draw_line_styled(rt, 18.8, 15.4, 18.8, 4.6, 2.4, duo, st_ref);
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 8.6, y: 5.6 }, D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(D2D_POINT_2F { x: 19.6, y: 3.4 });
                        sink.AddLine(D2D_POINT_2F { x: 19.6, y: 7.2 });
                        sink.AddLine(D2D_POINT_2F { x: 8.6, y: 9.4 });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &brush, None);
                    }
                }
            }
            1 => {
                // Web: crisp globe with meridian arcs
                let outer = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: 12.0, y: 12.0 },
                    radiusX: 8.6,
                    radiusY: 8.6,
                };
                rt.FillEllipse(&outer, &duo_brush);
                rt.DrawEllipse(&outer, &brush, sw, st_ref);
                draw_line_styled(rt, 3.4, 12.0, 20.6, 12.0, 2.2, color, st_ref);
                for sx in [8.2f32, 15.8f32] {
                    if let Ok(geo) = d2d.CreatePathGeometry() {
                        if let Ok(sink) = geo.Open() {
                            sink.BeginFigure(D2D_POINT_2F { x: 12.0, y: 3.4 }, D2D1_FIGURE_BEGIN_HOLLOW);
                            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                point1: D2D_POINT_2F { x: sx, y: 7.0 },
                                point2: D2D_POINT_2F { x: sx, y: 17.0 },
                                point3: D2D_POINT_2F { x: 12.0, y: 20.6 },
                            });
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            let _ = sink.Close();
                            rt.DrawGeometry(&geo, &brush, 2.1, st_ref);
                        }
                    }
                }
            }
            2 => {
                // Alerts: filled bell silhouette + separate clapper dot
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 4.4, y: 16.8 }, D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 6.2, y: 15.0 },
                            point2: D2D_POINT_2F { x: 6.4, y: 11.6 },
                            point3: D2D_POINT_2F { x: 6.4, y: 9.8 },
                        });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 6.4, y: 6.4 },
                            point2: D2D_POINT_2F { x: 8.8, y: 4.0 },
                            point3: D2D_POINT_2F { x: 12.0, y: 4.0 },
                        });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 15.2, y: 4.0 },
                            point2: D2D_POINT_2F { x: 17.6, y: 6.4 },
                            point3: D2D_POINT_2F { x: 17.6, y: 9.8 },
                        });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 17.6, y: 11.6 },
                            point2: D2D_POINT_2F { x: 17.8, y: 15.0 },
                            point3: D2D_POINT_2F { x: 19.6, y: 16.8 },
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 12.0, y: 18.2 },
                            point2: D2D_POINT_2F { x: 4.4, y: 16.8 },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &brush, None);
                    }
                }
                fill_circle(rt, 12.0, 19.4, 2.4, duo);
                fill_circle(rt, 12.0, 19.4, 2.0, color);
            }
            3 => {
                // Agents: 4-point sparkle silhouette
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 12.0, y: 2.6 }, D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 12.6, y: 9.4 },
                            point2: D2D_POINT_2F { x: 19.4, y: 12.0 },
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 12.6, y: 12.6 },
                            point2: D2D_POINT_2F { x: 12.0, y: 21.4 },
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 11.4, y: 12.6 },
                            point2: D2D_POINT_2F { x: 4.6, y: 12.0 },
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: 11.4, y: 9.4 },
                            point2: D2D_POINT_2F { x: 12.0, y: 2.6 },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &brush, None);
                    }
                }
                fill_circle(rt, 19.2, 5.2, 1.9, duo);
                fill_circle(rt, 5.0, 18.8, 1.7, duo);
            }
            4 => {
                // Shelf: solid rounded tray + rounded downward arrow
                fill_rounded_rect(rt, 3.6, 13.2, 16.8, 5.6, 3.0, color);
                draw_line_styled(rt, 12.0, 4.0, 12.0, 12.4, 2.6, duo, st_ref);
                draw_line_styled(rt, 8.6, 9.4, 12.0, 12.8, 2.6, duo, st_ref);
                draw_line_styled(rt, 15.4, 9.4, 12.0, 12.8, 2.6, duo, st_ref);
                fill_circle(rt, 12.0, 20.2, 1.9, duo);
            }
            5 => {
                // Clipboard: filled silhouette + top clasp notch
                fill_rounded_rect(rt, 4.6, 4.6, 14.8, 16.0, 3.2, color);
                fill_rounded_rect(rt, 7.4, 7.6, 9.2, 10.2, 2.0, duo);
                fill_rounded_rect(rt, 10.2, 10.2, 3.6, 1.8, 0.9, color);
                fill_rounded_rect(rt, 10.2, 14.0, 5.2, 1.8, 0.9, color);
            }
            6 => {
                // Widgets: 4 filled rounded squircle tiles (2x2)
                let tiles = [
                    (3.6, 3.6, true),
                    (13.0, 3.6, false),
                    (3.6, 13.0, false),
                    (13.0, 13.0, true),
                ];
                for (tx, ty, primary) in tiles {
                    let col = if primary { color } else { duo };
                    fill_rounded_rect(rt, tx, ty, 7.4, 7.4, 2.4, col);
                }
            }
            7 => {
                // Controls: 2-track sliders with solid knobs
                draw_line_styled(rt, 3.8, 8.2, 20.2, 8.2, 2.8, duo, st_ref);
                draw_line_styled(rt, 3.8, 15.8, 20.2, 15.8, 2.8, duo, st_ref);
                draw_line_styled(rt, 3.8, 8.2, 10.4, 8.2, 2.8, color, st_ref);
                draw_line_styled(rt, 3.8, 15.8, 16.6, 15.8, 2.8, color, st_ref);
                fill_circle(rt, 10.4, 8.2, 3.0, color);
                fill_circle(rt, 16.6, 15.8, 3.0, color);
            }
            8 => {
                // Capture: filled camera silhouette with circular lens cutout
                fill_rounded_rect(rt, 2.8, 6.6, 18.4, 12.8, 3.6, color);
                fill_rounded_rect(rt, 7.2, 4.2, 6.6, 3.6, 1.6, color);
                fill_circle(rt, 12.0, 13.0, 4.4, duo);
                fill_circle(rt, 12.0, 13.0, 2.2, color);
            }
            9 => {
                // Audio: filled headphones + layered wave arcs
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: 4.3, y: 14.0 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: D2D_POINT_2F { x: 19.7, y: 14.0 },
                            size: D2D_SIZE_F { width: 7.7, height: 8.6 },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: D2D1_ARC_SIZE_SMALL,
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &brush, sw, st_ref);
                    }
                }
                fill_rounded_rect(rt, 2.8, 12.2, 4.6, 8.0, 2.3, color);
                fill_rounded_rect(rt, 16.6, 12.2, 4.6, 8.0, 2.3, color);
                fill_circle(rt, 5.1, 16.2, 1.2, duo);
                fill_circle(rt, 18.9, 16.2, 1.2, duo);
            }
            10 => {
                // Settings: filled 8-tooth gear with circular hub cutout
                draw_line_styled(rt, 12.0, 3.6, 12.0, 20.4, 3.0, color, st_ref);
                draw_line_styled(rt, 3.6, 12.0, 20.4, 12.0, 3.0, color, st_ref);
                draw_line_styled(rt, 6.06, 6.06, 17.94, 17.94, 3.0, color, st_ref);
                draw_line_styled(rt, 17.94, 6.06, 6.06, 17.94, 3.0, color, st_ref);
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        let circle = |sink: &windows::Win32::Graphics::Direct2D::ID2D1GeometrySink,
                                      r: f32|
                         -> windows::core::Result<()> {
                            sink.BeginFigure(
                                D2D_POINT_2F { x: 12.0, y: 12.0 - r },
                                D2D1_FIGURE_BEGIN_FILLED,
                            );
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: D2D_POINT_2F { x: 12.0 + r, y: 12.0 },
                                size: D2D_SIZE_F { width: r, height: r },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: D2D1_ARC_SIZE_SMALL,
                            });
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: D2D_POINT_2F { x: 12.0, y: 12.0 + r },
                                size: D2D_SIZE_F { width: r, height: r },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: D2D1_ARC_SIZE_SMALL,
                            });
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: D2D_POINT_2F { x: 12.0 - r, y: 12.0 },
                                size: D2D_SIZE_F { width: r, height: r },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: D2D1_ARC_SIZE_SMALL,
                            });
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: D2D_POINT_2F { x: 12.0, y: 12.0 - r },
                                size: D2D_SIZE_F { width: r, height: r },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: D2D1_ARC_SIZE_SMALL,
                            });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            Ok(())
                        };
                        let _ = circle(&sink, 6.4);
                        let _ = circle(&sink, 2.6);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &brush, None);
                    }
                }
            }
            11 => {
                // Pin / Lock concentric precision ring
                fill_circle(rt, 12.0, 12.0, 6.4, duo);
                stroke_circle(rt, 12.0, 12.0, 6.4, sw, color);
                fill_circle(rt, 12.0, 12.0, 2.6, color);
            }
            _ => {}
        }
    });
}

/// Crisp SF-style quote-bubble lyrics vector icon.
pub unsafe fn draw_lyrics_bubble_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    size: f32,
    color: D2D1_COLOR_F,
) {
    let round = get_round_stroke(d2d);
    let st_ref = round.as_ref();
    with_24x24(rt, cx, cy, size, || {
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(D2D_POINT_2F { x: 3.6, y: 5.2 }, D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(D2D_POINT_2F { x: 20.4, y: 5.2 });
                sink.AddLine(D2D_POINT_2F { x: 20.4, y: 15.4 });
                sink.AddLine(D2D_POINT_2F { x: 11.6, y: 15.4 });
                sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                    point1: D2D_POINT_2F { x: 9.6, y: 17.0 },
                    point2: D2D_POINT_2F { x: 8.4, y: 19.4 },
                });
                sink.AddLine(D2D_POINT_2F { x: 8.8, y: 15.4 });
                sink.AddLine(D2D_POINT_2F { x: 3.6, y: 15.4 });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                let _ = sink.Close();
                if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
                    rt.DrawGeometry(&geo, &brush, 2.1, st_ref);
                }
            }
        }
        fill_rounded_rect(rt, 7.4, 8.0, 2.6, 4.8, 1.2, color);
        fill_rounded_rect(rt, 13.4, 8.0, 2.6, 4.8, 1.2, color);
    });
}
