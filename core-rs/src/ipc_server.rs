use crate::logging::{log_info, log_warn};
use drop_shared::{IpcRequest, IpcResponse};
use std::fs::OpenOptions;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_APP};

pub const WM_IPC_DISPATCH: u32 = WM_APP + 206;
const PIPE_NAME_STR: &str = r"\\.\pipe\drop_core_ipc";

pub struct PendingIpcCall {
    pub req: IpcRequest,
    pub resp: Option<IpcResponse>,
}

pub struct IpcServer {
    stop_flag: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl IpcServer {
    pub fn start(controller_hwnd: HWND) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let hwnd_raw = controller_hwnd.0 as isize;

        let handle = thread::spawn(move || {
            log_info("IPC server listening on \\\\.\\pipe\\drop_core_ipc");

            let pipe: HANDLE = unsafe {
                CreateNamedPipeW(
                    w!(r"\\.\pipe\drop_core_ipc"),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    4,
                    65536,
                    65536,
                    0,
                    None,
                )
            };

            if pipe.is_invalid() {
                log_warn("CreateNamedPipeW failed");
                return;
            }

            while !stop_clone.load(Ordering::Relaxed) {
                let connected = unsafe {
                    match ConnectNamedPipe(pipe, None) {
                        Ok(()) => true,
                        Err(_) => GetLastError() == ERROR_PIPE_CONNECTED,
                    }
                };

                if stop_clone.load(Ordering::Relaxed) {
                    unsafe {
                        let _ = DisconnectNamedPipe(pipe);
                    }
                    break;
                }

                if !connected {
                    continue;
                }

                let line = read_line_from_pipe(pipe);
                if let Some(trimmed) = line.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                    let response = match serde_json::from_str::<IpcRequest>(&trimmed) {
                        Ok(req) => {
                            let mut call = PendingIpcCall { req, resp: None };
                            unsafe {
                                SendMessageW(
                                    HWND(hwnd_raw as *mut _),
                                    WM_IPC_DISPATCH,
                                    WPARAM(&mut call as *mut PendingIpcCall as usize),
                                    LPARAM(0),
                                );
                            }
                            call.resp.unwrap_or_else(|| {
                                IpcResponse::err(String::new(), "No response from UI thread")
                            })
                        }
                        Err(e) => IpcResponse::err(String::new(), format!("Invalid IPC JSON: {e}")),
                    };

                    if let Ok(mut out) = serde_json::to_string(&response) {
                        out.push('\n');
                        write_all_pipe(pipe, out.as_bytes());
                    }
                }

                unsafe {
                    let _ = FlushFileBuffers(pipe);
                    let _ = DisconnectNamedPipe(pipe);
                }
            }

            unsafe {
                let _ = CloseHandle(pipe);
            }
            log_info("IPC server stopped");
        });

        Self {
            stop_flag,
            thread: Some(handle),
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        // Unblock ConnectNamedPipe if waiting
        let _ = OpenOptions::new().read(true).write(true).open(PIPE_NAME_STR);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn read_line_from_pipe(pipe: HANDLE) -> Option<String> {
    let mut buf = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    loop {
        let mut read_bytes = 0u32;
        let ok = unsafe { ReadFile(pipe, Some(&mut byte), Some(&mut read_bytes), None).is_ok() };
        if !ok || read_bytes == 0 {
            break;
        }
        if byte[0] == b'\n' {
            break;
        }
        buf.push(byte[0]);
        if buf.len() > 262_144 {
            break;
        }
    }
    if buf.is_empty() {
        None
    } else {
        Some(String::from_utf8_lossy(&buf).to_string())
    }
}

fn write_all_pipe(pipe: HANDLE, mut data: &[u8]) {
    while !data.is_empty() {
        let mut written = 0u32;
        let ok = unsafe { WriteFile(pipe, Some(data), Some(&mut written), None).is_ok() };
        if !ok || written == 0 {
            break;
        }
        data = &data[written as usize..];
    }
}
