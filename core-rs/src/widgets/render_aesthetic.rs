use super::icons::{draw_widget_icon, WidgetIcon};
use super::surface::{
    draw_line, draw_text, fill_circle, fill_rounded_rect, parse_hex_color, push_hit, rgba,
};
use super::types::HitRegion;
use crate::audio_visualizer::BAND_COUNT;
use crate::media_controller::MediaSnapshot;
use crate::typography;
use serde_json::Value;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, D2D1_DRAW_TEXT_OPTIONS_CLIP,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextLayout1, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::Interface;

const WEEKDAYS_FULL: [&str; 7] = [
    "SUNDAY",
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
];

const WEEKDAYS_SHORT: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

const WEEKDAYS_JP: [&str; 7] = [
    "日曜日",
    "月曜日",
    "火曜日",
    "水曜日",
    "木曜日",
    "金曜日",
    "土曜日",
];

const MONTHS_FULL: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];

const MONTHS_SHORT: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

fn greeting_for_hour(hour: u16) -> &'static str {
    match hour {
        5..=11 => "GOOD MORNING",
        12..=16 => "GOOD AFTERNOON",
        17..=21 => "GOOD EVENING",
        _ => "GOOD NIGHT",
    }
}

fn format_clock_time(hour24: u16, minute: u16, use_24h: bool) -> String {
    if use_24h {
        format!("{hour24:02}:{minute:02}")
    } else {
        let suffix = if hour24 >= 12 { "PM" } else { "AM" };
        let h12 = match hour24 % 12 {
            0 => 12,
            v => v,
        };
        format!("{h12}:{minute:02} {suffix}")
    }
}

fn resolve_ink(ink_str: &str, dark_bg_default: bool) -> D2D1_COLOR_F {
    match ink_str.trim().to_ascii_lowercase().as_str() {
        "dark" => rgba(15, 17, 21, 0.96),
        "light" => rgba(255, 255, 255, 0.98),
        _ => {
            if dark_bg_default {
                rgba(255, 255, 255, 0.98)
            } else {
                rgba(15, 17, 21, 0.96)
            }
        }
    }
}

