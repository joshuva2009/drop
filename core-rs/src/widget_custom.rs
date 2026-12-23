use super::*;
use crate::audio_visualizer::BAND_COUNT;
use crate::gif_player::GifFrame;
use crate::island_icons::{
    decode_image_bytes_to_bgra, draw_bgra_thumb_rounded, draw_line, fill_circle,
    fill_rounded_rect, stroke_circle, stroke_rounded_rect, DecodedThumb,
};
use windows::Win32::Graphics::Direct2D::{D2D1_CAP_STYLE_ROUND, D2D1_STROKE_STYLE_PROPERTIES};
use windows::Win32::Graphics::DirectWrite::DWRITE_WORD_WRAPPING_NO_WRAP;

#[derive(Clone, Copy)]
pub struct WidgetLiveExtras<'a> {
    pub bands: &'a [f32; BAND_COUNT],
    pub gif_frame: Option<&'a GifFrame>,
    pub playtime_rows: &'a [(String, String, f32)],
    pub playtime_total: &'a str,
    pub eq_phase: u32,
}

impl Default for WidgetLiveExtras<'static> {
    fn default() -> Self {
        static ZERO_BANDS: [f32; BAND_COUNT] = [0.0; BAND_COUNT];
        static EMPTY_ROWS: [(String, String, f32); 0] = [];
        Self {
            bands: &ZERO_BANDS,
            gif_frame: None,
            playtime_rows: &EMPTY_ROWS,
            playtime_total: "0m",
            eq_phase: 0,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw_custom_element(
    d2d: &ID2D1Factory,
    wic: &IWICImagingFactory,
    dwrite: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    el: &WidgetElement,
    cfg: &MountedWidgetConfig,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
    use_24h: bool,
    extras: &WidgetLiveExtras<'_>,
) {
    match el.kind.as_str() {
        "custom_visualizer" => draw_visualizer(
            rt,
            dwrite,
            el,
            cfg,
            bg_col,
            fg_col,
            accent_col,
            border_col,
            providers,
            extras,
        ),
        "custom_mond" => draw_mond(rt, dwrite, el, cfg, fg_col, providers, use_24h),
        "custom_nothing" => {
            draw_nothing(rt, dwrite, el, cfg, bg_col, fg_col, border_col, providers, use_24h)
        }
        "custom_gauges" => draw_gauges(
            d2d,
            rt,
            dwrite,
            el,
            bg_col,
            fg_col,
            accent_col,
            border_col,
            providers,
        ),
        "custom_cleartext" => draw_cleartext(
            d2d,
            wic,
            rt,
            dwrite,
            el,
            bg_col,
            fg_col,
            accent_col,
            border_col,
            providers,
            extras,
        ),
        "custom_gif" => {
            draw_gif_widget(d2d, rt, dwrite, el, bg_col, fg_col, border_col, extras)
        }
        "custom_playtime" => {
            draw_playtime(rt, dwrite, el, bg_col, fg_col, accent_col, border_col, extras)
        }
        "custom_social" => {
            draw_social(rt, dwrite, el, bg_col, fg_col, accent_col, border_col, providers)
        }
        "custom_ticker" => {
            draw_ticker(rt, dwrite, el, bg_col, fg_col, border_col, providers)
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_txt(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    size: f32,
    weight: u32,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) {
    if text.is_empty() {
        return;
    }
    let fam_w: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
    let Ok(fmt) = dwrite.CreateTextFormat(
        PCWSTR(fam_w.as_ptr()),
        None,
        DWRITE_FONT_WEIGHT(weight as i32),
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size.max(6.0),
        w!("en-US"),
    ) else {
        return;
    };
    let _ = fmt.SetTextAlignment(align);
    let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
        return;
    };
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let rect = D2D_RECT_F {
        left: x,
        top: y,
        right: x + w.max(8.0),
        bottom: y + h.max(size * 1.4),
    };
    rt.DrawText(
        &utf16,
        &fmt,
        &rect,
        &brush,
        D2D1_DRAW_TEXT_OPTIONS_CLIP,
        DWRITE_MEASURING_MODE_NATURAL,
    );
}

fn draw_card_bg(
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    bg_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
) {
    unsafe {
        fill_rounded_rect(rt, x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, bg_col);
        if let Some(bc) = border_col {
            stroke_rounded_rect(rt, x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, 1.0, bc);
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_visualizer(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    cfg: &MountedWidgetConfig,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
    extras: &WidgetLiveExtras<'_>,
) {
    let pcfg = providers.providers_config();
    let style = el
        .style
        .as_deref()
        .unwrap_or(pcfg.visualizer_style.as_str());
    let is_circle = style == "circle" || (el.w - el.h).abs() < 12.0;
    let bar_accent = if cfg.skin == "play" {
        accent_col
    } else if !pcfg.visualizer_accent.trim().is_empty() {
        parse_hex_color(&pcfg.visualizer_accent, Some(0.95))
    } else {
        accent_col
    };

    if is_circle {
        let cx = el.x + el.w * 0.5;
        let cy = el.y + el.h * 0.5;
        let inner_r = (el.w.min(el.h) * 0.27).max(36.0);
        let max_len = (el.w.min(el.h) * 0.20).max(20.0);

        fill_circle(
            rt,
            cx,
            cy,
            inner_r,
            D2D1_COLOR_F {
                r: bg_col.r,
                g: bg_col.g,
                b: bg_col.b,
                a: 0.72,
            },
        );
        if let Some(bc) = border_col {
            stroke_circle(rt, cx, cy, inner_r, 1.0, bc);
        }

        for i in 0..BAND_COUNT {
            let amp = extras.bands[i].clamp(0.04, 1.0);
            let ang = (std::f32::consts::TAU * i as f32 / BAND_COUNT as f32)
                - std::f32::consts::FRAC_PI_2;
            let len = 4.0 + amp * max_len;
            let x1 = cx + ang.cos() * (inner_r + 4.0);
            let y1 = cy + ang.sin() * (inner_r + 4.0);
            let x2 = cx + ang.cos() * (inner_r + 4.0 + len);
            let y2 = cy + ang.sin() * (inner_r + 4.0 + len);
            let col = D2D1_COLOR_F {
                r: bar_accent.r,
                g: bar_accent.g,
                b: bar_accent.b,
                a: 0.45 + 0.55 * amp,
            };
            draw_line(rt, x1, y1, x2, y2, 3.2, col);
        }

        let time_s = providers.resolve_text("clock.time_24h", true);
        draw_txt(
            rt,
            dwrite,
            &time_s,
            cx - 44.0,
            cy - 14.0,
            88.0,
            24.0,
            "Inter",
            18.0,
            500,
            fg_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    } else {
        // Vertical Monstercat / Fountain of Colors bars
        let panel_bg = D2D1_COLOR_F {
            r: bg_col.r,
            g: bg_col.g,
            b: bg_col.b,
            a: 0.58,
        };
        draw_card_bg(rt, el.x, el.y, el.w, el.h, 14.0, panel_bg, border_col);

        let pad_x = 16.0;
        let pad_y = 14.0;
        let usable_w = (el.w - pad_x * 2.0).max(64.0);
        let usable_h = (el.h - pad_y * 2.0).max(32.0);
        let gap = 3.0;
        let bar_w = ((usable_w - gap * (BAND_COUNT as f32 - 1.0)) / BAND_COUNT as f32).max(3.0);
        let mirrored = pcfg.visualizer_style == "mirrored";

        for i in 0..BAND_COUNT {
            let amp = extras.bands[i].clamp(0.03, 1.0);
            let bx = el.x + pad_x + (i as f32) * (bar_w + gap);
            let bh = (4.0 + amp * (usable_h - 8.0)).min(usable_h);
            let col = D2D1_COLOR_F {
                r: bar_accent.r,
                g: bar_accent.g,
                b: bar_accent.b,
                a: 0.42 + 0.58 * amp,
            };
            if mirrored {
                let by = el.y + pad_y + (usable_h - bh) * 0.5;
                fill_rounded_rect(rt, bx, by, bar_w, bh, bar_w * 0.5, col);
            } else {
                let by = el.y + pad_y + usable_h - bh;
                fill_rounded_rect(rt, bx, by, bar_w, bh, bar_w * 0.5, col);
                // Subtle bottom reflection
                let refl_h = (bh * 0.22).min(10.0);
                fill_rounded_rect(
                    rt,
                    bx,
                    el.y + pad_y + usable_h - refl_h + 4.0,
                    bar_w,
                    refl_h * 0.6,
                    bar_w * 0.5,
                    D2D1_COLOR_F {
                        r: col.r,
                        g: col.g,
                        b: col.b,
                        a: 0.14,
                    },
                );
            }
        }
    }
}

unsafe fn draw_mond(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    cfg: &MountedWidgetConfig,
    fg_col: D2D1_COLOR_F,
    providers: &DataProviders,
    use_24h: bool,
) {
    let day = providers.resolve_text("clock.weekday_spaced", use_24h);
    let date = providers.resolve_text("clock.date_long", use_24h);
    let time = providers.resolve_text("clock.time_24h", use_24h);

    let main_col = if cfg.skin == "mono" && cfg.surface == "paper" {
        parse_hex_color("#0A0A0C", Some(0.95))
    } else {
        fg_col
    };
    let muted_col = D2D1_COLOR_F {
        r: main_col.r,
        g: main_col.g,
        b: main_col.b,
        a: 0.72,
    };
    let shadow = D2D1_COLOR_F {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.55,
    };

    draw_txt(
        rt,
        dwrite,
        &day,
        el.x + 1.5,
        el.y + 11.5,
        el.w,
        44.0,
        "Inter",
        30.0,
        700,
        shadow,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );
    draw_txt(
        rt,
        dwrite,
        &day,
        el.x,
        el.y + 10.0,
        el.w,
        44.0,
        "Inter",
        30.0,
        700,
        main_col,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );

    draw_txt(
        rt,
        dwrite,
        &date,
        el.x + 1.0,
        el.y + 57.0,
        el.w,
        22.0,
        "JetBrains Mono",
        12.0,
        500,
        shadow,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );
    draw_txt(
        rt,
        dwrite,
        &date,
        el.x,
        el.y + 56.0,
        el.w,
        22.0,
        "JetBrains Mono",
        12.0,
        500,
        muted_col,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );

    let time_line = format!("—  {time}  —");
    draw_txt(
        rt,
        dwrite,
        &time_line,
        el.x,
        el.y + 84.0,
        el.w,
        22.0,
        "JetBrains Mono",
        12.5,
        500,
        muted_col,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_nothing(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    cfg: &MountedWidgetConfig,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
    use_24h: bool,
) {
    draw_card_bg(rt, el.x, el.y, el.w, el.h, 20.0, bg_col, border_col);

    let time_s = providers.resolve_text("clock.time_24h", use_24h);
    let bat_s = providers.resolve_text("battery.pc_pct", use_24h);
    let temp_s = providers.resolve_text("weather.temp", use_24h);
    let date_s = providers.resolve_text("clock.date_short", use_24h);

    let dot_off = D2D1_COLOR_F {
        r: fg_col.r,
        g: fg_col.g,
        b: fg_col.b,
        a: 0.12,
    };
    let nothing_red = D2D1_COLOR_F {
        r: 0.88,
        g: 0.11,
        b: 0.28,
        a: 1.0,
    };

    // Header date + signature Nothing red dot
    let dot_accent = if cfg.surface == "paper" {
        nothing_red
    } else {
        nothing_red
    };
    fill_circle(rt, el.x + 22.0, el.y + 20.0, 3.5, dot_accent);
    draw_txt(
        rt,
        dwrite,
        &date_s,
        el.x + 32.0,
        el.y + 13.0,
        el.w - 48.0,
        16.0,
        "JetBrains Mono",
        9.5,
        600,
        D2D1_COLOR_F {
            r: fg_col.r,
            g: fg_col.g,
            b: fg_col.b,
            a: 0.65,
        },
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );

    // 5x7 dot-matrix clock readout in center
    draw_dot_matrix_text(rt, &time_s, el.x + 22.0, el.y + 38.0, 6.2, 2.2, fg_col, dot_off);

    // Bottom dot-matrix stats (Temp + Battery)
    let sub = format!("{temp_s}  {bat_s}");
    draw_dot_matrix_text(
        rt,
        &sub,
        el.x + 22.0,
        el.y + 92.0,
        2.6,
        0.95,
        D2D1_COLOR_F {
            r: fg_col.r,
            g: fg_col.g,
            b: fg_col.b,
            a: 0.85,
        },
        D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        },
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_gauges(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
) {
    draw_card_bg(rt, el.x, el.y, el.w, el.h, 16.0, bg_col, border_col);
    let snap = providers.system_snapshot();
    let muted = D2D1_COLOR_F {
        r: fg_col.r,
        g: fg_col.g,
        b: fg_col.b,
        a: 0.55,
    };
    let track = D2D1_COLOR_F {
        r: fg_col.r,
        g: fg_col.g,
        b: fg_col.b,
        a: 0.14,
    };

    let stroke_style = d2d
        .CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            },
            None,
        )
        .ok();

    let metrics = [
        ("CPU", snap.cpu_pct, accent_col),
        ("RAM", snap.ram_pct, parse_hex_color("#38BDF8", None)),
        ("VRAM", snap.gpu_vram_pct, parse_hex_color("#F59E0B", None)),
    ];

    let step = el.w / 3.0;
    for (idx, (lbl, pct, ring_col)) in metrics.iter().enumerate() {
        let cx = el.x + step * (idx as f32 + 0.5);
        let cy = el.y + 48.0;
        let r = 27.0;
        stroke_circle(rt, cx, cy, r, 5.0, track);
        let prog = (*pct as f32 / 100.0).clamp(0.02, 1.0);
        if let Ok(geo) = build_arc_geometry(d2d, cx, cy, r, prog) {
            if let Ok(br) = rt.CreateSolidColorBrush(ring_col, None) {
                rt.DrawGeometry(&geo, &br, 5.0, stroke_style.as_ref());
            }
        }
        draw_txt(
            rt,
            dwrite,
            &format!("{pct}%"),
            cx - 26.0,
            cy - 10.0,
            52.0,
            18.0,
            "JetBrains Mono",
            12.0,
            600,
            fg_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        draw_txt(
            rt,
            dwrite,
            lbl,
            cx - 26.0,
            cy + 29.0,
            52.0,
            14.0,
            "JetBrains Mono",
            9.0,
            600,
            muted,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    }

    // Bottom Network Up/Down + 16-sample Sparkline
    let net_label = format!(
        "↓ {:.0} KB/s  ↑ {:.0} KB/s",
        snap.net_down_kbps, snap.net_up_kbps
    );
    draw_txt(
        rt,
        dwrite,
        &net_label,
        el.x + 14.0,
        el.y + el.h - 24.0,
        170.0,
        16.0,
        "JetBrains Mono",
        9.0,
        500,
        muted,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );

    let sp_x = el.x + 190.0;
    let sp_w = el.w - 204.0;
    let sp_y = el.y + el.h - 24.0;
    let sp_h = 14.0;
    let max_k = snap
        .net_history
        .iter()
        .copied()
        .fold(10.0_f32, f32::max);
    for i in 0..15usize {
        let x1 = sp_x + (i as f32 / 15.0) * sp_w;
        let x2 = sp_x + ((i + 1) as f32 / 15.0) * sp_w;
        let y1 = sp_y + sp_h - (snap.net_history[i] / max_k).clamp(0.0, 1.0) * sp_h;
        let y2 = sp_y + sp_h - (snap.net_history[i + 1] / max_k).clamp(0.0, 1.0) * sp_h;
        draw_line(rt, x1, y1, x2, y2, 1.5, accent_col);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_cleartext(
    d2d: &ID2D1Factory,
    wic: &IWICImagingFactory,
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
    extras: &WidgetLiveExtras<'_>,
) {
    let glass = D2D1_COLOR_F {
        r: bg_col.r,
        g: bg_col.g,
        b: bg_col.b,
        a: 0.78,
    };
    draw_card_bg(rt, el.x, el.y, el.w, el.h, 18.0, glass, border_col);

    let snap = providers.media_snapshot_clone();
    let art_r = D2D_RECT_F {
        left: el.x + 14.0,
        top: el.y + 14.0,
        right: el.x + 82.0,
        bottom: el.y + 82.0,
    };

    if !snap.artwork_bytes.is_empty() {
        if let Some(thumb) = decode_image_bytes_to_bgra(wic, &snap.artwork_bytes, 68, 68) {
            draw_bgra_thumb_rounded(d2d, rt, &thumb, art_r, 12.0);
        }
    } else {
        fill_rounded_rect(
            rt,
            art_r.left,
            art_r.top,
            68.0,
            68.0,
            12.0,
            D2D1_COLOR_F {
                r: fg_col.r,
                g: fg_col.g,
                b: fg_col.b,
                a: 0.08,
            },
        );
        draw_txt(
            rt,
            dwrite,
            "♪",
            art_r.left,
            art_r.top + 16.0,
            68.0,
            34.0,
            "Segoe UI",
            24.0,
            400,
            accent_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    }

    let title = if snap.title.is_empty() {
        "Nothing Playing".to_string()
    } else {
        snap.title
    };
    let artist = if snap.artist.is_empty() {
        "No active media session".to_string()
    } else {
        snap.artist
    };

    draw_txt(
        rt,
        dwrite,
        &title,
        el.x + 96.0,
        el.y + 22.0,
        el.w - 142.0,
        24.0,
        "Inter",
        15.0,
        600,
        fg_col,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    draw_txt(
        rt,
        dwrite,
        &artist,
        el.x + 96.0,
        el.y + 46.0,
        el.w - 142.0,
        20.0,
        "Inter",
        12.0,
        400,
        D2D1_COLOR_F {
            r: fg_col.r,
            g: fg_col.g,
            b: fg_col.b,
            a: 0.65,
        },
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );

    // 4-bar mini animated equalizer when playing
    let playing = snap.status.eq_ignore_ascii_case("playing");
    for b in 0..4u32 {
        let bx = el.x + el.w - 34.0 + (b as f32) * 5.0;
        let frac = if playing {
            let phase = (extras.eq_phase + b * 2) % 6;
            [0.35_f32, 0.72, 1.0, 0.58, 0.85, 0.42][phase as usize]
        } else {
            0.25
        };
        let bh = 18.0 * frac;
        fill_rounded_rect(
            rt,
            bx,
            el.y + 58.0 - bh,
            3.0,
            bh,
            1.5,
            if playing {
                accent_col
            } else {
                D2D1_COLOR_F {
                    r: fg_col.r,
                    g: fg_col.g,
                    b: fg_col.b,
                    a: 0.28,
                }
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_gif_widget(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    extras: &WidgetLiveExtras<'_>,
) {
    draw_card_bg(rt, el.x, el.y, el.w, el.h, 18.0, bg_col, border_col);
    if let Some(frame) = extras.gif_frame {
        let thumb = DecodedThumb {
            w: frame.w,
            h: frame.h,
            bgra: frame.bgra.clone(),
        };
        let dst = D2D_RECT_F {
            left: el.x + 6.0,
            top: el.y + 6.0,
            right: el.x + el.w - 6.0,
            bottom: el.y + el.h - 6.0,
        };
        draw_bgra_thumb_rounded(d2d, rt, &thumb, dst, 14.0);
    } else {
        draw_txt(
            rt,
            dwrite,
            "GIF",
            el.x,
            el.y + el.h * 0.5 - 16.0,
            el.w,
            24.0,
            "JetBrains Mono",
            16.0,
            600,
            fg_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        draw_txt(
            rt,
            dwrite,
            "Select .gif in Studio",
            el.x + 12.0,
            el.y + el.h * 0.5 + 10.0,
            el.w - 24.0,
            18.0,
            "Inter",
            10.5,
            400,
            D2D1_COLOR_F {
                r: fg_col.r,
                g: fg_col.g,
                b: fg_col.b,
                a: 0.55,
            },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_playtime(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    extras: &WidgetLiveExtras<'_>,
) {
    draw_card_bg(rt, el.x, el.y, el.w, el.h, 16.0, bg_col, border_col);
    let muted = D2D1_COLOR_F {
        r: fg_col.r,
        g: fg_col.g,
        b: fg_col.b,
        a: 0.55,
    };

    draw_txt(
        rt,
        dwrite,
        "PLAY TIME · TODAY",
        el.x + 16.0,
        el.y + 12.0,
        150.0,
        14.0,
        "JetBrains Mono",
        9.0,
        600,
        muted,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    draw_txt(
        rt,
        dwrite,
        extras.playtime_total,
        el.x + el.w - 96.0,
        el.y + 12.0,
        80.0,
        14.0,
        "JetBrains Mono",
        9.5,
        600,
        accent_col,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    );

    if extras.playtime_rows.is_empty() {
        draw_txt(
            rt,
            dwrite,
            "Tracking active apps cleanly…",
            el.x + 16.0,
            el.y + 66.0,
            el.w - 32.0,
            20.0,
            "Inter",
            11.5,
            400,
            muted,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        return;
    }

    for (idx, (name, dur, frac)) in extras.playtime_rows.iter().take(3).enumerate() {
        let ry = el.y + 38.0 + (idx as f32) * 38.0;
        draw_txt(
            rt,
            dwrite,
            name,
            el.x + 16.0,
            ry,
            el.w - 104.0,
            16.0,
            "Inter",
            11.5,
            500,
            fg_col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );
        draw_txt(
            rt,
            dwrite,
            dur,
            el.x + el.w - 86.0,
            ry,
            70.0,
            16.0,
            "JetBrains Mono",
            10.0,
            600,
            muted,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        );
        let bw = el.w - 32.0;
        fill_rounded_rect(
            rt,
            el.x + 16.0,
            ry + 19.0,
            bw,
            5.0,
            2.5,
            D2D1_COLOR_F {
                r: fg_col.r,
                g: fg_col.g,
                b: fg_col.b,
                a: 0.12,
            },
        );
        fill_rounded_rect(
            rt,
            el.x + 16.0,
            ry + 19.0,
            (bw * *frac).max(6.0),
            5.0,
            2.5,
            accent_col,
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_social(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
) {
    draw_card_bg(rt, el.x, el.y, el.w, el.h, 16.0, bg_col, border_col);
    let snap = providers.social_snapshot();
    let muted = D2D1_COLOR_F {
        r: fg_col.r,
        g: fg_col.g,
        b: fg_col.b,
        a: 0.58,
    };

    draw_txt(
        rt,
        dwrite,
        &snap.handle,
        el.x + 18.0,
        el.y + 14.0,
        el.w - 92.0,
        16.0,
        "JetBrains Mono",
        10.5,
        600,
        muted,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    draw_txt(
        rt,
        dwrite,
        &snap.platform.to_uppercase(),
        el.x + el.w - 78.0,
        el.y + 14.0,
        60.0,
        16.0,
        "JetBrains Mono",
        9.0,
        600,
        accent_col,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    );
    draw_txt(
        rt,
        dwrite,
        &snap.count_display,
        el.x + 18.0,
        el.y + 38.0,
        el.w - 36.0,
        36.0,
        "Inter",
        30.0,
        600,
        fg_col,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    draw_txt(
        rt,
        dwrite,
        &snap.label,
        el.x + 18.0,
        el.y + 78.0,
        el.w - 36.0,
        16.0,
        "JetBrains Mono",
        9.5,
        500,
        muted,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
}

unsafe fn draw_ticker(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    el: &WidgetElement,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
) {
    draw_card_bg(rt, el.x, el.y, el.w, el.h, 16.0, bg_col, border_col);
    let snap = providers.ticker_snapshot();
    let delta_col = if snap.positive {
        parse_hex_color("#22C55E", None)
    } else {
        parse_hex_color("#EF4444", None)
    };
    draw_txt(
        rt,
        dwrite,
        &snap.symbol,
        el.x + 18.0,
        el.y + 14.0,
        90.0,
        18.0,
        "JetBrains Mono",
        11.5,
        700,
        D2D1_COLOR_F {
            r: fg_col.r,
            g: fg_col.g,
            b: fg_col.b,
            a: 0.72,
        },
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    fill_rounded_rect(
        rt,
        el.x + el.w - 86.0,
        el.y + 13.0,
        68.0,
        20.0,
        10.0,
        D2D1_COLOR_F {
            r: delta_col.r,
            g: delta_col.g,
            b: delta_col.b,
            a: 0.18,
        },
    );
    draw_txt(
        rt,
        dwrite,
        &snap.delta_pct,
        el.x + el.w - 86.0,
        el.y + 15.0,
        68.0,
        16.0,
        "JetBrains Mono",
        9.5,
        600,
        delta_col,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );
    draw_txt(
        rt,
        dwrite,
        &snap.price,
        el.x + 18.0,
        el.y + 44.0,
        el.w - 36.0,
        36.0,
        "Inter",
        28.0,
        600,
        fg_col,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    draw_txt(
        rt,
        dwrite,
        "USD · 24H",
        el.x + 18.0,
        el.y + 82.0,
        el.w - 36.0,
        14.0,
        "JetBrains Mono",
        9.0,
        500,
        D2D1_COLOR_F {
            r: fg_col.r,
            g: fg_col.g,
            b: fg_col.b,
            a: 0.45,
        },
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_dot_matrix_text(
    rt: &ID2D1RenderTarget,
    text: &str,
    start_x: f32,
    start_y: f32,
    pitch: f32,
    dot_r: f32,
    on_col: D2D1_COLOR_F,
    off_col: D2D1_COLOR_F,
) {
    let mut cx = start_x;
    for ch in text.chars() {
        let rows = glyph_5x7(ch.to_ascii_uppercase());
        let cols = if matches!(ch, ':' | '.' | ' ') { 3 } else { 5 };
        for (ry, row_bits) in rows.iter().enumerate() {
            for rx in 0..cols {
                let bit = 1u8 << (4 - rx);
                let active = (row_bits & bit) != 0;
                if active {
                    fill_circle(rt, cx + (rx as f32) * pitch, start_y + (ry as f32) * pitch, dot_r, on_col);
                } else if off_col.a > 0.01 {
                    fill_circle(rt, cx + (rx as f32) * pitch, start_y + (ry as f32) * pitch, dot_r * 0.8, off_col);
                }
            }
        }
        cx += ((cols as f32) + 1.5) * pitch;
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        ':' => [0b00000, 0b01000, 0b01000, 0b00000, 0b01000, 0b01000, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01000, 0b01000],
        '°' => [0b01100, 0b10010, 0b10010, 0b01100, 0b00000, 0b00000, 0b00000],
        '%' => [0b11001, 0b11010, 0b00100, 0b00100, 0b01011, 0b10011, 0b00000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11110, 0b00000, 0b00000, 0b00000],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        _ => [0; 7],
    }
}
