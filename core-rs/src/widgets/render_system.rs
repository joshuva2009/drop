use super::data_bus::WidgetDataBus;
use super::icons::{draw_widget_icon, WidgetIcon};
use super::surface::{
    draw_line, draw_progress_arc, draw_text, fill_circle, fill_rounded_rect, push_hit, rgba,
    round_stroke_style, stroke_rounded_rect,
};
use super::types::HitRegion;
use serde_json::Value;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1RenderTarget};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

pub fn render_batteries_ring(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    bus: &WidgetDataBus,
) {
    let devs = &bus.batteries;
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 14.0;
    let cols = if cw < 220.0 { 2 } else { 4 };
    let show_n = devs.len().min(cols).max(1);

    if cw < 220.0 && devs.len() > 2 {
        // Small 2x2 grid for up to 4 devices
        let grid_w = (cw - pad * 2.0) / 2.0;
        let grid_h = (ch - pad * 2.0) / 2.0;
        for (i, d) in devs.iter().take(4).enumerate() {
            let cx = card.left + pad + ((i % 2) as f32 + 0.5) * grid_w;
            let cy = card.top + pad + ((i / 2) as f32 + 0.36) * grid_h;
            let r = 20.0;
            let col = battery_color(d.percent, d.charging);
            draw_progress_arc(
                d2d,
                rt,
                cx,
                cy,
                r,
                d.percent as f32 / 100.0,
                4.2,
                rgba(255, 255, 255, 0.11),
                col,
            );
            draw_widget_icon(
                d2d,
                rt,
                battery_icon_for(&d.kind),
                D2D_RECT_F {
                    left: cx - 8.5,
                    top: cy - 8.5,
                    right: cx + 8.5,
                    bottom: cy + 8.5,
                },
                rgba(244, 244, 246, 0.92),
                col,
            );
            draw_text(
                dw,
                rt,
                &format!("{}%", d.percent),
                D2D_RECT_F {
                    left: cx - grid_w * 0.45,
                    top: cy + r + 3.0,
                    right: cx + grid_w * 0.45,
                    bottom: cy + r + 18.0,
                },
                10.5,
                700,
                rgba(240, 240, 246, 0.94),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                true,
                true,
                false,
                None,
                false,
            );
        }
        return;
    }

    let col_w = (cw - pad * 2.0) / show_n as f32;
    let r = if cw < 220.0 { 26.0 } else { 29.0 };
    for (i, d) in devs.iter().take(cols).enumerate() {
        let cx = card.left + pad + (i as f32 + 0.5) * col_w;
        let cy = card.top + 52.0;
        let col = battery_color(d.percent, d.charging);
        draw_progress_arc(
            d2d,
            rt,
            cx,
            cy,
            r,
            d.percent as f32 / 100.0,
            5.0,
            rgba(255, 255, 255, 0.11),
            col,
        );
        draw_widget_icon(
            d2d,
            rt,
            battery_icon_for(&d.kind),
            D2D_RECT_F {
                left: cx - 10.5,
                top: cy - 10.5,
                right: cx + 10.5,
                bottom: cy + 10.5,
            },
            rgba(244, 244, 246, 0.95),
            col,
        );
        draw_text(
            dw,
            rt,
            &format!("{}%", d.percent),
            D2D_RECT_F {
                left: cx - col_w * 0.45,
                top: cy + r + 10.0,
                right: cx + col_w * 0.45,
                bottom: cy + r + 30.0,
            },
            15.0,
            700,
            rgba(244, 244, 246, 0.96),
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
            &d.name,
            D2D_RECT_F {
                left: cx - col_w * 0.46,
                top: cy + r + 32.0,
                right: cx + col_w * 0.46,
                bottom: card.bottom - 10.0,
            },
            10.5,
            500,
            rgba(152, 152, 159, 0.88),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
    }
}

pub fn render_system_telemetry(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    bus: &WidgetDataBus,
    accent: D2D1_COLOR_F,
) {
    let t = &bus.telemetry;
    let cw = card.right - card.left;
    let pad = 16.0;
    let style = settings
        .get("style")
        .and_then(|v| v.as_str())
        .unwrap_or("rings");

    draw_text(
        dw,
        rt,
        "SYSTEM",
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad - 96.0,
            bottom: card.top + pad + 16.0,
        },
        11.0,
        700,
        rgba(152, 152, 159, 0.92),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        Some(0.06),
        false,
    );
    draw_text(
        dw,
        rt,
        &format!("UP {}", format_uptime(t.uptime_sec)),
        D2D_RECT_F {
            left: card.right - pad - 104.0,
            top: card.top + pad,
            right: card.right - pad,
            bottom: card.top + pad + 16.0,
        },
        10.5,
        600,
        rgba(142, 142, 150, 0.86),
        DWRITE_TEXT_ALIGNMENT_TRAILING,
        true,
        true,
        false,
        None,
        false,
    );

    if style == "bars" || cw < 220.0 {
        let rows = [
            ("CPU", t.cpu_pct, format!("{:.0}%", t.cpu_pct), accent),
            (
                "RAM",
                t.ram_pct,
                format!("{:.1}/{:.0} GB", t.ram_used_gb, t.ram_total_gb),
                rgba(48, 209, 88, 1.0),
            ),
            (
                "VRAM",
                t.gpu_vram_pct as f32,
                format!("{}%", t.gpu_vram_pct),
                rgba(191, 90, 242, 1.0),
            ),
        ];
        let y0 = card.top + 42.0;
        let row_h = 34.0;
        for (i, (lbl, pct, val, col)) in rows.into_iter().enumerate() {
            let yy = y0 + i as f32 * row_h;
            draw_text(
                dw,
                rt,
                lbl,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: yy,
                    right: card.left + pad + 44.0,
                    bottom: yy + 16.0,
                },
                11.0,
                700,
                rgba(224, 224, 232, 0.92),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
                false,
                false,
                None,
                false,
            );
            draw_text(
                dw,
                rt,
                &val,
                D2D_RECT_F {
                    left: card.right - pad - 96.0,
                    top: yy,
                    right: card.right - pad,
                    bottom: yy + 16.0,
                },
                11.0,
                600,
                rgba(170, 170, 178, 0.92),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                true,
                true,
                false,
                None,
                false,
            );
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: yy + 20.0,
                    right: card.right - pad,
                    bottom: yy + 25.0,
                },
                2.5,
                rgba(255, 255, 255, 0.10),
            );
            let fw = ((cw - pad * 2.0) * (pct / 100.0).clamp(0.0, 1.0)).max(5.0);
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: yy + 20.0,
                    right: card.left + pad + fw,
                    bottom: yy + 25.0,
                },
                2.5,
                col,
            );
        }
        return;
    }

    // Medium / Large: 3 crisp gauges
    let gauges = [
        ("CPU", t.cpu_pct, format!("{:.0}%", t.cpu_pct), accent),
        (
            "RAM",
            t.ram_pct,
            format!("{:.1}G", t.ram_used_gb),
            rgba(48, 209, 88, 1.0),
        ),
        (
            "VRAM",
            t.gpu_vram_pct as f32,
            format!("{}%", t.gpu_vram_pct),
            rgba(191, 90, 242, 1.0),
        ),
    ];
    let col_w = (cw - pad * 2.0) / 3.0;
    let r = 34.0;
    let cy = card.top + 86.0;
    for (i, (lbl, pct, val, col)) in gauges.into_iter().enumerate() {
        let cx = card.left + pad + (i as f32 + 0.5) * col_w;
        draw_progress_arc(
            d2d,
            rt,
            cx,
            cy,
            r,
            (pct / 100.0).clamp(0.0, 1.0),
            5.5,
            rgba(255, 255, 255, 0.11),
            col,
        );
        draw_text(
            dw,
            rt,
            &val,
            D2D_RECT_F {
                left: cx - r,
                top: cy - 12.0,
                right: cx + r,
                bottom: cy + 12.0,
            },
            14.5,
            700,
            rgba(244, 244, 246, 0.96),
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
            lbl,
            D2D_RECT_F {
                left: cx - r,
                top: cy + r + 8.0,
                right: cx + r,
                bottom: cy + r + 24.0,
            },
            10.5,
            700,
            rgba(152, 152, 159, 0.9),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            Some(0.06),
            false,
        );
    }

    let ch = card.bottom - card.top;
    if ch >= 240.0 {
        draw_sparkline(
            d2d,
            rt,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + 184.0,
                right: card.right - pad,
                bottom: card.bottom - 24.0,
            },
            &t.cpu_history,
            100.0,
            accent,
        );
    }
}

