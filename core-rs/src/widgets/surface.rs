use super::types::{HitRegion, WidgetMaterial};
use crate::glass_material::build_g2_squircle;
use crate::typography::{configure_text_layout, create_text_format};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1Factory, ID2D1Geometry, ID2D1RenderTarget, ID2D1StrokeStyle,
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_LAYER_OPTIONS_NONE,
    D2D1_LAYER_PARAMETERS, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_ROUND,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextLayout1, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnLoad,
};

#[allow(dead_code)]
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a.clamp(0.0, 1.0),
    }
}

pub fn create_grain_bitmap(rt: &ID2D1RenderTarget) -> Option<ID2D1Bitmap> {
    const N: usize = 128;
    let mut pixels = vec![0u8; N * N * 4];
    let mut seed: u32 = 0x9E37_79B9;
    for px in pixels.chunks_exact_mut(4) {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let v = ((seed >> 24) as u8).saturating_sub(110);
        // Subtle neutral monochrome grain (~4-6% alpha premultiplied)
        let alpha = ((seed >> 18) & 0x0F) as u8;
        let lum = if v > 80 { 255 } else { 0 };
        let premul = ((lum as u16 * alpha as u16) / 255) as u8;
        px[0] = premul;
        px[1] = premul;
        px[2] = premul;
        px[3] = alpha;
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    unsafe {
        rt.CreateBitmap(
            D2D_SIZE_U {
                width: N as u32,
                height: N as u32,
            },
            Some(pixels.as_ptr() as *const _),
            (N * 4) as u32,
            &props,
        )
        .ok()
    }
}

pub fn paint_widget_surface(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    card_rect: D2D_RECT_F,
    radius: f32,
    material: WidgetMaterial,
    opacity: f32,
    grain_bmp: Option<&ID2D1Bitmap>,
    peek_highlight: bool,
) -> Option<ID2D1Geometry> {
    let op = opacity.clamp(0.25, 1.0);
    let squircle = build_g2_squircle(d2d, card_rect, radius)?;
    let geo: ID2D1Geometry = squircle.into();

    if material == WidgetMaterial::Frameless {
        // Fill with a virtually invisible 1% alpha hit-catch layer so UpdateLayeredWindow
        // delivers mouse clicks, drag-to-move, right-click menus, and scroll-resize across
        // the entire widget card (locked widgets still return HTTRANSPARENT in WM_NCHITTEST).
        if let Ok(hit_br) = unsafe { rt.CreateSolidColorBrush(&rgba(128, 128, 128, 0.01), None) } {
            unsafe {
                rt.FillGeometry(&geo, &hit_br, None);
            }
        }
        if peek_highlight {
            if let Ok(br) = unsafe { rt.CreateSolidColorBrush(&rgba(255, 255, 255, 0.35), None) } {
                unsafe {
                    rt.DrawGeometry(&geo, &br, 1.0, None);
                }
            }
        }
        return Some(geo);
    }

    unsafe {
        // 1. Soft multi-pass ambient + contact drop shadow outside card rect
        let layers: &[(f32, f32, f32, f32)] = &[
            (6.0, 4.0, 8.0, 0.08 * op),
            (3.0, 2.0, 5.0, 0.14 * op),
            (1.2, 1.0, 2.0, 0.22 * op),
        ];
        for &(expand, dx, dy, alpha) in layers {
            let sr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: card_rect.left - expand + dx * 0.2,
                    top: card_rect.top - expand + dy,
                    right: card_rect.right + expand + dx * 0.2,
                    bottom: card_rect.bottom + expand + dy,
                },
                radiusX: radius + expand * 0.85,
                radiusY: radius + expand * 0.85,
            };
            if let Ok(sbr) = rt.CreateSolidColorBrush(&rgba(0, 0, 0, alpha), None) {
                rt.FillRoundedRectangle(&sr, &sbr);
            }
        }

        // 2. Clipped surface body gradient
        let layer_params = D2D1_LAYER_PARAMETERS {
            contentBounds: card_rect,
            geometricMask: std::mem::ManuallyDrop::new(Some(geo.clone())),
            maskAntialiasMode: windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: windows::Foundation::Numerics::Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        rt.PushLayer(&layer_params, None);

        match material {
            WidgetMaterial::Obsidian | WidgetMaterial::Inherit => {
                let stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: rgba(16, 16, 20, 0.94 * op),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: rgba(9, 9, 12, 0.95 * op),
                    },
                ];
                if let Ok(sc) = rt.CreateGradientStopCollection(&stops, windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                    if let Ok(lg) = rt.CreateLinearGradientBrush(
                        &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: D2D_POINT_2F { x: card_rect.left, y: card_rect.top },
                            endPoint: D2D_POINT_2F { x: card_rect.left, y: card_rect.bottom },
                        },
                        None,
                        &sc,
                    ) {
                        rt.FillRectangle(&card_rect, &lg);
                    }
                }
            }
            WidgetMaterial::LiquidGlass => {
                let stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: rgba(24, 24, 29, 0.64 * op),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.55,
                        color: rgba(16, 17, 22, 0.69 * op),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: rgba(12, 13, 18, 0.74 * op),
                    },
                ];
                if let Ok(sc) = rt.CreateGradientStopCollection(&stops, windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                    if let Ok(lg) = rt.CreateLinearGradientBrush(
                        &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: D2D_POINT_2F { x: card_rect.left, y: card_rect.top },
                            endPoint: D2D_POINT_2F { x: card_rect.right, y: card_rect.bottom },
                        },
                        None,
                        &sc,
                    ) {
                        rt.FillRectangle(&card_rect, &lg);
                    }
                }
                // Diagonal glass sheen
                let sheen_stops = [
                    D2D1_GRADIENT_STOP { position: 0.0, color: rgba(255, 255, 255, 0.08 * op) },
                    D2D1_GRADIENT_STOP { position: 0.48, color: rgba(255, 255, 255, 0.0) },
                    D2D1_GRADIENT_STOP { position: 1.0, color: rgba(180, 210, 255, 0.04 * op) },
                ];
                if let Ok(sc2) = rt.CreateGradientStopCollection(&sheen_stops, windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                    if let Ok(lg2) = rt.CreateLinearGradientBrush(
                        &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: D2D_POINT_2F { x: card_rect.left, y: card_rect.top },
                            endPoint: D2D_POINT_2F { x: card_rect.right, y: card_rect.bottom },
                        },
                        None,
                        &sc2,
                    ) {
                        rt.FillRectangle(&card_rect, &lg2);
                    }
                }
            }
            WidgetMaterial::ClearGlass => {
                // Contrast scrim + airy frosted crystal
                if let Ok(scrim) = rt.CreateSolidColorBrush(&rgba(10, 10, 14, 0.36 * op), None) {
                    rt.FillRectangle(&card_rect, &scrim);
                }
                if let Ok(frost) = rt.CreateSolidColorBrush(&rgba(255, 255, 255, 0.11 * op), None) {
                    rt.FillRectangle(&card_rect, &frost);
                }
            }
            WidgetMaterial::TexturedGlass => {
                if let Ok(base) = rt.CreateSolidColorBrush(&rgba(20, 20, 24, 0.70 * op), None) {
                    rt.FillRectangle(&card_rect, &base);
                }
                if let Some(gb) = grain_bmp {
                    let w = card_rect.right - card_rect.left;
                    let h = card_rect.bottom - card_rect.top;
                    let mut y = card_rect.top;
                    while y < card_rect.bottom {
                        let mut x = card_rect.left;
                        while x < card_rect.right {
                            let tile = D2D_RECT_F {
                                left: x,
                                top: y,
                                right: (x + 128.0).min(card_rect.left + w),
                                bottom: (y + 128.0).min(card_rect.top + h),
                            };
                            let src = D2D_RECT_F {
                                left: 0.0,
                                top: 0.0,
                                right: tile.right - tile.left,
                                bottom: tile.bottom - tile.top,
                            };
                            rt.DrawBitmap(
                                gb,
                                Some(&tile),
                                0.9 * op,
                                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                Some(&src),
                            );
                            x += 128.0;
                        }
                        y += 128.0;
                    }
                }
            }
            WidgetMaterial::Frameless => {}
        }

        // Top inner hairline specular rim inside clipped surface
        let inner_top_stops = match material {
            WidgetMaterial::LiquidGlass => [
                D2D1_GRADIENT_STOP { position: 0.0, color: rgba(255, 255, 255, 0.34 * op) },
                D2D1_GRADIENT_STOP { position: 0.5, color: rgba(185, 215, 255, 0.16 * op) },
                D2D1_GRADIENT_STOP { position: 1.0, color: rgba(255, 255, 255, 0.10 * op) },
            ],
            WidgetMaterial::ClearGlass => [
                D2D1_GRADIENT_STOP { position: 0.0, color: rgba(255, 255, 255, 0.38 * op) },
                D2D1_GRADIENT_STOP { position: 0.5, color: rgba(255, 255, 255, 0.20 * op) },
                D2D1_GRADIENT_STOP { position: 1.0, color: rgba(255, 255, 255, 0.14 * op) },
            ],
            _ => [
                D2D1_GRADIENT_STOP { position: 0.0, color: rgba(255, 255, 255, 0.14 * op) },
                D2D1_GRADIENT_STOP { position: 0.5, color: rgba(255, 255, 255, 0.09 * op) },
                D2D1_GRADIENT_STOP { position: 1.0, color: rgba(255, 255, 255, 0.05 * op) },
            ],
        };

        rt.PopLayer();

        // 3. Outer crisp 1px rim (clipped cleanly onto G2 contour)
        if let Ok(sc) = rt.CreateGradientStopCollection(
            &inner_top_stops,
            windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        ) {
            if let Ok(border_br) = rt.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x: card_rect.left, y: card_rect.top },
                    endPoint: D2D_POINT_2F { x: card_rect.right, y: card_rect.bottom },
                },
                None,
                &sc,
            ) {
                rt.DrawGeometry(&geo, &border_br, if peek_highlight { 1.6 } else { 1.0 }, None);
            }
        }

        if peek_highlight {
            if let Ok(pk) = rt.CreateSolidColorBrush(&rgba(10, 132, 255, 0.65), None) {
                rt.DrawGeometry(&geo, &pk, 1.25, None);
            }
        }
    }

    Some(geo)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text(
    dwrite: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    text: &str,
    rect: D2D_RECT_F,
    size: f32,
    weight: i32,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
    mono: bool,
    tabular_nums: bool,
    wrap: bool,
    tracking_em: Option<f32>,
    drop_shadow: bool,
) {
    if text.is_empty() {
        return;
    }
    let family = if mono { "SF Mono" } else if size >= 15.0 { "SF Pro Display" } else { "SF Pro Text" };
    let Ok(fmt) = create_text_format(
        dwrite,
        family,
        DWRITE_FONT_WEIGHT(weight),
        DWRITE_FONT_STYLE_NORMAL,
        size.max(7.5),
    ) else {
        return;
    };
    unsafe {
        let _ = fmt.SetTextAlignment(align);
        let _ = fmt.SetParagraphAlignment(if wrap {
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR
        } else {
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER
        });
        let _ = fmt.SetWordWrapping(if wrap {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        });
    }

    let utf16: Vec<u16> = text.encode_utf16().collect();
    let max_w = (rect.right - rect.left).max(4.0);
    let max_h = (rect.bottom - rect.top).max(size * 1.2);
    let Ok(layout) = (unsafe { dwrite.CreateTextLayout(&utf16, &fmt, max_w, max_h) }) else {
        return;
    };
    if let Ok(layout1) = layout.cast::<IDWriteTextLayout1>() {
        configure_text_layout(
            dwrite,
            &layout1,
            utf16.len() as u32,
            size,
            tabular_nums,
            tracking_em,
        );
    }

    unsafe {
        if drop_shadow {
            let shadow_col = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.45 * color.a,
            };
            if let Ok(sb) = rt.CreateSolidColorBrush(&shadow_col, None) {
                rt.DrawTextLayout(
                    D2D_POINT_2F {
                        x: rect.left,
                        y: rect.top + 2.0,
                    },
                    &layout,
                    &sb,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
        if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
            rt.DrawTextLayout(
                D2D_POINT_2F {
                    x: rect.left,
                    y: rect.top,
                },
                &layout,
                &br,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
    }
}

pub fn parse_hex_color(hex: &str, alpha: f32) -> Option<D2D1_COLOR_F> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(rgba(r, g, b, alpha))
}

pub fn push_hit(hits: &mut Vec<HitRegion>, id: &str, card: D2D_RECT_F, rect: D2D_RECT_F) {
    hits.push(HitRegion::new(
        id,
        rect.left - card.left,
        rect.top - card.top,
        (rect.right - rect.left).max(4.0),
        (rect.bottom - rect.top).max(4.0),
    ));
}

pub fn round_stroke_style(d2d: &ID2D1Factory) -> Option<ID2D1StrokeStyle> {
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        dashCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 1.5,
        ..Default::default()
    };
    unsafe { d2d.CreateStrokeStyle(&props, None).ok() }
}

pub fn fill_rounded_rect(rt: &ID2D1RenderTarget, rect: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
    unsafe {
        if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                },
                &br,
            );
        }
    }
}

