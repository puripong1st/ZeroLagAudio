#![windows_subsystem = "windows"]

mod config;
mod wasapi;
mod web_ui;

use config::{AppConfig, SharedState};
use std::net::UdpSocket;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, COLOR_WINDOW, DEFAULT_GUI_FONT, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetDlgItem, GetMessageW, GetWindowTextW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetTimer, SetWindowTextW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, MSG, SW_SHOW,
    WINDOW_EX_STYLE, WM_COMMAND, WM_DESTROY, WM_SETFONT, WM_TIMER, WNDCLASSW, WS_BORDER,
    WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const ID_EDIT_IP: i32 = 101;
const ID_BTN_TOGGLE: i32 = 102;
const ID_BTN_WEB: i32 = 103;
const ID_BTN_MUTE_GAME: i32 = 104;
const ID_BTN_MUTE_MIC: i32 = 105;
const ID_LBL_STATUS: i32 = 106;
const ID_LBL_MODE: i32 = 107;
const ID_TIMER_UI: usize = 1;

static STATE: OnceLock<Arc<SharedState>> = OnceLock::new();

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

fn apply_font(hwnd: HWND, font: windows::Win32::Graphics::Gdi::HGDIOBJ) {
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    }
}

fn open_web_ui(port: u16) {
    let url = to_wide(&format!("http://127.0.0.1:{port}"));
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
    let gp = st.game_packets_sent.load(Ordering::Relaxed);
    let mp = st.mic_packets_sent.load(Ordering::Relaxed);
    let (game_on, mic_on, g_port, m_port) = {
        let c = st.config.lock().unwrap();
        (c.game_enabled, c.mic_enabled, c.game_port, c.mic_port)
    };

    set_ctrl_text(
        hwnd,
        ID_BTN_TOGGLE,
        if streaming { "⏹ Stop Streaming" } else { "▶ Start Streaming" },
    );
    set_ctrl_text(
        hwnd,
        ID_BTN_MUTE_GAME,
        if game_on { "🔊 Game: ON" } else { "🔇 Game: MUTED" },
    );
    set_ctrl_text(
        hwnd,
        ID_BTN_MUTE_MIC,
        if mic_on { "🎙 Mic: ON" } else { "🔇 Mic: MUTED" },
    );
    set_ctrl_text(
        hwnd,
        ID_LBL_STATUS,
        &format!(
            "Status: {} | Ports: {}/{} | Pkts: G={} M={}",
            if streaming { "STREAMING" } else { "STOPPED" },
            g_port,
            m_port,
            gp,
            mp
        ),
    );
    set_ctrl_text(hwnd, ID_LBL_MODE, &format!("Mode: {mode}"));
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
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
                        open_web_ui(port);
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

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("ZeroLagAudioSenderWnd");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as *mut _),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("ZeroLagAudio Sender (Rust — Zero-Lag Per-App & Mic)"),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE,
            200,
            180,
            470,
            245,
            HWND(std::ptr::null_mut()),
            None,
            hinst,
            None,
        )
        .expect("CreateWindowExW failed");

        let font = GetStockObject(DEFAULT_GUI_FONT);

        let mk = |cls: PCWSTR, txt: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: i32| {
            let wt = to_wide(txt);
            let ctrl = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                cls,
                PCWSTR(wt.as_ptr()),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(style),
                x,
                y,
                w,
                h,
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HMENU(id as isize as *mut _),
                hinst,
                None,
            );
            if let Ok(c) = ctrl {
                apply_font(c, font);
            }
        };

        let base = (WS_CHILD | WS_VISIBLE).0;
        mk(w!("STATIC"), "Streaming Laptop IP (OBS):", base, 16, 16, 155, 22, 200);
        mk(
            w!("EDIT"),
            &initial_ip,
            base | WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32,
            175,
            13,
            140,
            24,
            ID_EDIT_IP,
        );
        mk(w!("BUTTON"), "▶ Start Streaming", base | WS_TABSTOP.0, 325, 12, 122, 26, ID_BTN_TOGGLE);

        mk(w!("BUTTON"), "🔊 Game: ON", base | WS_TABSTOP.0, 16, 52, 130, 28, ID_BTN_MUTE_GAME);
        mk(w!("BUTTON"), "🎙 Mic: ON", base | WS_TABSTOP.0, 156, 52, 130, 28, ID_BTN_MUTE_MIC);
        mk(
            w!("BUTTON"),
            "⚙ เลือกปิด/เปิดแอป & ไมค์",
            base | WS_TABSTOP.0,
            296,
            52,
            151,
            28,
            ID_BTN_WEB,
        );

        mk(w!("STATIC"), "Status: Ready", base, 16, 94, 430, 20, ID_LBL_STATUS);
        mk(w!("STATIC"), "Mode: Idle", base, 16, 118, 430, 20, ID_LBL_MODE);
        mk(
            w!("STATIC"),
            &format!("OBS Dock / Control URL:  http://{lan_ip}:{web_port}"),
            base,
            16,
            150,
            430,
            20,
            201,
        );
        mk(
            w!("STATIC"),
            "Tip: เอาลิงก์ด้านบนไปใส่เป็น Custom Browser Dock ใน OBS เพื่อกดปิดเสียงแอปได้สดๆ",
            base,
            16,
            174,
            435,
            22,
            202,
        );

        refresh_ui(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);
        SetTimer(hwnd, ID_TIMER_UI, 500, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(std::ptr::null_mut()), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