pub fn render_network_speed(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    bus: &WidgetDataBus,
    accent: D2D1_COLOR_F,
) {
    let n = &bus.network;
    let cw = card.right - card.left;
    let pad = 16.0;

    draw_widget_icon(
        d2d,
        rt,
        WidgetIcon::ArrowDown,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.left + pad + 14.0,
            bottom: card.top + pad + 14.0,
        },
        rgba(48, 209, 88, 1.0),
        rgba(48, 209, 88, 0.5),
    );
    draw_text(
        dw,
        rt,
        &format!("DOWN {}", format_rate(n.down_kbps)),
        D2D_RECT_F {
            left: card.left + pad + 18.0,
            top: card.top + pad - 1.0,
            right: if cw < 220.0 { card.right - pad } else { card.left + cw * 0.52 },
            bottom: card.top + pad + 17.0,
        },
        12.0,
        700,
        rgba(244, 244, 246, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        true,
        true,
        false,
        None,
        false,
    );

    if cw >= 220.0 {
        draw_widget_icon(
            d2d,
            rt,
            WidgetIcon::ArrowUp,
            D2D_RECT_F {
                left: card.left + cw * 0.54,
                top: card.top + pad,
                right: card.left + cw * 0.54 + 14.0,
                bottom: card.top + pad + 14.0,
            },
            accent,
            accent,
        );
        draw_text(
            dw,
            rt,
            &format!("UP {}", format_rate(n.up_kbps)),
            D2D_RECT_F {
                left: card.left + cw * 0.54 + 18.0,
                top: card.top + pad - 1.0,
                right: card.right - pad,
                bottom: card.top + pad + 17.0,
            },
            12.0,
            700,
            rgba(220, 220, 228, 0.92),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
            true,
            false,
            None,
            false,
        );
    }

    let spark_r = D2D_RECT_F {
        left: card.left + pad,
        top: card.top + 46.0,
        right: card.right - pad,
        bottom: card.bottom - 34.0,
    };
    draw_line(
        rt,
        spark_r.left,
        spark_r.bottom,
        spark_r.right,
        spark_r.bottom,
        rgba(255, 255, 255, 0.10),
        1.0,
        None,
    );
    draw_sparkline(d2d, rt, spark_r, &n.down_history, n.peak_kbps, rgba(48, 209, 88, 1.0));
    draw_sparkline(d2d, rt, spark_r, &n.up_history, n.peak_kbps, accent);

    draw_text(
        dw,
        rt,
        &format!(
            "Session  RX {:.1} MB  ·  TX {:.1} MB",
            n.session_rx_mb, n.session_tx_mb
        ),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.bottom - 26.0,
            right: card.right - pad,
            bottom: card.bottom - 10.0,
        },
        10.5,
        500,
        rgba(142, 142, 150, 0.86),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        true,
        true,
        false,
        None,
        false,
    );
}

