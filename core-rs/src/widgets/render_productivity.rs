use super::data_bus::WidgetDataBus;
use super::icons::{draw_widget_icon, WidgetIcon};
use super::ics_parser::now_unix_epoch_sec;
use super::storage::{builtin_quotes, days_in_month, today_iso_date, WidgetStorage};
use super::surface::{
    draw_line, draw_progress_arc, draw_text, fill_circle, fill_rounded_rect, parse_hex_color,
    push_hit, rgba,
};
use super::types::HitRegion;
use crate::focus_hub::FocusSnapshot;
use drop_shared::PackContext;
use serde_json::Value;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1RenderTarget};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};

pub fn render_progress_time(
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    accent: D2D1_COLOR_F,
) {
    let lt = unsafe { GetLocalTime() };
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 16.0;

    let mode = settings
        .get("mode")
        .and_then(|v| v.as_str())
        .unwrap_or("bars");

    let (day_f, week_f, month_f, year_f, day_of_year, total_days) = compute_time_fractions(&lt);
    let year_lbl = settings
        .get("year_label")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{}", lt.wYear));

    if mode == "dots_365" && cw >= 260.0 && ch >= 150.0 {
        // 365-day dot matrix
        draw_text(
            dw,
            rt,
            &format!("{year_lbl} · DAY {day_of_year}/{total_days}"),
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + pad,
                right: card.right - pad - 60.0,
                bottom: card.top + pad + 18.0,
            },
            11.0,
            700,
            rgba(152, 152, 159, 0.92),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            true,
            false,
            Some(0.06),
            false,
        );
        draw_text(
            dw,
            rt,
            &format!("{:.1}%", year_f * 100.0),
            D2D_RECT_F {
                left: card.right - pad - 68.0,
                top: card.top + pad,
                right: card.right - pad,
                bottom: card.top + pad + 18.0,
            },
            12.0,
            700,
            accent,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            true,
            true,
            false,
            None,
            false,
        );

        let cols = if ch >= 280.0 { 20 } else { 31 };
        let rows = ((total_days as i32) + cols - 1) / cols;
        let area_w = cw - pad * 2.0;
        let area_h = ch - pad * 2.0 - 26.0;
        let step_x = area_w / cols as f32;
        let step_y = area_h / rows.max(1) as f32;
        let r = (step_x.min(step_y) * 0.34).clamp(1.8, 4.2);

        for d in 1..=total_days {
            let i = (d - 1) as i32;
            let gx = card.left + pad + ((i % cols) as f32 + 0.5) * step_x;
            let gy = card.top + pad + 24.0 + ((i / cols) as f32 + 0.5) * step_y;
            let col = if d < day_of_year {
                rgba(244, 244, 246, 0.86)
            } else if d == day_of_year {
                accent
            } else {
                rgba(255, 255, 255, 0.12)
            };
            fill_circle(rt, gx, gy, if d == day_of_year { r * 1.25 } else { r }, col);
        }
        return;
    }

    let mut rows: Vec<(String, f32)> = Vec::new();
    if settings.get("show_year").and_then(|v| v.as_bool()).unwrap_or(true) {
        rows.push((year_lbl, year_f));
    }
    if settings.get("show_month").and_then(|v| v.as_bool()).unwrap_or(true) {
        rows.push(("Month".to_string(), month_f));
    }
    if settings.get("show_week").and_then(|v| v.as_bool()).unwrap_or(true) {
        rows.push(("Week".to_string(), week_f));
    }
    if settings.get("show_day").and_then(|v| v.as_bool()).unwrap_or(true) {
        rows.push(("Day".to_string(), day_f));
    }
    if rows.is_empty() {
        rows.push(("Day".to_string(), day_f));
    }

    let slot_h = (ch - pad * 2.0) / rows.len() as f32;
    for (idx, (lbl, frac)) in rows.into_iter().enumerate() {
        let y0 = card.top + pad + idx as f32 * slot_h;
        draw_text(
            dw,
            rt,
            &lbl,
            D2D_RECT_F {
                left: card.left + pad,
                top: y0,
                right: card.left + cw * 0.55,
                bottom: y0 + 16.0,
            },
            11.5,
            600,
            rgba(228, 228, 232, 0.9),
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
            &format!("{:.0}%", frac * 100.0),
            D2D_RECT_F {
                left: card.right - pad - 54.0,
                top: y0,
                right: card.right - pad,
                bottom: y0 + 16.0,
            },
            11.5,
            600,
            rgba(162, 162, 170, 0.95),
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            true,
            true,
            false,
            None,
            false,
        );

        let bar_y = y0 + 20.0;
        let bar_h = 6.0;
        let full_w = cw - pad * 2.0;
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: card.left + pad,
                top: bar_y,
                right: card.right - pad,
                bottom: bar_y + bar_h,
            },
            3.0,
            rgba(255, 255, 255, 0.11),
        );
        let fill_w = (full_w * frac).max(6.0);
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: card.left + pad,
                top: bar_y,
                right: card.left + pad + fill_w,
                bottom: bar_y + bar_h,
            },
            3.0,
            if idx == 0 { accent } else { rgba(244, 244, 246, 0.88) },
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_pomodoro_focus(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    focus: &FocusSnapshot,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let label = settings
        .get("label")
        .and_then(|v| v.as_str())
        .unwrap_or("Deep Work");
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 16.0;

    let total_sec = if focus.pomodoro_phase == "break" {
        focus.break_min.max(1) * 60
    } else {
        focus.focus_min.max(1) * 60
    };
    let frac = (focus.remaining_sec as f32 / total_sec as f32).clamp(0.0, 1.0);
    let mins = focus.remaining_sec / 60;
    let secs = focus.remaining_sec % 60;
    let clock_str = format!("{:02}:{:02}", mins, secs);
    let phase_lbl = if focus.pomodoro_phase == "break" {
        "SHORT BREAK"
    } else {
        "DEEP FOCUS"
    };
    let ring_col = if focus.pomodoro_phase == "break" {
        rgba(48, 209, 88, 1.0)
    } else {
        accent
    };

    if cw < 220.0 {
        let r = (cw.min(ch) * 0.34).max(36.0);
        let cx = card.left + cw * 0.5;
        let cy = card.top + ch * 0.44;
        draw_progress_arc(d2d, rt, cx, cy, r, frac, 6.0, rgba(255, 255, 255, 0.12), ring_col);
        draw_text(
            dw,
            rt,
            &clock_str,
            D2D_RECT_F {
                left: cx - r,
                top: cy - 16.0,
                right: cx + r,
                bottom: cy + 16.0,
            },
            20.0,
            700,
            rgba(244, 244, 246, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
            true,
            false,
            None,
            false,
        );
        let toggle_r = D2D_RECT_F {
            left: card.left + 20.0,
            top: card.bottom - 34.0,
            right: card.right - 20.0,
            bottom: card.bottom - 12.0,
        };
        fill_rounded_rect(rt, toggle_r, 11.0, rgba(255, 255, 255, 0.12));
        draw_text(
            dw,
            rt,
            if focus.pomodoro_running { "PAUSE" } else { "START" },
            toggle_r,
            10.5,
            700,
            rgba(244, 244, 246, 0.95),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            Some(0.06),
            false,
        );
        push_hit(hits, "pomo_toggle", card, toggle_r);
        return;
    }

    // Medium: Ring left + Details & controls right
    let r = (ch * 0.36).clamp(38.0, 56.0);
    let cx = card.left + pad + r + 4.0;
    let cy = card.top + ch * 0.5;
    draw_progress_arc(d2d, rt, cx, cy, r, frac, 7.0, rgba(255, 255, 255, 0.11), ring_col);
    draw_text(
        dw,
        rt,
        &clock_str,
        D2D_RECT_F {
            left: cx - r + 4.0,
            top: cy - 16.0,
            right: cx + r - 4.0,
            bottom: cy + 16.0,
        },
        21.0,
        700,
        rgba(244, 244, 246, 0.98),
        DWRITE_TEXT_ALIGNMENT_CENTER,
        true,
        true,
        false,
        None,
        false,
    );

    let rx = cx + r + 22.0;
    draw_text(
        dw,
        rt,
        phase_lbl,
        D2D_RECT_F {
            left: rx,
            top: card.top + 22.0,
            right: card.right - pad,
            bottom: card.top + 38.0,
        },
        10.5,
        700,
        ring_col,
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
        label,
        D2D_RECT_F {
            left: rx,
            top: card.top + 40.0,
            right: card.right - pad,
            bottom: card.top + 66.0,
        },
        18.0,
        600,
        rgba(244, 244, 246, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        Some(-0.01),
        false,
    );
    let sub_status = if focus.pomodoro_running {
        "Synced with Dynamic Island"
    } else {
        "Tap Start to focus"
    };
    draw_text(
        dw,
        rt,
        sub_status,
        D2D_RECT_F {
            left: rx,
            top: card.top + 68.0,
            right: card.right - pad,
            bottom: card.top + 86.0,
        },
        11.5,
        400,
        rgba(142, 142, 150, 0.88),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        None,
        false,
    );

    let btn_y = card.bottom - pad - 30.0;
    let toggle_r = D2D_RECT_F {
        left: rx,
        top: btn_y,
        right: rx + 96.0,
        bottom: btn_y + 30.0,
    };
    let reset_r = D2D_RECT_F {
        left: rx + 104.0,
        top: btn_y,
        right: rx + 138.0,
        bottom: btn_y + 30.0,
    };
    fill_rounded_rect(
        rt,
        toggle_r,
        15.0,
        if focus.pomodoro_running {
            rgba(255, 255, 255, 0.14)
        } else {
            rgba(244, 244, 246, 0.95)
        },
    );
    draw_text(
        dw,
        rt,
        if focus.pomodoro_running { "Pause" } else { "Start" },
        toggle_r,
        12.5,
        600,
        if focus.pomodoro_running {
            rgba(244, 244, 246, 0.96)
        } else {
            rgba(9, 9, 11, 0.96)
        },
        DWRITE_TEXT_ALIGNMENT_CENTER,
        false,
        false,
        false,
        None,
        false,
    );
    fill_rounded_rect(rt, reset_r, 15.0, rgba(255, 255, 255, 0.08));
    draw_widget_icon(
        d2d,
        rt,
        WidgetIcon::Reset,
        D2D_RECT_F {
            left: reset_r.left + 8.0,
            top: reset_r.top + 6.0,
            right: reset_r.right - 8.0,
            bottom: reset_r.bottom - 6.0,
        },
        rgba(220, 220, 226, 0.9),
        rgba(220, 220, 226, 0.5),
    );

    push_hit(hits, "pomo_toggle", card, toggle_r);
    push_hit(hits, "pomo_reset", card, reset_r);
}

pub fn render_countdown_event(
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    pack_ctx: &PackContext,
    accent: D2D1_COLOR_F,
) {
    let title = settings
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if pack_ctx.countdown_label.trim().is_empty() {
                "Launch Day"
            } else {
                pack_ctx.countdown_label.as_str()
            }
        });
    let target_iso = settings
        .get("target_iso")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if pack_ctx.countdown_date.trim().is_empty() {
                "2027-01-01"
            } else {
                pack_ctx.countdown_date.as_str()
            }
        });

    let now = now_unix_epoch_sec();
    let target_ep = parse_iso_target_epoch(target_iso).unwrap_or(now + 14 * 86400);
    let diff_sec = target_ep as i64 - now as i64;
    let abs_days = (diff_sec.abs() + 43200) / 86400;
    let hero = if diff_sec.abs() < 43200 {
        "TODAY".to_string()
    } else if diff_sec > 0 {
        format!("D-{abs_days}")
    } else {
        format!("D+{abs_days}")
    };

    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let pad = 16.0;
    let date_short = target_iso.get(..10).unwrap_or(target_iso);

    draw_text(
        dw,
        rt,
        &title.to_ascii_uppercase(),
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

    draw_text(
        dw,
        rt,
        &hero,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad + 22.0,
            right: card.right - pad,
            bottom: card.bottom - 38.0,
        },
        if cw < 220.0 { 38.0 } else { 46.0 },
        700,
        accent,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        true,
        false,
        Some(-0.03),
        false,
    );

    draw_text(
        dw,
        rt,
        &format!("TARGET {date_short}"),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.bottom - 30.0,
            right: card.right - pad,
            bottom: card.bottom - 14.0,
        },
        10.5,
        600,
        rgba(142, 142, 150, 0.85),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        true,
        true,
        false,
        Some(0.04),
        false,
    );

    // Subtle 30-day proximity bar
    let bar_y = card.bottom - 12.0;
    let bar_w = cw - pad * 2.0;
    let prog = if diff_sec <= 0 {
        1.0
    } else {
        (1.0 - (diff_sec as f32 / (30.0 * 86400.0))).clamp(0.08, 0.98)
    };
    fill_rounded_rect(
        rt,
        D2D_RECT_F {
            left: card.left + pad,
            top: bar_y - 3.0,
            right: card.right - pad,
            bottom: bar_y,
        },
        1.5,
        rgba(255, 255, 255, 0.10),
    );
    fill_rounded_rect(
        rt,
        D2D_RECT_F {
            left: card.left + pad,
            top: bar_y - 3.0,
            right: card.left + pad + bar_w * prog,
            bottom: bar_y,
        },
        1.5,
        accent,
    );
    let _ = ch;
}

