use super::*;
use crate::island_icons::{
    draw_airplay_audio_icon, draw_bgra_thumb_rounded, draw_bluetooth_icon,
    draw_lyrics_bubble_icon, draw_mic_icon, draw_moon_icon, draw_next_icon, draw_pause_bars,
    draw_play_triangle, draw_prev_icon, draw_speaker_icon, draw_sun_icon, draw_wifi_icon,
    fill_circle,
    fill_rounded_rect, fill_squircle_rect, stroke_arc_ring, stroke_circle, stroke_rounded_rect,
    stroke_squircle_rect,
};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BORDER_MODE_SOFT, D2D1_COMPOSITE_MODE_SOURCE_OVER,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Effect, ID2D1Factory, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS,
    D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT,
};

fn fmt_total_or_remaining(pos: f64, dur: f64) -> String {
    if dur <= 0.1 {
        let _ = pos;
        return "0:00".to_string();
    }
    let s = dur.max(0.0).floor() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn fmt_elapsed(pos: f64) -> String {
    let s = pos.max(0.0).floor() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl IslandInner {
    pub(super) fn boosted_art_accent(&self, fallback: D2D1_COLOR_F) -> D2D1_COLOR_F {
        if self.decoded_art.is_some() {
            let max_c = self.art_tint.r.max(self.art_tint.g).max(self.art_tint.b);
            if max_c > 0.16 {
                let boost = (0.94 / max_c).clamp(1.0, 1.9);
                return D2D1_COLOR_F {
                    r: (self.art_tint.r * boost).min(1.0),
                    g: (self.art_tint.g * boost).min(1.0),
                    b: (self.art_tint.b * boost).min(1.0),
                    a: 1.0,
                };
            }
        }
        fallback
    }

    pub(super) unsafe fn draw_music_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        gpu_art_blur: Option<(&ID2D1DeviceContext, &ID2D1Effect, &ID2D1Bitmap1)>,
        bx: f32,
        bw: f32,
        bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        _active_pill: D2D1_COLOR_F,
        _active_text: D2D1_COLOR_F,
    ) {
        let is_paper = self.config.theme == "paper";
        let is_glass = crate::glass_material::is_glass_surface(&self.config.theme);
        let track_col = if is_paper {
            hex_color("#000000", 0.14)
        } else if is_glass {
            hex_color("#FFFFFF", 0.22)
        } else {
            hex_color("#2C2C2E", 1.0)
        };
        let eq_col = if is_glass {
            fg
        } else {
            self.boosted_art_accent(accent)
        };

        // Subtle ambient album-art tint ONLY on opaque Obsidian/Graphite modes
        if !is_glass {
            if let Some((dc, blur, bmp)) = gpu_art_blur {
                if self.media.status != "Idle" {
                    blur.SetInput(0, bmp, true);
                    let std_dev: f32 = 26.0;
                    let _ = blur.SetValue(
                        D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                        D2D1_PROPERTY_TYPE_FLOAT,
                        &std_dev.to_ne_bytes(),
                    );
                    let bm_soft: u32 = D2D1_BORDER_MODE_SOFT.0 as u32;
                    let _ = blur.SetValue(
                        D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                        D2D1_PROPERTY_TYPE_ENUM,
                        &bm_soft.to_ne_bytes(),
                    );
                    if let Ok(out_img) = blur.GetOutput() {
                        let bsz = bmp.GetSize();
                        let sx = (bw / bsz.width.max(1.0)).max(0.5);
                        let sy = (bh / bsz.height.max(1.0)).max(0.5);
                        let mut prev_tf = Matrix3x2::default();
                        dc.GetTransform(&mut prev_tf);
                        let lp = D2D1_LAYER_PARAMETERS {
                            contentBounds: D2D_RECT_F {
                                left: bx,
                                top: 0.0,
                                right: bx + bw,
                                bottom: bh,
                            },
                            geometricMask: std::mem::ManuallyDrop::new(None),
                            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                            maskTransform: Matrix3x2::identity(),
                            opacity: 0.12,
                            opacityBrush: std::mem::ManuallyDrop::new(None),
                            layerOptions: D2D1_LAYER_OPTIONS_NONE,
                        };
                        rt.PushLayer(&lp, None);
                        let xf = Matrix3x2 {
                            M11: sx,
                            M12: 0.0,
                            M21: 0.0,
                            M22: sy,
                            M31: bx,
                            M32: 0.0,
                        };
                        dc.SetTransform(&(xf * prev_tf));
                        dc.DrawImage(
                            &out_img,
                            None,
                            None,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                        dc.SetTransform(&prev_tf);
                        rt.PopLayer();
                    }
                }
            }
        }

        let (dy0, op0) = self.stagger_tier(0);
        let (dy1, op1) = self.stagger_tier(30);
        let (dy2, op2) = self.stagger_tier(55);

        // Tier 0: Compact header (50x50 art | title + artist | 5-bar equalizer)
        let pad = 20.0;
        let art_size = 50.0;
        let art_x = bx + pad;
        let art_y = 14.0 + dy0;
        let art_rect = D2D_RECT_F {
            left: art_x,
            top: art_y,
            right: art_x + art_size,
            bottom: art_y + art_size,
        };
        if let Some(ref art) = self.decoded_art {
            draw_bgra_thumb_rounded(d2d, rt, art, art_rect, 11.0);
        } else {
            fill_squircle_rect(d2d, rt, art_x, art_y, art_size, art_size, 11.0, subtle_pill);
            fill_circle(
                rt,
                art_x + 25.0,
                art_y + 25.0,
                8.0,
                D2D1_COLOR_F { a: 0.35 * op0, ..muted },
            );
        }
        stroke_squircle_rect(
            d2d,
            rt,
            art_x,
            art_y,
            art_size,
            art_size,
            11.0,
            0.75,
            if is_paper {
                hex_color("#000000", 0.12 * op0)
            } else {
                hex_color("#FFFFFF", 0.16 * op0)
            },
        );

        let eq_area_w = 30.0;
        let info_x = art_x + art_size + 12.0;
        let info_w = (bw - pad * 2.0 - art_size - 12.0 - eq_area_w - 8.0).max(120.0);
        let title_str = if self.media.title.is_empty() {
            "Nothing Playing"
        } else {
            self.media.title.as_str()
        };
        let artist_str = if self.media.artist.is_empty() {
            "Ready"
        } else {
            self.media.artist.as_str()
        };
        let artist_col = if is_paper {
            muted
        } else {
            hex_color("#9A9AA2", op0)
        };
        draw_text_aligned_ex(
            rt,
            dwrite,
            title_str,
            info_x,
            art_y + 2.0,
            info_w,
            22.0,
            &self.ui_font,
            15.5,
            600,
            D2D1_COLOR_F { a: fg.a * op0, ..fg },
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            Some(-0.012),
        );
        draw_text_aligned_ex(
            rt,
            dwrite,
            artist_str,
            info_x,
            art_y + 25.0,
            info_w,
            18.0,
            &self.ui_font,
            13.0,
            400,
            artist_col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
            Some(-0.010),
        );

        let eq_x = bx + bw - pad - 24.0;
        let eq_cy = art_y + 25.0;
        let is_playing = self.media.status == "Playing";
        let sym_weights: [f32; 5] = [0.42, 0.72, 1.0, 0.72, 0.42];
        for i in 0..5 {
            let phase = (self.waveform_phase + (i as f32 - 2.0).abs() * 0.9).sin() * 0.5 + 0.5;
            let amp = if is_playing {
                sym_weights[i] * (0.48 + 0.52 * phase)
            } else {
                sym_weights[i] * 0.55
            };
            let h_bar = 4.0 + amp * 15.0;
            fill_rounded_rect(
                rt,
                eq_x + (i as f32) * 5.2,
                eq_cy - h_bar * 0.5,
                2.5,
                h_bar,
                1.25,
                if is_playing {
                    D2D1_COLOR_F { a: op0, ..eq_col }
                } else {
                    D2D1_COLOR_F { a: 0.48 * op0, ..eq_col }
                },
            );
        }

        // Tier 1: scrubber + timestamps
        let pos = self.media.effective_position_sec();
        let dur = self.media.duration_sec;
        let frac = if dur > 0.1 {
            (pos / dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        let scrub_y = 86.0 + dy1;
        let time_w = 38.0;
        let time_col = if is_paper {
            muted
        } else {
            hex_color("#C8C8D0", 0.92 * op1)
        };
        draw_text_aligned_ex(
            rt,
            dwrite,
            &fmt_elapsed(pos),
            bx + pad,
            scrub_y - 8.0,
            time_w,
            16.0,
            &self.ui_font,
            11.5,
            500,
            time_col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
            None,
        );
        draw_text_aligned_ex(
            rt,
            dwrite,
            &fmt_total_or_remaining(pos, dur),
            bx + bw - pad - time_w,
            scrub_y - 8.0,
            time_w,
            16.0,
            &self.ui_font,
            11.5,
            500,
            time_col,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            true,
            None,
        );

        let track_x = bx + pad + time_w + 8.0;
        let track_w = (bw - pad * 2.0 - time_w * 2.0 - 16.0).max(80.0);
        let scrub_hit = D2D_RECT_F {
            left: track_x - 4.0,
            top: scrub_y - 10.0,
            right: track_x + track_w + 4.0,
            bottom: scrub_y + 14.0,
        };
        self.scrub_rect = scrub_hit;
        self.hit_rects.push(HitRect {
            rect: scrub_hit,
            id: HitId::MediaScrub,
        });

        let fill_col = D2D1_COLOR_F { a: op1, ..fg };
        let empty_col = D2D1_COLOR_F {
            a: track_col.a * op1,
            ..track_col
        };

        // Smooth continuous 5px rounded pill scrubber with circular orb thumb on hover/drag
        let scrub_active = self.dragging_scrub || self.hover_hit == Some(HitId::MediaScrub);
        let bar_h = 5.0;
        let bar_r = bar_h * 0.5;
        let bar_y = scrub_y + 1.0 - bar_r;
        fill_rounded_rect(rt, track_x, bar_y, track_w, bar_h, bar_r, empty_col);
        let fill_w = (track_w * frac).max(if frac > 0.005 { 5.0 } else { 0.0 });
        if fill_w > 0.5 {
            fill_rounded_rect(rt, track_x, bar_y, fill_w, bar_h, bar_r, fill_col);
        }
        let orb_x = track_x + (track_w * frac).clamp(4.0, (track_w - 4.0).max(4.0));
        let orb_y = scrub_y + 1.0;
        if scrub_active {
            fill_circle(
                rt,
                orb_x,
                orb_y,
                10.5,
                D2D1_COLOR_F { a: 0.16 * op1, ..fill_col },
            );
            fill_circle(rt, orb_x, orb_y, 7.0, fill_col);
        }

        // Tier 2: compact transport row
        let trans_y = 118.0 + dy2;
        let cx = bx + bw * 0.5;

        let lyr_r = D2D_RECT_F {
            left: bx + pad,
            top: trans_y - 11.0,
            right: bx + pad + 30.0,
            bottom: trans_y + 11.0,
        };
        if self.config.lyrics_enabled || self.hover_hit == Some(HitId::ToggleLyrics) {
            fill_rounded_rect(
                rt,
                lyr_r.left,
                lyr_r.top,
                30.0,
                22.0,
                11.0,
                if self.config.lyrics_enabled {
                    D2D1_COLOR_F { a: 0.20 * op2, ..fg }
                } else {
                    D2D1_COLOR_F { a: subtle_pill.a * op2, ..subtle_pill }
                },
            );
        }
        draw_lyrics_bubble_icon(
            d2d,
            rt,
            lyr_r.left + 15.0,
            trans_y,
            16.0,
            if self.config.lyrics_enabled {
                D2D1_COLOR_F { a: op2, ..fg }
            } else {
                D2D1_COLOR_F { a: 0.65 * op2, ..muted }
            },
        );
        self.hit_rects.push(HitRect {
            rect: lyr_r,
            id: HitId::ToggleLyrics,
        });

        let prev_s = self.press_scale_for(HitId::MediaPrev);
        let prev_cx = cx - 62.0;
        let prev_r = D2D_RECT_F {
            left: prev_cx - 16.0,
            top: trans_y - 16.0,
            right: prev_cx + 16.0,
            bottom: trans_y + 16.0,
        };
        if self.hover_hit == Some(HitId::MediaPrev) {
            fill_circle(
                rt,
                prev_cx,
                trans_y,
                19.0 * prev_s,
                D2D1_COLOR_F { a: 0.12 * op2, ..fg },
            );
        }
        draw_prev_icon(d2d, rt, prev_cx, trans_y, D2D1_COLOR_F { a: op2, ..fg });
        self.hit_rects.push(HitRect {
            rect: prev_r,
            id: HitId::MediaPrev,
        });

        let play_s = self.press_scale_for(HitId::MediaPlayPause);
        let play_r = D2D_RECT_F {
            left: cx - 22.0,
            top: trans_y - 22.0,
            right: cx + 22.0,
            bottom: trans_y + 22.0,
        };
        let play_hover = self.hover_hit == Some(HitId::MediaPlayPause);
        if play_hover {
            fill_circle(rt, cx, trans_y, 19.0 * play_s, D2D1_COLOR_F { a: 0.12 * op2, ..fg });
        } else if is_glass {
            fill_circle(rt, cx, trans_y, 19.0 * play_s, D2D1_COLOR_F { a: 0.07 * op2, ..fg });
        }
        if is_playing {
            draw_pause_bars(
                rt,
                cx,
                trans_y,
                18.0 * play_s,
                D2D1_COLOR_F { a: op2, ..fg },
            );
        } else {
            draw_play_triangle(
                d2d,
                rt,
                cx + 1.5,
                trans_y,
                19.0 * play_s,
                D2D1_COLOR_F { a: op2, ..fg },
            );
        }
        self.hit_rects.push(HitRect {
            rect: play_r,
            id: HitId::MediaPlayPause,
        });

        let next_s = self.press_scale_for(HitId::MediaNext);
        let next_cx = cx + 62.0;
        let next_r = D2D_RECT_F {
            left: next_cx - 16.0,
            top: trans_y - 16.0,
            right: next_cx + 16.0,
            bottom: trans_y + 16.0,
        };
        if self.hover_hit == Some(HitId::MediaNext) {
            fill_circle(
                rt,
                next_cx,
                trans_y,
                19.0 * next_s,
                D2D1_COLOR_F { a: 0.12 * op2, ..fg },
            );
        }
        draw_next_icon(d2d, rt, next_cx, trans_y, D2D1_COLOR_F { a: op2, ..fg });
        self.hit_rects.push(HitRect {
            rect: next_r,
            id: HitId::MediaNext,
        });

        let out_r = D2D_RECT_F {
            left: bx + bw - pad - 28.0,
            top: trans_y - 13.0,
            right: bx + bw - pad,
            bottom: trans_y + 13.0,
        };
        if self.hover_hit == Some(HitId::TabAudio) {
            fill_circle(
                rt,
                out_r.left + 14.0,
                trans_y,
                13.0,
                D2D1_COLOR_F { a: 0.10 * op2, ..fg },
            );
        }
        draw_airplay_audio_icon(
            d2d,
            rt,
            out_r.left + 14.0,
            trans_y,
            14.0,
            if self.hover_hit == Some(HitId::TabAudio) {
                D2D1_COLOR_F { a: op2, ..fg }
            } else {
                D2D1_COLOR_F { a: 0.65 * op2, ..muted }
            },
        );
        self.hit_rects.push(HitRect {
            rect: out_r,
            id: HitId::TabAudio,
        });

        // Optional synced lyrics strip only when the card grows above the compact size
        if self.config.lyrics_enabled && bh >= 204.0 {
            let lyr_box_col = if is_glass {
                hex_color("#FFFFFF", 0.08 * op2)
            } else {
                subtle_pill
            };
            fill_squircle_rect(
                d2d,
                rt,
                bx + pad,
                148.0,
                bw - pad * 2.0,
                32.0,
                12.0,
                lyr_box_col,
            );
            if let Some((_prev, cur, next)) = self.media.current_lyric_line() {
                draw_text_aligned_ex(
                    rt,
                    dwrite,
                    cur,
                    bx + pad + 8.0,
                    149.0,
                    bw - pad * 2.0 - 16.0,
                    15.0,
                    &self.ui_font,
                    11.0,
                    600,
                    D2D1_COLOR_F { a: op2, ..fg },
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    false,
                    None,
                );
                if let Some(nx) = next {
                    draw_text_aligned_ex(
                        rt,
                        dwrite,
                        nx,
                        bx + pad + 8.0,
                        164.0,
                        bw - pad * 2.0 - 16.0,
                        14.0,
                        &self.ui_font,
                        9.5,
                        400,
                        D2D1_COLOR_F { a: op2, ..muted },
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        false,
                        None,
                    );
                }
            } else {
                let st = if self.media.lyrics_status.is_empty() {
                    "No lyrics found"
                } else {
                    self.media.lyrics_status.as_str()
                };
                draw_text_aligned_ex(
                    rt,
                    dwrite,
                    st,
                    bx + pad + 8.0,
                    152.0,
                    bw - pad * 2.0 - 16.0,
                    24.0,
                    &self.ui_font,
                    11.0,
                    400,
                    D2D1_COLOR_F { a: op2, ..muted },
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    false,
                    None,
                );
            }
        }
    }

    pub(super) unsafe fn draw_controls_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        if self.controls_subpage == 1 || self.controls_subpage == 2 {
            let is_wifi = self.controls_subpage == 1;
            let x0 = bx + 20.0;
            let w0 = bw - 40.0;
            let hdr_y = 42.0;

            // Back pill: "< Wi-Fi" or "< Bluetooth"
            let back_rect = D2D_RECT_F {
                left: x0,
                top: hdr_y,
                right: x0 + 132.0,
                bottom: hdr_y + 26.0,
            };
            fill_rounded_rect(rt, back_rect.left, back_rect.top, 132.0, 26.0, 13.0, subtle_pill);
            draw_text_aligned(
                rt,
                dwrite,
                if is_wifi { "‹  Wi-Fi" } else { "‹  Bluetooth" },
                back_rect.left + 10.0,
                back_rect.top,
                114.0,
                26.0,
                &self.ui_font,
                11.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            self.hit_rects.push(HitRect {
                rect: back_rect,
                id: HitId::ControlsBack,
            });

            // Right ON/OFF radio toggle pill
            let on = if is_wifi { self.wifi_connected } else { self.bluetooth_on };
            let tog_w = 56.0;
            let tog_rect = D2D_RECT_F {
                left: x0 + w0 - tog_w,
                top: hdr_y,
                right: x0 + w0,
                bottom: hdr_y + 26.0,
            };
            fill_rounded_rect(
                rt,
                tog_rect.left,
                tog_rect.top,
                tog_w,
                26.0,
                13.0,
                if on { active_pill } else { subtle_pill },
            );
            draw_text_aligned(
                rt,
                dwrite,
                if on { "On" } else { "Off" },
                tog_rect.left,
                tog_rect.top,
                tog_w,
                26.0,
                &self.ui_font,
                10.5,
                600,
                if on { active_text } else { muted },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: tog_rect,
                id: if is_wifi { HitId::TileWifi } else { HitId::TileBluetooth },
            });

            let list_y = hdr_y + 32.0;
            let row_h = 30.0;
            if is_wifi {
                if self.wifi_networks.is_empty() {
                    draw_text_aligned(
                        rt,
                        dwrite,
                        if self.wifi_connected { "Scanning networks…" } else { "Wi-Fi is turned off" },
                        x0,
                        list_y + 24.0,
                        w0,
                        24.0,
                        &self.ui_font,
                        11.0,
                        500,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                    );
                } else {
                    for (idx, net) in self.wifi_networks.iter().take(3).enumerate() {
                        let ry = list_y + (idx as f32) * (row_h + 4.0);
                        let row_r = D2D_RECT_F {
                            left: x0,
                            top: ry,
                            right: x0 + w0,
                            bottom: ry + row_h,
                        };
                        fill_rounded_rect(
                            rt,
                            row_r.left,
                            row_r.top,
                            w0,
                            row_h,
                            10.0,
                            if net.connected {
                                D2D1_COLOR_F { a: 0.16, ..accent }
                            } else {
                                subtle_pill
                            },
                        );
                        draw_wifi_icon(d2d, rt, x0 + 16.0, ry + row_h * 0.5, 13.0, fg);
                        draw_text_aligned(
                            rt,
                            dwrite,
                            &net.ssid,
                            x0 + 32.0,
                            ry + 2.0,
                            w0 - 122.0,
                            14.0,
                            &self.ui_font,
                            10.5,
                            600,
                            fg,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                        let sub = if net.connected {
                            if net.secured { "Connected · Secured" } else { "Connected" }
                        } else if !net.profile_name.is_empty() {
                            "Saved"
                        } else {
                            "Available"
                        };
                        draw_text_aligned(
                            rt,
                            dwrite,
                            sub,
                            x0 + 32.0,
                            ry + 15.0,
                            w0 - 122.0,
                            12.0,
                            &self.mono_font,
                            8.5,
                            400,
                            muted,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                        let btn_w = 76.0;
                        let btn_r = D2D_RECT_F {
                            left: x0 + w0 - btn_w - 6.0,
                            top: ry + 4.0,
                            right: x0 + w0 - 6.0,
                            bottom: ry + row_h - 4.0,
                        };
                        fill_rounded_rect(
                            rt,
                            btn_r.left,
                            btn_r.top,
                            btn_w,
                            row_h - 8.0,
                            11.0,
                            if net.connected { subtle_pill } else { active_pill },
                        );
                        draw_text_aligned(
                            rt,
                            dwrite,
                            if net.connected { "Disconnect" } else { "Connect" },
                            btn_r.left,
                            btn_r.top,
                            btn_w,
                            row_h - 8.0,
                            &self.ui_font,
                            9.5,
                            600,
                            if net.connected { fg } else { active_text },
                            DWRITE_TEXT_ALIGNMENT_CENTER,
                        );
                        self.hit_rects.push(HitRect {
                            rect: btn_r,
                            id: HitId::WifiConnectIdx(idx),
                        });
                    }
                }
            } else if self.bt_devices.is_empty() {
                draw_text_aligned(
                    rt,
                    dwrite,
                    if self.bluetooth_on { "No paired devices found" } else { "Bluetooth is turned off" },
                    x0,
                    list_y + 24.0,
                    w0,
                    24.0,
                    &self.ui_font,
                    11.0,
                    500,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
            } else {
                for (idx, dev) in self.bt_devices.iter().take(3).enumerate() {
                    let ry = list_y + (idx as f32) * (row_h + 4.0);
                    let row_r = D2D_RECT_F {
                        left: x0,
                        top: ry,
                        right: x0 + w0,
                        bottom: ry + row_h,
                    };
                    fill_rounded_rect(
                        rt,
                        row_r.left,
                        row_r.top,
                        w0,
                        row_h,
                        10.0,
                        if dev.connected {
                            D2D1_COLOR_F { a: 0.16, ..accent }
                        } else {
                            subtle_pill
                        },
                    );
                    draw_bluetooth_icon(d2d, rt, x0 + 16.0, ry + row_h * 0.5, 13.0, fg);
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &dev.name,
                        x0 + 32.0,
                        ry + 2.0,
                        w0 - 122.0,
                        14.0,
                        &self.ui_font,
                        10.5,
                        600,
                        fg,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        if dev.connected { "Connected" } else { "Not connected" },
                        x0 + 32.0,
                        ry + 15.0,
                        w0 - 122.0,
                        12.0,
                        &self.mono_font,
                        8.5,
                        400,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    let btn_w = 76.0;
                    let btn_r = D2D_RECT_F {
                        left: x0 + w0 - btn_w - 6.0,
                        top: ry + 4.0,
                        right: x0 + w0 - 6.0,
                        bottom: ry + row_h - 4.0,
                    };
                    fill_rounded_rect(
                        rt,
                        btn_r.left,
                        btn_r.top,
                        btn_w,
                        row_h - 8.0,
                        11.0,
                        if dev.connected { subtle_pill } else { active_pill },
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        if dev.connected { "Disconnect" } else { "Connect" },
                        btn_r.left,
                        btn_r.top,
                        btn_w,
                        row_h - 8.0,
                        &self.ui_font,
                        9.5,
                        600,
                        if dev.connected { fg } else { active_text },
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                    );
                    self.hit_rects.push(HitRect {
                        rect: btn_r,
                        id: HitId::BtConnectIdx(idx),
                    });
                }
            }
            return;
        }

        // Left: two slim 36x124 vertical bars (Brightness | Volume)
        let slider_h = 124.0;
        let slider_w = 36.0;
        let top = 42.0;
        let b_rect = D2D_RECT_F {
            left: bx + 20.0,
            top,
            right: bx + 20.0 + slider_w,
            bottom: top + slider_h,
        };
        self.bright_rect = b_rect;
        self.hit_rects.push(HitRect {
            rect: b_rect,
            id: HitId::BrightSlider,
        });
        draw_vertical_pill_slider(
            d2d,
            rt,
            dwrite,
            b_rect,
            (self.brightness_pct as f32 / 100.0).clamp(0.0, 1.0),
            &if self.brightness_supported {
                format!("{}%", self.brightness_pct)
            } else {
                "N/A".to_string()
            },
            &self.mono_font,
            subtle_pill,
            fg,
            active_text,
            muted,
            false,
            false,
        );

        let v_rect = D2D_RECT_F {
            left: bx + 64.0,
            top,
            right: bx + 64.0 + slider_w,
            bottom: top + slider_h,
        };
        self.vol_rect = v_rect;
        self.hit_rects.push(HitRect {
            rect: v_rect,
            id: HitId::VolSlider,
        });
        let v_frac = if self.volume_muted { 0.0 } else { self.volume };
        draw_vertical_pill_slider(
            d2d,
            rt,
            dwrite,
            v_rect,
            v_frac,
            &format!("{}%", (v_frac * 100.0).round() as u32),
            &self.mono_font,
            subtle_pill,
            fg,
            active_text,
            muted,
            true,
            self.volume_muted,
        );

        // Right: compact 2x2 pill toggles (Wi-Fi split, Bluetooth split, Focus, Night)
        let gx = bx + 108.0;
        let gw = bw - 130.0;
        let gap = 8.0;
        let tile_w = (gw - gap) / 2.0;
        let tile_h = 40.0;
        let wifi_sub = self
            .wifi_networks
            .iter()
            .find(|n| n.connected)
            .map(|n| n.ssid.clone())
            .unwrap_or_else(|| if self.wifi_connected { "On".to_string() } else { "Off".to_string() });
        let bt_sub = self
            .bt_devices
            .iter()
            .find(|d| d.connected)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| if self.bluetooth_on { "On".to_string() } else { "Off".to_string() });
        let tiles: [(&str, String, bool, HitId, Option<HitId>); 4] = [
            (
                "Wi-Fi",
                wifi_sub,
                self.wifi_connected,
                HitId::TileWifi,
                Some(HitId::TileWifiDetail),
            ),
            (
                "Bluetooth",
                bt_sub,
                self.bluetooth_on,
                HitId::TileBluetooth,
                Some(HitId::TileBluetoothDetail),
            ),
            (
                "Focus",
                if self.dnd_active { "On".to_string() } else { "Off".to_string() },
                self.dnd_active,
                HitId::TileDnd,
                None,
            ),
            (
                "Night",
                if self.night_light_on { "On".to_string() } else { "Off".to_string() },
                self.night_light_on,
                HitId::TileNightLight,
                None,
            ),
        ];

        for (idx, (title, sub, active, hid, detail_hid)) in tiles.iter().enumerate() {
            let col = idx % 2;
            let row = idx / 2;
            let tx = gx + (col as f32) * (tile_w + gap);
            let ty = 42.0 + (row as f32) * (tile_h + 8.0);
            fill_squircle_rect(
                d2d,
                rt,
                tx,
                ty,
                tile_w,
                tile_h,
                13.0,
                if *active {
                    D2D1_COLOR_F { a: 0.16, ..accent }
                } else {
                    subtle_pill
                },
            );
            let badge_bg = if *active {
                active_pill
            } else {
                D2D1_COLOR_F { a: 0.14, ..fg }
            };
            let badge_fg = if *active { active_text } else { fg };
            fill_circle(rt, tx + 19.0, ty + 20.0, 13.0, badge_bg);
            match idx {
                0 => draw_wifi_icon(d2d, rt, tx + 19.0, ty + 20.0, 14.0, badge_fg),
                1 => draw_bluetooth_icon(d2d, rt, tx + 19.0, ty + 20.0, 14.0, badge_fg),
                2 => draw_moon_icon(d2d, rt, tx + 19.0, ty + 20.0, 14.0, badge_fg),
                _ => draw_sun_icon(d2d, rt, tx + 19.0, ty + 20.0, badge_fg),
            }
            let right_pad = if detail_hid.is_some() { 26.0 } else { 6.0 };
            draw_text_aligned(
                rt,
                dwrite,
                title,
                tx + 38.0,
                ty + 6.0,
                tile_w - 38.0 - right_pad,
                15.0,
                &self.ui_font,
                11.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned(
                rt,
                dwrite,
                sub,
                tx + 38.0,
                ty + 21.0,
                tile_w - 38.0 - right_pad,
                13.0,
                &self.mono_font,
                8.5,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            if let Some(dhid) = detail_hid {
                let split_x = tx + tile_w - 24.0;
                fill_rounded_rect(
                    rt,
                    split_x,
                    ty + 8.0,
                    1.0,
                    tile_h - 16.0,
                    0.5,
                    D2D1_COLOR_F { a: 0.14, ..fg },
                );
                draw_text_aligned(
                    rt,
                    dwrite,
                    "›",
                    split_x,
                    ty,
                    24.0,
                    tile_h,
                    &self.ui_font,
                    14.0,
                    600,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
                self.hit_rects.push(HitRect {
                    rect: D2D_RECT_F {
                        left: tx,
                        top: ty,
                        right: split_x,
                        bottom: ty + tile_h,
                    },
                    id: *hid,
                });
                self.hit_rects.push(HitRect {
                    rect: D2D_RECT_F {
                        left: split_x,
                        top: ty,
                        right: tx + tile_w,
                        bottom: ty + tile_h,
                    },
                    id: *dhid,
                });
            } else {
                self.hit_rects.push(HitRect {
                    rect: D2D_RECT_F {
                        left: tx,
                        top: ty,
                        right: tx + tile_w,
                        bottom: ty + tile_h,
                    },
                    id: *hid,
                });
            }
        }

        // Slim bottom power row inside y <= 166
        let py = 138.0;
        let pw = gw;
        fill_rounded_rect(rt, gx, py, pw, 28.0, 14.0, subtle_pill);
        let seg_w = (pw - 6.0) / 3.0;
        let modes = [
            ("battery", "Saver", 0u8),
            ("balanced", "Balanced", 1u8),
            ("performance", "Perf", 2u8),
        ];
        for (key, lbl, idx) in modes {
            let sx = gx + 3.0 + (idx as f32) * seg_w;
            let sr = D2D_RECT_F {
                left: sx,
                top: py + 3.0,
                right: sx + seg_w,
                bottom: py + 25.0,
            };
            let is_sel = self.power_mode == key;
            if is_sel {
                fill_rounded_rect(rt, sr.left, sr.top, seg_w, 22.0, 11.0, active_pill);
            }
            draw_text_aligned(
                rt,
                dwrite,
                lbl,
                sr.left,
                sr.top,
                seg_w,
                22.0,
                &self.ui_font,
                10.0,
                if is_sel { 600 } else { 500 },
                if is_sel { active_text } else { muted },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: sr,
                id: HitId::PowerMode(idx),
            });
        }
    }

    pub(super) unsafe fn draw_audio_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        _accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        _active_pill: D2D1_COLOR_F,
        _active_text: D2D1_COLOR_F,
    ) {
        // Left: compact mic status/timer badge OR live Camera Mirror preview (y 42..142)
        let lx = bx + 20.0;
        let lw = 112.0;
        fill_squircle_rect(d2d, rt, lx, 42.0, lw, 100.0, 16.0, subtle_pill);

        if self.camera_mirror_active {
            let cam_r = D2D_RECT_F {
                left: lx + 6.0,
                top: 46.0,
                right: lx + lw - 6.0,
                bottom: 110.0,
            };
            if let Some(ref frame) = self.camera_frame {
                draw_bgra_thumb_rounded(d2d, rt, frame, cam_r, 11.0);
                fill_rounded_rect(
                    rt,
                    cam_r.left + 4.0,
                    cam_r.top + 4.0,
                    42.0,
                    13.0,
                    6.5,
                    hex_color("#000000", 0.62),
                );
                draw_text_aligned(
                    rt,
                    dwrite,
                    "MIRROR",
                    cam_r.left + 4.0,
                    cam_r.top + 4.0,
                    42.0,
                    13.0,
                    &self.mono_font,
                    7.5,
                    700,
                    hex_color("#22C55E", 1.0),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
            } else {
                let st = if self.camera_status.is_empty() {
                    "Starting camera..."
                } else {
                    self.camera_status.as_str()
                };
                draw_text_aligned(
                    rt,
                    dwrite,
                    st,
                    cam_r.left + 4.0,
                    cam_r.top + 18.0,
                    lw - 20.0,
                    28.0,
                    &self.ui_font,
                    9.5,
                    500,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
            }
            self.hit_rects.push(HitRect {
                rect: cam_r,
                id: HitId::AudioCameraMirror,
            });
        } else {
            let call_lbl = if self.call_active {
                format!("{:02}:{:02}", self.call_seconds / 60, self.call_seconds % 60)
            } else {
                "IDLE".to_string()
            };
            draw_text_aligned(
                rt,
                dwrite,
                &call_lbl,
                lx + 8.0,
                46.0,
                lw - 16.0,
                14.0,
                &self.mono_font,
                9.5,
                600,
                if self.call_active {
                    hex_color("#22C55E", 1.0)
                } else {
                    muted
                },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );

            let mic_s = self.press_scale_for(HitId::QuickMicMute);
            let mic_cx = lx + lw * 0.5;
            let mic_cy = 84.0;
            let mic_r = 22.0 * mic_s;
            let mic_col = if self.mic_muted {
                hex_color("#EF4444", 1.0)
            } else {
                hex_color("#22C55E", 1.0)
            };
            fill_circle(rt, mic_cx, mic_cy, mic_r, D2D1_COLOR_F { a: 0.18, ..mic_col });
            stroke_circle(rt, mic_cx, mic_cy, mic_r, 1.4, mic_col);
            draw_mic_icon(d2d, rt, mic_cx, mic_cy - 3.0, 14.0 * mic_s, self.mic_muted, mic_col);
            draw_text_aligned(
                rt,
                dwrite,
                if self.mic_muted { "MUTED" } else { "LIVE" },
                mic_cx - 28.0,
                mic_cy + 7.0,
                56.0,
                12.0,
                &self.mono_font,
                8.0,
                700,
                mic_col,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: D2D_RECT_F {
                    left: mic_cx - 24.0,
                    top: mic_cy - 24.0,
                    right: mic_cx + 24.0,
                    bottom: mic_cy + 24.0,
                },
                id: HitId::QuickMicMute,
            });
        }

        let test_r = D2D_RECT_F {
            left: lx + 10.0,
            top: 114.0,
            right: lx + lw - 10.0,
            bottom: 134.0,
        };
        fill_rounded_rect(
            rt,
            test_r.left,
            test_r.top,
            lw - 20.0,
            20.0,
            10.0,
            D2D1_COLOR_F { a: 0.10, ..fg },
        );
        draw_text_aligned(
            rt,
            dwrite,
            "Test Chime",
            test_r.left,
            test_r.top,
            lw - 20.0,
            20.0,
            &self.ui_font,
            10.0,
            500,
            fg,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: test_r,
            id: HitId::AudioTestChime,
        });

        // Right: compact stacked Output pills + Input pills
        let rx = lx + lw + 12.0;
        let rw = bw - (rx - bx) - 22.0;
        draw_text_aligned(
            rt,
            dwrite,
            "OUTPUT",
            rx,
            42.0,
            (rw - 126.0).max(40.0),
            12.0,
            &self.mono_font,
            8.5,
            600,
            muted,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );
        let cam_r = D2D_RECT_F {
            left: rx + rw - 118.0,
            top: 40.0,
            right: rx + rw - 64.0,
            bottom: 58.0,
        };
        fill_rounded_rect(
            rt,
            cam_r.left,
            cam_r.top,
            54.0,
            18.0,
            9.0,
            if self.camera_mirror_active {
                D2D1_COLOR_F { a: 0.22, ..hex_color("#22C55E", 1.0) }
            } else {
                D2D1_COLOR_F { a: 0.08, ..fg }
            },
        );
        draw_text_aligned(
            rt,
            dwrite,
            if self.camera_mirror_active { "Cam ON" } else { "Mirror" },
            cam_r.left,
            cam_r.top,
            54.0,
            18.0,
            &self.ui_font,
            8.5,
            if self.camera_mirror_active { 600 } else { 500 },
            if self.camera_mirror_active {
                hex_color("#22C55E", 1.0)
            } else if self.has_camera {
                fg
            } else {
                muted
            },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: cam_r,
            id: HitId::AudioCameraMirror,
        });

        let snd_r = D2D_RECT_F {
            left: rx + rw - 60.0,
            top: 40.0,
            right: rx + rw,
            bottom: 58.0,
        };
        fill_rounded_rect(
            rt,
            snd_r.left,
            snd_r.top,
            60.0,
            18.0,
            9.0,
            D2D1_COLOR_F { a: 0.08, ..fg },
        );
        draw_text_aligned(
            rt,
            dwrite,
            "Sound ↗",
            snd_r.left,
            snd_r.top,
            60.0,
            18.0,
            &self.ui_font,
            8.5,
            400,
            muted,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: snd_r,
            id: HitId::AudioOpenSound,
        });

        let mut ry = 56.0;
        for (idx, dev) in self.render_devices.iter().take(2).enumerate() {
            let dr = D2D_RECT_F {
                left: rx,
                top: ry,
                right: rx + rw,
                bottom: ry + 20.0,
            };
            fill_rounded_rect(
                rt,
                dr.left,
                dr.top,
                rw,
                20.0,
                9.0,
                if dev.is_default {
                    D2D1_COLOR_F { a: 0.16, ..fg }
                } else {
                    subtle_pill
                },
            );
            fill_circle(
                rt,
                dr.left + 11.0,
                dr.top + 10.0,
                2.8,
                if dev.is_default {
                    hex_color("#22C55E", 1.0)
                } else {
                    D2D1_COLOR_F { a: 0.25, ..muted }
                },
            );
            draw_text_aligned(
                rt,
                dwrite,
                &dev.name,
                dr.left + 20.0,
                dr.top,
                rw - 28.0,
                20.0,
                &self.ui_font,
                10.0,
                if dev.is_default { 600 } else { 400 },
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            self.hit_rects.push(HitRect {
                rect: dr,
                id: HitId::AudioPickRender(idx),
            });
            ry += 23.0;
        }

        draw_text_aligned(
            rt,
            dwrite,
            "INPUT",
            rx,
            101.0,
            rw,
            12.0,
            &self.mono_font,
            8.5,
            600,
            muted,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );
        let cap_count = self.capture_devices.len().min(2).max(1);
        let cap_gap = 6.0;
        let cap_w = (rw - cap_gap * (cap_count as f32 - 1.0)) / (cap_count as f32);
        for (idx, dev) in self.capture_devices.iter().take(2).enumerate() {
            let cx = rx + (idx as f32) * (cap_w + cap_gap);
            let dr = D2D_RECT_F {
                left: cx,
                top: 116.0,
                right: cx + cap_w,
                bottom: 138.0,
            };
            fill_rounded_rect(
                rt,
                dr.left,
                dr.top,
                cap_w,
                22.0,
                10.0,
                if dev.is_default {
                    D2D1_COLOR_F { a: 0.16, ..fg }
                } else {
                    subtle_pill
                },
            );
            fill_circle(
                rt,
                dr.left + 10.0,
                dr.top + 11.0,
                2.8,
                if dev.is_default {
                    hex_color("#22C55E", 1.0)
                } else {
                    D2D1_COLOR_F { a: 0.25, ..muted }
                },
            );
            draw_text_aligned(
                rt,
                dwrite,
                &dev.name,
                dr.left + 18.0,
                dr.top,
                cap_w - 24.0,
                22.0,
                &self.ui_font,
                9.5,
                if dev.is_default { 600 } else { 400 },
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            self.hit_rects.push(HitRect {
                rect: dr,
                id: HitId::AudioPickCapture(idx),
            });
        }
        if self.capture_devices.is_empty() {
            draw_text_aligned(
                rt,
                dwrite,
                "No input device",
                rx,
                116.0,
                rw,
                22.0,
                &self.ui_font,
                10.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
        }
    }

    pub(super) unsafe fn draw_capture_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        _accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
    ) {
        // Top row: Shot | Snip | Record pills (y 42..82)
        let gap = 8.0;
        let card_w = (bw - 40.0 - gap * 2.0) / 3.0;
        let rec_lbl = if self.capture_recording {
            format!("{:02}:{:02}", self.capture_rec_seconds / 60, self.capture_rec_seconds % 60)
        } else {
            "Record MP4".to_string()
        };
        let actions = [
            ("Shot", "Clipboard", false, HitId::CaptureScreenshot),
            ("Snip", "Region", false, HitId::CaptureSnip),
            (
                if self.capture_recording { "Stop" } else { "Record" },
                &rec_lbl,
                self.capture_recording,
                HitId::CaptureRecordToggle,
            ),
        ];
        for (idx, (title, sub, active, hid)) in actions.iter().enumerate() {
            let cx = bx + 20.0 + (idx as f32) * (card_w + gap);
            let r = D2D_RECT_F {
                left: cx,
                top: 42.0,
                right: cx + card_w,
                bottom: 82.0,
            };
            let bg_c = if *active {
                hex_color("#EF4444", 0.24)
            } else {
                subtle_pill
            };
            fill_squircle_rect(d2d, rt, r.left, r.top, card_w, 40.0, 13.0, bg_c);
            draw_text_aligned(
                rt,
                dwrite,
                title,
                r.left + 6.0,
                r.top + 4.0,
                card_w - 12.0,
                17.0,
                &self.ui_font,
                12.0,
                600,
                if *active { hex_color("#FCA5A5", 1.0) } else { fg },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            draw_text_aligned(
                rt,
                dwrite,
                sub,
                r.left + 6.0,
                r.top + 20.0,
                card_w - 12.0,
                14.0,
                &self.mono_font,
                9.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect { rect: r, id: *hid });
        }

        draw_text_aligned(
            rt,
            dwrite,
            "QUICK APPS",
            bx + 20.0,
            89.0,
            bw - 40.0,
            12.0,
            &self.mono_font,
            8.5,
            600,
            muted,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );

        // Single compact 4-slot Quick Apps row (y 104..140)
        let qgap = 6.0;
        let app_w = (bw - 40.0 - qgap * 3.0) / 4.0;
        let app_h = 36.0;
        for slot in 0..4usize {
            let ax = bx + 20.0 + (slot as f32) * (app_w + qgap);
            let ay = 104.0;
            let r = D2D_RECT_F {
                left: ax,
                top: ay,
                right: ax + app_w,
                bottom: ay + app_h,
            };
            fill_squircle_rect(d2d, rt, ax, ay, app_w, app_h, 11.0, subtle_pill);
            if let Some(app) = self.config.quick_apps.get(slot).filter(|a| !a.exe_path.is_empty()) {
                if let Some(icon) = self.quick_app_icons.get(&app.exe_path) {
                    draw_bgra_thumb_rounded(
                        d2d,
                        rt,
                        icon,
                        D2D_RECT_F {
                            left: ax + 7.0,
                            top: ay + 8.0,
                            right: ax + 27.0,
                            bottom: ay + 28.0,
                        },
                        5.0,
                    );
                } else {
                    fill_rounded_rect(
                        rt,
                        ax + 7.0,
                        ay + 8.0,
                        20.0,
                        20.0,
                        5.0,
                        D2D1_COLOR_F { a: 0.14, ..fg },
                    );
                }
                draw_text_aligned(
                    rt,
                    dwrite,
                    &app.name,
                    ax + 31.0,
                    ay,
                    app_w - 35.0,
                    app_h,
                    &self.ui_font,
                    10.0,
                    500,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
                self.hit_rects.push(HitRect {
                    rect: r,
                    id: HitId::QuickAppLaunch(slot),
                });
            } else {
                draw_text_aligned(
                    rt,
                    dwrite,
                    "+ Slot",
                    ax + 4.0,
                    ay,
                    app_w - 8.0,
                    app_h,
                    &self.mono_font,
                    9.0,
                    400,
                    D2D1_COLOR_F { a: 0.5, ..muted },
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
                self.hit_rects.push(HitRect {
                    rect: r,
                    id: HitId::TileStudio,
                });
            }
        }
    }

    pub(super) unsafe fn draw_bento_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        if self.bento_focus_mode {
            let back_r = D2D_RECT_F {
                left: bx + bw - 88.0,
                top: 8.0,
                right: bx + bw - 20.0,
                bottom: 28.0,
            };
            fill_rounded_rect(rt, back_r.left, back_r.top, 66.0, 20.0, 10.0, subtle_pill);
            draw_text_aligned(
                rt,
                dwrite,
                "← Bento",
                back_r.left,
                back_r.top,
                66.0,
                20.0,
                &self.ui_font,
                10.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: back_r,
                id: HitId::BentoBellFocus,
            });
            self.draw_focus_tab(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            );
            return;
        }

        let gap = 8.0;
        let card_w = (bw - 40.0 - gap) / 2.0;
        let card_h = 46.0;

        for slot in 0..4usize {
            let kind = self
                .config
                .bento_cards
                .get(slot)
                .map(|s| s.as_str())
                .unwrap_or(match slot {
                    0 => "worldclock",
                    1 => "todo",
                    2 => "weather",
                    _ => "battery",
                });
            let col = slot % 2;
            let row = slot / 2;
            let cx = bx + 20.0 + (col as f32) * (card_w + gap);
            let cy = 42.0 + (row as f32) * (card_h + 6.0);
            let cr = D2D_RECT_F {
                left: cx,
                top: cy,
                right: cx + card_w,
                bottom: cy + card_h,
            };
            fill_squircle_rect(d2d, rt, cx, cy, card_w, card_h, 14.0, subtle_pill);
            self.hit_rects.push(HitRect {
                rect: cr,
                id: HitId::BentoCard(slot),
            });

            match kind {
                "worldclock" => {
                    let lt = GetLocalTime();
                    let h12 = if lt.wHour == 0 {
                        12
                    } else if lt.wHour > 12 {
                        lt.wHour - 12
                    } else {
                        lt.wHour
                    };
                    let ampm = if lt.wHour >= 12 { "PM" } else { "AM" };
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &format!("{}:{:02} {}", h12, lt.wMinute, ampm),
                        cx + 12.0,
                        cy + 6.0,
                        card_w - 24.0,
                        20.0,
                        &self.ui_font,
                        15.0,
                        700,
                        fg,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &self.bento_worldclock,
                        cx + 12.0,
                        cy + 26.0,
                        card_w - 24.0,
                        14.0,
                        &self.mono_font,
                        8.5,
                        500,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                }
                "todo" => {
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &format!(
                            "TO-DO · {}",
                            self.config.todo_items.iter().filter(|t| !t.done).count()
                        ),
                        cx + 12.0,
                        cy + 5.0,
                        card_w - 24.0,
                        12.0,
                        &self.mono_font,
                        8.0,
                        600,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    let mut ty = cy + 19.0;
                    for todo in self.config.todo_items.iter().take(1) {
                        let tr = D2D_RECT_F {
                            left: cx + 8.0,
                            top: ty,
                            right: cx + card_w - 8.0,
                            bottom: ty + 20.0,
                        };
                        stroke_rounded_rect(
                            rt,
                            cx + 12.0,
                            ty + 4.0,
                            10.0,
                            10.0,
                            3.0,
                            1.1,
                            if todo.done { accent } else { muted },
                        );
                        if todo.done {
                            fill_rounded_rect(rt, cx + 14.2, ty + 6.2, 5.6, 5.6, 2.0, accent);
                        }
                        draw_text_aligned(
                            rt,
                            dwrite,
                            &todo.text,
                            cx + 27.0,
                            ty,
                            card_w - 38.0,
                            18.0,
                            &self.ui_font,
                            10.0,
                            400,
                            if todo.done { muted } else { fg },
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                        self.hit_rects.push(HitRect {
                            rect: tr,
                            id: HitId::BentoTodoToggle(todo.id),
                        });
                        ty += 20.0;
                    }
                    if self.config.todo_items.is_empty() {
                        draw_text_aligned(
                            rt,
                            dwrite,
                            "No tasks",
                            cx + 12.0,
                            cy + 20.0,
                            card_w - 24.0,
                            16.0,
                            &self.ui_font,
                            10.0,
                            400,
                            muted,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                    }
                }
                "weather" => {
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &self.bento_weather_temp,
                        cx + 12.0,
                        cy + 5.0,
                        card_w - 24.0,
                        20.0,
                        &self.ui_font,
                        15.5,
                        700,
                        fg,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &self.bento_weather_sub,
                        cx + 12.0,
                        cy + 26.0,
                        card_w - 24.0,
                        14.0,
                        &self.ui_font,
                        9.5,
                        400,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                }
                "pc_stats" => {
                    draw_text_aligned(
                        rt,
                        dwrite,
                        "SYSTEM",
                        cx + 12.0,
                        cy + 6.0,
                        card_w - 24.0,
                        12.0,
                        &self.mono_font,
                        8.0,
                        600,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &self.bento_pc_stats,
                        cx + 12.0,
                        cy + 22.0,
                        card_w - 24.0,
                        18.0,
                        &self.mono_font,
                        10.0,
                        600,
                        fg,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                }
                "focus_timer" => {
                    let pm = self.focus.remaining_sec / 60;
                    let ps = self.focus.remaining_sec % 60;
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &format!("{:02}:{:02}", pm, ps),
                        cx + 12.0,
                        cy + 5.0,
                        card_w - 24.0,
                        20.0,
                        &self.mono_font,
                        15.5,
                        700,
                        fg,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        if self.focus.pomodoro_running {
                            "Focus Live"
                        } else {
                            "Focus Ready"
                        },
                        cx + 12.0,
                        cy + 26.0,
                        card_w - 24.0,
                        14.0,
                        &self.ui_font,
                        9.5,
                        400,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                }
                "calendar" => {
                    if let Some(ref ev) = self.calendar_next {
                        draw_text_aligned(
                            rt,
                            dwrite,
                            &ev.title,
                            cx + 12.0,
                            cy + 6.0,
                            card_w - 58.0,
                            16.0,
                            &self.ui_font,
                            11.5,
                            600,
                            fg,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                        draw_text_aligned(
                            rt,
                            dwrite,
                            &ev.countdown_label,
                            cx + 12.0,
                            cy + 25.0,
                            card_w - 58.0,
                            14.0,
                            &self.mono_font,
                            9.0,
                            600,
                            if ev.is_live {
                                hex_color("#22C55E", 1.0)
                            } else if ev.is_soon {
                                accent
                            } else {
                                muted
                            },
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                        if !ev.meeting_url.is_empty() {
                            let jr = D2D_RECT_F {
                                left: cx + card_w - 46.0,
                                top: cy + 12.0,
                                right: cx + card_w - 10.0,
                                bottom: cy + 34.0,
                            };
                            fill_rounded_rect(rt, jr.left, jr.top, 36.0, 22.0, 11.0, active_pill);
                            draw_text_aligned(
                                rt,
                                dwrite,
                                "Join",
                                jr.left,
                                jr.top,
                                36.0,
                                22.0,
                                &self.ui_font,
                                9.5,
                                600,
                                active_text,
                                DWRITE_TEXT_ALIGNMENT_CENTER,
                            );
                            self.hit_rects.push(HitRect {
                                rect: jr,
                                id: HitId::CalendarJoin,
                            });
                        }
                    } else {
                        draw_text_aligned(
                            rt,
                            dwrite,
                            "CALENDAR",
                            cx + 12.0,
                            cy + 6.0,
                            card_w - 24.0,
                            12.0,
                            &self.mono_font,
                            8.0,
                            600,
                            muted,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                        draw_text_aligned(
                            rt,
                            dwrite,
                            "No upcoming events",
                            cx + 12.0,
                            cy + 22.0,
                            card_w - 24.0,
                            16.0,
                            &self.ui_font,
                            10.0,
                            400,
                            muted,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        );
                    }
                }
                _ => {
                    let pct_f = (self.battery_pct as f32 / 100.0).clamp(0.0, 1.0);
                    let lbl = if self.has_battery {
                        format!("{}%", self.battery_pct)
                    } else {
                        "AC".to_string()
                    };
                    draw_text_aligned(
                        rt,
                        dwrite,
                        "BATTERY",
                        cx + 12.0,
                        cy + 6.0,
                        card_w - 24.0,
                        12.0,
                        &self.mono_font,
                        8.0,
                        600,
                        muted,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &lbl,
                        cx + 12.0,
                        cy + 18.0,
                        card_w - 24.0,
                        18.0,
                        &self.ui_font,
                        13.5,
                        700,
                        fg,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    fill_rounded_rect(
                        rt,
                        cx + 12.0,
                        cy + 36.0,
                        card_w - 24.0,
                        4.0,
                        2.0,
                        D2D1_COLOR_F { a: 0.12, ..fg },
                    );
                    fill_rounded_rect(
                        rt,
                        cx + 12.0,
                        cy + 36.0,
                        ((card_w - 24.0) * pct_f).max(8.0),
                        4.0,
                        2.0,
                        hex_color("#22C55E", 1.0),
                    );
                }
            }
        }
    }

    pub(super) unsafe fn draw_shelf_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        draw_text_aligned(
            rt,
            dwrite,
            &format!("File Shelf · {}", self.shelf_items.len()),
            bx + 20.0,
            42.0,
            bw - 180.0,
            20.0,
            &self.ui_font,
            12.5,
            600,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );

        let send_r = D2D_RECT_F {
            left: bx + bw - 130.0,
            top: 42.0,
            right: bx + bw - 66.0,
            bottom: 62.0,
        };
        fill_rounded_rect(rt, send_r.left, send_r.top, 64.0, 20.0, 10.0, active_pill);
        draw_text_aligned(
            rt,
            dwrite,
            "Beam",
            send_r.left,
            send_r.top,
            64.0,
            20.0,
            &self.ui_font,
            10.0,
            600,
            active_text,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: send_r,
            id: HitId::ShelfSendPhone,
        });

        let clear_r = D2D_RECT_F {
            left: bx + bw - 60.0,
            top: 42.0,
            right: bx + bw - 20.0,
            bottom: 62.0,
        };
        fill_rounded_rect(rt, clear_r.left, clear_r.top, 38.0, 20.0, 10.0, subtle_pill);
        draw_text_aligned(
            rt,
            dwrite,
            "Clear",
            clear_r.left,
            clear_r.top,
            38.0,
            20.0,
            &self.ui_font,
            10.0,
            500,
            muted,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: clear_r,
            id: HitId::ShelfClear,
        });

        if self.shelf_items.is_empty() {
            fill_squircle_rect(d2d, rt, bx + 20.0, 68.0, bw - 40.0, 72.0, 16.0, subtle_pill);
            draw_text_aligned(
                rt,
                dwrite,
                "Drop any file onto the Island to park",
                bx + 34.0,
                68.0,
                bw - 68.0,
                72.0,
                &self.ui_font,
                12.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            return;
        }

        let max_scroll = self.shelf_items.len().saturating_sub(3);
        if self.shelf_scroll > max_scroll {
            self.shelf_scroll = max_scroll;
        }

        let gap = 6.0;
        let pill_w = (bw - 40.0 - gap * 2.0) / 3.0;
        let pill_h = 72.0;
        let visible: Vec<ShelfItem> = self
            .shelf_items
            .iter()
            .skip(self.shelf_scroll)
            .take(3)
            .cloned()
            .collect();

        for (i, item) in visible.iter().enumerate() {
            let px = bx + 20.0 + (i as f32) * (pill_w + gap);
            let py = 68.0;
            fill_squircle_rect(d2d, rt, px, py, pill_w, pill_h, 14.0, subtle_pill);
            let card_r = D2D_RECT_F {
                left: px,
                top: py,
                right: px + pill_w,
                bottom: py + pill_h,
            };
            self.hit_rects.push(HitRect {
                rect: card_r,
                id: HitId::ShelfOpen(item.id),
            });
            self.hit_rects.push(HitRect {
                rect: card_r,
                id: HitId::ShelfRow(item.id),
            });

            let thumb_r = D2D_RECT_F {
                left: px + 8.0,
                top: py + 8.0,
                right: px + 38.0,
                bottom: py + 38.0,
            };
            if let Some(th) = self.shelf_thumbs.get(&item.id) {
                draw_bgra_thumb_rounded(d2d, rt, th, thumb_r, 7.0);
            } else {
                fill_rounded_rect(
                    rt,
                    thumb_r.left,
                    thumb_r.top,
                    30.0,
                    30.0,
                    7.0,
                    D2D1_COLOR_F { a: 0.16, ..accent },
                );
                let ext_tag = if item.ext.is_empty() {
                    "DIR".to_string()
                } else {
                    item.ext
                        .chars()
                        .take(4)
                        .collect::<String>()
                        .to_ascii_uppercase()
                };
                draw_text_aligned(
                    rt,
                    dwrite,
                    &ext_tag,
                    thumb_r.left,
                    thumb_r.top,
                    30.0,
                    30.0,
                    &self.mono_font,
                    7.5,
                    700,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
            }

            draw_text_aligned(
                rt,
                dwrite,
                &item.name,
                px + 8.0,
                py + 40.0,
                pill_w - 32.0,
                16.0,
                &self.ui_font,
                10.0,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let kb = (item.size_bytes as f64 / 1024.0).max(0.1);
            let sz_lbl = if kb >= 1024.0 {
                format!("{:.1} MB", kb / 1024.0)
            } else {
                format!("{:.0} KB", kb)
            };
            draw_text_aligned(
                rt,
                dwrite,
                &sz_lbl,
                px + 8.0,
                py + 55.0,
                pill_w - 32.0,
                12.0,
                &self.mono_font,
                8.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );

            let rem_r = D2D_RECT_F {
                left: px + pill_w - 26.0,
                top: py + 6.0,
                right: px + pill_w - 6.0,
                bottom: py + 26.0,
            };
            fill_circle(rt, rem_r.left + 10.0, rem_r.top + 10.0, 9.0, D2D1_COLOR_F { a: 0.10, ..fg });
            draw_text_aligned(
                rt,
                dwrite,
                "×",
                rem_r.left,
                rem_r.top,
                20.0,
                20.0,
                &self.mono_font,
                9.5,
                600,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: rem_r,
                id: HitId::ShelfRemove(item.id),
            });
        }
    }

    pub(super) unsafe fn draw_clipboard_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        let filters = [("all", "ALL", 34.0), ("text", "TEXT", 38.0), ("links", "LINKS", 44.0), ("images", "IMG", 36.0), ("files", "FILE", 36.0)];
        let mut fx = bx + 20.0;
        for (idx, (f, lbl, fw)) in filters.iter().enumerate() {
            let r = D2D_RECT_F {
                left: fx,
                top: 42.0,
                right: fx + fw,
                bottom: 62.0,
            };
            let sel = self.clipboard_filter == *f;
            fill_rounded_rect(
                rt,
                r.left,
                r.top,
                *fw,
                20.0,
                10.0,
                if sel { active_pill } else { subtle_pill },
            );
            draw_text_aligned(
                rt,
                dwrite,
                lbl,
                r.left,
                r.top,
                *fw,
                20.0,
                &self.mono_font,
                8.0,
                600,
                if sel { active_text } else { muted },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: r,
                id: HitId::ClipFilter(idx),
            });
            fx += fw + 4.0;
        }

        let clear_r = D2D_RECT_F {
            left: bx + bw - 66.0,
            top: 42.0,
            right: bx + bw - 20.0,
            bottom: 62.0,
        };
        fill_rounded_rect(rt, clear_r.left, clear_r.top, 44.0, 20.0, 10.0, subtle_pill);
        draw_text_aligned(
            rt,
            dwrite,
            "Clear",
            clear_r.left,
            clear_r.top,
            44.0,
            20.0,
            &self.ui_font,
            9.5,
            500,
            muted,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: clear_r,
            id: HitId::ClipClear,
        });

        let filter = self.clipboard_filter.as_str();
        let filtered: Vec<ClipboardItemView> = self
            .clipboard_items
            .iter()
            .filter(|i| filter == "all" || i.kind == filter)
            .cloned()
            .collect();

        if filtered.is_empty() {
            draw_text_aligned(
                rt,
                dwrite,
                "Clipboard empty · sensitive passwords skipped",
                bx + 20.0,
                68.0,
                bw - 40.0,
                72.0,
                &self.ui_font,
                11.5,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            return;
        }

        let max_scroll = filtered.len().saturating_sub(2);
        if self.clipboard_scroll > max_scroll {
            self.clipboard_scroll = max_scroll;
        }

        let row_h = 34.0;
        for (i, item) in filtered
            .iter()
            .skip(self.clipboard_scroll)
            .take(2)
            .enumerate()
        {
            let ry = 68.0 + (i as f32) * (row_h + 4.0);
            let row_w = bw - 40.0;
            fill_squircle_rect(d2d, rt, bx + 20.0, ry, row_w, row_h, 12.0, subtle_pill);
            let row_r = D2D_RECT_F {
                left: bx + 20.0,
                top: ry,
                right: bx + 20.0 + row_w - 58.0,
                bottom: ry + row_h,
            };
            self.hit_rects.push(HitRect {
                rect: row_r,
                id: HitId::ClipRow(item.id),
            });

            let mut text_x = bx + 28.0;
            if item.kind == "images" {
                if let Some(th) = self.clipboard_thumbs.get(&item.id) {
                    draw_bgra_thumb_rounded(
                        d2d,
                        rt,
                        th,
                        D2D_RECT_F {
                            left: text_x,
                            top: ry + 4.0,
                            right: text_x + 26.0,
                            bottom: ry + 30.0,
                        },
                        5.0,
                    );
                    text_x += 30.0;
                }
            } else {
                let (tag, col) = match item.kind.as_str() {
                    "links" => ("URL", hex_color("#38BDF8", 1.0)),
                    "files" => ("FILE", hex_color("#F59E0B", 1.0)),
                    "snippets" => ("SNIP", hex_color("#A855F7", 1.0)),
                    _ => ("TXT", accent),
                };
                fill_rounded_rect(
                    rt,
                    text_x,
                    ry + 9.0,
                    26.0,
                    16.0,
                    6.0,
                    D2D1_COLOR_F { a: 0.16, ..col },
                );
                draw_text_aligned(
                    rt,
                    dwrite,
                    tag,
                    text_x,
                    ry + 9.0,
                    26.0,
                    16.0,
                    &self.mono_font,
                    7.0,
                    700,
                    col,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
                text_x += 30.0;
            }

            draw_text_aligned(
                rt,
                dwrite,
                &item.preview,
                text_x,
                ry + 3.0,
                row_w - (text_x - bx) - 46.0,
                15.0,
                &self.ui_font,
                10.5,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned(
                rt,
                dwrite,
                &item.title,
                text_x,
                ry + 17.0,
                row_w - (text_x - bx) - 46.0,
                13.0,
                &self.mono_font,
                8.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );

            let pin_r = D2D_RECT_F {
                left: bx + 20.0 + row_w - 56.0,
                top: ry + 7.0,
                right: bx + 20.0 + row_w - 30.0,
                bottom: ry + 27.0,
            };
            fill_rounded_rect(
                rt,
                pin_r.left,
                pin_r.top,
                26.0,
                20.0,
                10.0,
                if item.pinned {
                    active_pill
                } else {
                    D2D1_COLOR_F { a: 0.10, ..fg }
                },
            );
            draw_text_aligned(
                rt,
                dwrite,
                if item.pinned { "PIN" } else { "·" },
                pin_r.left,
                pin_r.top,
                26.0,
                20.0,
                &self.mono_font,
                8.0,
                600,
                if item.pinned { active_text } else { muted },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: pin_r,
                id: HitId::ClipPin(item.id, !item.pinned),
            });

            let del_r = D2D_RECT_F {
                left: bx + 20.0 + row_w - 24.0,
                top: ry + 7.0,
                right: bx + 20.0 + row_w - 4.0,
                bottom: ry + 27.0,
            };
            fill_circle(rt, del_r.left + 10.0, del_r.top + 10.0, 9.0, D2D1_COLOR_F { a: 0.08, ..fg });
            draw_text_aligned(
                rt,
                dwrite,
                "×",
                del_r.left,
                del_r.top,
                20.0,
                20.0,
                &self.mono_font,
                9.0,
                600,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: del_r,
                id: HitId::ClipDelete(item.id),
            });
        }
    }

    pub(super) unsafe fn draw_web_tab_v2(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        let sub_tabs = [(0u8, "Web Apps"), (1u8, "Drop Beam")];
        let mut sx = bx + 20.0;
        for (idx, lbl) in sub_tabs {
            let sw = 78.0;
            let r = D2D_RECT_F {
                left: sx,
                top: 42.0,
                right: sx + sw,
                bottom: 62.0,
            };
            let sel = self.web_beam_subtab == idx;
            fill_rounded_rect(
                rt,
                r.left,
                r.top,
                sw,
                20.0,
                10.0,
                if sel { active_pill } else { subtle_pill },
            );
            draw_text_aligned(
                rt,
                dwrite,
                lbl,
                r.left,
                r.top,
                sw,
                20.0,
                &self.ui_font,
                10.0,
                600,
                if sel { active_text } else { muted },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: r,
                id: HitId::WebSubTab(idx),
            });
            sx += sw + 6.0;
        }

        if self.web_beam_subtab == 1 {
            self.draw_phone_tab(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            );
            return;
        }

        let tog_r = D2D_RECT_F {
            left: bx + bw - 84.0,
            top: 42.0,
            right: bx + bw - 20.0,
            bottom: 62.0,
        };
        fill_rounded_rect(
            rt,
            tog_r.left,
            tog_r.top,
            62.0,
            20.0,
            10.0,
            if self.web_drawer_open {
                active_pill
            } else {
                subtle_pill
            },
        );
        draw_text_aligned(
            rt,
            dwrite,
            if self.web_drawer_open { "Close" } else { "Open" },
            tog_r.left,
            tog_r.top,
            62.0,
            20.0,
            &self.ui_font,
            10.0,
            600,
            if self.web_drawer_open { active_text } else { fg },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: tog_r,
            id: HitId::WebDrawerToggleBtn,
        });

        for (idx, preset) in self.web_presets.iter().take(2).enumerate() {
            let ry = 68.0 + (idx as f32) * 38.0;
            let row_w = bw - 40.0;
            let r = D2D_RECT_F {
                left: bx + 20.0,
                top: ry,
                right: bx + 20.0 + row_w,
                bottom: ry + 34.0,
            };
            fill_squircle_rect(d2d, rt, r.left, r.top, row_w, 34.0, 12.0, subtle_pill);
            draw_text_aligned(
                rt,
                dwrite,
                &preset.name,
                r.left + 12.0,
                r.top + 2.0,
                row_w - 78.0,
                16.0,
                &self.ui_font,
                11.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned(
                rt,
                dwrite,
                &preset.url,
                r.left + 12.0,
                r.top + 18.0,
                row_w - 78.0,
                13.0,
                &self.mono_font,
                8.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned(
                rt,
                dwrite,
                "Open ↗",
                r.right - 64.0,
                r.top,
                52.0,
                34.0,
                &self.ui_font,
                10.0,
                600,
                accent,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            );
            self.hit_rects.push(HitRect {
                rect: r,
                id: HitId::WebOpenPreset(idx),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw_hero_live_activity_card(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    ui_font: &str,
    mono_font: &str,
    bx: f32,
    y: f32,
    bw: f32,
    badge_txt: &str,
    title: &str,
    subtitle: &str,
    metric: &str,
    progress: f32,
    fg: D2D1_COLOR_F,
    muted: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    pill_bg: D2D1_COLOR_F,
    track_col: D2D1_COLOR_F,
) {
    // Compact 60px-tall live activity card
    fill_circle(rt, bx + 18.0, y + 17.0, 13.0, pill_bg);
    draw_text_aligned(
        rt,
        dwrite,
        badge_txt,
        bx + 6.0,
        y + 17.0 - 9.0,
        24.0,
        18.0,
        mono_font,
        8.5,
        700,
        accent,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );
    draw_text_aligned(
        rt,
        dwrite,
        title,
        bx + 38.0,
        y + 5.0,
        bw - 96.0,
        15.0,
        ui_font,
        11.5,
        600,
        fg,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    draw_text_aligned(
        rt,
        dwrite,
        subtitle,
        bx + 38.0,
        y + 19.0,
        bw - 96.0,
        13.0,
        ui_font,
        9.5,
        400,
        muted,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );

    let ring_cx = bx + bw - 20.0;
    let ring_cy = y + 17.0;
    stroke_arc_ring(d2d, rt, ring_cx, ring_cy, 11.5, 3.0, progress, track_col, accent);
    draw_text_aligned(
        rt,
        dwrite,
        &format!("{}%", (progress.clamp(0.0, 1.0) * 100.0).round() as u32),
        ring_cx - 13.0,
        ring_cy - 7.0,
        26.0,
        14.0,
        mono_font,
        7.5,
        600,
        fg,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );

    draw_text_aligned(
        rt,
        dwrite,
        metric,
        bx + 12.0,
        y + 31.0,
        bw - 24.0,
        20.0,
        ui_font,
        14.5,
        700,
        fg,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    );
    let bar_w = bw - 24.0;
    fill_rounded_rect(rt, bx + 12.0, y + 53.0, bar_w, 6.0, 3.0, track_col);
    if progress > 0.005 {
        fill_rounded_rect(
            rt,
            bx + 12.0,
            y + 53.0,
            (bar_w * progress.clamp(0.0, 1.0)).max(8.0),
            6.0,
            3.0,
            accent,
        );
    }
}

unsafe fn draw_vertical_pill_slider(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    rect: D2D_RECT_F,
    frac: f32,
    pct_label: &str,
    mono_font: &str,
    track_col: D2D1_COLOR_F,
    fill_col: D2D1_COLOR_F,
    icon_dark: D2D1_COLOR_F,
    icon_light: D2D1_COLOR_F,
    is_speaker: bool,
    is_muted: bool,
) {
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    fill_rounded_rect(rt, rect.left, rect.top, w, h, 14.0, track_col);

    let clamped = frac.clamp(0.0, 1.0);
    let fill_h = (h * clamped).max(if clamped > 0.01 { 22.0 } else { 0.0 });
    if fill_h > 0.5 {
        fill_rounded_rect(rt, rect.left, rect.bottom - fill_h, w, fill_h, 14.0, fill_col);
    }

    draw_text_aligned(
        rt,
        dwrite,
        pct_label,
        rect.left,
        rect.top + 5.0,
        w,
        14.0,
        mono_font,
        8.5,
        600,
        if clamped > 0.84 { icon_dark } else { icon_light },
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );

    let ic_col = if clamped > 0.22 { icon_dark } else { icon_light };
    let cx = rect.left + w * 0.5;
    let cy = rect.bottom - 15.0;
    if is_speaker {
        draw_speaker_icon(d2d, rt, cx, cy, clamped, is_muted, ic_col);
    } else {
        draw_sun_icon(d2d, rt, cx, cy, ic_col);
    }
}
