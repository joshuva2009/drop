use super::icons::{draw_widget_icon, WidgetIcon};
use super::surface::{
    draw_text, fill_circle, fill_rounded_rect, push_hit, rgba, stroke_circle, stroke_rounded_rect,
};
use super::types::HitRegion;
use crate::media_controller::MediaSnapshot;
use serde_json::Value;
use std::fs;
use std::path::Path;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1Factory, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

#[allow(clippy::too_many_arguments)]
pub fn render_media_vinyl(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    media: &MediaSnapshot,
    art_bmp: Option<&ID2D1Bitmap>,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 16.0;
    let style = settings
        .get("art_style")
        .and_then(|v| v.as_str())
        .unwrap_or("vinyl");
    let show_scrub = settings
        .get("show_scrubber")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let playing = media.status.eq_ignore_ascii_case("PLAYING");
    let has_track = !media.title.trim().is_empty() && media.title != "Nothing Playing";

    if cw < 220.0 {
        // Small square hero vinyl / album cover
        let art_d = (cw.min(ch) - 52.0).clamp(64.0, 96.0);
        let cx = card.left + cw * 0.5;
        let cy = card.top + 14.0 + art_d * 0.5;
        if style == "vinyl" {
            draw_vinyl_disc(d2d, rt, cx, cy, art_d * 0.5, art_bmp, media.effective_position_sec());
        } else {
            let cover_r = D2D_RECT_F {
                left: cx - art_d * 0.5,
                top: cy - art_d * 0.5,
                right: cx + art_d * 0.5,
                bottom: cy + art_d * 0.5,
            };
            draw_rounded_artwork(d2d, rt, cover_r, 12.0, art_bmp, accent);
        }
        draw_text(
            dw,
            rt,
            if has_track { &media.title } else { "Nothing Playing" },
            D2D_RECT_F {
                left: card.left + 12.0,
                top: card.bottom - 38.0,
                right: card.right - 12.0,
                bottom: card.bottom - 22.0,
            },
            12.0,
            600,
            rgba(244, 244, 246, 0.95),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
        draw_text(
            dw,
            rt,
            if has_track { &media.artist } else { "Play music" },
            D2D_RECT_F {
                left: card.left + 12.0,
                top: card.bottom - 22.0,
                right: card.right - 12.0,
                bottom: card.bottom - 8.0,
            },
            10.5,
            400,
            rgba(142, 142, 150, 0.86),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
        let tap_r = D2D_RECT_F {
            left: cx - 28.0,
            top: cy - 28.0,
            right: cx + 28.0,
            bottom: cy + 28.0,
        };
        push_hit(hits, "media_play_pause", card, tap_r);
        return;
    }

    // Medium / Wide: Art on left, metadata + transport controls on right
    let art_sz = (ch - pad * 2.0).clamp(84.0, 132.0);
    let art_r = D2D_RECT_F {
        left: card.left + pad,
        top: card.top + (ch - art_sz) * 0.5,
        right: card.left + pad + art_sz,
        bottom: card.top + (ch + art_sz) * 0.5,
    };
    if style == "vinyl" {
        draw_vinyl_disc(
            d2d,
            rt,
            (art_r.left + art_r.right) * 0.5,
            (art_r.top + art_r.bottom) * 0.5,
            art_sz * 0.5,
            art_bmp,
            media.effective_position_sec(),
        );
    } else {
        draw_rounded_artwork(d2d, rt, art_r, 14.0, art_bmp, accent);
    }

    let rx = art_r.right + 16.0;
    let rw = card.right - pad;
    draw_text(
        dw,
        rt,
        if playing { "NOW PLAYING" } else { "MEDIA" },
        D2D_RECT_F {
            left: rx,
            top: card.top + pad,
            right: rw,
            bottom: card.top + pad + 14.0,
        },
        10.0,
        700,
        if playing { accent } else { rgba(142, 142, 150, 0.85) },
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        Some(0.08),
        false,
    );
    draw_text(
        dw,
        rt,
        if has_track { &media.title } else { "Nothing Playing" },
        D2D_RECT_F {
            left: rx,
            top: card.top + pad + 16.0,
            right: rw,
            bottom: card.top + pad + 38.0,
        },
        15.5,
        700,
        rgba(244, 244, 246, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        Some(-0.01),
        false,
    );
    draw_text(
        dw,
        rt,
        if has_track { &media.artist } else { "Start Spotify or YouTube Music" },
        D2D_RECT_F {
            left: rx,
            top: card.top + pad + 38.0,
            right: rw,
            bottom: card.top + pad + 56.0,
        },
        12.0,
        400,
        rgba(152, 152, 159, 0.90),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        None,
        false,
    );

    if show_scrub {
        let bar_y = card.top + pad + 64.0;
        let full_w = (rw - rx).max(40.0);
        let frac = if media.duration_sec > 0.5 {
            (media.effective_position_sec() / media.duration_sec).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: rx,
                top: bar_y,
                right: rw,
                bottom: bar_y + 3.5,
            },
            1.75,
            rgba(255, 255, 255, 0.14),
        );
        if frac > 0.01 {
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: rx,
                    top: bar_y,
                    right: rx + (full_w * frac).max(4.0),
                    bottom: bar_y + 3.5,
                },
                1.75,
                rgba(244, 244, 246, 0.92),
            );
        }
    }

    // Direct2D transport controls (Prev / Play-Pause / Next)
    let btn_y = card.bottom - pad - 30.0;
    let prev_r = D2D_RECT_F {
        left: rx,
        top: btn_y + 2.0,
        right: rx + 26.0,
        bottom: btn_y + 28.0,
    };
    let pp_r = D2D_RECT_F {
        left: rx + 36.0,
        top: btn_y,
        right: rx + 68.0,
        bottom: btn_y + 30.0,
    };
    let next_r = D2D_RECT_F {
        left: rx + 78.0,
        top: btn_y + 2.0,
        right: rx + 104.0,
        bottom: btn_y + 28.0,
    };
    fill_rounded_rect(rt, pp_r, 15.0, rgba(244, 244, 246, 0.95));
    draw_widget_icon(
        d2d,
        rt,
        WidgetIcon::PrevTrack,
        D2D_RECT_F {
            left: prev_r.left + 4.0,
            top: prev_r.top + 4.0,
            right: prev_r.right - 4.0,
            bottom: prev_r.bottom - 4.0,
        },
        rgba(220, 220, 228, 0.92),
        rgba(220, 220, 228, 0.5),
    );
    draw_widget_icon(
        d2d,
        rt,
        if playing { WidgetIcon::Pause } else { WidgetIcon::Play },
        D2D_RECT_F {
            left: pp_r.left + 7.0,
            top: pp_r.top + 6.0,
            right: pp_r.right - 7.0,
            bottom: pp_r.bottom - 6.0,
        },
        rgba(9, 9, 11, 0.98),
        rgba(9, 9, 11, 0.6),
    );
    draw_widget_icon(
        d2d,
        rt,
        WidgetIcon::NextTrack,
        D2D_RECT_F {
            left: next_r.left + 4.0,
            top: next_r.top + 4.0,
            right: next_r.right - 4.0,
            bottom: next_r.bottom - 4.0,
        },
        rgba(220, 220, 228, 0.92),
        rgba(220, 220, 228, 0.5),
    );

    push_hit(hits, "media_prev", card, prev_r);
    push_hit(hits, "media_play_pause", card, pp_r);
    push_hit(hits, "media_next", card, next_r);
}

