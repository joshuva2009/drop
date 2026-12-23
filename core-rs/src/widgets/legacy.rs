use crate::data_providers::DataProviders;
use crate::logging::{drop_data_root, log_warn};
use drop_shared::{MountedWidgetConfig, WidgetElement, WidgetManifest};
use std::fs;
use std::path::PathBuf;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1PathGeometry, ID2D1RenderTarget, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
    D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_ROUNDED_RECT, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_MEASURING_MODE_NATURAL, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};

#[path = "../widget_custom.rs"]
mod custom;
pub use custom::WidgetLiveExtras;

pub struct PaletteColors {
    pub ink: &'static str,
    pub paper: &'static str,
    pub accent: &'static str,
}

pub fn palette_for(id: &str) -> PaletteColors {
    match id {
        "cobalt-chalk" => PaletteColors {
            ink: "#131620",
            paper: "#F2F4F8",
            accent: "#5B8DEF",
        },
        "ember-sand" => PaletteColors {
            ink: "#1B1615",
            paper: "#F5EFEA",
            accent: "#F26D4B",
        },
        "mint-graphite" => PaletteColors {
            ink: "#141918",
            paper: "#EFF5F3",
            accent: "#5FE3B3",
        },
        "amber-obsidian" => PaletteColors {
            ink: "#171512",
            paper: "#F4F1EA",
            accent: "#F5B841",
        },
        "rose-slate" => PaletteColors {
            ink: "#1A1518",
            paper: "#F5EFF3",
            accent: "#F07AA5",
        },
        _ => PaletteColors {
            ink: "#151518",
            paper: "#F3F2EC",
            accent: "#D2F345",
        },
    }
}

pub fn widgets_dir() -> PathBuf {
    let dir = drop_data_root().join("widgets");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn seed_starter_manifests() {
    let root = widgets_dir();
    let starters: &[(&str, &str)] = &[
        (
            "drop-clock",
            r##"{
  "id": "drop-clock",
  "name": "Solitude Clock",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Native local time and day progress indicator.",
  "width": 280,
  "height": 124,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "palette": "acid-lime",
  "subscriptions": ["clock"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 280, "h": 124, "radius": 14, "fill": "#0D0D0F", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "text", "x": 20, "y": 18, "w": 180, "h": 52, "bind": "clock.time_24h", "font_family": "Inter", "font_size": 42, "font_weight": 300, "color": "#FFFFFF" },
    { "type": "text", "x": 20, "y": 78, "w": 180, "h": 20, "bind": "clock.date_short", "font_family": "JetBrains Mono", "font_size": 11, "font_weight": 500, "color": "#A1A1AA" },
    { "type": "progress_ring", "x": 214, "y": 36, "w": 46, "h": 46, "bind": "clock.day_progress", "color": "#D2F345", "stroke_width": 3, "wavy": true }
  ]
}"##,
        ),
        (
            "drop-visualizer-bars",
            r##"{
  "id": "drop-visualizer-bars",
  "name": "Spectrum Bars",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Live WASAPI 32-band audio spectrum visualizer (0% CPU when silent).",
  "width": 340,
  "height": 120,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["visualizer"],
  "elements": [
    { "type": "custom_visualizer", "x": 0, "y": 0, "w": 340, "h": 120, "style": "bars" }
  ]
}"##,
        ),
        (
            "drop-visualizer-circle",
            r##"{
  "id": "drop-visualizer-circle",
  "name": "VisBubble Ring",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Radial audio spectrum visualizer around minimalist clock.",
  "width": 220,
  "height": 220,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["visualizer", "clock"],
  "elements": [
    { "type": "custom_visualizer", "x": 0, "y": 0, "w": 220, "h": 220, "style": "circle" }
  ]
}"##,
        ),
        (
            "drop-nothing",
            r##"{
  "id": "drop-nothing",
  "name": "Nothing Dot Matrix",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Dot-matrix clock, weather, and battery readout.",
  "width": 280,
  "height": 124,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["clock", "weather", "battery"],
  "elements": [
    { "type": "custom_nothing", "x": 0, "y": 0, "w": 280, "h": 124 }
  ]
}"##,
        ),
        (
            "drop-cleartext",
            r##"{
  "id": "drop-cleartext",
  "name": "Cleartext Now Playing",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Minimal SMTC album art, track typography, and active mini equalizer.",
  "width": 340,
  "height": 96,
  "skin": "mono",
  "surface": "smoke",
  "shape": "rect",
  "subscriptions": ["media"],
  "elements": [
    { "type": "custom_cleartext", "x": 0, "y": 0, "w": 340, "h": 96 }
  ]
}"##,
        ),
        (
            "drop-gif",
            r##"{
  "id": "drop-gif",
  "name": "Animated GIF",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Native WIC looping animated GIF or WebP desktop companion.",
  "width": 180,
  "height": 180,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["gif"],
  "elements": [
    { "type": "custom_gif", "x": 0, "y": 0, "w": 180, "h": 180 }
  ]
}"##,
        ),
        (
            "drop-playtime",
            r##"{
  "id": "drop-playtime",
  "name": "Play Time Tracker",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Event-driven daily active time leaderboard across games and apps.",
  "width": 280,
  "height": 156,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["playtime"],
  "elements": [
    { "type": "custom_playtime", "x": 0, "y": 0, "w": 280, "h": 156 }
  ]
}"##,
        ),
        (
            "drop-social",
            r##"{
  "id": "drop-social",
  "name": "Social Counter",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Live follower/subscriber badge via GitHub or local webhook.",
  "width": 240,
  "height": 108,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["social"],
  "elements": [
    { "type": "custom_social", "x": 0, "y": 0, "w": 240, "h": 108 }
  ]
}"##,
        ),
        (
            "drop-ticker",
            r##"{
  "id": "drop-ticker",
  "name": "Market Ticker",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Live Crypto & Equity price + 24h delta badge.",
  "width": 240,
  "height": 108,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["ticker"],
  "elements": [
    { "type": "custom_ticker", "x": 0, "y": 0, "w": 240, "h": 108 }
  ]
}"##,
        ),
    ];

    for (id, json_text) in starters {
        let dir = root.join(id);
        let manifest_path = dir.join("manifest.json");
        if !manifest_path.is_file() {
            let _ = fs::create_dir_all(&dir);
            let _ = fs::write(&manifest_path, json_text.as_bytes());
        }
    }
}

