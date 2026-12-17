use crate::config::{SharedState, UpdateInfo, APP_VERSION, GITHUB_REPO};
use serde::Deserialize;
use std::ffi::c_void;
use std::sync::Arc;
use std::thread;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|p| p.split('-').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

fn fetch_latest_release_json() -> Result<String, String> {
    unsafe {
        let ua = HSTRING::from(format!("ZeroLagAudio/{APP_VERSION}"));
        let session = WinHttpOpen(
            &ua,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }

        let connect = WinHttpConnect(session, w!("api.github.com"), 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".to_string());
        }

        let path = HSTRING::from(format!("/repos/{GITHUB_REPO}/releases/latest"));
        let req = WinHttpOpenRequest(
            connect,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let headers = w!("Accept: application/vnd.github+json\r\n");
        let send_ok = WinHttpSendRequest(req, Some(headers.as_wide()), None, 0, 0, 0);
        if send_ok.is_err() {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("ไม่สามารถเชื่อมต่อ GitHub ได้".to_string());
        }

        if WinHttpReceiveResponse(req, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("ไม่ได้รับการตอบกลับจาก GitHub".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut c_void),
            &mut status_len,
            std::ptr::null_mut(),
        );

        let mut body = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_len = (avail as usize).min(16384);
            let mut buf = vec![0u8; chunk_len];
            let mut read: u32 = 0;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, chunk_len as u32, &mut read)
                .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > 262_144 {
                break;
            }
        }

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);

        if status_code != 200 {
            return Err(format!("GitHub HTTP {status_code}"));
        }
        String::from_utf8(body).map_err(|_| "Invalid UTF-8 response".to_string())
    }
}

pub fn check_for_updates_async(state: Arc<SharedState>) {
    {
        if let Ok(mut u) = state.update_info.lock() {
            if u.state == "checking" {
                return;
            }
            u.state = "checking".to_string();
            u.message = "กำลังตรวจสอบเวอร์ชันล่าสุดบน GitHub...".to_string();
        }
    }

    thread::spawn(move || {
        let result = fetch_latest_release_json().and_then(|text| {
            serde_json::from_str::<GithubRelease>(&text)
                .map_err(|e| format!("Parse release JSON: {e}"))
        });

        let info = match result {
            Ok(rel) => {
                let cur = parse_semver(APP_VERSION);
                let lat = parse_semver(&rel.tag_name);
                let zip_url = rel
                    .assets
                    .iter()
                    .find(|a| a.name.to_lowercase().ends_with(".zip"))
                    .or_else(|| {
                        rel.assets
                            .iter()
                            .find(|a| a.name.to_lowercase().ends_with(".exe"))
                    })
                    .map(|a| a.browser_download_url.clone())
                    .unwrap_or_else(|| rel.html_url.clone());

                let preview: String = rel
                    .body
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .take(4)
                    .collect::<Vec<_>>()
                    .join("\n");

                if lat > cur {
                    UpdateInfo {
                        state: "available".to_string(),
                        current_version: format!("v{APP_VERSION}"),
                        latest_version: rel.tag_name.clone(),
                        release_url: rel.html_url,
                        download_url: zip_url,
                        notes_preview: preview,
                        message: format!("มีเวอร์ชันใหม่ {} พร้อมให้ดาวน์โหลด!", rel.tag_name),
                    }
                } else {
                    UpdateInfo {
                        state: "up_to_date".to_string(),
                        current_version: format!("v{APP_VERSION}"),
                        latest_version: rel.tag_name.clone(),
                        release_url: rel.html_url,
                        download_url: zip_url,
                        notes_preview: preview,
                        message: format!("เป็นเวอร์ชันล่าสุดแล้ว (v{APP_VERSION})"),
                    }
                }
            }
            Err(err) => UpdateInfo {
                state: "error".to_string(),
                current_version: format!("v{APP_VERSION}"),
                latest_version: String::new(),
                release_url: format!("https://github.com/{GITHUB_REPO}/releases/latest"),
                download_url: String::new(),
                notes_preview: String::new(),
                message: format!("ตรวจสอบอัปเดตไม่สำเร็จ: {err}"),
            },
        };

        if let Ok(mut u) = state.update_info.lock() {
            *u = info;
        }
    });
}