fn draw_vinyl_disc(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    radius: f32,
    art_bmp: Option<&ID2D1Bitmap>,
    pos_sec: f64,
) {
    fill_circle(rt, cx, cy, radius, rgba(16, 16, 20, 0.98));
    stroke_circle(rt, cx, cy, radius - 0.5, rgba(255, 255, 255, 0.14), 1.0);
    for frac in [0.84_f32, 0.72, 0.60] {
        stroke_circle(rt, cx, cy, radius * frac, rgba(255, 255, 255, 0.06), 0.8);
    }

    let label_r = radius * 0.44;
    if let Some(bmp) = art_bmp {
        let ang_deg = ((pos_sec * 18.0) % 360.0) as f32;
        let rad = ang_deg.to_radians();
        let (sin_a, cos_a) = (rad.sin(), rad.cos());
        unsafe {
            let mut prev = Matrix3x2::default();
            rt.GetTransform(&mut prev);
            let rot = Matrix3x2 {
                M11: cos_a,
                M12: sin_a,
                M21: -sin_a,
                M22: cos_a,
                M31: cx - cx * cos_a + cy * sin_a,
                M32: cy - cx * sin_a - cy * cos_a,
            };
            let comb = Matrix3x2 {
                M11: rot.M11 * prev.M11 + rot.M12 * prev.M21,
                M12: rot.M11 * prev.M12 + rot.M12 * prev.M22,
                M21: rot.M21 * prev.M11 + rot.M22 * prev.M21,
                M22: rot.M21 * prev.M12 + rot.M22 * prev.M22,
                M31: rot.M31 * prev.M11 + rot.M32 * prev.M21 + prev.M31,
                M32: rot.M31 * prev.M12 + rot.M32 * prev.M22 + prev.M32,
            };
            rt.SetTransform(&comb);
            let dest = D2D_RECT_F {
                left: cx - label_r,
                top: cy - label_r,
                right: cx + label_r,
                bottom: cy + label_r,
            };
            if let Ok(geo) = d2d.CreateEllipseGeometry(&windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                point: windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F { x: cx, y: cy },
                radiusX: label_r,
                radiusY: label_r,
            }) {
                let lp = D2D1_LAYER_PARAMETERS {
                    contentBounds: dest,
                    geometricMask: std::mem::ManuallyDrop::new(Some(geo.into())),
                    maskAntialiasMode: windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                rt.PushLayer(&lp, None);
                rt.DrawBitmap(
                    bmp,
                    Some(&dest),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
                rt.PopLayer();
            }
            rt.SetTransform(&prev);
        }
    } else {
        fill_circle(rt, cx, cy, label_r, rgba(44, 44, 52, 0.95));
    }

    // Center spindle hole
    fill_circle(rt, cx, cy, (radius * 0.10).clamp(3.0, 6.0), rgba(10, 10, 14, 0.98));
    stroke_circle(rt, cx, cy, (radius * 0.10).clamp(3.0, 6.0), rgba(255, 255, 255, 0.22), 1.0);
}

fn draw_rounded_artwork(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    art_bmp: Option<&ID2D1Bitmap>,
    accent: D2D1_COLOR_F,
) {
    if let Some(bmp) = art_bmp {
        unsafe {
            if let Ok(geo) = d2d.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            }) {
                let lp = D2D1_LAYER_PARAMETERS {
                    contentBounds: rect,
                    geometricMask: std::mem::ManuallyDrop::new(Some(geo.into())),
                    maskAntialiasMode: windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                rt.PushLayer(&lp, None);
                rt.DrawBitmap(
                    bmp,
                    Some(&rect),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
                rt.PopLayer();
            }
        }
    } else {
        fill_rounded_rect(rt, rect, radius, rgba(28, 28, 34, 0.92));
        draw_widget_icon(
            d2d,
            rt,
            WidgetIcon::MusicNote,
            D2D_RECT_F {
                left: rect.left + 20.0,
                top: rect.top + 20.0,
                right: rect.right - 20.0,
                bottom: rect.bottom - 20.0,
            },
            accent,
            rgba(255, 255, 255, 0.4),
        );
    }
    stroke_rounded_rect(rt, rect, radius, rgba(255, 255, 255, 0.14), 1.0);
}

pub fn render_media_lyrics(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    media: &MediaSnapshot,
    accent: D2D1_COLOR_F,
    drop_shadow: bool,
) {
    let pad = 18.0;
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let has_track = !media.title.trim().is_empty() && media.title != "Nothing Playing";

    draw_widget_icon(
        d2d,
        rt,
        WidgetIcon::LyricsQuote,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + 14.0,
            right: card.left + pad + 16.0,
            bottom: card.top + 30.0,
        },
        accent,
        rgba(255, 255, 255, 0.5),
    );

    let header = if has_track {
        format!("{} · {}", media.title, media.artist)
    } else {
        "LYRICS".to_string()
    };
    draw_text(
        dw,
        rt,
        &header,
        D2D_RECT_F {
            left: card.left + pad + 22.0,
            top: card.top + 13.0,
            right: card.right - pad,
            bottom: card.top + 31.0,
        },
        11.0,
        600,
        rgba(170, 170, 178, 0.90),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        None,
        drop_shadow,
    );

    if let Some((prev, cur, next)) = media.current_lyric_line() {
        let mid_y = card.top + ch * 0.50;
        if let Some(p) = prev {
            draw_text(
                dw,
                rt,
                p,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: card.top + 38.0,
                    right: card.right - pad,
                    bottom: mid_y - 16.0,
                },
                12.5,
                500,
                rgba(255, 255, 255, 0.40),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                false,
                false,
                false,
                None,
                drop_shadow,
            );
        }
        draw_text(
            dw,
            rt,
            cur,
            D2D_RECT_F {
                left: card.left + pad,
                top: mid_y - 20.0,
                right: card.right - pad,
                bottom: mid_y + 24.0,
            },
            if cw >= 460.0 { 19.0 } else { 16.5 },
            700,
            rgba(255, 255, 255, 0.98),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            true,
            Some(-0.01),
            drop_shadow,
        );
        if let Some(n) = next {
            draw_text(
                dw,
                rt,
                n,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: mid_y + 24.0,
                    right: card.right - pad,
                    bottom: card.bottom - 10.0,
                },
                12.5,
                500,
                rgba(255, 255, 255, 0.40),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                false,
                false,
                false,
                None,
                drop_shadow,
            );
        }
    } else {
        let msg = if !has_track {
            "Play a track to see live synced lyrics"
        } else if !media.lyrics_status.is_empty() && media.lyrics_status != "Idle" {
            &media.lyrics_status
        } else {
            "Searching synced lyrics..."
        };
        draw_text(
            dw,
            rt,
            msg,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + 46.0,
                right: card.right - pad,
                bottom: card.bottom - 14.0,
            },
            14.5,
            600,
            rgba(216, 216, 224, 0.78),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            true,
            None,
            drop_shadow,
        );
    }
}

