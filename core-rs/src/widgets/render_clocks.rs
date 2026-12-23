use super::icons::{draw_widget_icon, WidgetIcon};
use super::storage::days_in_month;
use super::surface::{
    draw_line, draw_text, fill_circle, fill_rounded_rect, parse_hex_color, push_hit, rgba,
    round_stroke_style, stroke_circle, stroke_rounded_rect,
};
use super::types::HitRegion;
use serde_json::Value;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1Factory, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

#[allow(clippy::too_many_arguments)]
pub fn render_clock_depth(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    use_24h_global: bool,
    drop_shadow: bool,
    cached_mask: Option<&ID2D1Bitmap>,
) {
    let lt = unsafe { GetLocalTime() };
    let style = settings
        .get("style")
        .and_then(|v| v.as_str())
        .unwrap_or("ios_clean");
    let use_24h = settings
        .get("use_24h")
        .and_then(|v| v.as_bool())
        .unwrap_or(use_24h_global);
    let show_sec = settings
        .get("show_seconds")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let show_date = settings
        .get("show_date")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let align_str = settings
        .get("align")
        .and_then(|v| v.as_str())
        .unwrap_or("center");
    let align = match align_str {
        "left" => DWRITE_TEXT_ALIGNMENT_LEADING,
        "right" => DWRITE_TEXT_ALIGNMENT_TRAILING,
        _ => DWRITE_TEXT_ALIGNMENT_CENTER,
    };
    let text_scale = settings
        .get("scale")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(0.75, 1.35) as f32;
    let weight = match settings
        .get("font_weight")
        .and_then(|v| v.as_str())
        .unwrap_or("bold")
    {
        "light" | "thin" => 300,
        "regular" => 400,
        "semibold" | "medium" => 600,
        _ => 700,
    };
    let main_col = settings
        .get("text_color")
        .and_then(|v| v.as_str())
        .and_then(|h| parse_hex_color(h, 0.96))
        .unwrap_or_else(|| rgba(244, 244, 245, 0.96));
    let sub_col = rgba(
        (main_col.r * 255.0) as u8,
        (main_col.g * 255.0) as u8,
        (main_col.b * 255.0) as u8,
        0.72,
    );

    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 16.0;

    let time_str = format_clock_str(&lt, use_24h, show_sec);
    let weekday = weekday_full(lt.wDayOfWeek);
    let month = month_full(lt.wMonth);

    if style == "mond" {
        let spaced: String = weekday
            .chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join("  ");
        let wd_size = if cw >= 480.0 { 30.0 } else { 22.0 } * text_scale;
        draw_text(
            dw,
            rt,
            &spaced,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + ch * 0.14,
                right: card.right - pad,
                bottom: card.top + ch * 0.48,
            },
            wd_size,
            700,
            main_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            Some(0.24),
            true,
        );
        if show_date {
            let date_line = format!("{:02} {}, {}", lt.wDay, month, lt.wYear);
            draw_text(
                dw,
                rt,
                &date_line,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: card.top + ch * 0.48,
                    right: card.right - pad,
                    bottom: card.top + ch * 0.68,
                },
                12.5 * text_scale,
                500,
                sub_col,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                false,
                true,
                false,
                Some(0.14),
                true,
            );
        }
        draw_text(
            dw,
            rt,
            &time_str,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + ch * 0.68,
                right: card.right - pad,
                bottom: card.bottom - 10.0,
            },
            15.0 * text_scale,
            600,
            sub_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
            true,
            false,
            Some(0.04),
            true,
        );
    } else if style == "pill" {
        let pill_r = D2D_RECT_F {
            left: card.left + cw * 0.12,
            top: card.top + ch * 0.18,
            right: card.right - cw * 0.12,
            bottom: card.bottom - ch * 0.18,
        };
        stroke_rounded_rect(rt, pill_r, (pill_r.bottom - pill_r.top) * 0.5, rgba(255, 255, 255, 0.22), 1.2);
        let digits_size = (if cw >= 460.0 { 58.0 } else { 44.0 }) * text_scale;
        draw_text(
            dw,
            rt,
            &time_str,
            pill_r,
            digits_size,
            weight,
            main_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            true,
            false,
            Some(-0.03),
            drop_shadow,
        );
    } else {
        // ios_clean or minimal
        if show_date {
            let date_lbl = format!("{weekday}, {month} {}", lt.wDay);
            draw_text(
                dw,
                rt,
                &date_lbl,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: card.top + ch * 0.12,
                    right: card.right - pad,
                    bottom: card.top + ch * 0.34,
                },
                (if ch >= 190.0 { 15.0 } else { 12.5 }) * text_scale,
                600,
                sub_col,
                align,
                false,
                true,
                false,
                Some(0.04),
                drop_shadow,
            );
        }
        let base_sz = if cw >= 460.0 && ch >= 180.0 {
            84.0
        } else if cw >= 460.0 {
            64.0
        } else {
            52.0
        };
        let top_t = if show_date { card.top + ch * 0.28 } else { card.top + ch * 0.15 };
        draw_text(
            dw,
            rt,
            &time_str,
            D2D_RECT_F {
                left: card.left + pad,
                top: top_t,
                right: card.right - pad,
                bottom: card.bottom - 10.0,
            },
            base_sz * text_scale,
            weight,
            main_col,
            align,
            false,
            true,
            false,
            Some(-0.035),
            drop_shadow,
        );
    }

    // Optional foreground alpha depth cutout rendered strictly ON TOP of typography
    if let Some(mask) = cached_mask {
        let msize = unsafe { mask.GetSize() };
        let mw = msize.width.max(1.0);
        let mh = msize.height.max(1.0);
        let scale_f = (cw / mw).max(ch / mh);
        let dw_px = mw * scale_f;
        let dh_px = mh * scale_f;
        let dest = D2D_RECT_F {
            left: card.left + (cw - dw_px) * 0.5,
            top: card.top + (ch - dh_px) * 0.5,
            right: card.left + (cw + dw_px) * 0.5,
            bottom: card.top + (ch + dh_px) * 0.5,
        };
        let _ = d2d;
        unsafe {
            rt.DrawBitmap(
                mask,
                Some(&dest),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }
}

pub fn render_clock_flip(
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    use_24h_global: bool,
    flip_phase: u8,
) {
    let lt = unsafe { GetLocalTime() };
    let use_24h = settings
        .get("use_24h")
        .and_then(|v| v.as_bool())
        .unwrap_or(use_24h_global);
    let show_sec = settings
        .get("show_seconds")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let show_ampm = settings
        .get("show_ampm_badge")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let (disp_h, ampm) = if use_24h {
        (lt.wHour, None)
    } else {
        let h12 = match lt.wHour % 12 {
            0 => 12,
            x => x,
        };
        (h12, Some(if lt.wHour >= 12 { "PM" } else { "AM" }))
    };

    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 14.0;
    let gap = 10.0;
    let n_tiles = if show_sec { 3.0 } else { 2.0 };
    let tile_w = (cw - pad * 2.0 - gap * (n_tiles - 1.0)) / n_tiles;
    let tile_h = ch - pad * 2.0;

    // 180ms 3-frame minute-flip crease squeeze simulation on minute/hour boundary
    let squeeze = match flip_phase {
        1 => 0.14,
        2 => 0.06,
        _ => 0.0,
    };

    let vals = [
        (format!("{:02}", disp_h), if show_ampm { ampm } else { None }),
        (format!("{:02}", lt.wMinute), None),
        (format!("{:02}", lt.wSecond), None),
    ];

    let tile_count = if show_sec { 3 } else { 2 };
    for idx in 0..tile_count {
        let x0 = card.left + pad + (idx as f32) * (tile_w + gap);
        let sq = if idx > 0 && squeeze > 0.0 { tile_h * squeeze } else { 0.0 };
        let tr = D2D_RECT_F {
            left: x0,
            top: card.top + pad + sq * 0.5,
            right: x0 + tile_w,
            bottom: card.top + pad + tile_h - sq * 0.5,
        };
        fill_rounded_rect(rt, tr, 12.0, rgba(24, 24, 28, 0.92));
        stroke_rounded_rect(rt, tr, 12.0, rgba(255, 255, 255, 0.10), 1.0);

        let digit_sz = (tile_h * 0.56).clamp(30.0, 68.0);
        draw_text(
            dw,
            rt,
            &vals[idx].0,
            tr,
            digit_sz,
            700,
            rgba(244, 244, 246, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            true,
            false,
            Some(-0.04),
            false,
        );

        // Center split-flap hinge line + subtle side notches
        let mid_y = (tr.top + tr.bottom) * 0.5;
        draw_line(rt, tr.left + 2.0, mid_y, tr.right - 2.0, mid_y, rgba(5, 5, 7, 0.85), 1.8, None);
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: tr.left + 4.0,
                top: mid_y - 4.0,
                right: tr.left + 7.5,
                bottom: mid_y + 4.0,
            },
            1.5,
            rgba(255, 255, 255, 0.16),
        );
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: tr.right - 7.5,
                top: mid_y - 4.0,
                right: tr.right - 4.0,
                bottom: mid_y + 4.0,
            },
            1.5,
            rgba(255, 255, 255, 0.16),
        );

        if let Some(ap) = vals[idx].1 {
            draw_text(
                dw,
                rt,
                ap,
                D2D_RECT_F {
                    left: tr.left + 10.0,
                    top: tr.top + 8.0,
                    right: tr.left + 44.0,
                    bottom: tr.top + 22.0,
                },
                10.5,
                700,
                rgba(156, 156, 165, 0.9),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
                false,
                false,
                Some(0.06),
                false,
            );
        }
    }
}

