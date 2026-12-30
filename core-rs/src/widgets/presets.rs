use super::types::{
    WidgetKind, WidgetSize, WIDGET_GUTTER_LOGICAL, WIDGET_MARGIN_LOGICAL,
    WIDGET_TOP_ISLAND_CLEARANCE,
};
use drop_shared::{WidgetInstanceConfig, WidgetsV2Config};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetLayoutBundle {
    pub version: u32,
    pub widgets_v2: WidgetsV2Config,
}

fn make_inst(
    id: &str,
    kind_str: &str,
    size: WidgetSize,
    x: i32,
    y: i32,
    material: &str,
    settings_override: Option<serde_json::Value>,
) -> WidgetInstanceConfig {
    let kind = WidgetKind::parse(kind_str);
    let mut settings = kind.default_settings(kind_str);
    if let (Some(base_obj), Some(ov_obj)) = (
        settings.as_object_mut(),
        settings_override.as_ref().and_then(|v| v.as_object()),
    ) {
        for (k, v) in ov_obj {
            base_obj.insert(k.clone(), v.clone());
        }
    }
    WidgetInstanceConfig {
        instance_id: id.to_string(),
        kind: kind.canonical_str(),
        size: size.as_str().to_string(),
        monitor_id: "primary".to_string(),
        x: x.max(0),
        y: y.max(0),
        material: material.to_string(),
        opacity: 1.0,
        accent: "auto".to_string(),
        locked: false,
        visible: true,
        z_order: 0,
        scale: 1.0,
        settings,
    }
}