pub fn stroke_rounded_rect(
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    color: D2D1_COLOR_F,
    width: f32,
) {
    unsafe {
        if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
            rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                },
                &br,
                width,
                None,
            );
        }
    }
}

pub fn fill_circle(rt: &ID2D1RenderTarget, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F) {
    unsafe {
        if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
            rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                },
                &br,
            );
        }
    }
}

pub fn stroke_circle(
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
    width: f32,
) {
    unsafe {
        if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
            rt.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                },
                &br,
                width,
                None,
            );
        }
    }
}

pub fn draw_line(
    rt: &ID2D1RenderTarget,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: D2D1_COLOR_F,
    width: f32,
    stroke: Option<&ID2D1StrokeStyle>,
) {
    unsafe {
        if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
            rt.DrawLine(D2D_POINT_2F { x: x0, y: y0 }, D2D_POINT_2F { x: x1, y: y1 }, &br, width, stroke);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_progress_arc(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    fraction: f32,
    stroke_w: f32,
    track_col: D2D1_COLOR_F,
    fill_col: D2D1_COLOR_F,
) {
    stroke_circle(rt, cx, cy, r, track_col, stroke_w);
    let f = fraction.clamp(0.0, 1.0);
    if f <= 0.005 {
        return;
    }
    if f >= 0.997 {
        stroke_circle(rt, cx, cy, r, fill_col, stroke_w);
        return;
    }
    let start_ang = -90.0_f32.to_radians();
    let end_ang = (-90.0 + f * 360.0).to_radians();
    let p0 = D2D_POINT_2F {
        x: cx + r * start_ang.cos(),
        y: cy + r * start_ang.sin(),
    };
    let p1 = D2D_POINT_2F {
        x: cx + r * end_ang.cos(),
        y: cy + r * end_ang.sin(),
    };
    let st = round_stroke_style(d2d);
    unsafe {
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: p1,
                    size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
                        width: r,
                        height: r,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: if f > 0.5 {
                        D2D1_ARC_SIZE_LARGE
                    } else {
                        D2D1_ARC_SIZE_SMALL
                    },
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                if let Ok(br) = rt.CreateSolidColorBrush(&fill_col, None) {
                    rt.DrawGeometry(&geo, &br, stroke_w, st.as_ref());
                }
            }
        }
    }
}

