use crate::island_icons::DecodedThumb;
use crate::logging::log_warn;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFMediaBuffer, IMFMediaSource, IMFSourceReader, MFCreateAttributes,
    MFCreateMediaType, MFCreateSourceReaderFromMediaSource, MFEnumDeviceSources,
    MFMediaType_Video, MFVideoFormat_RGB32, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_CAMERA_FRAME: u32 = WM_APP + 247;

pub struct CameraMirror {
    active: Arc<AtomicBool>,
    frame: Arc<Mutex<Option<DecodedThumb>>>,
    status: Arc<Mutex<String>>,
    worker: Option<JoinHandle<()>>,
}

impl CameraMirror {
    pub fn new() -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            frame: Arc::new(Mutex::new(None)),
            status: Arc::new(Mutex::new("Idle".to_string())),
            worker: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    pub fn status_text(&self) -> String {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| "Idle".to_string())
    }

    pub fn latest_frame(&self) -> Option<DecodedThumb> {
        self.frame.lock().ok().and_then(|g| g.clone())
    }

    pub fn start(&mut self, notify_hwnd: HWND) -> bool {
        if self.active.load(Ordering::Acquire) {
            return true;
        }
        self.stop();

        self.active.store(true, Ordering::Release);
        if let Ok(mut s) = self.status.lock() {
            *s = "Starting camera...".to_string();
        }
        let active = self.active.clone();
        let frame_slot = self.frame.clone();
        let status_slot = self.status.clone();
        let hwnd_raw = notify_hwnd.0 as isize;

        let handle = std::thread::spawn(move || {
            run_camera_loop(active, frame_slot, status_slot, hwnd_raw);
        });
        self.worker = Some(handle);
        true
    }

    pub fn stop(&mut self) {
        self.active.store(false, Ordering::Release);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        if let Ok(mut f) = self.frame.lock() {
            *f = None;
        }
        if let Ok(mut s) = self.status.lock() {
            *s = "Idle".to_string();
        }
    }

    pub fn toggle(&mut self, notify_hwnd: HWND) -> bool {
        if self.is_active() {
            self.stop();
            false
        } else {
            self.start(notify_hwnd)
        }
    }
}

impl Drop for CameraMirror {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_camera_loop(
    active: Arc<AtomicBool>,
    frame_slot: Arc<Mutex<Option<DecodedThumb>>>,
    status_slot: Arc<Mutex<String>>,
    hwnd_raw: isize,
) {
    unsafe {
        let co_res = CoInitializeEx(None, COINIT_MULTITHREADED);
        let did_co_init = co_res.is_ok();

        if let Err(err) = capture_camera_frames(&active, &frame_slot, &status_slot, hwnd_raw) {
            log_warn(&format!("CameraMirror stopped: {err}"));
            if let Ok(mut s) = status_slot.lock() {
                *s = err;
            }
            active.store(false, Ordering::Release);
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut c_void),
                WM_CAMERA_FRAME,
                WPARAM(0),
                LPARAM(0),
            );
        }

        if did_co_init {
            CoUninitialize();
        }
    }
}