pub fn render_storage_drives(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    bus: &WidgetDataBus,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let pad = 16.0;
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;

    draw_text(
        dw,
        rt,
        "STORAGE",
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad,
            bottom: card.top + pad + 18.0,
        },
        11.0,
        700,
        rgba(152, 152, 159, 0.92),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        Some(0.06),
        false,
    );

    let max_drives = if cw < 220.0 { 2 } else { 3 };
    let drives: Vec<_> = bus.drives.iter().take(max_drives).collect();
    if drives.is_empty() {
        draw_text(
            dw,
            rt,
            "Scanning drives...",
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + 56.0,
                right: card.right - pad,
                bottom: card.bottom - pad,
            },
            12.0,
            500,
            rgba(142, 142, 150, 0.85),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            false,
            false,
            None,
            false,
        );
        return;
    }

    let row_h = ((ch - pad * 2.0 - 24.0) / drives.len() as f32).clamp(32.0, 48.0);
    for (i, drv) in drives.into_iter().enumerate() {
        let y0 = card.top + pad + 24.0 + i as f32 * row_h;
        let row_r = D2D_RECT_F {
            left: card.left + pad - 4.0,
            top: y0,
            right: card.right - pad + 4.0,
            bottom: y0 + row_h - 4.0,
        };
        draw_widget_icon(
            d2d,
            rt,
            WidgetIcon::Drive,
            D2D_RECT_F {
                left: card.left + pad,
                top: y0 + 2.0,
                right: card.left + pad + 16.0,
                bottom: y0 + 18.0,
            },
            rgba(220, 220, 228, 0.9),
            accent,
        );
        let title = format!("{}  {}", drv.letter, drv.label);
        draw_text(
            dw,
            rt,
            &title,
            D2D_RECT_F {
                left: card.left + pad + 22.0,
                top: y0,
                right: card.right - pad - 108.0,
                bottom: y0 + 18.0,
            },
            12.0,
            600,
            rgba(244, 244, 246, 0.95),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            false,
            false,
            None,
            false,
        );
        let stat = if cw < 220.0 {
            format!("{:.0}G free", drv.free_gb)
        } else {
            format!("{:.0} / {:.0} GB ({:.0}%)", drv.used_gb, drv.total_gb, drv.used_pct)
        };
        draw_text(
            dw,
            rt,
            &stat,
            D2D_RECT_F {
                left: card.right - pad - 134.0,
                top: y0,
                right: card.right - pad,
                bottom: y0 + 18.0,
            },
            10.5,
            600,
            rgba(152, 152, 159, 0.9),
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            true,
            true,
            false,
            None,
            false,
        );
        let bar_y = y0 + 22.0;
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: card.left + pad,
                top: bar_y,
                right: card.right - pad,
                bottom: bar_y + 5.0,
            },
            2.5,
            rgba(255, 255, 255, 0.11),
        );
        let fill_col = if drv.used_pct >= 90.0 {
            rgba(255, 69, 58, 1.0)
        } else {
            accent
        };
        let fw = ((cw - pad * 2.0) * (drv.used_pct / 100.0).clamp(0.0, 1.0)).max(5.0);
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: card.left + pad,
                top: bar_y,
                right: card.left + pad + fw,
                bottom: bar_y + 5.0,
            },
            2.5,
            fill_col,
        );
        push_hit(hits, &format!("drive_open:{}", drv.root_path), card, row_r);
    }
}