pub fn load_manifest(widget_id: &str, manifest_path: &str) -> Result<WidgetManifest, String> {
    let p = if manifest_path.trim().is_empty() {
        widgets_dir().join(widget_id).join("manifest.json")
    } else {
        PathBuf::from(manifest_path)
    };
    let raw = fs::read_to_string(&p)
        .map_err(|e| format!("Failed reading manifest '{}': {e}", p.display()))?;
    serde_json::from_str::<WidgetManifest>(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Invalid widget manifest '{}': {e}", p.display()))
}

pub fn parse_hex_color(hex: &str, alpha_override: Option<f32>) -> D2D1_COLOR_F {
    let clean = hex.trim().trim_start_matches('#');
    let rgb = u32::from_str_radix(clean, 16).unwrap_or(0xFFFFFF);
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a: alpha_override.unwrap_or(1.0),
    }
}

fn resolve_skin_colors(
    cfg: &MountedWidgetConfig,
) -> (D2D1_COLOR_F, D2D1_COLOR_F, D2D1_COLOR_F, Option<D2D1_COLOR_F>) {
    if cfg.skin == "play" {
        let pal = palette_for(&cfg.palette);
        return (
            parse_hex_color(pal.ink, Some(0.96)),
            parse_hex_color(pal.paper, Some(1.0)),
            parse_hex_color(pal.accent, Some(1.0)),
            None,
        );
    }

    match cfg.surface.as_str() {
        "paper" => (
            parse_hex_color("#F3F2EC", Some(0.98)),
            parse_hex_color("#0A0A0C", Some(1.0)),
            parse_hex_color("#0A0A0C", Some(1.0)),
            Some(parse_hex_color("#0A0A0C", Some(0.12))),
        ),
        "smoke" => (
            parse_hex_color("#101014", Some(0.76)),
            parse_hex_color("#FFFFFF", Some(1.0)),
            parse_hex_color("#A1A1AA", Some(1.0)),
            Some(parse_hex_color("#FFFFFF", Some(0.14))),
        ),
        _ => (
            parse_hex_color("#0D0D0F", Some(0.96)),
            parse_hex_color("#FFFFFF", Some(1.0)),
            parse_hex_color("#D2F345", Some(1.0)),
            Some(parse_hex_color("#FFFFFF", Some(0.12))),
        ),
    }
}

