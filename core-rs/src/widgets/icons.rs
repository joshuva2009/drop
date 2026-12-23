use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_POINT_2F,
    D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, ID2D1StrokeStyle, D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE,
    D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetIcon {
    // Weather
    Sun,
    Moon,
    Cloud,
    PartlyCloudyDay,
    PartlyCloudyNight,
    Rain,
    HeavyRain,
    Storm,
    Snow,
    Fog,
    Wind,
    Sunrise,
    Sunset,
    // Battery / Devices
    Laptop,
    Headphones,
    Earbuds,
    Mouse,
    Keyboard,
    Gamepad,
    BoltCharging,
    // Productivity
    Play,
    Pause,
    Reset,
    CheckCircle,
    CircleOutline,
    Plus,
    Flame,
    Calendar,
    Clock,
    Pin,
    Lock,
    Trash,
    ChevronLeft,
    ChevronRight,
    // Media
    PrevTrack,
    NextTrack,
    MusicNote,
    LyricsQuote,
    VinylDisc,
    PhotoStack,
    // System / Dev
    Cpu,
    Ram,
    Gpu,
    Drive,
    ArrowDown,
    ArrowUp,
    GithubMark,
    LinkExternal,
    Terminal,
    Folder,
    Globe,
    Gear,
}

pub fn round_stroke(d2d: &ID2D1Factory) -> Option<ID2D1StrokeStyle> {
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        dashCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 1.5,
        ..Default::default()
    };
    unsafe { d2d.CreateStrokeStyle(&props, None).ok() }
}

fn pt(rect: D2D_RECT_F, nx: f32, ny: f32) -> D2D_POINT_2F {
    let w = (rect.right - rect.left).max(1.0);
    let h = (rect.bottom - rect.top).max(1.0);
    D2D_POINT_2F {
        x: rect.left + (nx / 24.0) * w,
        y: rect.top + (ny / 24.0) * h,
    }
}

fn sc(rect: D2D_RECT_F) -> f32 {
    ((rect.right - rect.left).min(rect.bottom - rect.top) / 24.0).max(0.4)
}

#[allow(dead_code)]
pub fn weather_icon_for_wmo(code: i32, is_day: bool) -> WidgetIcon {
    match code {
        0 | 1 => {
            if is_day {
                WidgetIcon::Sun
            } else {
                WidgetIcon::Moon
            }
        }
        2 => {
            if is_day {
                WidgetIcon::PartlyCloudyDay
            } else {
                WidgetIcon::PartlyCloudyNight
            }
        }
        3 => WidgetIcon::Cloud,
        45 | 48 => WidgetIcon::Fog,
        51..=63 | 80..=81 => WidgetIcon::Rain,
        65..=67 | 82 => WidgetIcon::HeavyRain,
        71..=77 | 85..=86 => WidgetIcon::Snow,
        95..=99 => WidgetIcon::Storm,
        _ => WidgetIcon::PartlyCloudyDay,
    }
}