pub fn render_quick_launch(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    hover_region: Option<&str>,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let items = parsed_launch_items(settings);
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 12.0;

    let (cols, rows) = if cw >= 460.0 {
        (items.len().clamp(1, 6), 1)
    } else if cw >= 280.0 {
        (items.len().clamp(1, 4), 1)
    } else {
        (2, 2)
    };
    let gap = 8.0;
    let tile_w = (cw - pad * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    let tile_h = (ch - pad * 2.0 - gap * (rows as f32 - 1.0)) / rows as f32;

    for (idx, (lbl, _target, icon_name)) in items.into_iter().take(cols * rows).enumerate() {
        let c = idx % cols;
        let r = idx / cols;
        let x0 = card.left + pad + c as f32 * (tile_w + gap);
        let y0 = card.top + pad + r as f32 * (tile_h + gap);
        let tr = D2D_RECT_F {
            left: x0,
            top: y0,
            right: x0 + tile_w,
            bottom: y0 + tile_h,
        };
        let hid = format!("launch_idx:{idx}");
        let hovered = hover_region == Some(hid.as_str());
        fill_rounded_rect(
            rt,
            tr,
            12.0,
            if hovered {
                rgba(255, 255, 255, 0.14)
            } else {
                rgba(255, 255, 255, 0.06)
            },
        );
        stroke_rounded_rect(rt, tr, 12.0, rgba(255, 255, 255, 0.09), 1.0);

        let ic = icon_for_launch(&icon_name);
        let ic_sz = if tile_h >= 80.0 { 26.0 } else { 20.0 };
        let ic_y = y0 + (tile_h - ic_sz - 18.0) * 0.5;
        draw_widget_icon(
            d2d,
            rt,
            ic,
            D2D_RECT_F {
                left: x0 + tile_w * 0.5 - ic_sz * 0.5,
                top: ic_y.max(y0 + 8.0),
                right: x0 + tile_w * 0.5 + ic_sz * 0.5,
                bottom: ic_y.max(y0 + 8.0) + ic_sz,
            },
            if hovered { accent } else { rgba(244, 244, 246, 0.94) },
            accent,
        );
        draw_text(
            dw,
            rt,
            &lbl,
            D2D_RECT_F {
                left: x0 + 4.0,
                top: y0 + tile_h - 22.0,
                right: x0 + tile_w - 4.0,
                bottom: y0 + tile_h - 6.0,
            },
            10.5,
            600,
            rgba(220, 220, 228, 0.9),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
        push_hit(hits, &hid, card, tr);
    }
}

pub fn render_github_contrib(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    bus: &WidgetDataBus,
    accent: D2D1_COLOR_F,
) {
    let user = settings
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let theme = settings
        .get("theme")
        .and_then(|v| v.as_str())
        .unwrap_or("emerald");

    let pad = 16.0;
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let gh = bus.github_for(user);

    draw_widget_icon(
        d2d,
        rt,
        WidgetIcon::GithubMark,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.left + pad + 16.0,
            bottom: card.top + pad + 16.0,
        },
        rgba(244, 244, 246, 0.94),
        accent,
    );
    let hdr = if user.is_empty() {
        "GITHUB".to_string()
    } else {
        format!("@{user}")
    };
    draw_text(
        dw,
        rt,
        &hdr,
        D2D_RECT_F {
            left: card.left + pad + 22.0,
            top: card.top + pad - 1.0,
            right: card.right - pad - 120.0,
            bottom: card.top + pad + 17.0,
        },
        12.0,
        700,
        rgba(244, 244, 246, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        None,
        false,
    );

    if user.is_empty() {
        draw_text(
            dw,
            rt,
            "Set GitHub username in Drop Studio",
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + ch * 0.44,
                right: card.right - pad,
                bottom: card.bottom - pad,
            },
            12.5,
            500,
            rgba(142, 142, 150, 0.88),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
        return;
    }

    let summary = if gh.cells.is_empty() {
        gh.status_label.clone()
    } else {
        format!("{} contribs · {}d streak", gh.total_contributions, gh.current_streak)
    };
    draw_text(
        dw,
        rt,
        &summary,
        D2D_RECT_F {
            left: card.right - pad - 165.0,
            top: card.top + pad,
            right: card.right - pad,
            bottom: card.top + pad + 16.0,
        },
        10.5,
        600,
        rgba(162, 162, 170, 0.92),
        DWRITE_TEXT_ALIGNMENT_TRAILING,
        true,
        true,
        false,
        None,
        false,
    );

    let grid_top = card.top + 42.0;
    let avail_w = cw - pad * 2.0;
    let avail_h = ch - (grid_top - card.top) - pad;
    let cols = if cw >= 460.0 { 26 } else { 20 };
    let rows = 7usize;
    let step_x = avail_w / cols as f32;
    let step_y = avail_h / rows as f32;
    let sq = (step_x.min(step_y) - 2.6).clamp(6.0, 12.0);
    let total_slots = cols * rows;
    let start_idx = gh.cells.len().saturating_sub(total_slots);

    for i in 0..total_slots {
        let c = i / rows;
        let r = i % rows;
        let lvl = gh
            .cells
            .get(start_idx + i)
            .map(|d| d.level)
            .unwrap_or(0);
        let x0 = card.left + pad + c as f32 * step_x;
        let y0 = grid_top + r as f32 * step_y;
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: x0,
                top: y0,
                right: x0 + sq,
                bottom: y0 + sq,
            },
            2.2,
            github_level_color(lvl, theme),
        );
    }
}