pub fn render_clock_analog(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    let lt = unsafe { GetLocalTime() };
    let face = settings
        .get("face")
        .and_then(|v| v.as_str())
        .unwrap_or("apple_dark");
    let show_nums = settings
        .get("show_numbers")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let show_sec = settings
        .get("show_seconds")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let sec_col = settings
        .get("second_hand_color")
        .and_then(|v| v.as_str())
        .and_then(|h| parse_hex_color(h, 1.0))
        .unwrap_or(accent);
    let city_lbl = settings
        .get("city_label")
        .and_then(|v| v.as_str())
        .unwrap_or("LOCAL");

    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let cx = card.left + cw * 0.5;
    let cy = card.top + ch * 0.5;
    let r = (cw.min(ch) * 0.5 - 12.0).max(40.0);

    let is_swiss = face == "swiss_rail";
    let dial_bg = if is_swiss {
        rgba(244, 244, 246, 0.94)
    } else {
        rgba(14, 14, 18, 0.72)
    };
    let tick_fg = if is_swiss {
        rgba(18, 18, 22, 0.92)
    } else {
        rgba(255, 255, 255, 0.90)
    };
    let muted_tick = if is_swiss {
        rgba(24, 24, 28, 0.34)
    } else {
        rgba(255, 255, 255, 0.24)
    };

    fill_circle(rt, cx, cy, r, dial_bg);
    stroke_circle(rt, cx, cy, r, rgba(255, 255, 255, if is_swiss { 0.35 } else { 0.14 }), 1.2);

    let st = round_stroke_style(d2d);
    for i in 0..60 {
        let ang = ((i as f32) * 6.0 - 90.0).to_radians();
        let is_hr = i % 5 == 0;
        if face == "minimal" && !is_hr {
            continue;
        }
        let outer = r - 5.0;
        let inner = if is_hr { r - if is_swiss { 14.0 } else { 11.0 } } else { r - 8.5 };
        draw_line(
            rt,
            cx + inner * ang.cos(),
            cy + inner * ang.sin(),
            cx + outer * ang.cos(),
            cy + outer * ang.sin(),
            if is_hr { tick_fg } else { muted_tick },
            if is_hr { if is_swiss { 2.8 } else { 2.0 } } else { 1.0 },
            st.as_ref(),
        );
    }

    if show_nums && face != "minimal" && r >= 62.0 {
        let num_r = r - 23.0;
        let num_sz = if r >= 110.0 { 16.0 } else { 11.5 };
        for h in 1..=12u32 {
            if r < 90.0 && h % 3 != 0 {
                continue;
            }
            let ang = ((h as f32) * 30.0 - 90.0).to_radians();
            let nx = cx + num_r * ang.cos();
            let ny = cy + num_r * ang.sin();
            draw_text(
                dw,
                rt,
                &h.to_string(),
                D2D_RECT_F {
                    left: nx - 14.0,
                    top: ny - 10.0,
                    right: nx + 14.0,
                    bottom: ny + 10.0,
                },
                num_sz,
                600,
                tick_fg,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                false,
                true,
                false,
                None,
                false,
            );
        }
    }

    if !city_lbl.trim().is_empty() && r >= 58.0 {
        draw_text(
            dw,
            rt,
            &city_lbl.to_ascii_uppercase(),
            D2D_RECT_F {
                left: cx - 34.0,
                top: cy + r * 0.28,
                right: cx + 34.0,
                bottom: cy + r * 0.48,
            },
            if r >= 110.0 { 11.0 } else { 9.0 },
            600,
            muted_tick,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            Some(0.10),
            false,
        );
    }

    let sec = lt.wSecond as f32;
    let min = lt.wMinute as f32 + sec / 60.0;
    let hr = (lt.wHour % 12) as f32 + min / 60.0;

    let hr_ang = (hr * 30.0 - 90.0).to_radians();
    draw_line(
        rt,
        cx - 6.0 * hr_ang.cos(),
        cy - 6.0 * hr_ang.sin(),
        cx + (r * 0.50) * hr_ang.cos(),
        cy + (r * 0.50) * hr_ang.sin(),
        tick_fg,
        if is_swiss { 4.2 } else { 3.6 },
        st.as_ref(),
    );

    let min_ang = (min * 6.0 - 90.0).to_radians();
    draw_line(
        rt,
        cx - 8.0 * min_ang.cos(),
        cy - 8.0 * min_ang.sin(),
        cx + (r * 0.72) * min_ang.cos(),
        cy + (r * 0.72) * min_ang.sin(),
        tick_fg,
        if is_swiss { 3.0 } else { 2.5 },
        st.as_ref(),
    );

    if show_sec {
        let sec_ang = (sec * 6.0 - 90.0).to_radians();
        let sc = if is_swiss { rgba(220, 38, 38, 1.0) } else { sec_col };
        draw_line(
            rt,
            cx - 12.0 * sec_ang.cos(),
            cy - 12.0 * sec_ang.sin(),
            cx + (r * 0.79) * sec_ang.cos(),
            cy + (r * 0.79) * sec_ang.sin(),
            sc,
            1.4,
            st.as_ref(),
        );
        if is_swiss {
            fill_circle(
                rt,
                cx + (r * 0.66) * sec_ang.cos(),
                cy + (r * 0.66) * sec_ang.sin(),
                4.0,
                sc,
            );
        }
        fill_circle(rt, cx, cy, 3.2, sc);
    } else {
        fill_circle(rt, cx, cy, 3.4, tick_fg);
    }
}