#[allow(dead_code)]
pub fn draw_widget_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    icon: WidgetIcon,
    rect: D2D_RECT_F,
    primary: D2D1_COLOR_F,
    secondary: D2D1_COLOR_F,
) {
    let s = sc(rect);
    let sw = (1.6 * s).max(1.0);
    let stroke = round_stroke(d2d);
    let st = stroke.as_ref();
    let Ok(pbr) = (unsafe { rt.CreateSolidColorBrush(&primary, None) }) else {
        return;
    };
    let Ok(sbr) = (unsafe { rt.CreateSolidColorBrush(&secondary, None) }) else {
        return;
    };
    let _ = D2D1_ALPHA_MODE_PREMULTIPLIED;

    unsafe {
        match icon {
            WidgetIcon::Sun => {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 4.5 * s,
                        radiusY: 4.5 * s,
                    },
                    &pbr,
                );
                let rays: &[(f32, f32, f32, f32)] = &[
                    (12.0, 2.5, 12.0, 5.2),
                    (12.0, 18.8, 12.0, 21.5),
                    (2.5, 12.0, 5.2, 12.0),
                    (18.8, 12.0, 21.5, 12.0),
                    (5.2, 5.2, 7.2, 7.2),
                    (16.8, 16.8, 18.8, 18.8),
                    (18.8, 5.2, 16.8, 7.2),
                    (7.2, 16.8, 5.2, 18.8),
                ];
                for &(x1, y1, x2, y2) in rays {
                    rt.DrawLine(pt(rect, x1, y1), pt(rect, x2, y2), &sbr, sw, st);
                }
            }
            WidgetIcon::Moon => {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 11.5, 12.0),
                        radiusX: 6.5 * s,
                        radiusY: 6.5 * s,
                    },
                    &pbr,
                );
                if let Ok(cut) = rt.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: 0.05,
                        g: 0.05,
                        b: 0.07,
                        a: 0.9,
                    },
                    None,
                ) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt(rect, 15.2, 9.2),
                            radiusX: 5.2 * s,
                            radiusY: 5.2 * s,
                        },
                        &cut,
                    );
                }
            }
            WidgetIcon::Cloud | WidgetIcon::PartlyCloudyDay | WidgetIcon::PartlyCloudyNight => {
                if matches!(icon, WidgetIcon::PartlyCloudyDay) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt(rect, 16.5, 7.5),
                            radiusX: 3.4 * s,
                            radiusY: 3.4 * s,
                        },
                        &sbr,
                    );
                } else if matches!(icon, WidgetIcon::PartlyCloudyNight) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt(rect, 16.5, 7.5),
                            radiusX: 3.0 * s,
                            radiusY: 3.0 * s,
                        },
                        &sbr,
                    );
                }
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 9.5, 13.5),
                        radiusX: 4.5 * s,
                        radiusY: 4.5 * s,
                    },
                    &pbr,
                );
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 14.2, 12.2),
                        radiusX: 5.2 * s,
                        radiusY: 5.0 * s,
                    },
                    &pbr,
                );
                let base = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 5.2, 12.5).x,
                        top: pt(rect, 5.2, 12.5).y,
                        right: pt(rect, 19.8, 18.2).x,
                        bottom: pt(rect, 19.8, 18.2).y,
                    },
                    radiusX: 3.0 * s,
                    radiusY: 3.0 * s,
                };
                rt.FillRoundedRectangle(&base, &pbr);
            }
            WidgetIcon::Rain | WidgetIcon::HeavyRain | WidgetIcon::Storm => {
                let cloud_r = D2D_RECT_F {
                    left: rect.left,
                    top: rect.top - 2.2 * s,
                    right: rect.right,
                    bottom: rect.bottom - 2.2 * s,
                };
                draw_widget_icon(d2d, rt, WidgetIcon::Cloud, cloud_r, primary, secondary);
                if matches!(icon, WidgetIcon::Storm) {
                    if let Ok(geo) = d2d.CreatePathGeometry() {
                        if let Ok(sink) = geo.Open() {
                            sink.BeginFigure(pt(rect, 13.0, 14.5), D2D1_FIGURE_BEGIN_FILLED);
                            sink.AddLine(pt(rect, 10.2, 18.2));
                            sink.AddLine(pt(rect, 12.6, 18.2));
                            sink.AddLine(pt(rect, 11.2, 22.0));
                            sink.AddLine(pt(rect, 15.6, 17.2));
                            sink.AddLine(pt(rect, 13.0, 17.2));
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            rt.FillGeometry(&geo, &sbr, None);
                        }
                    }
                } else {
                    let count = if matches!(icon, WidgetIcon::HeavyRain) { 3 } else { 2 };
                    for i in 0..count {
                        let ox = 8.5 + (i as f32) * 3.4;
                        rt.DrawLine(pt(rect, ox, 16.5), pt(rect, ox - 1.2, 20.5), &sbr, sw, st);
                    }
                }
            }
            WidgetIcon::Snow => {
                let cloud_r = D2D_RECT_F {
                    left: rect.left,
                    top: rect.top - 2.2 * s,
                    right: rect.right,
                    bottom: rect.bottom - 2.2 * s,
                };
                draw_widget_icon(d2d, rt, WidgetIcon::Cloud, cloud_r, primary, secondary);
                for ox in [8.5, 12.2, 15.9] {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt(rect, ox, 18.6),
                            radiusX: 1.2 * s,
                            radiusY: 1.2 * s,
                        },
                        &sbr,
                    );
                }
            }
            WidgetIcon::Fog | WidgetIcon::Wind => {
                for (y, x1, x2) in [(8.5, 4.0, 18.5), (12.5, 5.5, 20.5), (16.5, 4.0, 16.5)] {
                    rt.DrawLine(pt(rect, x1, y), pt(rect, x2, y), &pbr, sw, st);
                }
            }
            WidgetIcon::Sunrise | WidgetIcon::Sunset => {
                rt.DrawLine(pt(rect, 3.5, 17.5), pt(rect, 20.5, 17.5), &sbr, sw, st);
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 15.0),
                        radiusX: 4.5 * s,
                        radiusY: 4.5 * s,
                    },
                    &pbr,
                    sw,
                    st,
                );
                let dy = if matches!(icon, WidgetIcon::Sunrise) { -1.0 } else { 1.0 };
                rt.DrawLine(pt(rect, 12.0, 4.5), pt(rect, 12.0, 8.8), &sbr, sw, st);
                rt.DrawLine(pt(rect, 12.0, 6.0 + dy), pt(rect, 9.5, 7.8), &sbr, sw, st);
                rt.DrawLine(pt(rect, 12.0, 6.0 + dy), pt(rect, 14.5, 7.8), &sbr, sw, st);
            }
            WidgetIcon::Laptop => {
                let scr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 5.0, 6.0).x,
                        top: pt(rect, 5.0, 6.0).y,
                        right: pt(rect, 19.0, 15.5).x,
                        bottom: pt(rect, 19.0, 15.5).y,
                    },
                    radiusX: 1.5 * s,
                    radiusY: 1.5 * s,
                };
                rt.DrawRoundedRectangle(&scr, &pbr, sw, st);
                rt.DrawLine(pt(rect, 3.0, 17.8), pt(rect, 21.0, 17.8), &pbr, sw * 1.1, st);
            }
            WidgetIcon::Headphones => {
                for cx in [7.0, 17.0] {
                    let cup = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: pt(rect, cx - 2.0, 12.0).x,
                            top: pt(rect, cx - 2.0, 12.0).y,
                            right: pt(rect, cx + 2.0, 18.5).x,
                            bottom: pt(rect, cx + 2.0, 18.5).y,
                        },
                        radiusX: 1.6 * s,
                        radiusY: 1.6 * s,
                    };
                    rt.FillRoundedRectangle(&cup, &pbr);
                }
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(rect, 5.5, 13.5), D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(pt(rect, 6.2, 8.2));
                        sink.AddLine(pt(rect, 12.0, 5.8));
                        sink.AddLine(pt(rect, 17.8, 8.2));
                        sink.AddLine(pt(rect, 18.5, 13.5));
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        rt.DrawGeometry(&geo, &pbr, sw, st);
                    }
                }
            }
            WidgetIcon::Earbuds => {
                for (bx, stem_x) in [(8.5, 9.2), (15.5, 14.8)] {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt(rect, bx, 10.0),
                            radiusX: 2.6 * s,
                            radiusY: 2.6 * s,
                        },
                        &pbr,
                    );
                    rt.DrawLine(pt(rect, stem_x, 12.0), pt(rect, stem_x, 18.0), &pbr, sw * 1.1, st);
                }
            }
            WidgetIcon::Mouse => {
                let body = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 7.5, 4.5).x,
                        top: pt(rect, 7.5, 4.5).y,
                        right: pt(rect, 16.5, 19.5).x,
                        bottom: pt(rect, 16.5, 19.5).y,
                    },
                    radiusX: 4.5 * s,
                    radiusY: 4.5 * s,
                };
                rt.DrawRoundedRectangle(&body, &pbr, sw, st);
                rt.DrawLine(pt(rect, 12.0, 7.5), pt(rect, 12.0, 11.0), &sbr, sw, st);
            }
            WidgetIcon::Keyboard => {
                let kb = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 3.5, 7.5).x,
                        top: pt(rect, 3.5, 7.5).y,
                        right: pt(rect, 20.5, 16.5).x,
                        bottom: pt(rect, 20.5, 16.5).y,
                    },
                    radiusX: 2.0 * s,
                    radiusY: 2.0 * s,
                };
                rt.DrawRoundedRectangle(&kb, &pbr, sw, st);
                rt.DrawLine(pt(rect, 7.0, 13.5), pt(rect, 17.0, 13.5), &sbr, sw, st);
            }
            WidgetIcon::Gamepad => {
                let pad = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 4.0, 8.0).x,
                        top: pt(rect, 4.0, 8.0).y,
                        right: pt(rect, 20.0, 16.5).x,
                        bottom: pt(rect, 20.0, 16.5).y,
                    },
                    radiusX: 4.0 * s,
                    radiusY: 4.0 * s,
                };
                rt.DrawRoundedRectangle(&pad, &pbr, sw, st);
                rt.DrawLine(pt(rect, 8.0, 10.5), pt(rect, 8.0, 14.0), &sbr, sw, st);
                rt.DrawLine(pt(rect, 6.2, 12.2), pt(rect, 9.8, 12.2), &sbr, sw, st);
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 16.2, 11.4),
                        radiusX: 1.0 * s,
                        radiusY: 1.0 * s,
                    },
                    &sbr,
                );
            }
            WidgetIcon::BoltCharging => {
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(rect, 13.5, 3.5), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(pt(rect, 7.5, 13.0));
                        sink.AddLine(pt(rect, 12.0, 13.0));
                        sink.AddLine(pt(rect, 10.5, 20.5));
                        sink.AddLine(pt(rect, 16.5, 11.0));
                        sink.AddLine(pt(rect, 12.0, 11.0));
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &pbr, None);
                    }
                }
            }
            WidgetIcon::Play => {
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(rect, 7.5, 5.5), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(pt(rect, 18.5, 12.0));
                        sink.AddLine(pt(rect, 7.5, 18.5));
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &pbr, None);
                    }
                }
            }
            WidgetIcon::Pause => {
                for lx in [7.2, 13.8] {
                    let bar = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: pt(rect, lx, 6.0).x,
                            top: pt(rect, lx, 6.0).y,
                            right: pt(rect, lx + 3.0, 18.0).x,
                            bottom: pt(rect, lx + 3.0, 18.0).y,
                        },
                        radiusX: 1.0 * s,
                        radiusY: 1.0 * s,
                    };
                    rt.FillRoundedRectangle(&bar, &pbr);
                }
            }
            WidgetIcon::Reset => {
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 6.2 * s,
                        radiusY: 6.2 * s,
                    },
                    &pbr,
                    sw,
                    st,
                );
                rt.DrawLine(pt(rect, 6.0, 5.5), pt(rect, 9.2, 6.5), &pbr, sw, st);
            }
            WidgetIcon::CheckCircle => {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 8.5 * s,
                        radiusY: 8.5 * s,
                    },
                    &pbr,
                );
                rt.DrawLine(pt(rect, 8.2, 12.2), pt(rect, 10.8, 15.0), &sbr, sw * 1.1, st);
                rt.DrawLine(pt(rect, 10.8, 15.0), pt(rect, 16.0, 9.2), &sbr, sw * 1.1, st);
            }
            WidgetIcon::CircleOutline => {
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 8.2 * s,
                        radiusY: 8.2 * s,
                    },
                    &pbr,
                    sw,
                    st,
                );
            }
            WidgetIcon::Plus => {
                rt.DrawLine(pt(rect, 12.0, 5.5), pt(rect, 12.0, 18.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 5.5, 12.0), pt(rect, 18.5, 12.0), &pbr, sw, st);
            }
            WidgetIcon::Flame => {
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(rect, 12.0, 3.5), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(pt(rect, 17.5, 11.5));
                        sink.AddLine(pt(rect, 16.5, 17.8));
                        sink.AddLine(pt(rect, 12.0, 20.5));
                        sink.AddLine(pt(rect, 7.5, 17.8));
                        sink.AddLine(pt(rect, 6.8, 12.0));
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &pbr, None);
                    }
                }
            }
            WidgetIcon::Calendar => {
                let r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 4.5, 5.5).x,
                        top: pt(rect, 4.5, 5.5).y,
                        right: pt(rect, 19.5, 19.5).x,
                        bottom: pt(rect, 19.5, 19.5).y,
                    },
                    radiusX: 2.2 * s,
                    radiusY: 2.2 * s,
                };
                rt.DrawRoundedRectangle(&r, &pbr, sw, st);
                rt.DrawLine(pt(rect, 4.5, 10.0), pt(rect, 19.5, 10.0), &sbr, sw, st);
            }
            WidgetIcon::Clock => {
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 8.2 * s,
                        radiusY: 8.2 * s,
                    },
                    &pbr,
                    sw,
                    st,
                );
                rt.DrawLine(pt(rect, 12.0, 7.5), pt(rect, 12.0, 12.2), &pbr, sw, st);
                rt.DrawLine(pt(rect, 12.0, 12.2), pt(rect, 15.5, 14.0), &sbr, sw, st);
            }
            WidgetIcon::Pin => {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 9.5),
                        radiusX: 3.5 * s,
                        radiusY: 3.5 * s,
                    },
                    &pbr,
                );
                rt.DrawLine(pt(rect, 12.0, 13.0), pt(rect, 12.0, 20.5), &pbr, sw, st);
            }
            WidgetIcon::Lock => {
                let b = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 6.0, 10.5).x,
                        top: pt(rect, 6.0, 10.5).y,
                        right: pt(rect, 18.0, 19.5).x,
                        bottom: pt(rect, 18.0, 19.5).y,
                    },
                    radiusX: 2.0 * s,
                    radiusY: 2.0 * s,
                };
                rt.DrawRoundedRectangle(&b, &pbr, sw, st);
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 8.2),
                        radiusX: 3.2 * s,
                        radiusY: 3.2 * s,
                    },
                    &pbr,
                    sw,
                    st,
                );
            }
            WidgetIcon::Trash => {
                rt.DrawLine(pt(rect, 5.5, 7.0), pt(rect, 18.5, 7.0), &pbr, sw, st);
                rt.DrawLine(pt(rect, 7.5, 7.0), pt(rect, 8.5, 19.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 16.5, 7.0), pt(rect, 15.5, 19.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 8.5, 19.5), pt(rect, 15.5, 19.5), &pbr, sw, st);
            }
            WidgetIcon::ChevronLeft => {
                rt.DrawLine(pt(rect, 14.5, 6.0), pt(rect, 8.5, 12.0), &pbr, sw, st);
                rt.DrawLine(pt(rect, 8.5, 12.0), pt(rect, 14.5, 18.0), &pbr, sw, st);
            }
            WidgetIcon::ChevronRight => {
                rt.DrawLine(pt(rect, 9.5, 6.0), pt(rect, 15.5, 12.0), &pbr, sw, st);
                rt.DrawLine(pt(rect, 15.5, 12.0), pt(rect, 9.5, 18.0), &pbr, sw, st);
            }
            WidgetIcon::PrevTrack => {
                rt.DrawLine(pt(rect, 6.5, 6.5), pt(rect, 6.5, 17.5), &pbr, sw * 1.1, st);
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(rect, 17.5, 6.5), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(pt(rect, 8.5, 12.0));
                        sink.AddLine(pt(rect, 17.5, 17.5));
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &pbr, None);
                    }
                }
            }
            WidgetIcon::NextTrack => {
                rt.DrawLine(pt(rect, 17.5, 6.5), pt(rect, 17.5, 17.5), &pbr, sw * 1.1, st);
                if let Ok(geo) = d2d.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(rect, 6.5, 6.5), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(pt(rect, 15.5, 12.0));
                        sink.AddLine(pt(rect, 6.5, 17.5));
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        rt.FillGeometry(&geo, &pbr, None);
                    }
                }
            }
            WidgetIcon::MusicNote => {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 8.5, 16.5),
                        radiusX: 2.8 * s,
                        radiusY: 2.4 * s,
                    },
                    &pbr,
                );
                rt.DrawLine(pt(rect, 11.0, 16.0), pt(rect, 11.0, 6.0), &pbr, sw * 1.1, st);
                rt.DrawLine(pt(rect, 11.0, 6.0), pt(rect, 17.5, 8.0), &pbr, sw * 1.2, st);
            }
            WidgetIcon::LyricsQuote => {
                rt.DrawLine(pt(rect, 5.0, 8.0), pt(rect, 19.0, 8.0), &pbr, sw, st);
                rt.DrawLine(pt(rect, 5.0, 12.5), pt(rect, 16.0, 12.5), &sbr, sw, st);
                rt.DrawLine(pt(rect, 5.0, 17.0), pt(rect, 13.0, 17.0), &sbr, sw, st);
            }
            WidgetIcon::VinylDisc => {
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 8.5 * s,
                        radiusY: 8.5 * s,
                    },
                    &pbr,
                    sw,
                    st,
                );
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 2.4 * s,
                        radiusY: 2.4 * s,
                    },
                    &sbr,
                );
            }
            WidgetIcon::PhotoStack | WidgetIcon::Folder => {
                let r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 4.5, 6.5).x,
                        top: pt(rect, 4.5, 6.5).y,
                        right: pt(rect, 19.5, 18.5).x,
                        bottom: pt(rect, 19.5, 18.5).y,
                    },
                    radiusX: 2.0 * s,
                    radiusY: 2.0 * s,
                };
                rt.DrawRoundedRectangle(&r, &pbr, sw, st);
                rt.DrawLine(pt(rect, 6.5, 16.0), pt(rect, 11.0, 11.5), &sbr, sw, st);
                rt.DrawLine(pt(rect, 11.0, 11.5), pt(rect, 17.5, 16.5), &sbr, sw, st);
            }
            WidgetIcon::Cpu | WidgetIcon::Gpu => {
                let r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 6.5, 6.5).x,
                        top: pt(rect, 6.5, 6.5).y,
                        right: pt(rect, 17.5, 17.5).x,
                        bottom: pt(rect, 17.5, 17.5).y,
                    },
                    radiusX: 2.0 * s,
                    radiusY: 2.0 * s,
                };
                rt.DrawRoundedRectangle(&r, &pbr, sw, st);
                rt.DrawLine(pt(rect, 10.0, 3.5), pt(rect, 10.0, 6.2), &sbr, sw, st);
                rt.DrawLine(pt(rect, 14.0, 3.5), pt(rect, 14.0, 6.2), &sbr, sw, st);
                rt.DrawLine(pt(rect, 10.0, 17.8), pt(rect, 10.0, 20.5), &sbr, sw, st);
                rt.DrawLine(pt(rect, 14.0, 17.8), pt(rect, 14.0, 20.5), &sbr, sw, st);
            }
            WidgetIcon::Ram | WidgetIcon::Drive => {
                let r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 4.0, 8.0).x,
                        top: pt(rect, 4.0, 8.0).y,
                        right: pt(rect, 20.0, 16.0).x,
                        bottom: pt(rect, 20.0, 16.0).y,
                    },
                    radiusX: 2.2 * s,
                    radiusY: 2.2 * s,
                };
                rt.DrawRoundedRectangle(&r, &pbr, sw, st);
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 16.2, 12.0),
                        radiusX: 1.2 * s,
                        radiusY: 1.2 * s,
                    },
                    &sbr,
                );
            }
            WidgetIcon::ArrowDown => {
                rt.DrawLine(pt(rect, 12.0, 5.5), pt(rect, 12.0, 18.0), &pbr, sw, st);
                rt.DrawLine(pt(rect, 7.5, 13.5), pt(rect, 12.0, 18.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 16.5, 13.5), pt(rect, 12.0, 18.5), &pbr, sw, st);
            }
            WidgetIcon::ArrowUp => {
                rt.DrawLine(pt(rect, 12.0, 18.5), pt(rect, 12.0, 6.0), &pbr, sw, st);
                rt.DrawLine(pt(rect, 7.5, 10.5), pt(rect, 12.0, 5.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 16.5, 10.5), pt(rect, 12.0, 5.5), &pbr, sw, st);
            }
            WidgetIcon::GithubMark | WidgetIcon::Globe => {
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 8.2 * s,
                        radiusY: 8.2 * s,
                    },
                    &pbr,
                    sw,
                    st,
                );
                rt.DrawLine(pt(rect, 4.0, 12.0), pt(rect, 20.0, 12.0), &sbr, sw * 0.85, st);
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 3.6 * s,
                        radiusY: 8.2 * s,
                    },
                    &sbr,
                    sw * 0.85,
                    st,
                );
            }
            WidgetIcon::LinkExternal => {
                rt.DrawLine(pt(rect, 9.0, 15.0), pt(rect, 18.5, 5.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 12.5, 5.5), pt(rect, 18.5, 5.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 18.5, 5.5), pt(rect, 18.5, 11.5), &pbr, sw, st);
            }
            WidgetIcon::Terminal => {
                let r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pt(rect, 4.0, 5.5).x,
                        top: pt(rect, 4.0, 5.5).y,
                        right: pt(rect, 20.0, 18.5).x,
                        bottom: pt(rect, 20.0, 18.5).y,
                    },
                    radiusX: 2.0 * s,
                    radiusY: 2.0 * s,
                };
                rt.DrawRoundedRectangle(&r, &pbr, sw, st);
                rt.DrawLine(pt(rect, 7.5, 9.5), pt(rect, 10.5, 12.0), &pbr, sw, st);
                rt.DrawLine(pt(rect, 10.5, 12.0), pt(rect, 7.5, 14.5), &pbr, sw, st);
                rt.DrawLine(pt(rect, 12.0, 14.8), pt(rect, 16.0, 14.8), &sbr, sw, st);
            }
            WidgetIcon::Gear => {
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 5.8 * s,
                        radiusY: 5.8 * s,
                    },
                    &pbr,
                    sw * 1.4,
                    st,
                );
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(rect, 12.0, 12.0),
                        radiusX: 2.2 * s,
                        radiusY: 2.2 * s,
                    },
                    &sbr,
                );
            }
        }
    }
}
