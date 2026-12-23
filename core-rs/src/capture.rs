use crate::file_shelf::write_dib_to_png_via_wic;
use crate::logging::{drop_data_root, log_warn};
use std::ffi::c_void;
use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn screenshots_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|p| p.join("Pictures").join("Drop Captures"))
        .unwrap_or_else(|| drop_data_root().join("captures"));
    let _ = fs::create_dir_all(&base);
    base
}

fn recordings_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|p| p.join("Videos").join("Drop Captures"))
        .unwrap_or_else(|| drop_data_root().join("captures"));
    let _ = fs::create_dir_all(&base);
    base
}

fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Captures the primary monitor via GDI BitBlt, writes a PNG under
/// `%USERPROFILE%\Pictures\Drop Captures\`, and returns `(png_path, dib_bytes)`
/// so caller can copy DIB to clipboard and pin PNG to File Shelf.
pub fn capture_primary_screenshot() -> Result<(String, Vec<u8>), String> {
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);

    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.0.is_null() {
            return Err("GetDC failed".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleDC failed".to_string());
        }
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if bmp.0.is_null() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleBitmap failed".to_string());
        }

        let old = SelectObject(mem_dc, bmp);
        let blt_ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, 0, 0, SRCCOPY).is_ok();
        SelectObject(mem_dc, old);

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let hdr_sz = std::mem::size_of::<BITMAPINFOHEADER>();
        let px_bytes = (w as usize) * (h as usize) * 4;
        let mut dib = vec![0u8; hdr_sz + px_bytes];
        std::ptr::copy_nonoverlapping(
            &bmi.bmiHeader as *const BITMAPINFOHEADER as *const u8,
            dib.as_mut_ptr(),
            hdr_sz,
        );

        let lines = GetDIBits(
            mem_dc,
            bmp,
            0,
            h as u32,
            Some(dib.as_mut_ptr().add(hdr_sz) as *mut c_void),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        if !blt_ok && lines == 0 {
            return Err("BitBlt/GetDIBits failed capturing primary screen".to_string());
        }

        // Force opaque alpha channel on captured screen pixels
        for px in dib[hdr_sz..].chunks_exact_mut(4) {
            px[3] = 255;
        }

        let out_path = screenshots_dir().join(format!("drop_shot_{}.png", unix_ms()));
        write_dib_to_png_via_wic(&dib, &out_path)?;
        Ok((out_path.to_string_lossy().to_string(), dib))
    }
}

pub enum RecordToggleResult {
    Started { output_path: String },
    Stopped { output_path: String },
}

pub struct ScreenRecorder {
    child: Option<Child>,
    pipe_stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pipe_feeder: Option<std::thread::JoinHandle<()>>,
    output_path: Option<PathBuf>,
    started_at: Option<Instant>,
}

impl ScreenRecorder {
    pub fn new() -> Self {
        Self {
            child: None,
            pipe_stop: None,
            pipe_feeder: None,
            output_path: None,
            started_at: None,
        }
    }

    pub fn is_recording(&mut self) -> bool {
        if let Some(ref mut ch) = self.child {
            if let Ok(Some(_)) = ch.try_wait() {
                if let Some(sf) = self.pipe_stop.take() {
                    sf.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                self.pipe_feeder = None;
                self.child = None;
                self.started_at = None;
                return false;
            }
            return true;
        }
        false
    }

    pub fn elapsed_seconds(&mut self) -> u64 {
        if !self.is_recording() {
            return 0;
        }
        self.started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0)
    }

