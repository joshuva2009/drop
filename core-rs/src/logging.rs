use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::{
    MiniDumpNormal, MiniDumpWriteDump, OutputDebugStringW, SetUnhandledExceptionFilter,
    EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId};

static LOG_FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub fn drop_data_root() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let root = base.join("Drop");
    let _ = fs::create_dir_all(&root);
    root
}

pub fn logs_dir() -> PathBuf {
    let dir = drop_data_root().join("logs");
    let _ = fs::create_dir_all(&dir);
    dir
}

unsafe extern "system" fn unhandled_exception_filter(
    exception_info: *const EXCEPTION_POINTERS,
) -> i32 {
    crate::translucent_tb::ensure_native_taskbar_shown();
    crate::translucent_tb::restore_native_tb_appearance();
    let dir = logs_dir();
    let pid = GetCurrentProcessId();
    let tick = GetTickCount64();
    let dump_path = dir.join(format!("drop_core_crash_{pid}_{tick}.dmp"));

    if let Ok(file) = File::create(&dump_path) {
        let mei = MINIDUMP_EXCEPTION_INFORMATION {
            ThreadId: GetCurrentThreadId(),
            ExceptionPointers: exception_info as *mut _,
            ClientPointers: false.into(),
        };
        let ep_opt = if exception_info.is_null() {
            None
        } else {
            Some(&mei as *const MINIDUMP_EXCEPTION_INFORMATION)
        };
        let _ = MiniDumpWriteDump(
            GetCurrentProcess(),
            pid,
            HANDLE(file.as_raw_handle()),
            MiniDumpNormal,
            ep_opt,
            None,
            None,
        );
    }

    let code = if !exception_info.is_null() && !(*exception_info).ExceptionRecord.is_null() {
        (*(*exception_info).ExceptionRecord).ExceptionCode.0
    } else {
        0
    };
    log_error(&format!(
        "Unhandled SEH exception 0x{:08X}; minidump written to {}",
        code,
        dump_path.display()
    ));
    0 // EXCEPTION_CONTINUE_SEARCH
}

pub fn init_logging() {
    let dir = logs_dir();
    rotate_logs(&dir, 4);

    let tick = unsafe { GetTickCount64() };
    let pid = std::process::id();
    let path = dir.join(format!("drop_core_{pid}_{tick}.log"));
    let file = OpenOptions::new().create(true).append(true).open(&path).ok();

    let _ = LOG_FILE.set(Mutex::new(file));

    unsafe {
        SetUnhandledExceptionFilter(Some(unhandled_exception_filter));
    }

    std::panic::set_hook(Box::new(|info| {
        crate::translucent_tb::ensure_native_taskbar_shown();
    crate::translucent_tb::restore_native_tb_appearance();
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        log_error(&format!("PANIC at {loc}: {payload}"));
    }));

    log_info("drop_core logging & SEH minidump handler initialized");
}

fn rotate_logs(dir: &PathBuf, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("log") {
                let mtime = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                Some((mtime, p))
            } else {
                None
            }
        })
        .collect();

    if files.len() <= keep {
        return;
    }

    files.sort_by_key(|(t, _)| *t);
    let remove_count = files.len().saturating_sub(keep);
    for (_, path) in files.into_iter().take(remove_count) {
        let _ = fs::remove_file(path);
    }
}

pub fn log_info(msg: &str) {
    write_line("INFO", msg);
}

pub fn log_warn(msg: &str) {
    write_line("WARN", msg);
}

pub fn log_error(msg: &str) {
    write_line("ERROR", msg);
}

fn write_line(level: &str, msg: &str) {
    let line = format!("[{level}] {msg}\n");
    let wide: Vec<u16> = line.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        OutputDebugStringW(PCWSTR(wide.as_ptr()));
    }

    if let Some(lock) = LOG_FILE.get() {
        if let Ok(mut guard) = lock.lock() {
            if let Some(ref mut f) = *guard {
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
            }
        }
    }
}
