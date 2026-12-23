use crate::logging::log_warn;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GENERIC_READ, HWND};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, IWICMetadataQueryReader,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

pub const GIF_FRAME_TIMER_ID: usize = 3040;
const MAX_GIF_DIM: u32 = 256;
const MAX_GIF_FRAMES: u32 = 60;

#[derive(Clone)]
pub struct GifFrame {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    pub delay_ms: u32,
}

pub struct GifPlayer {
    controller_hwnd: HWND,
    loaded_path: String,
    frames: Vec<GifFrame>,
    current_idx: usize,
    next_due_ms: u64,
    timer_active: bool,
}

impl GifPlayer {
    pub fn new(controller_hwnd: HWND) -> Self {
        Self {
            controller_hwnd,
            loaded_path: String::new(),
            frames: Vec::new(),
            current_idx: 0,
            next_due_ms: 0,
            timer_active: false,
        }
    }

    pub fn sync_source(
        &mut self,
        needed: bool,
        path: &str,
        wic: Option<&IWICImagingFactory>,
        paused: bool,
    ) {
        let trimmed = path.trim();
        if !needed || trimmed.is_empty() || !Path::new(trimmed).is_file() {
            if !self.frames.is_empty() || !self.loaded_path.is_empty() {
                self.clear();
            }
            return;
        }

        if !self.loaded_path.eq_ignore_ascii_case(trimmed) {
            self.stop_timer();
            self.frames.clear();
            self.current_idx = 0;
            self.loaded_path = trimmed.to_string();
            if let Some(w) = wic {
                self.frames = decode_animated_gif(w, trimmed);
            }
            let now = unsafe { GetTickCount64() };
            let delay = self
                .frames
                .first()
                .map(|f| f.delay_ms as u64)
                .unwrap_or(100);
            self.next_due_ms = now + delay;
        }

        self.update_timer(paused);
    }

    pub fn clear(&mut self) {
        self.stop_timer();
        self.loaded_path.clear();
        self.frames.clear();
        self.current_idx = 0;
    }

    pub fn update_timer(&mut self, paused: bool) {
        if self.frames.len() <= 1 || paused {
            self.stop_timer();
            return;
        }
        let delay = self
            .frames
            .get(self.current_idx)
            .map(|f| f.delay_ms)
            .unwrap_or(100)
            .clamp(33, 2000);
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(self.controller_hwnd, GIF_FRAME_TIMER_ID, delay, None);
            }
            self.timer_active = true;
        }
    }

    fn stop_timer(&mut self) {
        if self.timer_active && !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, GIF_FRAME_TIMER_ID);
            }
        }
        self.timer_active = false;
    }

    pub fn on_timer_tick(&mut self, paused: bool) -> bool {
        if self.frames.len() <= 1 || paused {
            self.stop_timer();
            return false;
        }
        self.current_idx = (self.current_idx + 1) % self.frames.len();
        self.update_timer(paused);
        true
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    #[allow(dead_code)]
    pub fn current_index(&self) -> usize {
        self.current_idx
    }

    pub fn current_frame(&self) -> Option<&GifFrame> {
        self.frames.get(self.current_idx)
    }
}

impl Drop for GifPlayer {
    fn drop(&mut self) {
        self.stop_timer();
    }
}

unsafe fn read_meta_u32(meta: &IWICMetadataQueryReader, key: PCWSTR) -> Option<u32> {
    let mut pv = windows_core::PROPVARIANT::default();
    if meta.GetMetadataByName(key, &mut pv).is_ok() {
        let parsed = pv.to_string().trim().parse::<u32>().ok();
        let _ = PropVariantClear(&mut pv);
        parsed
    } else {
        None
    }
}