pub fn build_preset_instances(
    preset_id: &str,
    work_logical_w: i32,
    work_logical_h: i32,
) -> Option<Vec<WidgetInstanceConfig>> {
    let w = work_logical_w.max(960);
    let h = work_logical_h.max(600);
    let m = WIDGET_MARGIN_LOGICAL;
    let top = WIDGET_TOP_ISLAND_CLEARANCE;
    let gap = WIDGET_GUTTER_LOGICAL;

    match preset_id.trim().to_ascii_lowercase().as_str() {
        "apple_minimal" => {
            let hero_w = 480;
            let small = 164;
            let med_w = 344;
            let bottom_y = (h - m - small).max(top + 220);
            Some(vec![
                make_inst(
                    "preset_apple_clock",
                    "clock-depth",
                    WidgetSize::Hero,
                    ((w - hero_w) / 2).max(m),
                    top + 12,
                    "frameless",
                    None,
                ),
                make_inst(
                    "preset_apple_weather",
                    "weather-current",
                    WidgetSize::Small,
                    m,
                    bottom_y,
                    "inherit",
                    None,
                ),
                make_inst(
                    "preset_apple_batteries",
                    "batteries-ring",
                    WidgetSize::Small,
                    m + small + gap,
                    bottom_y,
                    "inherit",
                    None,
                ),
                make_inst(
                    "preset_apple_media",
                    "media-vinyl",
                    WidgetSize::Medium,
                    (w - m - med_w).max(m + small * 2 + gap * 2),
                    bottom_y,
                    "inherit",
                    None,
                ),
            ])
        }
        "developer_cockpit" => {
            let med_w = 344;
            let row_h = 164;
            let left_x = m;
            let right_x = (w - m - med_w).max(left_x + med_w + gap);
            let y0 = top;
            let y1 = (y0 + row_h + gap).min(h - m - row_h);
            let y2 = (y1 + row_h + gap).min(h - m - row_h);
            // Guarantee zero vertical collision on shorter screens (e.g. 1280x720 or 100% 1080p)
            let safe_y2 = if y2 < y1 + row_h + 8 { y1 + row_h + gap } else { y2 };
            let final_y2 = if safe_y2 + row_h > h {
                // Shift column spacing compactly upward cleanly above bottom edge
                h - m - row_h
            } else {
                safe_y2
            };
            let (ry0, ry1, ry2) = if final_y2 < y1 + row_h + 4 {
                // On tight vertical height, stack cleanly without overlap (left gets telemetry/net/drives only if fits, else place drives right-bottom)
                (top, top + row_h + gap, top + row_h + gap)
            } else {
                (y0, y1, final_y2)
            };

            let mut list = vec![
                make_inst("preset_dev_telemetry", "system-telemetry", WidgetSize::Medium, left_x, ry0, "inherit", None),
                make_inst("preset_dev_net", "network-speed", WidgetSize::Medium, left_x, ry1, "inherit", None),
                make_inst("preset_dev_gh", "github-contrib", WidgetSize::Medium, right_x, ry0, "inherit", None),
                make_inst("preset_dev_tasks", "tasks-checklist", WidgetSize::Medium, right_x, ry1, "inherit", None),
            ];
            if ry2 > ry1 + row_h {
                list.push(make_inst("preset_dev_drives", "storage-drives", WidgetSize::Medium, left_x, ry2, "inherit", None));
                list.push(make_inst("preset_dev_world", "clock-world", WidgetSize::Medium, right_x, ry2, "inherit", None));
            } else {
                let mid_x = ((left_x + med_w + right_x - med_w) / 2).max(left_x + med_w + gap);
                if right_x - (left_x + med_w) >= med_w + gap * 2 {
                    list.push(make_inst("preset_dev_drives", "storage-drives", WidgetSize::Medium, mid_x, ry0, "inherit", None));
                    list.push(make_inst("preset_dev_world", "clock-world", WidgetSize::Medium, mid_x, ry1, "inherit", None));
                } else {
                    list.push(make_inst("preset_dev_drives", "storage-drives", WidgetSize::Medium, left_x, ry2 + 4, "inherit", None));
                    list.push(make_inst("preset_dev_world", "clock-world", WidgetSize::Medium, right_x, ry2 + 4, "inherit", None));
                }
            }
            Some(list)
        }
        "focus_studio" => {
            let med_w = 344;
            let small_h = 164;
            let large_h = 344;
            let top_x = ((w - med_w) / 2).max(m);
            let left_x = m;
            let right_x = (w - m - med_w).max(left_x + med_w + gap);
            let side_y0 = top + small_h + gap;
            let left_y1 = side_y0 + small_h + gap;
            let right_y1 = side_y0 + small_h + gap;
            let third_row_fits = right_y1 + small_h * 2 + gap + m <= h;
            let (quote_x, quote_y) = if third_row_fits {
                (right_x, right_y1 + small_h + gap)
            } else if left_x + med_w + gap <= top_x && top_x + med_w + gap <= right_x {
                (top_x, side_y0)
            } else {
                (top_x, left_y1)
            };
            Some(vec![
                make_inst("preset_focus_flip", "clock-flip", WidgetSize::Medium, top_x, top, "inherit", None),
                make_inst("preset_focus_pomo", "pomodoro-focus", WidgetSize::Medium, left_x, side_y0, "inherit", None),
                make_inst(
                    "preset_focus_tasks",
                    "tasks-checklist",
                    if left_y1 + large_h + m <= h { WidgetSize::Large } else { WidgetSize::Medium },
                    left_x,
                    left_y1,
                    "inherit",
                    None,
                ),
                make_inst("preset_focus_prog", "progress-time", WidgetSize::Medium, right_x, side_y0, "inherit", None),
                make_inst("preset_focus_habits", "habits-grid", WidgetSize::Medium, right_x, right_y1, "inherit", None),
                make_inst("preset_focus_quote", "quotes-daily", WidgetSize::Medium, quote_x, quote_y, "frameless", None),
            ])
        }
        "aesthetic_music" => {
            let hero_w = 480;
            let wide_w = 524;
            let wide_h = 136;
            let small = 164;
            let bottom_y = (h - m - small).max(top + 220);
            let lyrics_y = (h - m - wide_h).max(top + 240);
            Some(vec![
                make_inst(
                    "preset_music_mond",
                    "clock-depth",
                    WidgetSize::Hero,
                    ((w - hero_w) / 2).max(m),
                    top + 16,
                    "frameless",
                    Some(json!({ "style": "mond" })),
                ),
                make_inst(
                    "preset_music_vinyl",
                    "media-vinyl",
                    WidgetSize::Small,
                    m,
                    bottom_y,
                    "inherit",
                    Some(json!({ "art_style": "vinyl" })),
                ),
                make_inst(
                    "preset_music_lyrics",
                    "media-lyrics",
                    WidgetSize::Wide,
                    ((w - wide_w) / 2).max(m + small + gap),
                    lyrics_y,
                    "frameless",
                    None,
                ),
                make_inst(
                    "preset_music_photo",
                    "photo-frame",
                    WidgetSize::Small,
                    (w - m - small).max(m + small + gap + wide_w + gap),
                    bottom_y,
                    "inherit",
                    None,
                ),
            ])
        }
        "mond_dark" => {
            let hero_w = 480;
            let wide_w = 524;
            let badge_w = 344;
            let badge_h = 164;
            let vis_h = 136;
            let vis_y = (h - m - vis_h).max(top + 240);
            let badge_y = (h - m - badge_h).max(top + 220);
            Some(vec![
                make_inst(
                    "preset_mond_clock",
                    "clock-aesthetic",
                    WidgetSize::Hero,
                    ((w - hero_w) / 2).max(m),
                    top + 16,
                    "frameless",
                    Some(json!({ "preset": "mond_stencil", "ink": "light", "glow": false })),
                ),
                make_inst(
                    "preset_mond_badge",
                    "media-badge",
                    WidgetSize::Medium,
                    m,
                    badge_y,
                    "frameless",
                    Some(json!({ "ink": "light" })),
                ),
                make_inst(
                    "preset_mond_vis",
                    "visualizer-edge",
                    WidgetSize::Wide,
                    ((w - wide_w) / 2).max(m + badge_w + gap),
                    vis_y,
                    "frameless",
                    Some(json!({ "anchor": "bottom_rising", "ink": "light" })),
                ),
            ])
        }
        "milk_manga" => {
            let wide_w = 524;
            let badge_h = 164;
            let vis_h = 136;
            let badge_y = (h - m - badge_h).max(top + 380);
            Some(vec![
                make_inst(
                    "preset_milk_vis",
                    "visualizer-edge",
                    WidgetSize::Wide,
                    ((w - wide_w) / 2).max(m),
                    top,
                    "frameless",
                    Some(json!({ "anchor": "top_hanging", "ink": "dark" })),
                ),
                make_inst(
                    "preset_milk_clock",
                    "clock-aesthetic",
                    WidgetSize::Hero,
                    m,
                    top + vis_h + gap,
                    "frameless",
                    Some(json!({ "preset": "milk_editorial", "ink": "dark", "glow": false, "show_greeting": true })),
                ),
                make_inst(
                    "preset_milk_badge",
                    "media-badge",
                    WidgetSize::Medium,
                    m,
                    badge_y,
                    "frameless",
                    Some(json!({ "ink": "dark" })),
                ),
            ])
        }
        "anime_katana" => {
            let hero_w = 480;
            let wide_w = 524;
            let badge_h = 164;
            let vis_h = 136;
            let vis_y = (h - m - vis_h).max(top + 240);
            let badge_y = (h - m - badge_h).max(top + 220);
            Some(vec![
                make_inst(
                    "preset_katana_clock",
                    "clock-aesthetic",
                    WidgetSize::Hero,
                    ((w - hero_w) / 2).max(m),
                    top + 16,
                    "frameless",
                    Some(json!({ "preset": "anime_glow", "ink": "light", "glow": true, "glow_color": "#FFFFFF" })),
                ),
                make_inst(
                    "preset_katana_badge",
                    "media-badge",
                    WidgetSize::Medium,
                    m,
                    badge_y,
                    "frameless",
                    Some(json!({ "ink": "light" })),
                ),
                make_inst(
                    "preset_katana_vis",
                    "visualizer-edge",
                    WidgetSize::Wide,
                    ((w - wide_w) / 2).max(m + 344 + gap),
                    vis_y,
                    "frameless",
                    Some(json!({ "anchor": "bottom_rising", "ink": "light" })),
                ),
            ])
        }
        "sonoma_glass" => {
            let small = 164;
            let med_w = 344;
            let left_x = m;
            let right_x = (w - m - med_w).max(left_x + med_w + gap);
            let row0 = top;
            let row1 = (top + small + gap).min(h - m - small);
            Some(vec![
                make_inst("preset_sonoma_weather", "weather-current", WidgetSize::Small, left_x, row0, "liquid_glass", None),
                make_inst("preset_sonoma_batteries", "batteries-ring", WidgetSize::Small, left_x + small + gap, row0, "liquid_glass", None),
                make_inst("preset_sonoma_world", "clock-world", WidgetSize::Medium, right_x, row0, "liquid_glass", None),
                make_inst("preset_sonoma_media", "media-vinyl", WidgetSize::Medium, left_x, row1, "liquid_glass", None),
                make_inst("preset_sonoma_activity", "system-telemetry", WidgetSize::Medium, right_x, row1, "liquid_glass", None),
            ])
        }
        "gaming_hud" => {
            let hero_w = 480;
            let med_w = 344;
            let wide_w = 524;
            let wide_h = 136;
            let left_x = m;
            let right_x = (w - m - med_w).max(left_x + med_w + gap);
            let dock_y = (h - m - wide_h).max(top + 220);
            Some(vec![
                make_inst(
                    "preset_gaming_clock",
                    "clock-aesthetic",
                    WidgetSize::Hero,
                    ((w - hero_w) / 2).max(m),
                    top + 12,
                    "frameless",
                    Some(json!({ "preset": "mond_stencil", "ink": "light" })),
                ),
                make_inst(
                    "preset_gaming_fps",
                    "gaming-fps-hud",
                    WidgetSize::Medium,
                    left_x,
                    top,
                    "liquid_glass",
                    None,
                ),
                make_inst(
                    "preset_gaming_rings",
                    "gaming-system-rings",
                    WidgetSize::Medium,
                    right_x,
                    top,
                    "liquid_glass",
                    None,
                ),
                make_inst(
                    "preset_gaming_dock",
                    "gaming-quick-launch",
                    WidgetSize::Wide,
                    ((w - wide_w) / 2).max(m),
                    dock_y,
                    "liquid_glass",
                    None,
                ),
            ])
        }
        "gaming_setup" => {
            let hero_w = 480;
            let wide_w = 524;
            let wide_h = 136;
            let small = 164;
            let med_w = 344;
            let bottom_small_y = (h - m - small).max(top + 220);
            let bottom_vis_y = (h - m - wide_h).max(top + 240);
            Some(vec![
                make_inst(
                    "preset_gsetup_clock",
                    "clock-aesthetic",
                    WidgetSize::Hero,
                    ((w - hero_w) / 2).max(m),
                    top + 16,
                    "frameless",
                    Some(json!({ "preset": "anime_glow", "ink": "light", "glow": true })),
                ),
                make_inst(
                    "preset_gsetup_vis_circle",
                    "gaming-audio-reactive",
                    WidgetSize::Small,
                    m,
                    bottom_small_y,
                    "frameless",
                    None,
                ),
                make_inst(
                    "preset_gsetup_vis_edge",
                    "visualizer-edge",
                    WidgetSize::Wide,
                    ((w - wide_w) / 2).max(m + small + gap),
                    bottom_vis_y,
                    "frameless",
                    Some(json!({ "anchor": "bottom_rising", "ink": "light" })),
                ),
                make_inst(
                    "preset_gsetup_media",
                    "media-badge",
                    WidgetSize::Medium,
                    (w - m - med_w).max(m + small + wide_w + gap * 2),
                    bottom_small_y,
                    "frameless",
                    Some(json!({ "ink": "light" })),
                ),
            ])
        }
        "clean_slate" => Some(Vec::new()),
        _ => None,
    }
}

pub fn export_layout_bundle(cfg: &WidgetsV2Config) -> String {
    let bundle = WidgetLayoutBundle {
        version: 2,
        widgets_v2: cfg.clone(),
    };
    serde_json::to_string_pretty(&bundle).unwrap_or_else(|_| "{}".to_string())
}

pub fn import_layout_bundle(raw: &str) -> Result<WidgetsV2Config, String> {
    if let Ok(bundle) = serde_json::from_str::<WidgetLayoutBundle>(raw.trim()) {
        return Ok(bundle.widgets_v2);
    }
    if let Ok(cfg) = serde_json::from_str::<WidgetsV2Config>(raw.trim()) {
        return Ok(cfg);
    }
    Err("Invalid .drop-layout.json payload".to_string())
}