pub fn render_photo_frame(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    photo_bmp: Option<&ID2D1Bitmap>,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let caption = settings
        .get("caption")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    if let Some(bmp) = photo_bmp {
        let bsize = unsafe { bmp.GetSize() };
        let bw = bsize.width.max(1.0);
        let bh = bsize.height.max(1.0);
        // Aspect-fill crop within card rect (card surface already pushed rounded G2 clip!)
        let scale = (cw / bw).max(ch / bh);
        let dw_px = bw * scale;
        let dh_px = bh * scale;
        let dest = D2D_RECT_F {
            left: card.left + (cw - dw_px) * 0.5,
            top: card.top + (ch - dh_px) * 0.5,
            right: card.left + (cw + dw_px) * 0.5,
            bottom: card.top + (ch + dh_px) * 0.5,
        };
        unsafe {
            rt.DrawBitmap(
                bmp,
                Some(&dest),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        if !caption.is_empty() {
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: card.left,
                    top: card.bottom - 38.0,
                    right: card.right,
                    bottom: card.bottom,
                },
                0.0,
                rgba(6, 6, 8, 0.58),
            );
            draw_text(
                dw,
                rt,
                caption,
                D2D_RECT_F {
                    left: card.left + 14.0,
                    top: card.bottom - 32.0,
                    right: card.right - 14.0,
                    bottom: card.bottom - 8.0,
                },
                12.0,
                600,
                rgba(248, 248, 250, 0.96),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
                false,
                false,
                None,
                true,
            );
        }
        push_hit(hits, "photo_next", card, card);
    } else {
        let pad = 16.0;
        draw_widget_icon(
            d2d,
            rt,
            WidgetIcon::PhotoStack,
            D2D_RECT_F {
                left: card.left + cw * 0.5 - 16.0,
                top: card.top + ch * 0.5 - 26.0,
                right: card.left + cw * 0.5 + 16.0,
                bottom: card.top + ch * 0.5 + 6.0,
            },
            accent,
            rgba(255, 255, 255, 0.45),
        );
        draw_text(
            dw,
            rt,
            "Choose a photo or folder in Studio",
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + ch * 0.5 + 12.0,
                right: card.right - pad,
                bottom: card.bottom - pad,
            },
            11.5,
            500,
            rgba(162, 162, 170, 0.88),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            true,
            None,
            false,
        );
    }
}

pub fn resolve_photo_path(source_path: &str, index: usize) -> Option<String> {
    let trimmed = source_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let p = Path::new(trimmed);
    if p.is_file() {
        return Some(trimmed.to_string());
    }
    if p.is_dir() {
        let mut imgs = Vec::new();
        if let Ok(rd) = fs::read_dir(p) {
            for ent in rd.flatten() {
                let fp = ent.path();
                if fp.is_file() {
                    let ext = fp
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
                        imgs.push(fp.to_string_lossy().to_string());
                    }
                }
            }
        }
        imgs.sort();
        if !imgs.is_empty() {
            return Some(imgs[index % imgs.len()].clone());
        }
    }
    None
}