fn draw_sparkline(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    values: &[f32; 32],
    max_val: f32,
    color: D2D1_COLOR_F,
) {
    let w = (rect.right - rect.left).max(10.0);
    let h = (rect.bottom - rect.top).max(10.0);
    let denom = max_val.max(1.0);
    let st = round_stroke_style(d2d);
    unsafe {
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                for (i, &val) in values.iter().enumerate() {
                    let fx = i as f32 / (values.len() - 1) as f32;
                    let fy = (val / denom).clamp(0.0, 1.0);
                    let pt = D2D_POINT_2F {
                        x: rect.left + fx * w,
                        y: rect.bottom - fy * h,
                    };
                    if i == 0 {
                        sink.BeginFigure(pt, D2D1_FIGURE_BEGIN_HOLLOW);
                    } else {
                        sink.AddLine(pt);
                    }
                }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
                    rt.DrawGeometry(&geo, &br, 1.8, st.as_ref());
                }
            }
        }
    }
    let last_y = rect.bottom - (values[31] / denom).clamp(0.0, 1.0) * h;
    fill_circle(rt, rect.right, last_y, 2.8, color);
}

fn battery_color(pct: u8, charging: bool) -> D2D1_COLOR_F {
    if charging || pct >= 30 {
        rgba(48, 209, 88, 1.0)
    } else if pct >= 15 {
        rgba(255, 159, 10, 1.0)
    } else {
        rgba(255, 69, 58, 1.0)
    }
}

