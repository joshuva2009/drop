use crate::logging::log_warn;
use std::f32::consts::PI;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_VISUALIZER_FRAME: u32 = WM_APP + 225;

const FFT_SIZE: usize = 512;
pub const BAND_COUNT: usize = 32;
const SILENCE_RMS_THRESHOLD: f32 = 0.001; // ~ -60 dB
const SILENCE_GATE_SEC: f32 = 1.5;

const WAVE_FORMAT_PCM_TAG: u16 = 1;
const WAVE_FORMAT_IEEE_FLOAT_TAG: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT_GUID: GUID =
    GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const KSDATAFORMAT_SUBTYPE_PCM_GUID: GUID =
    GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

pub struct AudioVisualizer {
    controller_hwnd: HWND,
    running: Arc<AtomicBool>,
    silent_idle: Arc<AtomicBool>,
    bands: Arc<Mutex<[f32; BAND_COUNT]>>,
    worker: Option<JoinHandle<()>>,
}

impl AudioVisualizer {
    pub fn new(controller_hwnd: HWND) -> Self {
        Self {
            controller_hwnd,
            running: Arc::new(AtomicBool::new(false)),
            silent_idle: Arc::new(AtomicBool::new(true)),
            bands: Arc::new(Mutex::new([0.0; BAND_COUNT])),
            worker: None,
        }
    }

    pub fn set_active(&mut self, active: bool) {
        if active && self.worker.is_none() {
            self.running.store(true, Ordering::SeqCst);
            self.silent_idle.store(true, Ordering::SeqCst);
            let running = Arc::clone(&self.running);
            let silent = Arc::clone(&self.silent_idle);
            let bands = Arc::clone(&self.bands);
            let hwnd_raw = self.controller_hwnd.0 as isize;
            self.worker = Some(thread::spawn(move || {
                wasapi_loopback_worker(hwnd_raw, running, silent, bands);
            }));
        } else if !active && self.worker.is_some() {
            self.stop();
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        self.silent_idle.store(true, Ordering::SeqCst);
        if let Ok(mut b) = self.bands.lock() {
            *b = [0.0; BAND_COUNT];
        }
    }

    pub fn is_active(&self) -> bool {
        self.worker.is_some()
    }

    pub fn is_silent_idle(&self) -> bool {
        self.silent_idle.load(Ordering::Relaxed)
    }

    pub fn snapshot_bands(&self) -> ([f32; BAND_COUNT], bool) {
        let silent = self.silent_idle.load(Ordering::Relaxed);
        let b = self.bands.lock().map(|g| *g).unwrap_or([0.0; BAND_COUNT]);
        (b, silent)
    }
}

impl Drop for AudioVisualizer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone, Copy, Default)]
struct Complex {
    re: f32,
    im: f32,
}

fn build_hann_window() -> [f32; FFT_SIZE] {
    let mut w = [0.0_f32; FFT_SIZE];
    for (i, slot) in w.iter_mut().enumerate() {
        *slot = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
    }
    w
}