fn ink_with_alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: a.clamp(0.0, 1.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_family_text(
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    text: &str,
    rect: D2D_RECT_F,
    family: &str,
    size: f32,
    weight: i32,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
    tracking_em: Option<f32>,
    tabular_nums: bool,
) {
    if text.is_empty() {
        return;
    }
    let Ok(fmt) = typography::create_text_format(
        dw,
        family,
        DWRITE_FONT_WEIGHT(weight),
        DWRITE_FONT_STYLE_NORMAL,
        size.max(7.5),
    ) else {
        draw_text(dw, rt, text, rect, size, weight, color, align, tabular_nums, tabular_nums, false, tracking_em, false);
        return;
    };
    unsafe {
        let _ = fmt.SetTextAlignment(align);
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    }
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let max_w = (rect.right - rect.left).max(4.0);
    let max_h = (rect.bottom - rect.top).max(size * 1.2);
    let Ok(layout) = (unsafe { dw.CreateTextLayout(&utf16, &fmt, max_w, max_h) }) else {
        return;
    };
    if let Ok(l1) = layout.cast::<IDWriteTextLayout1>() {
        typography::configure_text_layout(dw, &l1, utf16.len() as u32, size, tabular_nums, tracking_em);
    }
    unsafe {
        if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
            rt.DrawTextLayout(
                D2D_POINT_2F { x: rect.left, y: rect.top },
                &layout,
                &br,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
    }
}

/// Draw a wide-tracked geometric cut-stencil uppercase string using pure Direct2D
/// filled chamfered polygons (matching the iconic broken-stroke diagonal-cut look).
fn draw_stencil_text(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    text: &str,
    center_x: f32,
    top_y: f32,
    glyph_h: f32,
    color: D2D1_COLOR_F,
) {
    let chars: Vec<char> = text
        .chars()
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    if chars.is_empty() {
        return;
    }
    let gw = glyph_h * 0.72;
    let t = (glyph_h * 0.145).clamp(2.0, 10.0);
    let track = glyph_h * 0.36;
    let total_w = (chars.len() as f32) * gw + ((chars.len().saturating_sub(1)) as f32) * track;
    let mut x = center_x - total_w * 0.5;
    let gap = (t * 0.72).max(2.0);
    let Ok(br) = (unsafe { rt.CreateSolidColorBrush(&color, None) }) else {
        return;
    };

    let fill_poly = |pts: &[(f32, f32)]| unsafe {
        if pts.len() < 3 {
            return;
        }
        if let Ok(geo) = d2d.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(D2D_POINT_2F { x: pts[0].0, y: pts[0].1 }, D2D1_FIGURE_BEGIN_FILLED);
                for &(px, py) in &pts[1..] {
                    sink.AddLine(D2D_POINT_2F { x: px, y: py });
                }
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                let _ = sink.Close();
                rt.FillGeometry(&geo, &br, None);
            }
        }
    };

    for ch in chars {
        if ch == ' ' {
            x += gw * 0.75 + track;
            continue;
        }
        let l = x;
        let r = x + gw;
        let m = (l + r) * 0.5;
        let ty = top_y;
        let by = top_y + glyph_h;
        let mid = ty + glyph_h * 0.50;
        let c = t * 0.65; // sharp diagonal chamfer

        match ch {
            'F' => {
                // Iconic cut-stencil F: detached angled top bar + mid-to-bottom stem + mid bar
                fill_poly(&[(l + c * 0.6, ty), (r, ty), (r - c, ty + t), (l, ty + t)]);
                fill_poly(&[(l, mid - t * 0.45), (r - gw * 0.14, mid - t * 0.45), (r - gw * 0.14 - c * 0.5, mid + t * 0.55), (l + t, mid + t * 0.55), (l + t, by), (l, by)]);
            }
            'R' => {
                // Iconic cut-stencil R: angled top bar curving into right bowl + diagonal leg, detached from left stem
                fill_poly(&[(l + gap * 0.25, ty), (r - t * 0.9, ty), (r, ty + t), (l + gap * 0.25 + c, ty + t)]);
                fill_poly(&[(r - t, ty + t * 0.6), (r, ty + t), (r, mid - t * 0.3), (r - t * 0.85, mid + t * 0.5), (l + gap * 0.6, mid + t * 0.5), (l + gap * 0.6, mid - t * 0.4), (r - t, mid - t * 0.4)]);
                fill_poly(&[(l + gap * 0.9, mid + t * 0.2), (l + gap * 0.9 + t, mid + t * 0.2), (r, by), (r - t * 1.15, by)]);
                fill_poly(&[(l, mid - t * 0.2), (l + t, mid + t * 0.3), (l + t, by), (l, by)]);
            }
            'I' => {
                // Thick vertical bar with crisp angled top-right / bottom-left cuts
                fill_poly(&[(m - t * 0.52, ty), (m + t * 0.52, ty), (m + t * 0.52, by - c), (m - t * 0.52, by)]);
            }
            'D' => {
                // Iconic open semicircle D (no left vertical stem!)
                if let Ok(geo) = unsafe { d2d.CreatePathGeometry() } {
                    if let Ok(sink) = unsafe { geo.Open() } {
                        let rad = glyph_h * 0.5;
                        let ox = l + gw * 0.22;
                        let outer_r = rad;
                        let inner_r = (rad - t).max(2.0);
                        unsafe {
                            sink.BeginFigure(D2D_POINT_2F { x: ox, y: ty }, D2D1_FIGURE_BEGIN_FILLED);
                            sink.AddArc(&windows::Win32::Graphics::Direct2D::D2D1_ARC_SEGMENT {
                                point: D2D_POINT_2F { x: ox, y: by },
                                size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F { width: outer_r, height: outer_r },
                                rotationAngle: 0.0,
                                sweepDirection: windows::Win32::Graphics::Direct2D::D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_SMALL,
                            });
                            sink.AddLine(D2D_POINT_2F { x: ox, y: by - t });
                            sink.AddArc(&windows::Win32::Graphics::Direct2D::D2D1_ARC_SEGMENT {
                                point: D2D_POINT_2F { x: ox, y: ty + t },
                                size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F { width: inner_r, height: inner_r },
                                rotationAngle: 0.0,
                                sweepDirection: windows::Win32::Graphics::Direct2D::D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                                arcSize: windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_SMALL,
                            });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            rt.FillGeometry(&geo, &br, None);
                        }
                    }
                }
            }
            'A' => {
                // Iconic cut-stencil A: full left leg, right upper arm + broken lower foot + detached crossbar stub
                fill_poly(&[(l, by), (m - t * 0.1, ty), (m + t * 0.55, ty + t * 0.9), (l + t * 1.12, by)]);
                fill_poly(&[(m + t * 0.05, ty + t * 0.7), (m + t * 0.85, ty + t * 0.2), (r - gw * 0.12, by - t * 1.35), (r - gw * 0.12 - t * 1.0, by - t * 1.35)]);
                fill_poly(&[(r - t * 1.15, by - t * 0.95), (r - t * 0.15, by - t * 0.95), (r, by), (r - t * 1.05, by)]);
                fill_poly(&[(m - gw * 0.06, by - t * 1.35), (r - gw * 0.15, by - t * 1.35), (r - gw * 0.18, by - t * 0.45), (m - gw * 0.14, by - t * 0.45)]);
            }
            'Y' => {
                // Sharp chamfered Y with detached right diagonal arm
                fill_poly(&[(l, ty), (l + t * 1.15, ty), (m + t * 0.1, mid + t * 0.15), (m - t * 0.5, mid + t * 0.55)]);
                fill_poly(&[(r - t * 1.1, ty), (r, ty), (m + t * 0.5, mid + t * 0.3), (m + t * 0.5, by), (m - t * 0.5, by), (m - t * 0.5, mid + t * 0.2)]);
            }
            'M' => {
                // Cut-stencil M: left stem, right stem, floating center V
                fill_poly(&[(l, ty + c), (l + t, ty), (l + t, by), (l, by)]);
                fill_poly(&[(r - t, ty), (r, ty + c), (r, by), (r - t, by)]);
                fill_poly(&[(l + t + gap * 0.4, ty), (l + t + gap * 0.4 + t, ty), (m, mid + t * 0.8), (m - t * 0.5, mid + t * 0.8)]);
                fill_poly(&[(r - t - gap * 0.4 - t, ty), (r - t - gap * 0.4, ty), (m + t * 0.5, mid + t * 0.8), (m, mid + t * 0.8)]);
            }
            'O' | '0' => {
                // Iconic split circular O
                fill_poly(&[(l + t, ty), (r - t, ty), (r - t - c, ty + t), (l + t + c, ty + t)]);
                fill_poly(&[(l + t + c, by - t), (r - t - c, by - t), (r - t, by), (l + t, by)]);
                fill_poly(&[(l, ty + c * 1.2), (l + t, ty + c * 1.2), (l + t, by - c * 1.2), (l, by - c * 1.2)]);
                fill_poly(&[(r - t, ty + c * 1.2), (r, ty + c * 1.2), (r, by - c * 1.2), (r - t, by - c * 1.2)]);
            }
            'N' => {
                fill_poly(&[(l, ty), (l + t, ty), (l + t, by), (l, by)]);
                fill_poly(&[(r - t, ty), (r, ty), (r, by), (r - t, by)]);
                fill_poly(&[(l + t + gap * 0.4, ty), (l + t + gap * 0.4 + t, ty), (r - t - gap * 0.4, by), (r - t - gap * 0.4 - t, by)]);
            }
            'S' | '5' => {
                fill_poly(&[(l + t * 0.4, ty), (r, ty), (r - c, ty + t), (l + t * 0.4, ty + t)]);
                fill_poly(&[(l, ty + t * 0.6), (l + t, ty + t * 0.6), (l + t, mid - t * 0.3), (l, mid - t * 0.3)]);
                fill_poly(&[(l + t * 0.4, mid - t * 0.4), (r - t * 0.4, mid - t * 0.4), (r - t * 0.4, mid + t * 0.55), (l + t * 0.4, mid + t * 0.55)]);
                fill_poly(&[(r - t, mid + t * 0.3), (r, mid + t * 0.3), (r, by - t * 0.6), (r - t, by - t * 0.6)]);
                fill_poly(&[(l + c, by - t), (r - t * 0.4, by - t), (r - t * 0.4, by), (l, by)]);
            }
            'T' => {
                fill_poly(&[(l, ty), (r, ty), (r - c, ty + t), (l + c, ty + t)]);
                fill_poly(&[(m - t * 0.5, ty + t + gap * 0.35), (m + t * 0.5, ty + t + gap * 0.35), (m + t * 0.5, by), (m - t * 0.5, by)]);
            }
            'U' => {
                fill_poly(&[(l, ty), (l + t, ty), (l + t, by - t), (l, by - t)]);
                fill_poly(&[(r - t, ty), (r, ty), (r, by - t), (r - t, by - t)]);
                fill_poly(&[(l + t * 0.5, by - t), (r - t * 0.5, by - t), (r - t * 0.5, by), (l + t * 0.5, by)]);
            }
            'W' => {
                fill_poly(&[(l, ty), (l + t, ty), (l + gw * 0.28, by), (l + gw * 0.28 - t, by)]);
                fill_poly(&[(r - t, ty), (r, ty), (r - gw * 0.28 + t, by), (r - gw * 0.28, by)]);
                fill_poly(&[(m - t * 0.5, mid), (m + t * 0.5, mid), (l + gw * 0.28, by), (l + gw * 0.28 - t * 0.4, by - t * 0.6)]);
                fill_poly(&[(m - t * 0.5, mid), (m + t * 0.5, mid), (r - gw * 0.28 + t * 0.4, by - t * 0.6), (r - gw * 0.28, by)]);
            }
            'E' => {
                fill_poly(&[(l + c, ty), (r, ty), (r - c, ty + t), (l, ty + t)]);
                fill_poly(&[(l, mid - t * 0.45), (r - gw * 0.14, mid - t * 0.45), (r - gw * 0.14 - c * 0.5, mid + t * 0.5), (l, mid + t * 0.5)]);
                fill_poly(&[(l, by - t), (r - c, by - t), (r, by), (l, by)]);
                fill_poly(&[(l, ty + t + gap * 0.35), (l + t, ty + t + gap * 0.35), (l + t, by - t - gap * 0.35), (l, by - t - gap * 0.35)]);
            }
            'H' => {
                fill_poly(&[(l, ty), (l + t, ty), (l + t, by), (l, by)]);
                fill_poly(&[(r - t, ty), (r, ty), (r, by), (r - t, by)]);
                fill_poly(&[(l + t + gap * 0.35, mid - t * 0.45), (r - t - gap * 0.35, mid - t * 0.45), (r - t - gap * 0.35, mid + t * 0.5), (l + t + gap * 0.35, mid + t * 0.5)]);
            }
            '-' => {
                fill_poly(&[(l + gw * 0.15, mid - t * 0.4), (r - gw * 0.15, mid - t * 0.4), (r - gw * 0.15, mid + t * 0.4), (l + gw * 0.15, mid + t * 0.4)]);
            }
            _ => {
                // Fallback clean geometric stroke for digits/other letters
                draw_line(rt, l + t * 0.5, ty, l + t * 0.5, by, color, t, None);
            }
        }
        x += gw + track;
    }
}