pub fn create_bitmap_from_bytes(
    wic: &IWICImagingFactory,
    rt: &ID2D1RenderTarget,
    bytes: &[u8],
    target_w: u32,
    target_h: u32,
) -> Option<ID2D1Bitmap> {
    let thumb = crate::island_icons::decode_image_bytes_to_bgra(wic, bytes, target_w, target_h)?;
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    unsafe {
        rt.CreateBitmap(
            D2D_SIZE_U {
                width: thumb.w,
                height: thumb.h,
            },
            Some(thumb.bgra.as_ptr() as *const std::ffi::c_void),
            thumb.w * 4,
            &props,
        )
        .ok()
    }
}

pub fn load_wic_bitmap_scaled(
    wic: &IWICImagingFactory,
    rt: &ID2D1RenderTarget,
    path: &str,
    max_w: u32,
    max_h: u32,
    monochrome: bool,
) -> Option<ID2D1Bitmap> {
    if path.trim().is_empty() || !std::path::Path::new(path).is_file() {
        return None;
    }
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let dec = wic
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )
            .ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let mut sw = 0u32;
        let mut sh = 0u32;
        frame.GetSize(&mut sw, &mut sh).ok()?;
        if sw == 0 || sh == 0 {
            return None;
        }
        let scale = (max_w.max(64) as f32 / sw as f32)
            .min(max_h.max(64) as f32 / sh as f32)
            .min(1.0);
        let tw = ((sw as f32 * scale).round() as u32).max(16);
        let th = ((sh as f32 * scale).round() as u32).max(16);
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, tw, th, WICBitmapInterpolationModeFant)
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
        if !monochrome {
            return rt.CreateBitmapFromWicBitmap(&conv, None).ok();
        }
        let stride = tw * 4;
        let mut buf = vec![0u8; (stride * th) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut buf).ok()?;
        for px in buf.chunks_exact_mut(4) {
            let luma = (0.114 * px[0] as f32 + 0.587 * px[1] as f32 + 0.299 * px[2] as f32)
                .round()
                .clamp(0.0, 255.0) as u8;
            px[0] = luma;
            px[1] = luma;
            px[2] = luma;
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        rt.CreateBitmap(
            D2D_SIZE_U {
                width: tw,
                height: th,
            },
            Some(buf.as_ptr() as *const std::ffi::c_void),
            stride,
            &props,
        )
        .ok()
    }
}