/// In-place iterative radix-2 Cooley-Tukey FFT on 512 samples.
fn fft_512(buf: &mut [Complex; FFT_SIZE]) {
    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..FFT_SIZE {
        let mut bit = FFT_SIZE >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= FFT_SIZE {
        let half = len >> 1;
        let ang = -2.0 * PI / (len as f32);
        let wlen = Complex {
            re: ang.cos(),
            im: ang.sin(),
        };
        for i in (0..FFT_SIZE).step_by(len) {
            let mut w = Complex { re: 1.0, im: 0.0 };
            for k in 0..half {
                let u = buf[i + k];
                let v_raw = buf[i + k + half];
                let v = Complex {
                    re: v_raw.re * w.re - v_raw.im * w.im,
                    im: v_raw.re * w.im + v_raw.im * w.re,
                };
                buf[i + k] = Complex {
                    re: u.re + v.re,
                    im: u.im + v.im,
                };
                buf[i + k + half] = Complex {
                    re: u.re - v.re,
                    im: u.im - v.im,
                };
                w = Complex {
                    re: w.re * wlen.re - w.im * wlen.im,
                    im: w.re * wlen.im + w.im * wlen.re,
                };
            }
        }
        len <<= 1;
    }
}

#[derive(Clone, Copy)]
enum SampleFmt {
    F32,
    I16,
}

fn inspect_wave_format(wf: *const WAVEFORMATEX) -> Option<(u32, usize, SampleFmt)> {
    if wf.is_null() {
        return None;
    }
    unsafe {
        let w = &*wf;
        let ch = (w.nChannels as usize).max(1);
        let sr = w.nSamplesPerSec.max(8000);
        if w.wFormatTag == WAVE_FORMAT_IEEE_FLOAT_TAG && w.wBitsPerSample == 32 {
            return Some((sr, ch, SampleFmt::F32));
        }
        if w.wFormatTag == WAVE_FORMAT_PCM_TAG && w.wBitsPerSample == 16 {
            return Some((sr, ch, SampleFmt::I16));
        }
        if w.wFormatTag == WAVE_FORMAT_EXTENSIBLE_TAG
            && (w.cbSize as usize) >= 22
        {
            let ext = &*(wf as *const WAVEFORMATEXTENSIBLE);
            let sub = ext.SubFormat;
            if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT_GUID && w.wBitsPerSample == 32 {
                return Some((sr, ch, SampleFmt::F32));
            }
            if sub == KSDATAFORMAT_SUBTYPE_PCM_GUID && w.wBitsPerSample == 16 {
                return Some((sr, ch, SampleFmt::I16));
            }
        }
        None
    }
}

fn wasapi_loopback_worker(
    hwnd_raw: isize,
    running: Arc<AtomicBool>,
    silent_flag: Arc<AtomicBool>,
    shared_bands: Arc<Mutex<[f32; BAND_COUNT]>>,
) {
    unsafe {
        let hr_co = CoInitializeEx(None, COINIT_MULTITHREADED);
        if hr_co.is_err() {
            return;
        }
    }

    let hann = build_hann_window();
    let mut ring = [0.0_f32; FFT_SIZE];
    let mut ring_pos = 0usize;
    let mut smooth = [0.0_f32; BAND_COUNT];

    'outer: while running.load(Ordering::Relaxed) {
        let setup = unsafe {
            (|| -> Result<(IAudioClient, IAudioCaptureClient, u32, usize, SampleFmt), windows::core::Error> {
                let enum_: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let dev = enum_.GetDefaultAudioEndpoint(eRender, eConsole)?;
                let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
                let wf_ptr = client.GetMixFormat()?;
                let fmt = inspect_wave_format(wf_ptr);
                CoTaskMemFree(Some(wf_ptr as *const c_void));
                let Some((sr, ch, sfmt)) = fmt else {
                    return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL));
                };
                // GetMixFormat re-acquired because Initialize expects valid WAVEFORMATEX
                let wf_ptr2 = client.GetMixFormat()?;
                let init_res = client.Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_LOOPBACK,
                    200_000, // 20ms
                    0,
                    wf_ptr2,
                    None,
                );
                CoTaskMemFree(Some(wf_ptr2 as *const c_void));
                init_res?;
                let capture: IAudioCaptureClient = client.GetService()?;
                client.Start()?;
                Ok((client, capture, sr, ch, sfmt))
            })()
        };

        let Ok((client, capture, sample_rate, channels, sfmt)) = setup else {
            log_warn("AudioVisualizer: WASAPI loopback init failed; sleeping 2s before retry");
            for _ in 0..20 {
                if !running.load(Ordering::Relaxed) {
                    break 'outer;
                }
                thread::sleep(Duration::from_millis(100));
            }
            continue;
        };

        let mut silent_since: Option<Instant> = Some(Instant::now());
        let mut last_post = Instant::now();
        let mut was_silent_gated = true;

        while running.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(18));
            if !running.load(Ordering::Relaxed) {
                break;
            }

            let mut pkt_frames = match unsafe { capture.GetNextPacketSize() } {
                Ok(n) => n,
                Err(_) => break, // device changed/invalidated -> re-init
            };

            let mut chunk_sq_sum = 0.0_f64;
            let mut chunk_samples = 0usize;

            while pkt_frames > 0 {
                let mut data_ptr: *mut u8 = std::ptr::null_mut();
                let mut frames_avail = 0u32;
                let mut flags = 0u32;
                let hr = unsafe {
                    capture.GetBuffer(
                        &mut data_ptr,
                        &mut frames_avail,
                        &mut flags,
                        None,
                        None,
                    )
                };
                if hr.is_err() {
                    break;
                }

                let is_silent_flag = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0;
                if is_silent_flag || data_ptr.is_null() {
                    for _ in 0..frames_avail {
                        ring[ring_pos] = 0.0;
                        ring_pos = (ring_pos + 1) % FFT_SIZE;
                    }
                    chunk_samples += frames_avail as usize;
                } else {
                    match sfmt {
                        SampleFmt::F32 => {
                            let total_floats = (frames_avail as usize) * channels;
                            let slice = unsafe {
                                std::slice::from_raw_parts(data_ptr as *const f32, total_floats)
                            };
                            for f in slice.chunks_exact(channels) {
                                let mono = f.iter().copied().sum::<f32>() / (channels as f32);
                                ring[ring_pos] = mono;
                                ring_pos = (ring_pos + 1) % FFT_SIZE;
                                chunk_sq_sum += (mono as f64) * (mono as f64);
                                chunk_samples += 1;
                            }
                        }
                        SampleFmt::I16 => {
                            let total_i16 = (frames_avail as usize) * channels;
                            let slice = unsafe {
                                std::slice::from_raw_parts(data_ptr as *const i16, total_i16)
                            };
                            for f in slice.chunks_exact(channels) {
                                let mono = (f.iter().map(|&v| v as f32).sum::<f32>() / (channels as f32))
                                    / 32768.0;
                                ring[ring_pos] = mono;
                                ring_pos = (ring_pos + 1) % FFT_SIZE;
                                chunk_sq_sum += (mono as f64) * (mono as f64);
                                chunk_samples += 1;
                            }
                        }
                    }
                }

                if unsafe { capture.ReleaseBuffer(frames_avail) }.is_err() {
                    break;
                }
                pkt_frames = match unsafe { capture.GetNextPacketSize() } {
                    Ok(n) => n,
                    Err(_) => break,
                };
            }

            let rms = if chunk_samples > 0 {
                (chunk_sq_sum / (chunk_samples as f64)).sqrt() as f32
            } else {
                0.0
            };

            if rms < SILENCE_RMS_THRESHOLD {
                let s_start = silent_since.get_or_insert_with(Instant::now);
                if s_start.elapsed().as_secs_f32() >= SILENCE_GATE_SEC {
                    if !was_silent_gated {
                        was_silent_gated = true;
                        silent_flag.store(true, Ordering::Relaxed);
                        smooth = [0.0; BAND_COUNT];
                        if let Ok(mut g) = shared_bands.lock() {
                            *g = smooth;
                        }
                        if hwnd_raw != 0 {
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(hwnd_raw as *mut c_void),
                                    WM_VISUALIZER_FRAME,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        }
                    }
                    // True idle silence gate: zero redraws pushed while silent!
                    continue;
                }
            } else {
                silent_since = None;
                was_silent_gated = false;
                silent_flag.store(false, Ordering::Relaxed);
            }

            // Compute 512-point windowed FFT -> 32 logarithmic bands (40 Hz .. 14 kHz)
            let mut fft_buf = [Complex::default(); FFT_SIZE];
            for (i, slot) in fft_buf.iter_mut().enumerate() {
                let idx = (ring_pos + i) % FFT_SIZE;
                slot.re = ring[idx] * hann[i];
            }
            fft_512(&mut fft_buf);

            let nyquist = (sample_rate as f32) * 0.5;
            let f_min = 40.0_f32;
            let f_max = 14000.0_f32.min(nyquist * 0.95);
            let bin_hz = (sample_rate as f32) / (FFT_SIZE as f32);

            for (b, slot) in smooth.iter_mut().enumerate() {
                let t0 = b as f32 / BAND_COUNT as f32;
                let t1 = (b + 1) as f32 / BAND_COUNT as f32;
                let lo_hz = f_min * (f_max / f_min).powf(t0);
                let hi_hz = f_min * (f_max / f_min).powf(t1);
                let bin0 = ((lo_hz / bin_hz).floor() as usize).clamp(1, FFT_SIZE / 2 - 1);
                let bin1 = ((hi_hz / bin_hz).ceil() as usize).clamp(bin0 + 1, FFT_SIZE / 2);

                let mut peak = 0.0_f32;
                for k in bin0..bin1 {
                    let c = fft_buf[k];
                    let mag = (c.re * c.re + c.im * c.im).sqrt() / (FFT_SIZE as f32 * 0.25);
                    if mag > peak {
                        peak = mag;
                    }
                }
                // Gentle perceptual curve with tilt compensation for higher frequencies
                let tilt = 1.0 + (b as f32 / BAND_COUNT as f32) * 1.4;
                let norm = ((peak * tilt * 3.8).powf(0.65)).clamp(0.0, 1.0);
                if norm > *slot {
                    *slot = *slot * 0.35 + norm * 0.65;
                } else {
                    *slot *= 0.82;
                }
            }

            if let Ok(mut g) = shared_bands.lock() {
                *g = smooth;
            }

            if last_post.elapsed() >= Duration::from_millis(32) && hwnd_raw != 0 {
                last_post = Instant::now();
                unsafe {
                    let _ = PostMessageW(
                        HWND(hwnd_raw as *mut c_void),
                        WM_VISUALIZER_FRAME,
                        WPARAM(1),
                        LPARAM(0),
                    );
                }
            }
        }

        unsafe {
            let _ = client.Stop();
        }
    }

    unsafe {
        CoUninitialize();
    }
}