pub fn render_clock_world(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    use_24h_global: bool,
) {
    let use_24h = settings
        .get("use_24h")
        .and_then(|v| v.as_bool())
        .unwrap_or(use_24h_global);
    let show_dial = settings
        .get("show_mini_dial")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let cities = parsed_cities(settings);
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 16.0;

    let utc = unsafe { GetSystemTime() };
    let local = unsafe { GetLocalTime() };

    if cw < 220.0 {
        // Small: 2 stacked rows
        let rows = cities.iter().take(2).collect::<Vec<_>>();
        let row_h = (ch - pad * 2.0) / rows.len().max(1) as f32;
        for (i, (label, off_min)) in rows.into_iter().enumerate() {
            let y0 = card.top + pad + i as f32 * row_h;
            let (hh, mm, day_tag) = compute_city_time(&utc, &local, *off_min);
            let tstr = format_hhmm(hh, mm, use_24h);
            draw_text(
                dw,
                rt,
                &label.to_ascii_uppercase(),
                D2D_RECT_F {
                    left: card.left + pad,
                    top: y0 + 2.0,
                    right: card.right - pad,
                    bottom: y0 + 18.0,
                },
                10.5,
                600,
                rgba(152, 152, 159, 0.9),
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
                &tstr,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: y0 + 18.0,
                    right: card.right - pad - 34.0,
                    bottom: y0 + row_h - 4.0,
                },
                24.0,
                700,
                rgba(244, 244, 246, 0.96),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
                true,
                false,
                Some(-0.02),
                false,
            );
            draw_text(
                dw,
                rt,
                day_tag,
                D2D_RECT_F {
                    left: card.right - pad - 44.0,
                    top: y0 + 24.0,
                    right: card.right - pad,
                    bottom: y0 + 42.0,
                },
                10.5,
                500,
                rgba(142, 142, 150, 0.85),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                false,
                false,
                false,
                None,
                false,
            );
            if i == 0 {
                draw_line(
                    rt,
                    card.left + pad,
                    y0 + row_h - 2.0,
                    card.right - pad,
                    y0 + row_h - 2.0,
                    rgba(255, 255, 255, 0.08),
                    1.0,
                    None,
                );
            }
        }
        return;
    }

    // Medium / Wide: 4 columns side by side
    let cols = cities.iter().take(4).collect::<Vec<_>>();
    let count = cols.len().max(1);
    let col_w = (cw - pad * 2.0) / count as f32;
    let st = round_stroke_style(d2d);

    for (i, (label, off_min)) in cols.into_iter().enumerate() {
        let x0 = card.left + pad + i as f32 * col_w;
        let (hh, mm, day_tag) = compute_city_time(&utc, &local, *off_min);
        let tstr = format_hhmm(hh, mm, use_24h);
        let is_day = (6..19).contains(&hh);

        if show_dial {
            let cx = x0 + col_w * 0.5;
            let cy = card.top + 38.0;
            let dr = 16.0;
            fill_circle(
                rt,
                cx,
                cy,
                dr,
                if is_day { rgba(244, 244, 246, 0.92) } else { rgba(28, 28, 34, 0.95) },
            );
            stroke_circle(rt, cx, cy, dr, rgba(255, 255, 255, 0.16), 1.0);
            let hcol = if is_day { rgba(16, 16, 20, 0.95) } else { rgba(244, 244, 246, 0.95) };
            let h_ang = (((hh % 12) as f32 + mm as f32 / 60.0) * 30.0 - 90.0).to_radians();
            let m_ang = (mm as f32 * 6.0 - 90.0).to_radians();
            draw_line(rt, cx, cy, cx + 8.0 * h_ang.cos(), cy + 8.0 * h_ang.sin(), hcol, 1.8, st.as_ref());
            draw_line(rt, cx, cy, cx + 12.0 * m_ang.cos(), cy + 12.0 * m_ang.sin(), hcol, 1.3, st.as_ref());
        }

        let lbl_top = if show_dial { card.top + 66.0 } else { card.top + 26.0 };
        draw_text(
            dw,
            rt,
            &label.to_ascii_uppercase(),
            D2D_RECT_F {
                left: x0 + 2.0,
                top: lbl_top,
                right: x0 + col_w - 2.0,
                bottom: lbl_top + 16.0,
            },
            10.5,
            600,
            rgba(152, 152, 159, 0.9),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            Some(0.05),
            false,
        );
        draw_text(
            dw,
            rt,
            &tstr,
            D2D_RECT_F {
                left: x0 + 2.0,
                top: lbl_top + 18.0,
                right: x0 + col_w - 2.0,
                bottom: lbl_top + 48.0,
            },
            20.0,
            700,
            rgba(244, 244, 246, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            true,
            false,
            Some(-0.02),
            false,
        );
        draw_text(
            dw,
            rt,
            day_tag,
            D2D_RECT_F {
                left: x0 + 2.0,
                top: lbl_top + 48.0,
                right: x0 + col_w - 2.0,
                bottom: lbl_top + 66.0,
            },
            10.5,
            500,
            rgba(142, 142, 150, 0.8),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
        if i + 1 < count {
            let sx = x0 + col_w;
            draw_line(
                rt,
                sx,
                card.top + 22.0,
                sx,
                card.bottom - 22.0,
                rgba(255, 255, 255, 0.06),
                1.0,
                None,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_calendar_month(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    month_offset: i32,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let lt = unsafe { GetLocalTime() };
    let week_mon = settings
        .get("week_starts_monday")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let hl_col = settings
        .get("highlight_color")
        .and_then(|v| v.as_str())
        .filter(|s| *s != "auto")
        .and_then(|h| parse_hex_color(h, 1.0))
        .unwrap_or(accent);

    let total_m = (lt.wYear as i32) * 12 + (lt.wMonth as i32 - 1) + month_offset;
    let disp_year = total_m.div_euclid(12);
    let disp_month = total_m.rem_euclid(12) + 1;
    let is_cur_month = disp_year == lt.wYear as i32 && disp_month == lt.wMonth as i32;

    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let is_small = cw < 220.0;
    let pad = if is_small { 12.0 } else { 18.0 };

    let title = format!("{} {}", month_short_title(disp_month), disp_year);
    if is_small {
        draw_text(
            dw,
            rt,
            &title,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + pad,
                right: card.right - pad,
                bottom: card.top + pad + 16.0,
            },
            11.0,
            700,
            hl_col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            true,
            false,
            Some(0.06),
            false,
        );
    } else {
        draw_text(
            dw,
            rt,
            &format!("{} {}", month_full(disp_month as u16), disp_year),
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + pad,
                right: card.right - pad - 68.0,
                bottom: card.top + pad + 24.0,
            },
            15.0,
            700,
            rgba(244, 244, 246, 0.96),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            true,
            false,
            Some(-0.01),
            false,
        );
        let reset_r = D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad - 68.0,
            bottom: card.top + pad + 24.0,
        };
        push_hit(hits, "reset_today", card, reset_r);

        let prev_r = D2D_RECT_F {
            left: card.right - pad - 54.0,
            top: card.top + pad,
            right: card.right - pad - 30.0,
            bottom: card.top + pad + 24.0,
        };
        let next_r = D2D_RECT_F {
            left: card.right - pad - 24.0,
            top: card.top + pad,
            right: card.right - pad,
            bottom: card.top + pad + 24.0,
        };
        fill_rounded_rect(rt, prev_r, 6.0, rgba(255, 255, 255, 0.08));
        fill_rounded_rect(rt, next_r, 6.0, rgba(255, 255, 255, 0.08));
        draw_widget_icon(
            d2d,
            rt,
            WidgetIcon::ChevronLeft,
            D2D_RECT_F {
                left: prev_r.left + 4.0,
                top: prev_r.top + 4.0,
                right: prev_r.right - 4.0,
                bottom: prev_r.bottom - 4.0,
            },
            rgba(244, 244, 246, 0.9),
            rgba(244, 244, 246, 0.5),
        );
        draw_widget_icon(
            d2d,
            rt,
            WidgetIcon::ChevronRight,
            D2D_RECT_F {
                left: next_r.left + 4.0,
                top: next_r.top + 4.0,
                right: next_r.right - 4.0,
                bottom: next_r.bottom - 4.0,
            },
            rgba(244, 244, 246, 0.9),
            rgba(244, 244, 246, 0.5),
        );
        push_hit(hits, "prev_month", card, prev_r);
        push_hit(hits, "next_month", card, next_r);
    }

    let grid_top = if is_small { card.top + pad + 20.0 } else { card.top + pad + 34.0 };
    let col_w = (cw - pad * 2.0) / 7.0;
    let headers: [&str; 7] = if week_mon {
        ["M", "T", "W", "T", "F", "S", "S"]
    } else {
        ["S", "M", "T", "W", "T", "F", "S"]
    };
    for (c, lbl) in headers.iter().enumerate() {
        let x0 = card.left + pad + c as f32 * col_w;
        draw_text(
            dw,
            rt,
            lbl,
            D2D_RECT_F {
                left: x0,
                top: grid_top,
                right: x0 + col_w,
                bottom: grid_top + 16.0,
            },
            if is_small { 9.0 } else { 11.0 },
            600,
            rgba(142, 142, 150, 0.75),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
    }

    let first_sun0 = sakamoto_dow(disp_year, disp_month, 1);
    let offset = if week_mon { (first_sun0 + 6) % 7 } else { first_sun0 };
    let dim = days_in_month(disp_year, disp_month);

    let cells_top = grid_top + if is_small { 16.0 } else { 22.0 };
    let row_h = ((ch - (cells_top - card.top) - pad) / 6.0).max(16.0);

    for d in 1..=dim {
        let slot = offset + d - 1;
        let row = slot / 7;
        let col = slot % 7;
        let x0 = card.left + pad + col as f32 * col_w;
        let y0 = cells_top + row as f32 * row_h;
        let is_today = is_cur_month && d as u16 == lt.wDay;
        let is_weekend = if week_mon { col >= 5 } else { col == 0 || col == 6 };

        if is_today {
            let pr = (col_w.min(row_h) * 0.42).max(8.0);
            fill_circle(rt, x0 + col_w * 0.5, y0 + row_h * 0.5, pr, hl_col);
        }
        let col_txt = if is_today {
            rgba(8, 8, 10, 0.98)
        } else if is_weekend {
            rgba(142, 142, 150, 0.65)
        } else {
            rgba(244, 244, 246, 0.92)
        };
        draw_text(
            dw,
            rt,
            &d.to_string(),
            D2D_RECT_F {
                left: x0,
                top: y0,
                right: x0 + col_w,
                bottom: y0 + row_h,
            },
            if is_small { 10.5 } else { 13.0 },
            if is_today { 700 } else { 500 },
            col_txt,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            true,
            false,
            None,
            false,
        );
    }
}

fn format_clock_str(lt: &SYSTEMTIME, use_24h: bool, show_sec: bool) -> String {
    let h = if use_24h {
        lt.wHour
    } else {
        match lt.wHour % 12 {
            0 => 12,
            x => x,
        }
    };
    if show_sec {
        format!("{h:02}:{:02}:{:02}", lt.wMinute, lt.wSecond)
    } else {
        format!("{h:02}:{:02}", lt.wMinute)
    }
}

fn weekday_full(dow: u16) -> &'static str {
    match dow {
        0 => "SUNDAY",
        1 => "MONDAY",
        2 => "TUESDAY",
        3 => "WEDNESDAY",
        4 => "THURSDAY",
        5 => "FRIDAY",
        _ => "SATURDAY",
    }
}

fn month_full(m: u16) -> &'static str {
    match m {
        1 => "JANUARY",
        2 => "FEBRUARY",
        3 => "MARCH",
        4 => "APRIL",
        5 => "MAY",
        6 => "JUNE",
        7 => "JULY",
        8 => "AUGUST",
        9 => "SEPTEMBER",
        10 => "OCTOBER",
        11 => "NOVEMBER",
        _ => "DECEMBER",
    }
}

fn month_short_title(m: i32) -> &'static str {
    match m {
        1 => "JAN",
        2 => "FEB",
        3 => "MAR",
        4 => "APR",
        5 => "MAY",
        6 => "JUN",
        7 => "JUL",
        8 => "AUG",
        9 => "SEP",
        10 => "OCT",
        11 => "NOV",
        _ => "DEC",
    }
}