fn battery_icon_for(kind: &str) -> WidgetIcon {
    match kind {
        "headphones" => WidgetIcon::Headphones,
        "mouse" => WidgetIcon::Mouse,
        "keyboard" => WidgetIcon::Keyboard,
        "controller" => WidgetIcon::Gamepad,
        "bluetooth" => WidgetIcon::Earbuds,
        _ => WidgetIcon::Laptop,
    }
}

fn format_uptime(sec: u64) -> String {
    let hrs = sec / 3600;
    let mins = (sec % 3600) / 60;
    if hrs >= 24 {
        format!("{}d {}h", hrs / 24, hrs % 24)
    } else if hrs > 0 {
        format!("{hrs}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

fn format_rate(kbps: f32) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else {
        format!("{:.0} KB/s", kbps)
    }
}

pub fn parsed_launch_items(settings: &Value) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    if let Some(arr) = settings.get("items").and_then(|v| v.as_array()) {
        for item in arr {
            let lbl = item.get("label").and_then(|v| v.as_str()).unwrap_or("").trim();
            let tgt = item.get("target").and_then(|v| v.as_str()).unwrap_or("").trim();
            let icon = item.get("icon").and_then(|v| v.as_str()).unwrap_or("globe").trim();
            if !lbl.is_empty() && !tgt.is_empty() {
                out.push((lbl.to_string(), tgt.to_string(), icon.to_string()));
            }
        }
    }
    if out.is_empty() {
        out = vec![
            ("Terminal".into(), "wt.exe".into(), "terminal".into()),
            ("Explorer".into(), "explorer.exe".into(), "folder".into()),
            ("Browser".into(), "https://www.google.com".into(), "globe".into()),
            ("Settings".into(), "ms-settings:".into(), "gear".into()),
        ];
    }
    out
}

fn icon_for_launch(name: &str) -> WidgetIcon {
    match name.to_ascii_lowercase().as_str() {
        "terminal" => WidgetIcon::Terminal,
        "folder" => WidgetIcon::Folder,
        "gear" | "settings" => WidgetIcon::Gear,
        "github" => WidgetIcon::GithubMark,
        "calendar" => WidgetIcon::Calendar,
        "play" => WidgetIcon::Play,
        "flame" => WidgetIcon::Flame,
        _ => WidgetIcon::Globe,
    }
}

fn github_level_color(level: u8, theme: &str) -> D2D1_COLOR_F {
    match (theme, level) {
        (_, 0) => rgba(255, 255, 255, 0.08),
        ("mono", 1) => rgba(255, 255, 255, 0.28),
        ("mono", 2) => rgba(255, 255, 255, 0.50),
        ("mono", 3) => rgba(255, 255, 255, 0.76),
        ("mono", _) => rgba(255, 255, 255, 0.96),
        ("amber", 1) => rgba(255, 159, 10, 0.30),
        ("amber", 2) => rgba(255, 159, 10, 0.54),
        ("amber", 3) => rgba(255, 159, 10, 0.78),
        ("amber", _) => rgba(255, 159, 10, 1.0),
        (_, 1) => rgba(48, 209, 88, 0.28),
        (_, 2) => rgba(48, 209, 88, 0.52),
        (_, 3) => rgba(48, 209, 88, 0.78),
        (_, _) => rgba(48, 209, 88, 1.0),
    }
}
