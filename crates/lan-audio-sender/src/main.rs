#![windows_subsystem = "windows"]

mod config;
mod updater;
mod wasapi;
mod web_ui;

use config::{AppConfig, SharedState, APP_VERSION};
use std::ffi::c_void;
use std::net::UdpSocket;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, SetBkColor, SetTextColor, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DEFAULT_QUALITY, FF_SWISS, HDC, HGDIOBJ, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetDlgItem, GetMessageW, GetWindowTextW,
    LoadIconW, PostQuitMessage, RegisterClassW, SendMessageW, SetTimer, SetWindowTextW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, HMENU, MSG, SW_SHOW, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFONT, WM_TIMER,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const ID_EDIT_IP: i32 = 101;
const ID_BTN_TOGGLE: i32 = 102;
const ID_BTN_WEB: i32 = 103;
const ID_BTN_MUTE_GAME: i32 = 104;
const ID_BTN_MUTE_MIC: i32 = 105;
const ID_BTN_UPDATE: i32 = 106;
const ID_LBL_STATUS: i32 = 107;
const ID_LBL_MODE: i32 = 108;
const ID_LBL_PEER: i32 = 109;
const ID_LBL_UPDATE: i32 = 110;
const ID_TIMER_UI: usize = 1;

// Dark Studio Theme Colors (BGR format for Win32 COLORREF)
const BG_COLOR: u32 = 0x0018100A;     // #0A1018
const EDIT_BG_COLOR: u32 = 0x00261910; // #101926
const TEXT_COLOR: u32 = 0x00FFF4EE;   // #EEF4FF
const MUTED_COLOR: u32 = 0x00BDA08E;  // #8EA0BD

static STATE: OnceLock<Arc<SharedState>> = OnceLock::new();
static BG_BRUSH: OnceLock<isize> = OnceLock::new();
static EDIT_BRUSH: OnceLock<isize> = OnceLock::new();

fn detect_local_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_ctrl_text(hwnd: HWND, id: i32, text: &str) {
    unsafe {
        if let Ok(ctrl) = GetDlgItem(hwnd, id) {
            let w = to_wide(text);
            let _ = SetWindowTextW(ctrl, PCWSTR(w.as_ptr()));
        }
    }
}

fn get_ctrl_text(hwnd: HWND, id: i32) -> String {
    unsafe {
        if let Ok(ctrl) = GetDlgItem(hwnd, id) {
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(ctrl, &mut buf);
            if n > 0 {
                return String::from_utf16_lossy(&buf[..n as usize]);
            }
        }
    }
    String::new()
}

