use super::data_bus::WidgetDataBus;
use super::icons::{draw_widget_icon, weather_icon_for_wmo};
use super::surface::{
    draw_line, draw_text, fill_circle, fill_rounded_rect, push_hit, rgba, round_stroke_style,
};
use super::types::HitRegion;
use super::weather_cache::{temp_in_unit, unit_symbol};
use drop_shared::WeatherDefaultConfig;
use serde_json::Value;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1RenderTarget};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::System::SystemInformation::GetLocalTime;

pub fn resolve_weather_coords(settings: &Value, def: &WeatherDefaultConfig) -> (f64, f64, String, String) {
    let lat = settings
        .get("lat")
        .and_then(|v| v.as_f64())
        .unwrap_or(def.lat);
    let lon = settings
        .get("lon")
        .and_then(|v| v.as_f64())
        .unwrap_or(def.lon);
    let city = settings
        .get("city")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&def.city)
        .to_string();
    let unit = settings
        .get("unit")
        .and_then(|v| v.as_str())
        .unwrap_or(&def.unit)
        .to_string();
    (lat, lon, city, unit)
}

#[allow(clippy::too_many_arguments)]
pub fn render_weather_current(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    def: &WeatherDefaultConfig,
    bus: &WidgetDataBus,
    accent: D2D1_COLOR_F,
) {
    let (lat, lon, city, unit) = resolve_weather_coords(settings, def);
    let w = bus.weather_for(lat, lon, &city);
    let cw = card.right - card.left;
    let pad = 16.0;

    let temp_str = if w.fetched_epoch_sec == 0 {
        format!("--{}", unit_symbol(&unit))
    } else {
        format!("{}°", temp_in_unit(w.temp_c, &unit))
    };
    let hi_lo = if w.fetched_epoch_sec == 0 {
        "-- / --".to_string()
    } else {
        format!(
            "H:{}°  L:{}°",
            temp_in_unit(w.hi_c, &unit),
            temp_in_unit(w.lo_c, &unit)
        )
    };

    let wicon = weather_icon_for_wmo(w.wmo_code as i32, w.is_day);
    let icon_col = if matches!(w.wmo_code, 0 | 1) && w.is_day {
        rgba(255, 198, 64, 1.0)
    } else {
        accent
    };

    if cw < 220.0 {
        // Small: City top-left, Weather icon top-right, Giant temp middle, Condition + H/L bottom
        draw_text(
            dw,
            rt,
            &w.city.to_ascii_uppercase(),
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + pad,
                right: card.right - pad - 28.0,
                bottom: card.top + pad + 18.0,
            },
            10.5,
            700,
            rgba(220, 220, 228, 0.92),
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
            wicon,
            D2D_RECT_F {
                left: card.right - pad - 24.0,
                top: card.top + pad - 2.0,
                right: card.right - pad,
                bottom: card.top + pad + 22.0,
            },
            icon_col,
            rgba(235, 240, 255, 0.8),
        );
        draw_text(
            dw,
            rt,
            &temp_str,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.top + 38.0,
                right: card.right - pad,
                bottom: card.top + 96.0,
            },
            44.0,
            700,
            rgba(248, 248, 250, 0.98),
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
            &w.condition,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.bottom - 42.0,
                right: card.right - pad,
                bottom: card.bottom - 26.0,
            },
            12.0,
            600,
            rgba(228, 228, 234, 0.9),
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
            &hi_lo,
            D2D_RECT_F {
                left: card.left + pad,
                top: card.bottom - 24.0,
                right: card.right - pad,
                bottom: card.bottom - 10.0,
            },
            10.5,
            500,
            rgba(142, 142, 150, 0.86),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            true,
            false,
            None,
            false,
        );
        return;
    }

    // Medium: Left summary + Right daylight Sun Arc + metrics
    let mid_x = card.left + cw * 0.48;
    draw_text(
        dw,
        rt,
        &w.city.to_ascii_uppercase(),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: mid_x - 8.0,
            bottom: card.top + pad + 18.0,
        },
        11.0,
        700,
        rgba(200, 200, 210, 0.9),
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
        &temp_str,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + 38.0,
            right: card.left + pad + 104.0,
            bottom: card.top + 98.0,
        },
        48.0,
        700,
        rgba(248, 248, 250, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        true,
        false,
        Some(-0.03),
        false,
    );
    draw_widget_icon(
        d2d,
        rt,
        wicon,
        D2D_RECT_F {
            left: card.left + pad + 106.0,
            top: card.top + 50.0,
            right: card.left + pad + 136.0,
            bottom: card.top + 80.0,
        },
        icon_col,
        rgba(235, 240, 255, 0.8),
    );
    draw_text(
        dw,
        rt,
        &format!("{}  ·  {}", w.condition, hi_lo),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.bottom - 42.0,
            right: mid_x,
            bottom: card.bottom - 24.0,
        },
        12.0,
        600,
        rgba(228, 228, 234, 0.92),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        true,
        false,
        None,
        false,
    );
    let sub_line = if w.fetched_epoch_sec == 0 {
        "Fetching Open-Meteo...".to_string()
    } else if w.stale {
        format!("Feels {}° · Cached", temp_in_unit(w.feels_like_c, &unit))
    } else {
        format!(
            "Feels {}° · UV {:.0}",
            temp_in_unit(w.feels_like_c, &unit),
            w.uv_index
        )
    };
    draw_text(
        dw,
        rt,
        &sub_line,
        D2D_RECT_F {
            left: card.left + pad,
            top: card.bottom - 24.0,
            right: mid_x,
            bottom: card.bottom - 10.0,
        },
        10.5,
        500,
        rgba(142, 142, 150, 0.86),
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
        true,
        false,
        None,
        false,
    );

    // Right panel: Daylight Sun Arc + Wind/Humidity pills
    let rx0 = mid_x + 12.0;
    let rx1 = card.right - pad;
    let arc_y_base = card.top + 86.0;
    let arc_h = 44.0;
    draw_line(rt, rx0, arc_y_base, rx1, arc_y_base, rgba(255, 255, 255, 0.14), 1.0, None);
    let lt = unsafe { GetLocalTime() };
    let now_min = lt.wHour as u32 * 60 + lt.wMinute as u32;
    let span = w.sunset_min.saturating_sub(w.sunrise_min).max(1) as f32;
    let sun_t = ((now_min.saturating_sub(w.sunrise_min)) as f32 / span).clamp(0.0, 1.0);
    draw_sun_arc(d2d, rt, rx0 + 6.0, rx1 - 6.0, arc_y_base, arc_h, sun_t, w.is_day);

    draw_text(
        dw,
        rt,
        &format!("Sunrise {}   Sunset {}", w.sunrise_label, w.sunset_label),
        D2D_RECT_F {
            left: rx0,
            top: arc_y_base + 4.0,
            right: rx1,
            bottom: arc_y_base + 20.0,
        },
        10.0,
        500,
        rgba(152, 152, 159, 0.86),
        DWRITE_TEXT_ALIGNMENT_CENTER,
        false,
        true,
        false,
        None,
        false,
    );
    draw_text(
        dw,
        rt,
        &format!("Wind {:.0} km/h  ·  {}% RH", w.wind_kph, w.humidity),
        D2D_RECT_F {
            left: rx0,
            top: card.bottom - 30.0,
            right: rx1,
            bottom: card.bottom - 12.0,
        },
        10.5,
        600,
        rgba(216, 216, 224, 0.88),
        DWRITE_TEXT_ALIGNMENT_CENTER,
        false,
        true,
        false,
        None,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn render_weather_forecast(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    def: &WeatherDefaultConfig,
    bus: &WidgetDataBus,
    accent: D2D1_COLOR_F,
    hits: &mut Vec<HitRegion>,
) {
    let (lat, lon, city, unit) = resolve_weather_coords(settings, def);
    let w = bus.weather_for(lat, lon, &city);
    let view = settings
        .get("view")
        .and_then(|v| v.as_str())
        .unwrap_or("hourly");

    let pad = 16.0;
    let cw = card.right - card.left;
    let ch = card.bottom - card.top;

    draw_text(
        dw,
        rt,
        &format!("{} · FORECAST", w.city.to_ascii_uppercase()),
        D2D_RECT_F {
            left: card.left + pad,
            top: card.top + pad,
            right: card.right - pad - 74.0,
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

    let toggle_r = D2D_RECT_F {
        left: card.right - pad - 64.0,
        top: card.top + pad - 1.0,
        right: card.right - pad,
        bottom: card.top + pad + 19.0,
    };
    fill_rounded_rect(rt, toggle_r, 9.5, rgba(255, 255, 255, 0.08));
    draw_text(
        dw,
        rt,
        if view == "daily" { "5-DAY" } else { "HOURLY" },
        toggle_r,
        9.5,
        700,
        rgba(232, 232, 240, 0.92),
        DWRITE_TEXT_ALIGNMENT_CENTER,
        false,
        false,
        false,
        Some(0.05),
        false,
    );
    push_hit(hits, "weather_toggle_view", card, toggle_r);

    let show_both = ch >= 260.0;
    let draw_hourly_section = view != "daily" || show_both;
    let draw_daily_section = view == "daily" || show_both;

    if draw_hourly_section {
        let top_h = card.top + pad + 28.0;
        let hrs: Vec<_> = w.hourly.iter().take(6).collect();
        if hrs.is_empty() {
            draw_text(
                dw,
                rt,
                "Waiting for forecast data...",
                D2D_RECT_F {
                    left: card.left + pad,
                    top: top_h + 24.0,
                    right: card.right - pad,
                    bottom: top_h + 54.0,
                },
                12.5,
                500,
                rgba(142, 142, 150, 0.85),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                false,
                false,
                false,
                None,
                false,
            );
        } else {
            let col_w = (cw - pad * 2.0) / hrs.len() as f32;
            for (i, h) in hrs.into_iter().enumerate() {
                let x0 = card.left + pad + i as f32 * col_w;
                draw_text(
                    dw,
                    rt,
                    &h.hour_label,
                    D2D_RECT_F {
                        left: x0,
                        top: top_h,
                        right: x0 + col_w,
                        bottom: top_h + 14.0,
                    },
                    10.5,
                    600,
                    rgba(152, 152, 159, 0.88),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    true,
                    true,
                    false,
                    None,
                    false,
                );
                let ic = weather_icon_for_wmo(h.wmo_code as i32, true);
                draw_widget_icon(
                    d2d,
                    rt,
                    ic,
                    D2D_RECT_F {
                        left: x0 + col_w * 0.5 - 12.0,
                        top: top_h + 22.0,
                        right: x0 + col_w * 0.5 + 12.0,
                        bottom: top_h + 46.0,
                    },
                    accent,
                    rgba(235, 240, 255, 0.78),
                );
                if h.precip_prob > 10 {
                    draw_text(
                        dw,
                        rt,
                        &format!("{}%", h.precip_prob),
                        D2D_RECT_F {
                            left: x0,
                            top: top_h + 48.0,
                            right: x0 + col_w,
                            bottom: top_h + 62.0,
                        },
                        9.5,
                        600,
                        rgba(96, 165, 250, 0.95),
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        true,
                        true,
                        false,
                        None,
                        false,
                    );
                }
                draw_text(
                    dw,
                    rt,
                    &format!("{}°", temp_in_unit(h.temp_c, &unit)),
                    D2D_RECT_F {
                        left: x0,
                        top: top_h + 66.0,
                        right: x0 + col_w,
                        bottom: top_h + 88.0,
                    },
                    15.0,
                    700,
                    rgba(244, 244, 246, 0.96),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    false,
                    true,
                    false,
                    None,
                    false,
                );
            }
        }
    }

    if draw_daily_section {
        let daily_top = if show_both { card.top + 158.0 } else { card.top + pad + 26.0 };
        if show_both {
            draw_line(
                rt,
                card.left + pad,
                daily_top - 8.0,
                card.right - pad,
                daily_top - 8.0,
                rgba(255, 255, 255, 0.08),
                1.0,
                None,
            );
        }
        let days: Vec<_> = w.daily.iter().take(5).collect();
        let min_lo = days.iter().map(|d| d.lo_c).fold(f64::INFINITY, f64::min);
        let max_hi = days.iter().map(|d| d.hi_c).fold(f64::NEG_INFINITY, f64::max);
        let span = (max_hi - min_lo).max(1.0);
        let row_h = ((card.bottom - pad - daily_top) / days.len().max(1) as f32).clamp(20.0, 32.0);

        for (i, d) in days.into_iter().enumerate() {
            let y0 = daily_top + i as f32 * row_h;
            draw_text(
                dw,
                rt,
                &d.day_label,
                D2D_RECT_F {
                    left: card.left + pad,
                    top: y0,
                    right: card.left + pad + 52.0,
                    bottom: y0 + row_h,
                },
                12.0,
                600,
                rgba(240, 240, 245, 0.94),
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
                false,
                false,
                None,
                false,
            );
            let ic = weather_icon_for_wmo(d.wmo_code as i32, true);
            draw_widget_icon(
                d2d,
                rt,
                ic,
                D2D_RECT_F {
                    left: card.left + pad + 58.0,
                    top: y0 + (row_h - 16.0) * 0.5,
                    right: card.left + pad + 74.0,
                    bottom: y0 + (row_h + 16.0) * 0.5,
                },
                accent,
                rgba(235, 240, 255, 0.78),
            );
            draw_text(
                dw,
                rt,
                &format!("{}°", temp_in_unit(d.lo_c, &unit)),
                D2D_RECT_F {
                    left: card.left + pad + 82.0,
                    top: y0,
                    right: card.left + pad + 114.0,
                    bottom: y0 + row_h,
                },
                11.5,
                500,
                rgba(142, 142, 150, 0.88),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                true,
                true,
                false,
                None,
                false,
            );
            let bar_x0 = card.left + pad + 122.0;
            let bar_x1 = card.right - pad - 42.0;
            let bar_y = y0 + row_h * 0.5 - 2.0;
            let bar_w = (bar_x1 - bar_x0).max(20.0);
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: bar_x0,
                    top: bar_y,
                    right: bar_x1,
                    bottom: bar_y + 4.0,
                },
                2.0,
                rgba(255, 255, 255, 0.10),
            );
            let f0 = ((d.lo_c - min_lo) / span) as f32;
            let f1 = ((d.hi_c - min_lo) / span) as f32;
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: bar_x0 + bar_w * f0,
                    top: bar_y,
                    right: (bar_x0 + bar_w * f1).max(bar_x0 + bar_w * f0 + 6.0),
                    bottom: bar_y + 4.0,
                },
                2.0,
                accent,
            );
            draw_text(
                dw,
                rt,
                &format!("{}°", temp_in_unit(d.hi_c, &unit)),
                D2D_RECT_F {
                    left: card.right - pad - 36.0,
                    top: y0,
                    right: card.right - pad,
                    bottom: y0 + row_h,
                },
                11.5,
                700,
                rgba(244, 244, 246, 0.96),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                true,
                true,
                false,
                None,
                false,
            );
        }
    }
}

