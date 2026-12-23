use std::ffi::c_void;
use windows::core::HSTRING;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

#[derive(Debug, Clone)]
pub struct ParsedUrl {
    pub https: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

pub fn parse_http_url(raw: &str) -> Option<ParsedUrl> {
    let trimmed = raw.trim();
    let (https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        return None;
    };

    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };
    if authority.is_empty() {
        return None;
    }

    let (host, port) = if let Some(colon) = authority.rfind(':') {
        let p_str = &authority[colon + 1..];
        if let Ok(p) = p_str.parse::<u16>() {
            (authority[..colon].to_string(), p)
        } else {
            (authority.to_string(), if https { 443 } else { 80 })
        }
    } else {
        (authority.to_string(), if https { 443 } else { 80 })
    };

    if host.is_empty() {
        return None;
    }

    Some(ParsedUrl {
        https,
        host,
        port,
        path,
    })
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn http_get(url: &str, max_bytes: usize) -> Result<(u16, String), String> {
    let parsed = parse_http_url(url).ok_or_else(|| "Invalid URL".to_string())?;
    let host_h = HSTRING::from(parsed.host.as_str());
    let path_h = HSTRING::from(parsed.path.as_str());
    let agent = HSTRING::from("Drop-Desktop/1.6");
    let get_verb = HSTRING::from("GET");

    unsafe {
        let h_session = WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, None, None, 0);
        if h_session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session, 4_000, 4_000, 5_000, 6_000);

        let h_connect = WinHttpConnect(h_session, &host_h, parsed.port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpConnect failed".to_string());
        }

        let flags = if parsed.https {
            WINHTTP_FLAG_SECURE
        } else {
            Default::default()
        };
        let h_req = WinHttpOpenRequest(
            h_connect,
            &get_verb,
            &path_h,
            None,
            None,
            std::ptr::null(),
            flags,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let headers: Vec<u16> = "Accept: application/json, text/plain, text/html, */*\r\n"
            .encode_utf16()
            .collect();
        let ok = WinHttpSendRequest(h_req, Some(headers.as_slice()), None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();
        if !ok {
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("HTTP request failed".to_string());
        }

        let mut status: u32 = 0;
        let mut slen = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            h_req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some(&mut status as *mut u32 as *mut c_void),
            &mut slen,
            std::ptr::null_mut(),
        );

        let mut body = Vec::new();
        let cap = max_bytes.clamp(16 * 1024, 2 * 1024 * 1024);
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk = (avail as usize).min(64 * 1024);
            let mut buf = vec![0u8; chunk];
            let mut read = 0u32;
            if WinHttpReadData(
                h_req,
                buf.as_mut_ptr() as *mut c_void,
                chunk as u32,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() >= cap {
                body.truncate(cap);
                break;
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        Ok((status as u16, String::from_utf8_lossy(&body).into_owned()))
    }
}