#[allow(clippy::too_many_arguments)]
pub fn render_tasks_checklist(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    storage: &WidgetStorage,
    scroll_offset: i32,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let title = settings
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Today");
    let list_id = settings
        .get("list_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let hide_done = settings
        .get("hide_completed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let all = storage.tasks_for(list_id);
    let rem_count = all.iter().filter(|t| !t.done).count();
    let visible: Vec<_> = all.iter().filter(|t| !hide_done || !t.done).collect();

    let pad = 16.0;
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;

    draw_text(
        dw,
        rt,
        title,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad - 64.0,
            bottom: card.top + pad + 20.0,
        },
        14.0,
        700,
        rgba(244, 244, 246, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        Some(-0.01),
        false,
    );
    let filter_r = D2D_RECT_F {
        left: card.right - pad - 60.0,
        top: card.top + pad,
        right: card.right - pad,
        bottom: card.top + pad + 20.0,
    };
    fill_rounded_rect(rt, filter_r, 9.0, rgba(255, 255, 255, 0.08));
    draw_text(
        dw,
        rt,
        &format!("{rem_count} left"),
        filter_r,
        10.5,
        600,
        rgba(182, 182, 190, 0.92),
        DWRITE_TEXT_ALIGNMENT_CENTER,
        false,
        true,
        false,
        None,
        false,
    );
    push_hit(hits, "toggle_completed_filter", card, filter_r);

    let row_h = 28.0;
    let start_y = card.top + pad + 28.0;
    let max_rows = (((ch - pad * 2.0 - 28.0) / row_h).floor() as usize).clamp(1, 10);
    let max_off = visible.len().saturating_sub(max_rows);
    let start_idx = (scroll_offset.max(0) as usize).min(max_off);

    if visible.is_empty() {
        draw_text(
            dw,
            rt,
            "All clear — add tasks in Drop Studio",
            D2D_RECT_F {
                left: card.left + pad,
                top: start_y + 10.0,
                right: card.right - pad,
                bottom: card.bottom - pad,
            },
            12.0,
            400,
            rgba(142, 142, 150, 0.8),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            true,
            None,
            false,
        );
        return;
    }

    for (row_i, item) in visible.iter().skip(start_idx).take(max_rows).enumerate() {
        let y0 = start_y + row_i as f32 * row_h;
        let row_r = D2D_RECT_F {
            left: card.left + pad - 4.0,
            top: y0,
            right: card.right - pad + 4.0,
            bottom: y0 + row_h - 2.0,
        };
        let icon_r = D2D_RECT_F {
            left: card.left + pad,
            top: y0 + 5.0,
            right: card.left + pad + 16.0,
            bottom: y0 + 21.0,
        };
        draw_widget_icon(
            d2d,
            rt,
            if item.done { WidgetIcon::CheckCircle } else { WidgetIcon::CircleOutline },
            icon_r,
            if item.done { accent } else { rgba(162, 162, 170, 0.85) },
            rgba(255, 255, 255, 0.35),
        );
        draw_text(
            dw,
            rt,
            &item.text,
            D2D_RECT_F {
                left: card.left + pad + 24.0,
                top: y0,
                right: card.left + cw - pad,
                bottom: y0 + row_h - 2.0,
            },
            13.0,
            500,
            if item.done {
                rgba(142, 142, 150, 0.55)
            } else {
                rgba(244, 244, 246, 0.94)
            },
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            false,
            false,
            None,
            false,
        );
        if item.done {
            let approx_w = (item.text.len() as f32 * 6.8).min(cw - pad * 2.0 - 26.0);
            let sy = y0 + (row_h - 2.0) * 0.5;
            draw_line(
                rt,
                card.left + pad + 24.0,
                sy,
                card.left + pad + 24.0 + approx_w,
                sy,
                rgba(142, 142, 150, 0.5),
                1.0,
                None,
            );
        }
        push_hit(hits, &format!("task_toggle:{}", item.id), card, row_r);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_notes_scratchpad(
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    storage: &WidgetStorage,
    copied_active: bool,
    scroll_offset: i32,
) {
    let note_id = settings
        .get("note_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let stored = storage.notes.notes.get(note_id);
    let title = stored
        .map(|n| n.title.as_str())
        .or_else(|| settings.get("title").and_then(|v| v.as_str()))
        .unwrap_or("Scratchpad");
    let content = stored
        .map(|n| n.content.as_str())
        .or_else(|| settings.get("content").and_then(|v| v.as_str()))
        .unwrap_or("");
    let tint = stored
        .map(|n| n.tint.as_str())
        .or_else(|| settings.get("tint").and_then(|v| v.as_str()))
        .unwrap_or("neutral");

    let tint_wash = match tint {
        "amber" => Some(rgba(255, 190, 90, 0.06)),
        "sage" => Some(rgba(110, 220, 150, 0.06)),
        "slate" => Some(rgba(130, 175, 255, 0.06)),
        _ => None,
    };
    if let Some(wash) = tint_wash {
        fill_rounded_rect(rt, card, 18.0, wash);
    }

    let pad = 16.0;
    draw_text(
        dw,
        rt,
        &title.to_ascii_uppercase(),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad - 72.0,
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

    if copied_active {
        let badge = D2D_RECT_F {
            left: card.right - pad - 62.0,
            top: card.top + pad - 1.0,
            right: card.right - pad,
            bottom: card.top + pad + 17.0,
        };
        fill_rounded_rect(rt, badge, 8.0, rgba(48, 209, 88, 0.24));
        draw_text(
            dw,
            rt,
            "COPIED",
            badge,
            9.5,
            700,
            rgba(74, 222, 128, 1.0),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            Some(0.06),
            false,
        );
    }

    let lines: Vec<&str> = content.lines().collect();
    let start_y = card.top + pad + 24.0;
    let line_h = 20.0;
    let ch = card.bottom - card.top;
    let max_lines = (((ch - pad * 2.0 - 24.0) / line_h).floor() as usize).max(1);
    let skip = (scroll_offset.max(0) as usize).min(lines.len().saturating_sub(max_lines));

    for (i, line) in lines.iter().skip(skip).take(max_lines).enumerate() {
        let y0 = start_y + i as f32 * line_h;
        let tr = line.trim_start();
        let (txt, weight, sz, col) = if let Some(h) = tr.strip_prefix("# ") {
            (h.to_string(), 700, 14.0, rgba(244, 244, 246, 0.96))
        } else if let Some(b) = tr.strip_prefix("- ") {
            (format!("•  {b}"), 400, 12.5, rgba(224, 224, 230, 0.90))
        } else {
            (tr.to_string(), 400, 12.5, rgba(212, 212, 220, 0.88))
        };
        draw_text(
            dw,
            rt,
            &txt,
            D2D_RECT_F {
                left: card.left + pad,
                top: y0,
                right: card.right - pad,
                bottom: y0 + line_h,
            },
            sz,
            weight,
            col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            false,
            false,
            None,
            false,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_habits_grid(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    storage: &WidgetStorage,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let today = today_iso_date();
    let habits = parsed_habits(settings);
    let pad = 16.0;
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;
    let days_n = if cw < 220.0 { 7 } else if ch > 250.0 { 21 } else { 14 };

    draw_text(
        dw,
        rt,
        "HABITS",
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

    let max_h = ((ch - pad * 2.0 - 24.0) / 48.0).floor().max(1.0) as usize;
    let slot_h = (ch - pad * 2.0 - 22.0) / habits.len().min(max_h).max(1) as f32;
    let dates = recent_dates_desc(&today, days_n);

    for (idx, (hid, name, hcol_opt)) in habits.into_iter().take(max_h).enumerate() {
        let y0 = card.top + pad + 24.0 + idx as f32 * slot_h;
        let hcol = hcol_opt.unwrap_or(accent);
        let done_today = storage
            .habits
            .entries
            .get(&hid)
            .map(|v| v.iter().any(|d| d == &today))
            .unwrap_or(false);
        let streak = storage.streak_for(&hid, &today);

        let chk_r = D2D_RECT_F {
            left: card.left + pad,
            top: y0 + 2.0,
            right: card.left + pad + 18.0,
            bottom: y0 + 20.0,
        };
        draw_widget_icon(
            d2d,
            rt,
            if done_today { WidgetIcon::CheckCircle } else { WidgetIcon::CircleOutline },
            chk_r,
            if done_today { hcol } else { rgba(162, 162, 170, 0.8) },
            rgba(255, 255, 255, 0.3),
        );
        draw_text(
            dw,
            rt,
            &name,
            D2D_RECT_F {
                left: card.left + pad + 24.0,
                top: y0,
                right: card.right - pad - 44.0,
                bottom: y0 + 20.0,
            },
            13.0,
            600,
            rgba(244, 244, 246, 0.95),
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
            &format!("{streak}d"),
            D2D_RECT_F {
                left: card.right - pad - 44.0,
                top: y0,
                right: card.right - pad,
                bottom: y0 + 20.0,
            },
            11.5,
            700,
            if streak > 0 { hcol } else { rgba(142, 142, 150, 0.8) },
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            true,
            true,
            false,
            None,
            false,
        );

        let toggle_row = D2D_RECT_F {
            left: card.left + pad,
            top: y0,
            right: card.right - pad,
            bottom: y0 + 22.0,
        };
        push_hit(hits, &format!("habit_toggle:{hid}"), card, toggle_row);

        // N-day squares strip (oldest -> today left to right)
        let strip_w = cw - pad * 2.0;
        let step = strip_w / days_n as f32;
        let sq = (step - 3.5).clamp(6.0, 12.0);
        let sq_y = y0 + 24.0;
        let entry_list = storage.habits.entries.get(&hid);
        for (di, dt) in dates.iter().rev().enumerate() {
            let filled = entry_list.map(|v| v.iter().any(|x| x == dt)).unwrap_or(false);
            let sx = card.left + pad + di as f32 * step;
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: sx,
                    top: sq_y,
                    right: sx + sq,
                    bottom: sq_y + sq,
                },
                3.0,
                if filled {
                    hcol
                } else {
                    rgba(255, 255, 255, 0.10)
                },
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_calendar_upnext(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    bus: &WidgetDataBus,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let ics_path = settings.get("ics_path").and_then(|v| v.as_str()).unwrap_or("");
    let ics_url = settings.get("ics_url").and_then(|v| v.as_str()).unwrap_or("");
    let mut events = bus.ics_for(ics_path, ics_url);
    let now = now_unix_epoch_sec();

    // Merge optional manual_events array [{ title, start_epoch, time_label, meeting_url }]
    if let Some(arr) = settings.get("manual_events").and_then(|v| v.as_array()) {
        for ev in arr {
            let title = ev.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
            if title.is_empty() {
                continue;
            }
            let start = ev.get("start_epoch").and_then(|v| v.as_u64()).unwrap_or(now + 1800);
            let dur_min = ev.get("duration_min").and_then(|v| v.as_u64()).unwrap_or(30);
            let tlabel = ev
                .get("time_label")
                .and_then(|v| v.as_str())
                .unwrap_or("Today")
                .to_string();
            let url = ev
                .get("meeting_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            events.push(super::ics_parser::UpcomingEvent {
                title: title.to_string(),
                start_epoch: start,
                end_epoch: start + dur_min * 60,
                is_all_day: false,
                time_label: tlabel,
                location: String::new(),
                meeting_url: url,
            });
        }
    }
    events.retain(|e| e.end_epoch >= now.saturating_sub(300));
    events.sort_by_key(|e| e.start_epoch);

    let pad = 16.0;
    draw_text(
        dw,
        rt,
        "UP NEXT",
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad - 24.0,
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
    draw_widget_icon(
        d2d,
        rt,
        WidgetIcon::Calendar,
        D2D_RECT_F {
            left: card.right - pad - 16.0,
            top: card.top + pad,
            right: card.right - pad,
            bottom: card.top + pad + 16.0,
        },
        accent,
        rgba(255, 255, 255, 0.4),
    );

    let Some(first) = events.first() else {
        draw_text(
            dw,
            rt,
            "Clear schedule",
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + 48.0,
                right: card.right - pad,
                bottom: card.bottom - pad - 14.0,
            },
            15.0,
            600,
            rgba(224, 224, 232, 0.88),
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
            "Bind .ics file or calendar URL in Studio",
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + 74.0,
                right: card.right - pad,
                bottom: card.bottom - pad,
            },
            11.5,
            400,
            rgba(142, 142, 150, 0.8),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            false,
            false,
            None,
            false,
        );
        return;
    };

    let rel = if first.start_epoch <= now && first.end_epoch > now {
        let left_m = (first.end_epoch - now) / 60;
        format!("LIVE · {left_m}m left")
    } else if first.start_epoch > now {
        let mins = (first.start_epoch - now) / 60;
        if mins < 60 {
            format!("IN {mins} MIN · {}", first.time_label)
        } else {
            format!("{} · IN {}H", first.time_label, mins / 60)
        }
    } else {
        first.time_label.clone()
    };

    draw_text(
        dw,
        rt,
        &rel,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad + 24.0,
            right: card.right - pad - 54.0,
            bottom: card.top + pad + 40.0,
        },
        11.0,
        700,
        accent,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        true,
        false,
        Some(0.05),
        false,
    );

    draw_text(
        dw,
        rt,
        &first.title,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad + 42.0,
            right: card.right - pad - 56.0,
            bottom: card.top + pad + 68.0,
        },
        16.0,
        700,
        rgba(244, 244, 246, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        false,
        false,
        Some(-0.01),
        false,
    );

    if !first.meeting_url.is_empty() {
        let join_r = D2D_RECT_F {
            left: card.right - pad - 48.0,
            top: card.top + pad + 36.0,
            right: card.right - pad,
            bottom: card.top + pad + 62.0,
        };
        fill_rounded_rect(rt, join_r, 13.0, accent);
        draw_text(
            dw,
            rt,
            "Join",
            join_r,
            11.0,
            700,
            rgba(9, 9, 11, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
            false,
            false,
            None,
            false,
        );
        push_hit(hits, &format!("cal_join:{}", first.meeting_url), card, join_r);
    }

    // Secondary upcoming events
    let ch = card.bottom - card.top;
    let extra_top = card.top + pad + 78.0;
    if ch >= 150.0 {
        for (i, ev) in events.iter().skip(1).take(3).enumerate() {
            let y0 = extra_top + i as f32 * 22.0;
            if y0 + 18.0 > card.bottom - pad {
                break;
            }
            draw_text(
                dw,
                rt,
                &ev.time_label,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: y0,
                    right: card.left + pad + 54.0,
                    bottom: y0 + 18.0,
                },
                11.0,
                600,
                rgba(142, 142, 150, 0.85),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                true,
                true,
                false,
                None,
                false,
            );
            draw_text(
                dw,
                rt,
                &ev.title,
                D2D_RECT_F {
                    left: card.left + pad + 58.0,
                    top: y0,
                    right: card.right - pad,
                    bottom: y0 + 18.0,
                },
                12.0,
                500,
                rgba(220, 220, 228, 0.90),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
                false,
                false,
                None,
                false,
            );
        }
    }
}

pub fn render_quotes_daily(
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    pack_ctx: &PackContext,
    quote_index: usize,
    drop_shadow: bool,
) {
    let mut pool: Vec<(String, String)> = Vec::new();
    if let Some(arr) = settings.get("custom_quotes").and_then(|v| v.as_array()) {
        for q in arr {
            if let Some(s) = q.as_str() {
                if !s.trim().is_empty() {
                    pool.push((s.trim().to_string(), "Personal".to_string()));
                }
            }
        }
    }
    for pq in &pack_ctx.quotes {
        if !pq.trim().is_empty() {
            pool.push((pq.trim().to_string(), pack_ctx.title.clone()));
        }
    }
    for bq in builtin_quotes() {
        pool.push((bq.text, bq.author));
    }

    let lt = unsafe { GetLocalTime() };
    let day_idx = (lt.wYear as usize * 366 + lt.wMonth as usize * 31 + lt.wDay as usize)
        .wrapping_add(quote_index);
    let (quote_txt, author) = &pool[day_idx % pool.len()];

    let align = match settings.get("align").and_then(|v| v.as_str()).unwrap_or("left") {
        "center" => DWRITE_TEXT_ALIGNMENT_CENTER,
        "right" => DWRITE_TEXT_ALIGNMENT_TRAILING,
        _ => DWRITE_TEXT_ALIGNMENT_LEADING,
    };

    let pad = 18.0;
    let cw = card.right - card.left;
    draw_text(
        dw,
        rt,
        &format!("\u{201C}{quote_txt}\u{201D}"),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad,
            bottom: card.bottom - 36.0,
        },
        if cw >= 420.0 { 20.0 } else { 17.5 },
        600,
        rgba(244, 244, 246, 0.96),
        align,
        false,
        false,
        true,
        Some(-0.01),
        drop_shadow,
    );
    draw_text(
        dw,
        rt,
        &format!("— {}", author.to_ascii_uppercase()),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.bottom - 30.0,
            right: card.right - pad,
            bottom: card.bottom - 12.0,
        },
        10.5,
        700,
        rgba(170, 170, 178, 0.88),
        align,
        false,
        false,
        false,
        Some(0.08),
        drop_shadow,
    );
}

fn compute_time_fractions(lt: &SYSTEMTIME) -> (f32, f32, f32, f32, u32, u32) {
    let sec_of_day = lt.wHour as f32 * 3600.0 + lt.wMinute as f32 * 60.0 + lt.wSecond as f32;
    let day_f = (sec_of_day / 86400.0).clamp(0.0, 1.0);

    // Monday-start week index 0..6
    let mon0 = ((lt.wDayOfWeek as i32 + 6) % 7) as f32;
    let week_f = ((mon0 + day_f) / 7.0).clamp(0.0, 1.0);

    let dim = days_in_month(lt.wYear as i32, lt.wMonth as i32).max(1) as f32;
    let month_f = (((lt.wDay as f32 - 1.0) + day_f) / dim).clamp(0.0, 1.0);

    let mut doy = lt.wDay as u32;
    for m in 1..lt.wMonth as i32 {
        doy += days_in_month(lt.wYear as i32, m) as u32;
    }
    let y = lt.wYear as i32;
    let total_days = if (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0) { 366 } else { 365 };
    let year_f = (((doy as f32 - 1.0) + day_f) / total_days as f32).clamp(0.0, 1.0);
    (day_f, week_f, month_f, year_f, doy, total_days)
}

fn parse_iso_target_epoch(raw: &str) -> Option<u64> {
    let clean = raw.trim().trim_end_matches('Z');
    let (dpart, tpart) = match clean.split_once('T') {
        Some((d, t)) => (d, t),
        None => (clean, "00:00:00"),
    };
    let dp: Vec<&str> = dpart.split('-').collect();
    if dp.len() != 3 {
        return None;
    }
    let tp: Vec<&str> = tpart.split(':').collect();
    let st = SYSTEMTIME {
        wYear: dp[0].parse().ok()?,
        wMonth: dp[1].parse().ok()?,
        wDay: dp[2].parse().ok()?,
        wHour: tp.first().and_then(|s| s.parse().ok()).unwrap_or(0),
        wMinute: tp.get(1).and_then(|s| s.parse().ok()).unwrap_or(0),
        wSecond: tp.get(2).and_then(|s| s.get(..2)).and_then(|s| s.parse().ok()).unwrap_or(0),
        ..Default::default()
    };
    unsafe {
        let mut utc = SYSTEMTIME::default();
        let mut ft = FILETIME::default();
        if TzSpecificLocalTimeToSystemTime(None, &st, &mut utc).is_ok()
            && SystemTimeToFileTime(&utc, &mut ft).is_ok()
        {
            let ticks = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
            return Some(ticks.saturating_sub(116_444_736_000_000_000) / 10_000_000);
        }
    }
    None
}

fn parsed_habits(settings: &Value) -> Vec<(String, String, Option<D2D1_COLOR_F>)> {
    let mut out = Vec::new();
    if let Some(arr) = settings.get("habits").and_then(|v| v.as_array()) {
        for h in arr {
            let id = h.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
            let name = h.get("name").and_then(|v| v.as_str()).unwrap_or(id).trim();
            let col = h
                .get("color")
                .and_then(|v| v.as_str())
                .and_then(|hex| parse_hex_color(hex, 1.0));
            if !id.is_empty() {
                out.push((id.to_string(), name.to_string(), col));
            }
        }
    }
    if out.is_empty() {
        out = vec![
            ("workout".into(), "Workout".into(), Some(rgba(48, 209, 88, 1.0))),
            ("build".into(), "Deep Work".into(), Some(rgba(10, 132, 255, 1.0))),
        ];
    }
    out
}

fn recent_dates_desc(today: &str, count: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(count);
    let mut cur = today.to_string();
    for _ in 0..count {
        out.push(cur.clone());
        if let Some(prev) = super::storage::prev_iso_date(&cur) {
            cur = prev;
        } else {
            break;
        }
    }
    out
}