fn sakamoto_dow(year: i32, month: i32, day: i32) -> i32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    (y + y / 4 - y / 100 + y / 400 + T[(month.clamp(1, 12) - 1) as usize] + day).rem_euclid(7)
}

fn parsed_cities(settings: &Value) -> Vec<(String, i32)> {
    let mut out = Vec::new();
    if let Some(arr) = settings.get("cities").and_then(|v| v.as_array()) {
        for item in arr {
            let lbl = item.get("label").and_then(|v| v.as_str()).unwrap_or("").trim();
            let off = item.get("tz_offset_min").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if !lbl.is_empty() {
                out.push((lbl.to_string(), off));
            }
        }
    }
    if out.is_empty() {
        out = vec![
            ("Chennai".into(), 330),
            ("London".into(), 0),
            ("New York".into(), -300),
            ("Tokyo".into(), 540),
        ];
    }
    out
}

fn compute_city_time(utc: &SYSTEMTIME, local: &SYSTEMTIME, offset_min: i32) -> (i32, i32, &'static str) {
    let utc_min = utc.wHour as i32 * 60 + utc.wMinute as i32;
    let total = utc_min + offset_min;
    let day_shift_utc = total.div_euclid(1440);
    let mod_min = total.rem_euclid(1440);
    let hh = mod_min / 60;
    let mm = mod_min % 60;

    let city_abs_day = utc.wDay as i32 + day_shift_utc;
    let delta_local = city_abs_day - local.wDay as i32;
    let tag = if delta_local > 0 {
        "+1D"
    } else if delta_local < 0 {
        "-1D"
    } else {
        "TODAY"
    };
    (hh, mm, tag)
}

fn format_hhmm(hh: i32, mm: i32, use_24h: bool) -> String {
    if use_24h {
        format!("{:02}:{:02}", hh, mm)
    } else {
        let h12 = match hh % 12 {
            0 => 12,
            x => x,
        };
        let suffix = if hh >= 12 { "p" } else { "a" };
        format!("{}:{:02}{}", h12, mm, suffix)
    }
}