/// 5x7 dot-matrix glyph pattern for Nothing OS aesthetic (0 KB bundled fonts).
fn dot_glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b11100],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'M' => [0b10001, 0b11011, 0b10101, 0b10001, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        _ => [0; 7],
    }
}

fn draw_dot_matrix_text(
    rt: &ID2D1RenderTarget,
    text: &str,
    center_x: f32,
    top_y: f32,
    dot_step: f32,
    dot_r: f32,
    on_color: D2D1_COLOR_F,
    off_color: D2D1_COLOR_F,
) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }
    let char_w = 5.0 * dot_step;
    let char_gap = 1.6 * dot_step;
    let total_w = chars.len() as f32 * char_w + (chars.len().saturating_sub(1)) as f32 * char_gap;
    let mut ox = center_x - total_w * 0.5;
    for ch in chars {
        let g = dot_glyph(ch);
        for (ry, row) in g.iter().enumerate() {
            for rx in 0..5 {
                let bit = (row >> (4 - rx)) & 1;
                let cx = ox + rx as f32 * dot_step + dot_step * 0.5;
                let cy = top_y + ry as f32 * dot_step + dot_step * 0.5;
                if bit == 1 {
                    fill_circle(rt, cx, cy, dot_r, on_color);
                } else if off_color.a > 0.01 {
                    fill_circle(rt, cx, cy, dot_r * 0.72, off_color);
                }
            }
        }
        ox += char_w + char_gap;
    }
}