fn draw_sun_arc(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    x0: f32,
    x1: f32,
    y_base: f32,
    height: f32,
    t: f32,
    is_day: bool,
) {
    let st = round_stroke_style(d2d);
    unsafe {
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                let steps = 20;
                for s in 0..=steps {
                    let f = s as f32 / steps as f32;
                    let px = x0 + (x1 - x0) * f;
                    let py = y_base - height * (std::f32::consts::PI * f).sin();
                    if s == 0 {
                        sink.BeginFigure(D2D_POINT_2F { x: px, y: py }, D2D1_FIGURE_BEGIN_HOLLOW);
                    } else {
                        sink.AddLine(D2D_POINT_2F { x: px, y: py });
                    }
                }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                if let Ok(br) = rt.CreateSolidColorBrush(&rgba(255, 204, 102, 0.55), None) {
                    rt.DrawGeometry(&geo, &br, 2.0, st.as_ref());
                }
            }
        }
    }
    if is_day {
        let sx = x0 + (x1 - x0) * t;
        let sy = y_base - height * (std::f32::consts::PI * t).sin();
        fill_circle(rt, sx, sy, 6.0, rgba(255, 204, 102, 0.25));
        fill_circle(rt, sx, sy, 3.6, rgba(255, 214, 118, 1.0));
    }
}