pub fn render_legacy_manifest(
    d2d: &ID2D1Factory,
    wic: Option<&IWICImagingFactory>,
    dwrite: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    manifest: &WidgetManifest,
    cfg: &MountedWidgetConfig,
    providers: &DataProviders,
    use_24h: bool,
    extras: &WidgetLiveExtras<'_>,
) {
    let (bg_col, fg_col, accent_col, border_col) = resolve_skin_colors(cfg);
    let owned_wic;
    let wic_ref = match wic {
        Some(w) => w,
        None => {
            owned_wic = unsafe {
                windows::Win32::System::Com::CoCreateInstance(
                    &windows::Win32::Graphics::Imaging::CLSID_WICImagingFactory,
                    None,
                    windows::Win32::System::Com::CLSCTX_INPROC_SERVER,
                )
                .ok()
            };
            match owned_wic.as_ref() {
                Some(w) => w,
                None => {
                    log_warn("Legacy widget render missing WIC factory");
                    return;
                }
            }
        }
    };

    for (idx, el) in manifest.elements.iter().enumerate() {
        let is_bg = idx == 0;
        unsafe {
            draw_element(
                d2d,
                wic_ref,
                dwrite,
                rt,
                el,
                cfg,
                is_bg,
                bg_col,
                fg_col,
                accent_col,
                border_col,
                providers,
                use_24h,
                extras,
            );
        }
    }
}