    pub fn toggle(&mut self) -> Result<RecordToggleResult, String> {
        if self.is_recording() {
            return self.stop().map(|path| RecordToggleResult::Stopped { output_path: path });
        }

        let out_path = recordings_dir().join(format!("drop_rec_{}.mp4", unix_ms()));
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "gdigrab",
            "-framerate",
            "30",
            "-i",
            "desktop",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-g",
            "60",
            "-movflags",
            "+faststart",
        ])
        .arg(&out_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed starting ffmpeg screen recorder (ensure ffmpeg is on PATH): {e}"))?;

        std::thread::sleep(std::time::Duration::from_millis(120));
        if let Ok(Some(_)) = child.try_wait() {
            // Headless/UAC-locked session fallback: feed raw GDI BitBlt frames into ffmpeg stdin
            return self.start_gdi_pipe_fallback(&out_path);
        }

        self.child = Some(child);
        self.output_path = Some(out_path.clone());
        self.started_at = Some(Instant::now());
        Ok(RecordToggleResult::Started {
            output_path: out_path.to_string_lossy().to_string(),
        })
    }

    fn start_gdi_pipe_fallback(&mut self, out_path: &PathBuf) -> Result<RecordToggleResult, String> {
        let mut w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(2);
        let mut h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(2);
        if w % 2 != 0 {
            w -= 1;
        }
        if h % 2 != 0 {
            h -= 1;
        }
        let size_arg = format!("{w}x{h}");
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            &size_arg,
            "-r",
            "15",
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-g",
            "30",
            "-movflags",
            "+faststart",
        ])
        .arg(out_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed starting fallback screen recorder: {e}"))?;
        let Some(mut stdin) = child.stdin.take() else {
            let _ = child.kill();
            return Err("Failed acquiring ffmpeg stdin pipe".to_string());
        };

        let stop_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_c = std::sync::Arc::clone(&stop_flag);
        let feeder = std::thread::spawn(move || {
            while !stop_c.load(std::sync::atomic::Ordering::Relaxed) {
                let t0 = Instant::now();
                let frame = capture_raw_bgra_frame(w, h);
                if stdin.write_all(&frame).is_err() {
                    break;
                }
                let elapsed = t0.elapsed();
                if elapsed < std::time::Duration::from_millis(66) {
                    std::thread::sleep(std::time::Duration::from_millis(66) - elapsed);
                }
            }
            let _ = stdin.flush();
            drop(stdin);
        });

        self.child = Some(child);
        self.pipe_stop = Some(stop_flag);
        self.pipe_feeder = Some(feeder);
        self.output_path = Some(out_path.clone());
        self.started_at = Some(Instant::now());
        Ok(RecordToggleResult::Started {
            output_path: out_path.to_string_lossy().to_string(),
        })
    }

    pub fn stop(&mut self) -> Result<String, String> {
        let mut child = self
            .child
            .take()
            .ok_or_else(|| "No active screen recording".to_string())?;
        self.started_at = None;
        let out_path = self.output_path.take().unwrap_or_default();

        if let Some(stop_f) = self.pipe_stop.take() {
            stop_f.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if let Some(h) = self.pipe_feeder.take() {
            let _ = h.join();
        }

        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }

        let deadline = Instant::now() + std::time::Duration::from_millis(2500);
        let mut exited = false;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                exited = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if !exited {
            log_warn("ScreenRecorder: ffmpeg did not exit cleanly, terminating");
            let _ = child.kill();
            let _ = child.wait();
        }

        if out_path.is_file() {
            Ok(out_path.to_string_lossy().to_string())
        } else {
            Err("Recording did not produce an MP4 file".to_string())
        }
    }

    pub fn stop_on_shutdown(&mut self) {
        if self.is_recording() {
            let _ = self.stop();
        }
    }
}

fn capture_raw_bgra_frame(w: i32, h: i32) -> Vec<u8> {
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.0.is_null() {
            return out;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if !mem_dc.0.is_null() && !bmp.0.is_null() {
            let old = SelectObject(mem_dc, bmp);
            let _ = BitBlt(mem_dc, 0, 0, w, h, screen_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old);
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let _ = GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(out.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
        }
        if !bmp.0.is_null() {
            let _ = DeleteObject(bmp);
        }
        if !mem_dc.0.is_null() {
            let _ = DeleteDC(mem_dc);
        }
        let _ = ReleaseDC(None, screen_dc);
    }
    for px in out.chunks_exact_mut(4) {
        px[3] = 255;
    }
    out
}
