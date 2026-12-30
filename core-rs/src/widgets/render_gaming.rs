use super::data_bus::WidgetDataBus;
use super::surface::{
    draw_line, draw_progress_arc, draw_text, fill_circle, fill_rounded_rect, push_hit, rgba,
    stroke_rounded_rect,
};
use super::types::HitRegion;
use serde_json::Value;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1RenderTarget};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

pub fn render_gaming_fps_hud(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    bus: &WidgetDataBus,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    settings: &Value,
) {
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 16.0;
    let show_graph = settings
        .get("show_graph")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let target_hz = settings
        .get("target_hz")
        .and_then(|v| v.as_u64())
        .unwrap_or(144)
        .clamp(30, 360) as f32;

    let cpu = bus.telemetry.cpu_pct.clamp(0.0, 100.0);
    let vram = bus.telemetry.gpu_vram_pct.min(100);
    let ram = bus.telemetry.ram_pct.clamp(0.0, 100.0);
    let load_factor = (cpu * 0.45 + vram as f32 * 0.55) / 100.0;
    let est_fps = (target_hz * (1.0 - load_factor * 0.28)).round().max(30.0) as u32;
    let frametime_ms = 1000.0 / (est_fps as f32).max(1.0);

    // Header
    draw_text(
        dw,
        rt,
        "PERFORMANCE HUD",
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + 12.0,
            right: card.right - pad - 70.0,
            bottom: card.top + 28.0,
        },
        10.0,
        700,
        rgba(160, 165, 178, 0.90),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        true,
        false,
        None,
        false,
    );

    draw_text(
        dw,
        rt,
        &format!("{:.1} ms", frametime_ms),
        D2D_RECT_F {
            left: card.right - pad - 76.0,
            top: card.top + 12.0,
            right: card.right - pad,
            bottom: card.top + 28.0,
        },
        10.5,
        600,
        accent,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
        true,
        true,
        false,
        None,
        false,
    );

    // Big FPS number + label
    draw_text(
        dw,
        rt,
        &format!("{est_fps}"),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + 30.0,
            right: card.left + 116.0,
            bottom: card.top + 76.0,
        },
        36.0,
        700,
        rgba(248, 249, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        true,
        false,
        false,
        None,
        false,
    );
    draw_text(
        dw,
        rt,
        "FPS",
        D2D_RECT_F {
            left: card.left + pad + 72.0,
            top: card.top + 48.0,
            right: card.left + 140.0,
            bottom: card.top + 70.0,
        },
        11.0,
        700,
        rgba(155, 160, 172, 0.85),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        None,
        false,
    );

    // Right metric pills: GPU / CPU / RAM
    let metrics = [
        ("GPU", format!("{vram}%"), rgba(94, 234, 212, 0.95)),
        ("CPU", format!("{:.0}%", cpu), rgba(147, 197, 253, 0.95)),
        (
            "RAM",
            format!("{:.0}%", ram),
            rgba(253, 224, 71, 0.92),
        ),
    ];
    let pill_w = ((cw - pad * 2.0 - 116.0) / 3.0).max(46.0);
    let pill_start_x = card.right - pad - pill_w * 3.0 - 12.0;
    for (i, (lbl, val, col)) in metrics.iter().enumerate() {
        let px = pill_start_x + i as f32 * (pill_w + 6.0);
        let box_r = D2D_RECT_F {
            left: px,
            top: card.top + 34.0,
            right: px + pill_w,
            bottom: card.top + 74.0,
        };
        fill_rounded_rect(rt, box_r, 8.0, rgba(255, 255, 255, 0.06));
        draw_text(
            dw,
            rt,
            lbl,
            D2D_RECT_F {
                left: box_r.left,
                top: box_r.top + 5.0,
                right: box_r.right,
                bottom: box_r.top + 18.0,
            },
            9.0,
            700,
            rgba(160, 165, 178, 0.85),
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
            val,
            D2D_RECT_F {
                left: box_r.left,
                top: box_r.top + 18.0,
                right: box_r.right,
                bottom: box_r.bottom - 3.0,
            },
            13.0,
            700,
            *col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
            true,
            false,
            None,
            false,
        );
    }

    // Bottom rolling frame-pacing / load bars
    if show_graph && ch >= 130.0 {
        let graph_top = card.top + 88.0;
        let graph_h = (card.bottom - 14.0 - graph_top).max(24.0);
        let graph_w = cw - pad * 2.0;
        let n = bus.telemetry.cpu_history.len();
        let step = graph_w / n as f32;
        for (i, &val) in bus.telemetry.cpu_history.iter().enumerate() {
            let norm = (val / 100.0).clamp(0.10, 1.0);
            let bh = (graph_h * norm).max(4.0);
            let bx = card.left + pad + i as f32 * step;
            let bar_r = D2D_RECT_F {
                left: bx + 1.0,
                top: graph_top + (graph_h - bh),
                right: (bx + step - 1.5).max(bx + 2.0),
                bottom: graph_top + graph_h,
            };
            let alpha = 0.35 + 0.55 * (i as f32 / n.max(1) as f32);
            fill_rounded_rect(
                rt,
                bar_r,
                2.0,
                rgba(
                    (accent.r * 255.0) as u8,
                    (accent.g * 255.0) as u8,
                    (accent.b * 255.0) as u8,
                    alpha,
                ),
            );
        }
        let _ = d2d;
    }
}