pub fn compute_legacy_render_key(
    manifest: &WidgetManifest,
    cfg: &MountedWidgetConfig,
    providers: &DataProviders,
    use_24h: bool,
    extras: &WidgetLiveExtras<'_>,
) -> String {
    let mut key = format!(
        "leg:{}:{}:{}:{}:{}:{:.2}",
        manifest.version, cfg.skin, cfg.surface, cfg.palette, cfg.shape, cfg.scale
    );
    for el in &manifest.elements {
        if let Some(ref b) = el.bind {
            let txt = providers.resolve_text(b, use_24h);
            let prog = providers.resolve_progress(b);
            key.push('|');
            key.push_str(&txt);
            key.push(':');
            key.push_str(&format!("{prog:.3}"));
        }
        if el.kind.starts_with("custom_") {
            match el.kind.as_str() {
                "custom_visualizer" => {
                    let sum: u32 = extras
                        .bands
                        .iter()
                        .map(|&v| (v * 100.0).round() as u32)
                        .sum();
                    let pcfg = providers.providers_config();
                    key.push_str(&format!(
                        "|vis:{}:{}:{}:{sum}",
                        pcfg.visualizer_style,
                        pcfg.visualizer_accent,
                        providers.resolve_text("clock.time_24h", use_24h)
                    ));
                }
                "custom_mond" => {
                    key.push_str(&format!(
                        "|mond:{}:{}:{}",
                        providers.resolve_text("clock.weekday_spaced", use_24h),
                        providers.resolve_text("clock.date_long", use_24h),
                        providers.resolve_text("clock.time_24h", use_24h)
                    ));
                }
                "custom_nothing" => {
                    key.push_str(&format!(
                        "|noth:{}:{}:{}:{}",
                        providers.resolve_text("clock.time_24h", use_24h),
                        providers.resolve_text("weather.temp", use_24h),
                        providers.resolve_text("battery.pc_pct", use_24h),
                        providers.resolve_text("clock.date_short", use_24h)
                    ));
                }
                "custom_gauges" => {
                    let s = providers.system_snapshot();
                    key.push_str(&format!(
                        "|gauge:{}:{}:{}:{:.0}:{:.0}",
                        s.cpu_pct, s.ram_pct, s.gpu_vram_pct, s.net_down_kbps, s.net_up_kbps
                    ));
                }
                "custom_cleartext" => {
                    let m = providers.media_snapshot_clone();
                    key.push_str(&format!(
                        "|ct:{}:{}:{}:{}:{}",
                        m.title,
                        m.artist,
                        m.status,
                        m.artwork_bytes.len(),
                        extras.eq_phase
                    ));
                }
                "custom_gif" => {
                    let ptr_id = extras.gif_frame.map(|f| f.bgra.as_ptr() as usize).unwrap_or(0);
                    key.push_str(&format!("|gif:{ptr_id}"));
                }
                "custom_playtime" => {
                    key.push_str(&format!("|pt:{}:{:?}", extras.playtime_total, extras.playtime_rows));
                }
                "custom_social" => {
                    key.push_str(&format!(
                        "|soc:{}:{}:{}",
                        providers.resolve_text("social.handle", use_24h),
                        providers.resolve_text("social.count", use_24h),
                        providers.resolve_text("social.label", use_24h)
                    ));
                }
                "custom_ticker" => {
                    key.push_str(&format!(
                        "|tck:{}:{}:{}",
                        providers.resolve_text("ticker.symbol", use_24h),
                        providers.resolve_text("ticker.price", use_24h),
                        providers.resolve_text("ticker.delta", use_24h)
                    ));
                }
                _ => {}
            }
        }
    }
    key
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_element(
    d2d: &ID2D1Factory,
    wic: &IWICImagingFactory,
    dwrite: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    el: &WidgetElement,
    cfg: &MountedWidgetConfig,
    is_bg: bool,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
    use_24h: bool,
    extras: &WidgetLiveExtras<'_>,
) {
    if el.kind.starts_with("custom_") {
        custom::draw_custom_element(
            d2d,
            wic,
            dwrite,
            rt,
            el,
            cfg,
            bg_col,
            fg_col,
            accent_col,
            border_col,
            providers,
            use_24h,
            extras,
        );
        return;
    }
    let kind = if is_bg && cfg.skin == "play" && matches!(cfg.shape.as_str(), "pill" | "scallop" | "soft") {
        cfg.shape.as_str()
    } else if is_bg && cfg.skin == "mono" && el.kind == "scallop" {
        "rect"
    } else {
        el.kind.as_str()
    };

    match kind {
        "image" => {
            let path = el
                .bind
                .as_deref()
                .map(|b| providers.resolve_text(b, use_24h))
                .unwrap_or_default();
            let dst = D2D_RECT_F {
                left: el.x,
                top: el.y,
                right: el.x + el.w.max(16.0),
                bottom: el.y + el.h.max(16.0),
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: dst,
                radiusX: el.radius.max(4.0),
                radiusY: el.radius.max(4.0),
            };
            if let Ok(b) = rt.CreateSolidColorBrush(&parse_hex_color("#1A1A1E", Some(0.9)), None) {
                rt.FillRoundedRectangle(&rr, &b);
            }
            if !path.trim().is_empty() && std::path::Path::new(&path).is_file() {
                let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
                if let Ok(decoder) = wic.CreateDecoderFromFilename(
                    PCWSTR(path_w.as_ptr()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                ) {
                    if let (Ok(frame), Ok(conv)) = (decoder.GetFrame(0), wic.CreateFormatConverter())
                    {
                        if conv
                            .Initialize(
                                &frame,
                                &GUID_WICPixelFormat32bppPBGRA,
                                WICBitmapDitherTypeNone,
                                None,
                                0.0,
                                WICBitmapPaletteTypeMedianCut,
                            )
                            .is_ok()
                        {
                            let (mut img_w, mut img_h) = (0u32, 0u32);
                            let _ = conv.GetSize(&mut img_w, &mut img_h);
                            if let Ok(d2d_bmp) = rt.CreateBitmapFromWicBitmap(&conv, None) {
                                let (sx, sy, sw, sh) = if img_w > 0 && img_h > 0 {
                                    let (iw, ih) = (img_w as f32, img_h as f32);
                                    let target_ar = el.w.max(1.0) / el.h.max(1.0);
                                    let src_ar = iw / ih;
                                    if src_ar > target_ar {
                                        let cw = ih * target_ar;
                                        ((iw - cw) * 0.5, 0.0, cw, ih)
                                    } else {
                                        let ch = iw / target_ar;
                                        (0.0, (ih - ch) * 0.5, iw, ch)
                                    }
                                } else {
                                    (0.0, 0.0, 1.0, 1.0)
                                };
                                let src_rect = D2D_RECT_F {
                                    left: sx,
                                    top: sy,
                                    right: sx + sw,
                                    bottom: sy + sh,
                                };
                                rt.DrawBitmap(
                                    &d2d_bmp,
                                    Some(&dst),
                                    1.0,
                                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                    Some(&src_rect),
                                );
                            }
                        }
                    }
                }
            }
            if let Some(bc) = border_col {
                if let Ok(sb) = rt.CreateSolidColorBrush(&bc, None) {
                    rt.DrawRoundedRectangle(&rr, &sb, 1.0, None);
                }
            }
        }
        "rect" | "pill" | "soft" => {
            let fill_col = if is_bg {
                bg_col
            } else {
                el.fill
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(bg_col)
            };
            let radius = match kind {
                "pill" => (el.h.min(el.w) * 0.5).max(16.0),
                "soft" => 26.0,
                _ => {
                    if el.radius > 0.0 {
                        el.radius
                    } else {
                        14.0
                    }
                }
            };
            let rrect = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: el.x + 0.5,
                    top: el.y + 0.5,
                    right: el.x + el.w - 0.5,
                    bottom: el.y + el.h - 0.5,
                },
                radiusX: radius,
                radiusY: radius,
            };
            if let Ok(brush) = rt.CreateSolidColorBrush(&fill_col, None) {
                rt.FillRoundedRectangle(&rrect, &brush);
            }
            if let Some(stroke_col) = border_col {
                if is_bg {
                    if let Ok(sb) = rt.CreateSolidColorBrush(&stroke_col, None) {
                        rt.DrawRoundedRectangle(&rrect, &sb, el.stroke_width.unwrap_or(1.0).max(1.0), None);
                    }
                }
            }
        }
        "scallop" => {
            let fill_col = if is_bg {
                bg_col
            } else {
                el.fill
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(bg_col)
            };
            if let Ok(geo) = build_scallop_geometry(d2d, el.x, el.y, el.w, el.h, 12) {
                if let Ok(brush) = rt.CreateSolidColorBrush(&fill_col, None) {
                    rt.FillGeometry(&geo, &brush, None);
                }
            }
        }
        "progress_ring" => {
            let progress = el
                .bind
                .as_deref()
                .map(|b| providers.resolve_progress(b))
                .unwrap_or(0.65);
            let (cx, cy) = (el.x + el.w * 0.5, el.y + el.h * 0.5);
            let r = (el.w.min(el.h) * 0.5) - 3.0;
            let sw = el.stroke_width.unwrap_or(3.0);
            let track_col = D2D1_COLOR_F {
                r: fg_col.r,
                g: fg_col.g,
                b: fg_col.b,
                a: 0.16,
            };
            if let Ok(tb) = rt.CreateSolidColorBrush(&track_col, None) {
                rt.DrawEllipse(
                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy },
                        radiusX: r,
                        radiusY: r,
                    },
                    &tb,
                    sw,
                    None,
                );
            }
            let ring_col = if cfg.skin == "play" {
                accent_col
            } else {
                el.color
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(accent_col)
            };
            if progress > 0.01 {
                if let Ok(geo) = build_arc_geometry(d2d, cx, cy, r, progress) {
                    if let Ok(br) = rt.CreateSolidColorBrush(&ring_col, None) {
                        rt.DrawGeometry(&geo, &br, sw, None);
                    }
                }
            }
        }
        "progress_bar" => {
            let progress = el
                .bind
                .as_deref()
                .map(|b| providers.resolve_progress(b))
                .unwrap_or(0.5);
            let bar_h = el.h.max(6.0);
            let track_col = D2D1_COLOR_F {
                r: fg_col.r,
                g: fg_col.g,
                b: fg_col.b,
                a: 0.16,
            };
            let track = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: el.x,
                    top: el.y,
                    right: el.x + el.w,
                    bottom: el.y + bar_h,
                },
                radiusX: bar_h * 0.5,
                radiusY: bar_h * 0.5,
            };
            if let Ok(tb) = rt.CreateSolidColorBrush(&track_col, None) {
                rt.FillRoundedRectangle(&track, &tb);
            }
            let fill = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: el.x,
                    top: el.y,
                    right: el.x + (el.w * progress).max(bar_h),
                    bottom: el.y + bar_h,
                },
                radiusX: bar_h * 0.5,
                radiusY: bar_h * 0.5,
            };
            if let Ok(fb) = rt.CreateSolidColorBrush(&accent_col, None) {
                rt.FillRoundedRectangle(&fill, &fb);
            }
        }
        "text" => {
            let content = if let Some(ref b) = el.bind {
                providers.resolve_text(b, use_24h)
            } else {
                el.text.clone().unwrap_or_default()
            };
            if content.is_empty() {
                return;
            }
            let family = el.font_family.as_deref().unwrap_or("Geist Sans");
            let font_size = el.font_size.unwrap_or(14.0).max(8.0);
            let weight = DWRITE_FONT_WEIGHT(el.font_weight.unwrap_or(400) as i32);
            let style = if el.italic.unwrap_or(false) {
                DWRITE_FONT_STYLE_ITALIC
            } else {
                DWRITE_FONT_STYLE_NORMAL
            };
            let Ok(fmt) = crate::typography::create_text_format(dwrite, family, weight, style, font_size) else {
                return;
            };
            let align = match el.align.as_deref() {
                Some("center") => DWRITE_TEXT_ALIGNMENT_CENTER,
                Some("right") => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            };
            let _ = fmt.SetTextAlignment(align);
            let text_col = if cfg.skin == "play" && el.color.as_deref() == Some("#D2F345") {
                accent_col
            } else if cfg.skin == "play" {
                fg_col
            } else {
                el.color
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(fg_col)
            };
            let Ok(brush) = rt.CreateSolidColorBrush(&text_col, None) else {
                return;
            };
            let utf16: Vec<u16> = content.encode_utf16().collect();
            let rect = D2D_RECT_F {
                left: el.x,
                top: el.y,
                right: el.x + el.w.max(40.0),
                bottom: el.y + el.h.max(font_size * 1.4),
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
        _ => {}
    }
}