unsafe fn capture_camera_frames(
    active: &Arc<AtomicBool>,
    frame_slot: &Arc<Mutex<Option<DecodedThumb>>>,
    status_slot: &Arc<Mutex<String>>,
    hwnd_raw: isize,
) -> Result<(), String> {
    let mut dev_attrs_opt = None;
    MFCreateAttributes(&mut dev_attrs_opt, 1).map_err(|_| "MFCreateAttributes failed".to_string())?;
    let dev_attrs = dev_attrs_opt.ok_or_else(|| "No MF attributes".to_string())?;
    dev_attrs
        .SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
        .map_err(|_| "SetGUID VIDCAP failed".to_string())?;

    let mut raw_ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count: u32 = 0;
    MFEnumDeviceSources(&dev_attrs, &mut raw_ptr, &mut count)
        .map_err(|_| "No webcam detected".to_string())?;

    if raw_ptr.is_null() || count == 0 {
        if !raw_ptr.is_null() {
            CoTaskMemFree(Some(raw_ptr as *const c_void));
        }
        return Err("No camera found".to_string());
    }

    let slice = std::slice::from_raw_parts_mut(raw_ptr, count as usize);
    let first_act = slice[0].take();
    for slot in slice.iter_mut() {
        drop(slot.take());
    }
    CoTaskMemFree(Some(raw_ptr as *const c_void));

    let act = first_act.ok_or_else(|| "Camera activate unavailable".to_string())?;
    let source: IMFMediaSource = act
        .ActivateObject()
        .map_err(|_| "Camera in use or permission denied".to_string())?;
    drop(act);

    let mut rd_attrs_opt = None;
    let _ = MFCreateAttributes(&mut rd_attrs_opt, 2);
    if let Some(ref rd_attrs) = rd_attrs_opt {
        let _ = rd_attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
        let _ = rd_attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
    }

    let reader: IMFSourceReader =
        match MFCreateSourceReaderFromMediaSource(&source, rd_attrs_opt.as_ref()) {
            Ok(r) => r,
            Err(_) => {
                let _ = source.Shutdown();
                return Err("Could not open camera stream".to_string());
            }
        };

    if let Ok(rgb_mt) = MFCreateMediaType() {
        let _ = rgb_mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video);
        let _ = rgb_mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32);
        let _ = reader.SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &rgb_mt);
    }

    let cur_mt = match reader.GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32) {
        Ok(m) => m,
        Err(_) => {
            drop(reader);
            let _ = source.Shutdown();
            return Err("Camera format unsupported".to_string());
        }
    };

    let packed_sz = cur_mt.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
    let src_w = (packed_sz >> 32) as usize;
    let src_h = (packed_sz & 0xFFFF_FFFF) as usize;
    if src_w == 0 || src_h == 0 || src_w > 4096 || src_h > 4096 {
        drop(reader);
        let _ = source.Shutdown();
        return Err("Invalid camera frame size".to_string());
    }
    let default_stride = cur_mt
        .GetUINT32(&MF_MT_DEFAULT_STRIDE)
        .map(|s| s as i32)
        .unwrap_or((src_w * 4) as i32);

    if let Ok(mut s) = status_slot.lock() {
        *s = "Live preview".to_string();
    }

    // Target crisp 128px wide thumbnail for Island card
    let dst_w = 128usize;
    let dst_h = ((src_h * dst_w) / src_w).clamp(48, 128);

    while active.load(Ordering::Acquire) {
        let mut actual_idx: u32 = 0;
        let mut flags: u32 = 0;
        let mut ts: i64 = 0;
        let mut sample_opt = None;
        let res = reader.ReadSample(
            MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
            0,
            Some(&mut actual_idx),
            Some(&mut flags),
            Some(&mut ts),
            Some(&mut sample_opt),
        );
        if res.is_err() {
            break;
        }
        if let Some(sample) = sample_opt {
            if let Ok(buf) = sample.ConvertToContiguousBuffer() {
                if let Some(thumb) = copy_mirrored_rgb32(&buf, src_w, src_h, default_stride, dst_w, dst_h) {
                    if let Ok(mut f) = frame_slot.lock() {
                        *f = Some(thumb);
                    }
                    let _ = PostMessageW(
                        HWND(hwnd_raw as *mut c_void),
                        WM_CAMERA_FRAME,
                        WPARAM(1),
                        LPARAM(0),
                    );
                }
            }
        }
        std::thread::sleep(Duration::from_millis(33));
    }

    drop(reader);
    let _ = source.Shutdown();
    Ok(())
}

unsafe fn copy_mirrored_rgb32(
    buf: &IMFMediaBuffer,
    src_w: usize,
    src_h: usize,
    default_stride: i32,
    dst_w: usize,
    dst_h: usize,
) -> Option<DecodedThumb> {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut max_len: u32 = 0;
    let mut cur_len: u32 = 0;
    if buf.Lock(&mut ptr, Some(&mut max_len), Some(&mut cur_len)).is_err() || ptr.is_null() {
        return None;
    }

    let stride_abs = default_stride.unsigned_abs().max((src_w * 4) as u32) as usize;
    let need = stride_abs.saturating_mul(src_h);
    let out = if (cur_len as usize) >= need {
        let data = std::slice::from_raw_parts(ptr, cur_len as usize);
        let top_down = default_stride >= 0;
        let mut bgra = vec![0u8; dst_w * dst_h * 4];
        for dy in 0..dst_h {
            let sy_logical = (dy * src_h) / dst_h;
            let sy = if top_down {
                sy_logical
            } else {
                src_h.saturating_sub(1 + sy_logical)
            };
            let row_off = sy * stride_abs;
            for dx in 0..dst_w {
                // Mirror horizontally so it acts like a real vanity mirror
                let sx = (dst_w - 1 - dx) * src_w / dst_w;
                let s_off = row_off + sx * 4;
                let d_off = (dy * dst_w + dx) * 4;
                if s_off + 3 < data.len() {
                    bgra[d_off] = data[s_off];
                    bgra[d_off + 1] = data[s_off + 1];
                    bgra[d_off + 2] = data[s_off + 2];
                    bgra[d_off + 3] = 255;
                }
            }
        }
        Some(DecodedThumb {
            w: dst_w as u32,
            h: dst_h as u32,
            bgra,
        })
    } else {
        None
    };
    let _ = buf.Unlock();
    out
}