fn pick_style_font(dw: &IDWriteFactory, custom: Option<&str>, candidates: &[&str], fallback: &str) -> String {
    if let Some(c) = custom {
        let trimmed = c.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    typography::pick_installed_system_font(dw, candidates, fallback)
}

#[allow(clippy::too_many_arguments)]
pub fn render_clock_aesthetic(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    use_24h_global: bool,
) {
    let lt = unsafe { GetLocalTime() };
    let preset = settings
        .get("preset")
        .and_then(|v| v.as_str())
        .unwrap_or("mond_stencil");
    let ink_str = settings
        .get("ink")
        .and_then(|v| v.as_str())
        .unwrap_or("light");
    let ink = resolve_ink(ink_str, true);
    let glow_default = preset == "anime_glow";
    let glow_on = settings
        .get("glow")
        .and_then(|v| v.as_bool())
        .unwrap_or(glow_default);
    let glow_hex = settings
        .get("glow_color")
        .and_then(|v| v.as_str())
        .unwrap_or("#FFFFFF");
    let glow_rgb = parse_hex_color(glow_hex, 1.0).unwrap_or(rgba(255, 255, 255, 1.0));
    let use_24h = settings
        .get("use_24h")
        .and_then(|v| v.as_bool())
        .unwrap_or(use_24h_global);
    let show_greeting = settings
        .get("show_greeting")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let scale = settings
        .get("scale")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(0.7, 1.6) as f32;
    let custom_font = settings
        .get("custom_font")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty());

    let w = (card.right - card.left).max(120.0);
    let h = (card.bottom - card.top).max(80.0);
    let cx = (card.left + card.right) * 0.5;
    let cy = (card.top + card.bottom) * 0.5;
    let dow = (lt.wDayOfWeek as usize).min(6);
    let mon = ((lt.wMonth as usize).saturating_sub(1)).min(11);
    let time_str = format_clock_time(lt.wHour, lt.wMinute, use_24h);

    match preset {
        "milk_editorial" => {
            let line_col = ink_with_alpha(ink, 0.55);
            let rule_h = (h * 0.11).clamp(16.0, 28.0);
            let top_y = cy - h * 0.40;
            draw_line(rt, cx, top_y, cx, top_y + rule_h, line_col, 1.4, None);

            let mut cur_y = top_y + rule_h + 6.0;
            if show_greeting {
                let gr = greeting_for_hour(lt.wHour);
                let mut parts = gr.splitn(2, ' ');
                let g1 = parts.next().unwrap_or("GOOD");
                let g2 = parts.next().unwrap_or("");
                draw_family_text(
                    dw,
                    rt,
                    g1,
                    D2D_RECT_F {
                        left: card.left + 8.0,
                        top: cur_y,
                        right: card.right - 8.0,
                        bottom: cur_y + 13.0,
                    },
                    "Geist",
                    (9.0 * scale).clamp(7.5, 12.0),
                    700,
                    ink_with_alpha(ink, 0.90),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    Some(0.24),
                    false,
                );
                cur_y += 12.0;
                if !g2.is_empty() {
                    draw_family_text(
                        dw,
                        rt,
                        g2,
                        D2D_RECT_F {
                            left: card.left + 8.0,
                            top: cur_y,
                            right: card.right - 8.0,
                            bottom: cur_y + 13.0,
                        },
                        "Geist",
                        (9.0 * scale).clamp(7.5, 12.0),
                        700,
                        ink_with_alpha(ink, 0.90),
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        Some(0.24),
                        false,
                    );
                    cur_y += 15.0;
                }
            }

            let fam = pick_style_font(dw, custom_font, &["Reggae One", "Syne", "Segoe UI Variable Display"], "Geist");
            let wd_size = (h * 0.25 * scale).clamp(24.0, 62.0);
            let wd_h = wd_size * 1.15;
            draw_family_text(
                dw,
                rt,
                WEEKDAYS_SHORT[dow],
                D2D_RECT_F {
                    left: card.left + 6.0,
                    top: cur_y,
                    right: card.right - 6.0,
                    bottom: cur_y + wd_h,
                },
                &fam,
                wd_size,
                700,
                ink,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.06),
                false,
            );
            cur_y += wd_h;

            let date_str = format!("{:02} {}", lt.wDay, MONTHS_FULL[mon]);
            draw_family_text(
                dw,
                rt,
                &date_str,
                D2D_RECT_F {
                    left: card.left + 8.0,
                    top: cur_y,
                    right: card.right - 8.0,
                    bottom: cur_y + 20.0,
                },
                "Geist",
                (12.0 * scale).clamp(9.5, 16.0),
                600,
                ink_with_alpha(ink, 0.90),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.22),
                false,
            );
            cur_y += 18.0;

            let t_hm = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
            draw_family_text(
                dw,
                rt,
                &t_hm,
                D2D_RECT_F {
                    left: card.left + 8.0,
                    top: cur_y,
                    right: card.right - 8.0,
                    bottom: cur_y + 22.0,
                },
                "Geist Mono",
                (14.0 * scale).clamp(11.0, 20.0),
                500,
                ink_with_alpha(ink, 0.85),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.14),
                true,
            );
            let bot_y = (cur_y + 24.0).min(card.bottom - rule_h - 4.0);
            draw_line(rt, cx, bot_y, cx, bot_y + rule_h, line_col, 1.4, None);
        }
        "anime_glow" => {
            let fam = pick_style_font(dw, custom_font, &["Reggae One", "Yuji Syuku", "Georgia"], "Geist");
            let wd_size = (w * 0.088 * scale).clamp(24.0, 56.0).min(h * 0.34);
            let wd_rect = D2D_RECT_F {
                left: card.left + 8.0,
                top: cy - wd_size * 0.95,
                right: card.right - 8.0,
                bottom: cy + wd_size * 0.25,
            };
            if glow_on {
                for &(dx, dy, a) in &[
                    (-2.5, 0.0, 0.22),
                    (2.5, 0.0, 0.22),
                    (0.0, -2.5, 0.22),
                    (0.0, 2.5, 0.22),
                    (-5.0, 0.0, 0.11),
                    (5.0, 0.0, 0.11),
                    (0.0, -5.0, 0.11),
                    (0.0, 5.0, 0.11),
                ] {
                    draw_family_text(
                        dw,
                        rt,
                        WEEKDAYS_FULL[dow],
                        D2D_RECT_F {
                            left: wd_rect.left + dx,
                            top: wd_rect.top + dy,
                            right: wd_rect.right + dx,
                            bottom: wd_rect.bottom + dy,
                        },
                        &fam,
                        wd_size,
                        600,
                        ink_with_alpha(glow_rgb, a),
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        Some(0.24),
                        false,
                    );
                }
            }
            draw_family_text(
                dw,
                rt,
                WEEKDAYS_FULL[dow],
                wd_rect,
                &fam,
                wd_size,
                600,
                ink,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.24),
                false,
            );
            let date_str = format!("{:02} {} {}", lt.wDay, MONTHS_SHORT[mon], lt.wYear);
            draw_family_text(
                dw,
                rt,
                &date_str,
                D2D_RECT_F {
                    left: card.left + 8.0,
                    top: cy + wd_size * 0.24,
                    right: card.right - 8.0,
                    bottom: cy + wd_size * 0.24 + 24.0,
                },
                "Geist",
                (14.0 * scale).clamp(11.0, 20.0),
                600,
                ink_with_alpha(ink, 0.90),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.26),
                false,
            );
            let t_flank = format!("-{:02}:{:02}-", lt.wHour, lt.wMinute);
            draw_family_text(
                dw,
                rt,
                &t_flank,
                D2D_RECT_F {
                    left: card.left + 8.0,
                    top: cy + wd_size * 0.24 + 24.0,
                    right: card.right - 8.0,
                    bottom: cy + wd_size * 0.24 + 48.0,
                },
                "Geist Mono",
                (13.0 * scale).clamp(10.0, 18.0),
                500,
                ink_with_alpha(ink, 0.80),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.18),
                true,
            );
        }
        "nothing_dots" => {
            let dot_step = (h * 0.056 * scale).clamp(4.0, 9.5);
            let dot_r = dot_step * 0.36;
            let t_hm = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
            draw_dot_matrix_text(
                rt,
                WEEKDAYS_SHORT[dow],
                cx,
                cy - dot_step * 8.2,
                dot_step * 0.62,
                dot_r * 0.62,
                ink_with_alpha(ink, 0.82),
                ink_with_alpha(ink, 0.08),
            );
            draw_dot_matrix_text(
                rt,
                &t_hm,
                cx,
                cy - dot_step * 3.2,
                dot_step,
                dot_r,
                ink,
                ink_with_alpha(ink, 0.10),
            );
            let date_pill = format!("{:02} {}", lt.wDay, MONTHS_SHORT[mon]);
            let pill_w = 96.0 * scale;
            let pill_h = 22.0;
            let py = cy + dot_step * 4.8;
            fill_rounded_rect(
                rt,
                D2D_RECT_F {
                    left: cx - pill_w * 0.5,
                    top: py,
                    right: cx + pill_w * 0.5,
                    bottom: py + pill_h,
                },
                11.0,
                ink_with_alpha(ink, 0.12),
            );
            draw_family_text(
                dw,
                rt,
                &date_pill,
                D2D_RECT_F {
                    left: cx - pill_w * 0.5,
                    top: py,
                    right: cx + pill_w * 0.5,
                    bottom: py + pill_h,
                },
                "Geist Mono",
                10.5,
                600,
                ink,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.18),
                true,
            );
        }
        "vogue_serif" => {
            let fam = pick_style_font(dw, custom_font, &["Cormorant Garamond", "Cinzel", "Georgia"], "Segoe UI Light");
            let wd_size = (w * 0.105 * scale).clamp(28.0, 62.0).min(h * 0.38);
            draw_family_text(
                dw,
                rt,
                WEEKDAYS_FULL[dow],
                D2D_RECT_F {
                    left: card.left + 8.0,
                    top: cy - wd_size * 0.90,
                    right: card.right - 8.0,
                    bottom: cy + wd_size * 0.25,
                },
                &fam,
                wd_size,
                600,
                ink,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.14),
                false,
            );
            let rule_w = (w * 0.36).clamp(80.0, 220.0);
            draw_line(
                rt,
                cx - rule_w * 0.5,
                cy + wd_size * 0.28,
                cx + rule_w * 0.5,
                cy + wd_size * 0.28,
                ink_with_alpha(ink, 0.42),
                1.0,
                None,
            );
            let sub = format!("{} {:02}, {} · {}", MONTHS_SHORT[mon], lt.wDay, lt.wYear, time_str);
            draw_family_text(
                dw,
                rt,
                &sub,
                D2D_RECT_F {
                    left: card.left + 8.0,
                    top: cy + wd_size * 0.34,
                    right: card.right - 8.0,
                    bottom: cy + wd_size * 0.34 + 24.0,
                },
                "Geist",
                (11.5 * scale).clamp(9.5, 16.0),
                500,
                ink_with_alpha(ink, 0.80),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.24),
                true,
            );
        }
        "tokyo_vertical" => {
            let jp = WEEKDAYS_JP[dow];
            let chars: Vec<char> = jp.chars().collect();
            let col_x = cx + w * 0.14;
            let step = (h * 0.24).clamp(24.0, 44.0);
            let start_y = cy - (chars.len() as f32 * step) * 0.5;
            let jp_fam = pick_style_font(dw, custom_font, &["Yuji Syuku", "Yu Gothic UI", "Meiryo"], "Segoe UI");
            for (i, ch) in chars.iter().enumerate() {
                let s = ch.to_string();
                draw_family_text(
                    dw,
                    rt,
                    &s,
                    D2D_RECT_F {
                        left: col_x - 24.0,
                        top: start_y + i as f32 * step,
                        right: col_x + 24.0,
                        bottom: start_y + (i + 1) as f32 * step,
                    },
                    &jp_fam,
                    (step * 0.72).clamp(18.0, 32.0),
                    600,
                    ink,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    None,
                    false,
                );
            }
            draw_line(rt, cx + 4.0, cy - h * 0.32, cx + 4.0, cy + h * 0.32, ink_with_alpha(ink, 0.45), 1.2, None);
            draw_family_text(
                dw,
                rt,
                &format!("{} · {:02} {}", WEEKDAYS_SHORT[dow], lt.wDay, MONTHS_SHORT[mon]),
                D2D_RECT_F {
                    left: card.left + 12.0,
                    top: cy - 30.0,
                    right: cx - 12.0,
                    bottom: cy + 4.0,
                },
                "Geist",
                (12.0 * scale).clamp(10.0, 16.0),
                600,
                ink_with_alpha(ink, 0.80),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                Some(0.20),
                false,
            );
            draw_family_text(
                dw,
                rt,
                &format!("{:02}:{:02}", lt.wHour, lt.wMinute),
                D2D_RECT_F {
                    left: card.left + 12.0,
                    top: cy - 2.0,
                    right: cx - 12.0,
                    bottom: cy + 44.0,
                },
                "Geist Mono",
                (28.0 * scale).clamp(20.0, 44.0),
                600,
                ink,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                Some(0.04),
                true,
            );
        }
        _ => {
            // mond_stencil (default): pure Direct2D geometric stencil vector glyphs
            let wd = WEEKDAYS_FULL[dow];
            let max_glyph_w = (w * 0.90) / (wd.len() as f32 * 1.06).max(1.0);
            let glyph_h = (max_glyph_w * 1.38 * scale)
                .clamp(22.0, 62.0)
                .min(h * 0.42);
            let wd_top = cy - glyph_h * 0.88;
            if glow_on {
                draw_stencil_text(d2d, rt, wd, cx, wd_top + 1.5, glyph_h, ink_with_alpha(glow_rgb, 0.22));
            }
            draw_stencil_text(d2d, rt, wd, cx, wd_top, glyph_h, ink);

            let date_str = format!("{:02} {}, {}.", lt.wDay, MONTHS_FULL[mon], lt.wYear);
            draw_family_text(
                dw,
                rt,
                &date_str,
                D2D_RECT_F {
                    left: card.left + 10.0,
                    top: wd_top + glyph_h + 14.0,
                    right: card.right - 10.0,
                    bottom: wd_top + glyph_h + 38.0,
                },
                "Geist",
                (12.5 * scale).clamp(10.0, 18.0),
                500,
                ink_with_alpha(ink, 0.88),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.28),
                false,
            );
            let t_flank = format!("- {time_str} -");
            draw_family_text(
                dw,
                rt,
                &t_flank,
                D2D_RECT_F {
                    left: card.left + 10.0,
                    top: wd_top + glyph_h + 38.0,
                    right: card.right - 10.0,
                    bottom: wd_top + glyph_h + 64.0,
                },
                "Geist Mono",
                (12.0 * scale).clamp(9.5, 16.0),
                500,
                ink_with_alpha(ink, 0.78),
                DWRITE_TEXT_ALIGNMENT_CENTER,
                Some(0.22),
                true,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_visualizer_edge(
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    bands: &[f32; BAND_COUNT],
    silent: bool,
    accent: D2D1_COLOR_F,
) {
    let anchor = settings
        .get("anchor")
        .and_then(|v| v.as_str())
        .unwrap_or("top_hanging");
    let bar_count = settings
        .get("bar_count")
        .and_then(|v| v.as_u64())
        .unwrap_or(48)
        .clamp(24, 96) as usize;
    let bar_w_req = settings
        .get("bar_width")
        .and_then(|v| v.as_f64())
        .unwrap_or(4.0)
        .clamp(2.0, 8.0) as f32;
    let ink_str = settings
        .get("ink")
        .and_then(|v| v.as_str())
        .unwrap_or("light");
    let hide_silent = settings
        .get("hide_when_silent")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let color = match ink_str {
        "dark" => rgba(15, 17, 21, 0.90),
        "accent" => accent,
        _ => rgba(255, 255, 255, 0.92),
    };

    if silent && hide_silent {
        let cy = match anchor {
            "top_hanging" => card.top + 2.0,
            "bottom_rising" => card.bottom - 2.0,
            _ => (card.top + card.bottom) * 0.5,
        };
        draw_line(
            rt,
            card.left + 8.0,
            cy,
            card.right - 8.0,
            cy,
            ink_with_alpha(color, 0.14),
            1.5,
            None,
        );
        return;
    }

    let w = (card.right - card.left - 8.0).max(40.0);
    let h = (card.bottom - card.top - 4.0).max(20.0);
    let step = w / bar_count as f32;
    let bw = bar_w_req.min((step - 1.5).max(1.5));
    let min_bh = 3.0;

    for i in 0..bar_count {
        let t = i as f32 / (bar_count.saturating_sub(1)).max(1) as f32;
        let idx_f = t * (BAND_COUNT - 1) as f32;
        let i0 = (idx_f.floor() as usize).min(BAND_COUNT - 1);
        let i1 = (i0 + 1).min(BAND_COUNT - 1);
        let frac = idx_f - i0 as f32;
        let amp = if silent {
            0.03
        } else {
            (bands[i0] * (1.0 - frac) + bands[i1] * frac).clamp(0.0, 1.0)
        };
        let bh = (min_bh + amp * (h - min_bh)).min(h);
        let x0 = card.left + 4.0 + i as f32 * step + (step - bw) * 0.5;
        let (y0, y1) = match anchor {
            "bottom_rising" => (card.bottom - 2.0 - bh, card.bottom - 2.0),
            "center_mirror" => {
                let cy = (card.top + card.bottom) * 0.5;
                (cy - bh * 0.5, cy + bh * 0.5)
            }
            _ => (card.top + 2.0, card.top + 2.0 + bh),
        };
        fill_rounded_rect(
            rt,
            D2D_RECT_F {
                left: x0,
                top: y0,
                right: x0 + bw,
                bottom: y1,
            },
            bw * 0.5,
            color,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_media_badge(
    d2d: &ID2D1Factory,
    dw: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    card: D2D_RECT_F,
    settings: &Value,
    media: &MediaSnapshot,
    hovered: bool,
    hits: &mut Vec<HitRegion>,
) {
    let hide_idle = settings
        .get("hide_when_idle")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let has_track = !media.title.trim().is_empty();
    if hide_idle && !has_track {
        return;
    }
    let ink_str = settings
        .get("ink")
        .and_then(|v| v.as_str())
        .unwrap_or("light");
    let show_controls_hover = settings
        .get("show_controls_on_hover")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let ink = resolve_ink(ink_str, true);
    let ink_sub = ink_with_alpha(ink, 0.72);
    let is_playing = media.status.eq_ignore_ascii_case("playing");

    let cy = (card.top + card.bottom) * 0.5;
    let icon_rect = D2D_RECT_F {
        left: card.left + 10.0,
        top: cy - 11.0,
        right: card.left + 32.0,
        bottom: cy + 11.0,
    };
    draw_widget_icon(d2d, rt, WidgetIcon::MusicNote, icon_rect, ink, ink_sub);

    let ctrl_reserve = if hovered && show_controls_hover { 78.0 } else { 8.0 };
    let text_left = card.left + 40.0;
    let text_right = (card.right - ctrl_reserve).max(text_left + 40.0);

    let artist = if media.artist.trim().is_empty() {
        if has_track { "NOW PLAYING" } else { "DROP AUDIO" }
    } else {
        media.artist.trim()
    };
    let title = if has_track {
        media.title.trim()
    } else {
        "Nothing playing"
    };

    draw_family_text(
        dw,
        rt,
        &artist.to_ascii_uppercase(),
        D2D_RECT_F {
            left: text_left,
            top: cy - 16.0,
            right: text_right,
            bottom: cy,
        },
        "Geist",
        10.5,
        700,
        ink,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        Some(0.14),
        false,
    );
    draw_family_text(
        dw,
        rt,
        title,
        D2D_RECT_F {
            left: text_left,
            top: cy - 1.0,
            right: text_right,
            bottom: cy + 17.0,
        },
        "Geist",
        12.0,
        500,
        ink_sub,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        None,
        false,
    );

    if hovered && show_controls_hover {
        let bx = card.right - 72.0;
        for (i, (id, icon)) in [
            ("media_prev", WidgetIcon::PrevTrack),
            (
                "media_playpause",
                if is_playing {
                    WidgetIcon::Pause
                } else {
                    WidgetIcon::Play
                },
            ),
            ("media_next", WidgetIcon::NextTrack),
        ]
        .iter()
        .enumerate()
        {
            let x = bx + i as f32 * 23.0;
            let btn_rect = D2D_RECT_F {
                left: x + 3.0,
                top: cy - 7.0,
                right: x + 17.0,
                bottom: cy + 7.0,
            };
            draw_widget_icon(d2d, rt, *icon, btn_rect, ink, ink_sub);
            push_hit(hits, id, card, D2D_RECT_F { left: x, top: cy - 12.0, right: x + 20.0, bottom: cy + 12.0 });
        }
    }
}