unsafe fn build_scallop_geometry(
    d2d: &ID2D1Factory,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    lobes: usize,
) -> windows::core::Result<ID2D1PathGeometry> {
    let geo = d2d.CreatePathGeometry()?;
    let sink = geo.Open()?;
    let (cx, cy) = (x + w * 0.5, y + h * 0.5);
    let (rx_outer, ry_outer) = (w * 0.48, h * 0.48);
    let (rx_inner, ry_inner) = (rx_outer * 0.84, ry_outer * 0.84);
    let total = lobes * 2;
    for i in 0..total {
        let angle = (std::f32::consts::TAU * i as f32) / total as f32 - std::f32::consts::FRAC_PI_2;
        let (rx, ry) = if i % 2 == 0 {
            (rx_outer, ry_outer)
        } else {
            (rx_inner, ry_inner)
        };
        let pt = D2D_POINT_2F {
            x: cx + angle.cos() * rx,
            y: cy + angle.sin() * ry,
        };
        if i == 0 {
            sink.BeginFigure(pt, D2D1_FIGURE_BEGIN_FILLED);
        } else {
            sink.AddLine(pt);
        }
    }
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    Ok(geo)
}

unsafe fn build_arc_geometry(
    d2d: &ID2D1Factory,
    cx: f32,
    cy: f32,
    r: f32,
    progress: f32,
) -> windows::core::Result<ID2D1PathGeometry> {
    let geo = d2d.CreatePathGeometry()?;
    let sink = geo.Open()?;
    let clamped = progress.clamp(0.01, 0.999);
    let sweep = std::f32::consts::TAU * clamped;
    let start_angle = -std::f32::consts::FRAC_PI_2;
    let end_angle = start_angle + sweep;
    let start = D2D_POINT_2F {
        x: cx + start_angle.cos() * r,
        y: cy + start_angle.sin() * r,
    };
    let end = D2D_POINT_2F {
        x: cx + end_angle.cos() * r,
        y: cy + end_angle.sin() * r,
    };
    sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
    let arc = D2D1_ARC_SEGMENT {
        point: end,
        size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
            width: r,
            height: r,
        },
        rotationAngle: 0.0,
        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
        arcSize: if sweep > std::f32::consts::PI {
            D2D1_ARC_SIZE_LARGE
        } else {
            D2D1_ARC_SIZE_SMALL
        },
    };
    sink.AddArc(&arc);
    sink.EndFigure(D2D1_FIGURE_END_OPEN);
    sink.Close()?;
    Ok(geo)
}