fn open_url(url_str: &str) {
    let url = to_wide(url_str);
    unsafe {
        ShellExecuteW(
            HWND(std::ptr::null_mut()),
            w!("open"),
            PCWSTR(url.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
    }
}

fn refresh_ui(hwnd: HWND) {
    let Some(st) = STATE.get() else { return };
    let streaming = st.streaming.load(Ordering::Relaxed);
    let mode = st.capture_mode_text.lock().unwrap().clone();
    let peer = st.obs_peer_text.lock().unwrap().clone();
    let err = st.last_error.lock().unwrap().clone();
    let upd = st.update_info.lock().unwrap().clone();
    let gp = st.game_packets_sent.load(Ordering::Relaxed);
    let mp = st.mic_packets_sent.load(Ordering::Relaxed);
    let g_lvl = (st.game_peak().sqrt() * 100.0).min(100.0) as u32;
    let m_lvl = (st.mic_peak().sqrt() * 100.0).min(100.0) as u32;
    let (game_on, mic_on) = {
        let c = st.config.lock().unwrap();
        (c.game_enabled, c.mic_enabled)
    };

    set_ctrl_text(
        hwnd,
        ID_BTN_TOGGLE,
        if streaming { "⏹ หยุดส่งเสียง" } else { "▶ เริ่มส่งเสียง" },
    );
    let game_btn_txt = if game_on {
        format!("🔊 Game: ON ({g_lvl}%)")
    } else {
        "🔇 Game: MUTED".to_string()
    };
    set_ctrl_text(hwnd, ID_BTN_MUTE_GAME, &game_btn_txt);

    let mic_btn_txt = if mic_on {
        format!("🎙 Mic: ON ({m_lvl}%)")
    } else {
        "🔇 Mic: MUTED".to_string()
    };
    set_ctrl_text(hwnd, ID_BTN_MUTE_MIC, &mic_btn_txt);

    set_ctrl_text(
        hwnd,
        ID_LBL_STATUS,
        &format!(
            "Status: {}   |   Packets: Game {}  /  Mic {}",
            if streaming { "● STREAMING" } else { "STOPPED" },
            gp,
            mp
        ),
    );
    let mode_lbl = if err.is_empty() {
        format!("Capture: {mode}")
    } else {
        format!("Error: {err}")
    };
    set_ctrl_text(hwnd, ID_LBL_MODE, &mode_lbl);
    set_ctrl_text(hwnd, ID_LBL_PEER, &format!("OBS Link: {peer}"));
    set_ctrl_text(hwnd, ID_LBL_UPDATE, &format!("Update: {}", upd.message));
    set_ctrl_text(
        hwnd,
        ID_BTN_UPDATE,
        if upd.state == "available" {
            "⬇ โหลดอัปเดตใหม่"
        } else {
            "🔄 เช็กอัปเดต"
        },
    );
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC => {
            let hdc = HDC(wparam.0 as *mut c_void);
            let ctrl_id = windows::Win32::UI::WindowsAndMessaging::GetDlgCtrlID(HWND(
                lparam.0 as *mut c_void,
            ));
            let col = if ctrl_id == 202 || ctrl_id == ID_LBL_PEER || ctrl_id == ID_LBL_UPDATE {
                MUTED_COLOR
            } else {
                TEXT_COLOR
            };
            SetTextColor(hdc, COLORREF(col));
            SetBkColor(hdc, COLORREF(BG_COLOR));
            return LRESULT(*BG_BRUSH.get().unwrap_or(&0));
        }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut c_void);
            SetTextColor(hdc, COLORREF(TEXT_COLOR));
            SetBkColor(hdc, COLORREF(EDIT_BG_COLOR));
            return LRESULT(*EDIT_BRUSH.get().unwrap_or(&0));
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            if let Some(st) = STATE.get() {
                match id {
                    ID_BTN_TOGGLE => {
                        let ip = get_ctrl_text(hwnd, ID_EDIT_IP).trim().to_string();
                        if !ip.is_empty() {
                            let mut cfg = st.config.lock().unwrap();
                            cfg.target_ip = ip;
                            cfg.save();
                        }
                        let next = !st.streaming.load(Ordering::Relaxed);
                        st.streaming.store(next, Ordering::Relaxed);
                        st.config_dirty.store(true, Ordering::Relaxed);
                        refresh_ui(hwnd);
                    }
                    ID_BTN_WEB => {
                        let port = st.config.lock().unwrap().web_port;
                        open_url(&format!("http://127.0.0.1:{port}"));
                    }
                    ID_BTN_MUTE_GAME => {
                        let mut cfg = st.config.lock().unwrap();
                        cfg.game_enabled = !cfg.game_enabled;
                        cfg.save();
                        st.config_dirty.store(true, Ordering::Relaxed);
                        refresh_ui(hwnd);
                    }
                    ID_BTN_MUTE_MIC => {
                        let mut cfg = st.config.lock().unwrap();
                        cfg.mic_enabled = !cfg.mic_enabled;
                        cfg.save();
                        st.config_dirty.store(true, Ordering::Relaxed);
                        refresh_ui(hwnd);
                    }
                    ID_BTN_UPDATE => {
                        let upd = st.update_info.lock().unwrap().clone();
                        if upd.state == "available" {
                            open_url(&upd.release_url);
                        } else {
                            updater::check_for_updates_async(st.clone());
                            refresh_ui(hwnd);
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            refresh_ui(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(st) = STATE.get() {
                st.streaming.store(false, Ordering::Relaxed);
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let cfg = AppConfig::load();
    let auto_start = cfg.auto_start;
    let initial_ip = cfg.target_ip.clone();
    let web_port = cfg.web_port;
    let lan_ip = detect_local_lan_ip();

    let state = SharedState::new(cfg);
    if auto_start {
        state.streaming.store(true, Ordering::Relaxed);
    }
    let _ = STATE.set(state.clone());

    wasapi::start_audio_engine(state.clone());
    web_ui::start_web_server(state.clone());
    updater::check_for_updates_async(state.clone());

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let bg_brush = CreateSolidBrush(COLORREF(BG_COLOR));
        let edit_brush = CreateSolidBrush(COLORREF(EDIT_BG_COLOR));
        let _ = BG_BRUSH.set(bg_brush.0 as isize);
        let _ = EDIT_BRUSH.set(edit_brush.0 as isize);

        let hicon = LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default();

        let class_name = w!("ZeroLagAudioSenderDarkWnd");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            hIcon: hicon,
            hbrBackground: bg_brush,
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let title = to_wide(&format!("⚡ ZeroLagAudio v{APP_VERSION} — Gaming PC Sender"));
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            PCWSTR(title.as_ptr()),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE,
            220,
            160,
            520,
            292,
            HWND(std::ptr::null_mut()),
            None,
            hinst,
            None,
        )
        .expect("CreateWindowExW failed");

        // Enable Windows 11 Native Dark Titlebar
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );

        let font = CreateFontW(
            -14,
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            DEFAULT_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            w!("Segoe UI"),
        );

        let mk = |cls: PCWSTR, txt: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: i32| {
            let wt = to_wide(txt);
            let ctrl = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                cls,
                PCWSTR(wt.as_ptr()),
                WINDOW_STYLE(style),
                x,
                y,
                w,
                h,
                hwnd,
                HMENU(id as isize as *mut _),
                hinst,
                None,
            );
            if let Ok(c) = ctrl {
                SendMessageW(c, WM_SETFONT, WPARAM(HGDIOBJ(font.0).0 as usize), LPARAM(1));
            }
        };

        let base = (WS_CHILD | WS_VISIBLE).0;
        mk(w!("STATIC"), "IP โน้ตบุ๊ก (OBS):", base, 18, 19, 118, 22, 200);
        mk(
            w!("EDIT"),
            &initial_ip,
            base | WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32,
            140,
            15,
            155,
            26,
            ID_EDIT_IP,
        );
        mk(w!("BUTTON"), "▶ เริ่มส่งเสียง", base | WS_TABSTOP.0, 308, 14, 186, 28, ID_BTN_TOGGLE);

        mk(w!("BUTTON"), "🔊 Game: ON", base | WS_TABSTOP.0, 18, 54, 152, 30, ID_BTN_MUTE_GAME);
        mk(w!("BUTTON"), "🎙 Mic: ON", base | WS_TABSTOP.0, 178, 54, 152, 30, ID_BTN_MUTE_MIC);
        mk(w!("BUTTON"), "🎛 เปิดหน้า Mixer เต็ม", base | WS_TABSTOP.0, 338, 54, 156, 30, ID_BTN_WEB);

        mk(w!("STATIC"), "Status: Ready", base, 18, 98, 476, 20, ID_LBL_STATUS);
        mk(w!("STATIC"), "Capture: Idle", base, 18, 122, 476, 20, ID_LBL_MODE);
        mk(w!("STATIC"), "OBS Link: Waiting...", base, 18, 146, 476, 20, ID_LBL_PEER);
        mk(
            w!("STATIC"),
            &format!("OBS Dock URL:  http://{lan_ip}:{web_port}"),
            base,
            18,
            174,
            476,
            20,
            201,
        );

        mk(w!("STATIC"), "Update: กำลังเช็ก...", base, 18, 206, 330, 22, ID_LBL_UPDATE);
        mk(w!("BUTTON"), "🔄 เช็กอัปเดต", base | WS_TABSTOP.0, 358, 201, 136, 28, ID_BTN_UPDATE);

        mk(
            w!("STATIC"),
            "Tip: เอาลิงก์ OBS Dock ด้านบนไปใส่ใน OBS บนโน้ตบุ๊ก เพื่อปิดเสียงรายแอปได้สดๆ",
            base,
            18,
            234,
            476,
            20,
            202,
        );

        refresh_ui(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);
        SetTimer(hwnd, ID_TIMER_UI, 350, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(std::ptr::null_mut()), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