pub fn render_gaming_system_rings(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    bus: &WidgetDataBus,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    settings: &Value,
) {
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 14.0;
    let mode = settings
        .get("accent_mode")
        .and_then(|v| v.as_str())
        .unwrap_or("tactical");

    let cpu = bus.telemetry.cpu_pct.clamp(0.0, 100.0);
    let vram = bus.telemetry.gpu_vram_pct.min(100) as f32;
    let ram = bus.telemetry.ram_pct.clamp(0.0, 100.0);

    let (c_cpu, c_gpu, c_ram) = match mode {
        "mono" => (
            rgba(244, 244, 248, 0.95),
            rgba(200, 204, 212, 0.90),
            rgba(155, 160, 170, 0.85),
        ),
        "neon_mint" => (
            rgba(94, 234, 212, 0.96),
            rgba(52, 211, 153, 0.96),
            rgba(167, 243, 208, 0.90),
        ),
        "cyber_amber" => (
            rgba(251, 191, 36, 0.96),
            rgba(244, 114, 182, 0.95),
            rgba(56, 189, 248, 0.95),
        ),
        _ => (
            accent,
            rgba(94, 234, 212, 0.95),
            rgba(147, 197, 253, 0.95),
        ),
    };

    let items = [
        ("CPU", cpu, format!("{:.0}%", cpu), c_cpu),
        ("GPU", vram, format!("{:.0}%", vram), c_gpu),
        (
            "RAM",
            ram,
            format!("{:.1}G", bus.telemetry.ram_used_gb),
            c_ram,
        ),
    ];

    let col_w = (cw - pad * 2.0) / 3.0;
    let r = if cw < 220.0 { 22.0 } else { 34.0 };
    let cy = card.top + ch * 0.45;
    let stroke = if cw < 220.0 { 4.5 } else { 6.5 };

    for (i, (label, pct, sub, col)) in items.iter().enumerate() {
        let cx = card.left + pad + (i as f32 + 0.5) * col_w;
        draw_progress_arc(
            d2d,
            rt,
            cx,
            cy,
            r,
            (*pct / 100.0).clamp(0.03, 1.0),
            stroke,
            rgba(255, 255, 255, 0.10),
            *col,
        );
        draw_text(
            dw,
            rt,
            &format!("{:.0}%", pct),
            D2D_RECT_F {
                left: cx - r,
                top: cy - 11.0,
                right: cx + r,
                bottom: cy + 11.0,
            },
            if cw < 220.0 { 11.0 } else { 15.0 },
            700,
            rgba(246, 247, 250, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
            true,
            false,
            None,
            false,
        );
        draw_text(
            dw,
            rt,
            &format!("{label} · {sub}"),
            D2D_RECT_F {
                left: cx - col_w * 0.48,
                top: cy + r + 8.0,
                right: cx + col_w * 0.48,
                bottom: card.bottom - 6.0,
            },
            if cw < 220.0 { 9.5 } else { 11.0 },
            600,
            rgba(170, 175, 188, 0.90),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
            true,
            false,
            None,
            false,
        );
    }
}

pub fn render_gaming_audio_reactive(
    _d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    bands: &[f32],
    active: bool,
    st: &SYSTEMTIME,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    settings: &Value,
) {
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let cx = card.left + cw * 0.5;
    let cy = card.top + ch * 0.5;
    let min_dim = cw.min(ch);
    let inner_r = min_dim * 0.25;
    let max_bar = min_dim * 0.20;
    let show_clock = settings
        .get("show_clock")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let ink_mode = settings
        .get("ink")
        .and_then(|v| v.as_str())
        .unwrap_or("accent");

    let bar_col = match ink_mode {
        "light" => rgba(255, 255, 255, 0.92),
        "dark" => rgba(15, 17, 21, 0.90),
        _ => accent,
    };

    let bar_count = 36usize;
    for i in 0..bar_count {
        let angle = (i as f32 / bar_count as f32) * std::f32::consts::TAU
            - std::f32::consts::FRAC_PI_2;
        let band_idx = (i * bands.len().max(1)) / bar_count;
        let raw_amp = if active && !bands.is_empty() {
            bands[band_idx.min(bands.len() - 1)].clamp(0.05, 1.0)
        } else {
            // Calm subtle geometric halo when silent
            0.14 + 0.08 * ((i as f32 * 0.5).sin().abs())
        };
        let len = 4.0 + raw_amp * max_bar;
        let x0 = cx + angle.cos() * inner_r;
        let y0 = cy + angle.sin() * inner_r;
        let x1 = cx + angle.cos() * (inner_r + len);
        let y1 = cy + angle.sin() * (inner_r + len);
        draw_line(
            rt,
            x0,
            y0,
            x1,
            y1,
            bar_col,
            if cw > 220.0 { 3.2 } else { 2.2 },
            None,
        );
    }

    // Center clean circle + time
    fill_circle(rt, cx, cy, inner_r - 4.0, rgba(12, 13, 18, 0.72));
    if show_clock {
        let hh = if st.wHour == 0 {
            12
        } else if st.wHour > 12 {
            st.wHour - 12
        } else {
            st.wHour
        };
        let clock_str = format!("{hh}:{:02}", st.wMinute);
        draw_text(
            dw,
            rt,
            &clock_str,
            D2D_RECT_F {
                left: cx - inner_r,
                top: cy - 13.0,
                right: cx + inner_r,
                bottom: cy + 13.0,
            },
            if cw > 220.0 { 22.0 } else { 15.5 },
            700,
            rgba(248, 249, 252, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
            true,
            false,
            None,
            false,
        );
    }
}

pub fn render_gaming_quick_launch(
    _d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    hits: &mut Vec<HitRegion>,
    hover_region: Option<&str>,
) {
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 14.0;

    let default_apps = [
        ("Steam", "ST", "steam://open/main"),
        ("Discord", "DC", "discord://"),
        ("Spotify", "SP", "spotify:"),
        ("Browser", "WB", "https://"),
        ("Terminal", "WT", "wt.exe"),
    ];

    let custom_list: Vec<String> = settings
        .get("apps")
        .and_then(|v| v.as_str())
        .map(|s| {
            s.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let count = if custom_list.is_empty() {
        default_apps.len()
    } else {
        custom_list.len().min(6)
    };

    let tile_gap = 10.0;
    let tile_w = ((cw - pad * 2.0 - tile_gap * (count.saturating_sub(1) as f32))
        / count.max(1) as f32)
        .max(54.0);
    let tile_top = card.top + 14.0;
    let tile_bot = card.bottom - 14.0;

    for idx in 0..count {
        let (label, glyph) = if custom_list.is_empty() {
            (default_apps[idx].0, default_apps[idx].1)
        } else {
            let name = custom_list[idx].as_str();
            let code = match name.to_ascii_lowercase().as_str() {
                "steam" => "ST",
                "discord" => "DC",
                "spotify" => "SP",
                "obs" => "OB",
                "valorant" => "VL",
                "browser" => "WB",
                _ => "AP",
            };
            (name, code)
        };
        let x0 = card.left + pad + idx as f32 * (tile_w + tile_gap);
        let tile = D2D_RECT_F {
            left: x0,
            top: tile_top,
            right: x0 + tile_w,
            bottom: tile_bot,
        };
        let hid = format!("launch_idx:{idx}");
        let is_hover = hover_region == Some(hid.as_str());
        fill_rounded_rect(
            rt,
            tile,
            14.0,
            if is_hover {
                rgba(255, 255, 255, 0.16)
            } else {
                rgba(255, 255, 255, 0.07)
            },
        );
        if is_hover {
            stroke_rounded_rect(rt, tile, 14.0, rgba(255, 255, 255, 0.35), 1.0);
        }

        let badge_r = 18.0;
        let bx = (tile.left + tile.right) * 0.5;
        let by = tile.top + (ch - 28.0) * 0.36;
        fill_circle(rt, bx, by, badge_r, rgba(255, 255, 255, 0.12));
        draw_text(
            dw,
            rt,
            glyph,
            D2D_RECT_F {
                left: bx - badge_r,
                top: by - 10.0,
                right: bx + badge_r,
                bottom: by + 10.0,
            },
            11.5,
            700,
            rgba(248, 249, 252, 0.96),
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
            label,
            D2D_RECT_F {
                left: tile.left + 4.0,
                top: tile.bottom - 24.0,
                right: tile.right - 4.0,
                bottom: tile.bottom - 6.0,
            },
            10.5,
            600,
            rgba(220, 224, 232, 0.90),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            true,
            false,
            None,
            false,
        );
        push_hit(hits, &hid, card, tile);
    }
}