fn decode_animated_gif(wic: &IWICImagingFactory, path: &str) -> Vec<GifFrame> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut out = Vec::new();
    unsafe {
        let Ok(decoder) = wic.CreateDecoderFromFilename(
            PCWSTR(wide.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        ) else {
            log_warn(&format!("GifPlayer: failed decoding '{path}'"));
            return out;
        };

        let raw_count = decoder.GetFrameCount().unwrap_or(0);
        if raw_count == 0 {
            return out;
        }
        let count = raw_count.min(MAX_GIF_FRAMES);

        // Read frame 0 dimensions as logical canvas bounds (fallback to frame size)
        let Ok(frame0) = decoder.GetFrame(0) else {
            return out;
        };
        let (mut cw, mut ch) = (0u32, 0u32);
        let _ = frame0.GetSize(&mut cw, &mut ch);
        if cw == 0 || ch == 0 {
            return out;
        }

        let scale = (MAX_GIF_DIM as f32 / cw.max(ch) as f32).min(1.0);
        let tw = ((cw as f32) * scale).round().max(16.0) as u32;
        let th = ((ch as f32) * scale).round().max(16.0) as u32;

        // Logical full-canvas premultiplied BGRA composition buffer
        let mut canvas = vec![0u8; (cw * ch * 4) as usize];

        for idx in 0..count {
            let Ok(frame) = decoder.GetFrame(idx) else {
                continue;
            };
            let mut delay_ms = 100u32;
            let mut off_x = 0u32;
            let mut off_y = 0u32;
            let mut disposal = 0u8;

            if let Ok(meta) = frame.GetMetadataQueryReader() {
                if let Some(v) = read_meta_u32(&meta, windows::core::w!("/grctlext/Delay")) {
                    delay_ms = (v * 10).clamp(40, 2000);
                }
                if let Some(v) = read_meta_u32(&meta, windows::core::w!("/imgdesc/Left")) {
                    off_x = v;
                }
                if let Some(v) = read_meta_u32(&meta, windows::core::w!("/imgdesc/Top")) {
                    off_y = v;
                }
                if let Some(v) = read_meta_u32(&meta, windows::core::w!("/grctlext/Disposal")) {
                    disposal = v as u8;
                }
            }

            let Ok(conv) = wic.CreateFormatConverter() else {
                continue;
            };
            if conv
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeMedianCut,
                )
                .is_err()
            {
                continue;
            }

            let (mut fw, mut fh) = (0u32, 0u32);
            let _ = conv.GetSize(&mut fw, &mut fh);
            if fw == 0 || fh == 0 {
                continue;
            }

            let fstride = fw * 4;
            let mut fbuf = vec![0u8; (fstride * fh) as usize];
            if conv.CopyPixels(std::ptr::null(), fstride, &mut fbuf).is_err() {
                continue;
            }

            // Alpha-over sub-frame onto logical canvas (handles delta GIFs cleanly)
            for row in 0..fh {
                let dy = off_y + row;
                if dy >= ch {
                    break;
                }
                for col in 0..fw {
                    let dx = off_x + col;
                    if dx >= cw {
                        break;
                    }
                    let si = ((row * fw + col) * 4) as usize;
                    let di = ((dy * cw + dx) * 4) as usize;
                    let sa = fbuf[si + 3] as u32;
                    if sa == 255 {
                        canvas[di..di + 4].copy_from_slice(&fbuf[si..si + 4]);
                    } else if sa > 0 {
                        let inv = 255 - sa;
                        canvas[di] = (fbuf[si] as u32 + (canvas[di] as u32 * inv) / 255).min(255) as u8;
                        canvas[di + 1] =
                            (fbuf[si + 1] as u32 + (canvas[di + 1] as u32 * inv) / 255).min(255) as u8;
                        canvas[di + 2] =
                            (fbuf[si + 2] as u32 + (canvas[di + 2] as u32 * inv) / 255).min(255) as u8;
                        canvas[di + 3] = (sa + (canvas[di + 3] as u32 * inv) / 255).min(255) as u8;
                    }
                }
            }

            // Downsample composed logical canvas to cached sprite dimensions
            let scaled = if tw == cw && th == ch {
                canvas.clone()
            } else {
                downsample_pbgra(&canvas, cw, ch, tw, th)
            };

            out.push(GifFrame {
                w: tw,
                h: th,
                bgra: scaled,
                delay_ms,
            });

            if disposal == 2 {
                for row in 0..fh {
                    let dy = off_y + row;
                    if dy >= ch {
                        break;
                    }
                    for col in 0..fw {
                        let dx = off_x + col;
                        if dx >= cw {
                            break;
                        }
                        let di = ((dy * cw + dx) * 4) as usize;
                        canvas[di..di + 4].fill(0);
                    }
                }
            }
        }
    }
    out
}

fn downsample_pbgra(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut dst = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let sy = ((y as u64 * sh as u64) / dh as u64).min((sh - 1) as u64) as u32;
        for x in 0..dw {
            let sx = ((x as u64 * sw as u64) / dw as u64).min((sw - 1) as u64) as u32;
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((y * dw + x) * 4) as usize;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    dst
}
