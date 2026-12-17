//! Native OBS Studio 30–33+ Audio Source Plugin written in pure Rust (v1.1.0).
//! - Receives ultra-low-latency 48 kHz 16-bit PCM + XOR-2 FEC audio packets over LAN UDP
//! - Sends periodic 8-byte outbound "LAUH" UDP heartbeats to Gaming PC so Windows Public
//!   Firewall automatically permits return audio packets (same stateful punch-through as Moonlight)

use lan_audio_proto::{
    encode_hello, JitterFecReceiver, PacketHeader, DEFAULT_GAME_PORT, HEADER_SIZE, SAMPLE_RATE,
};
use std::ffi::{c_char, c_void, CStr};
use std::mem::size_of;
use std::net::UdpSocket;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

const OBS_SOURCE_TYPE_INPUT: u32 = 0;
const OBS_SOURCE_AUDIO: u32 = 1 << 1;
const OBS_ICON_TYPE_AUDIO_OUTPUT: u32 = 5;

const OBS_COMBO_TYPE_LIST: i32 = 2;
const OBS_COMBO_FORMAT_INT: i32 = 1;
const OBS_TEXT_DEFAULT: i32 = 0;

const AUDIO_FORMAT_16BIT: u32 = 2;
const SPEAKERS_MONO: u32 = 1;
const SPEAKERS_STEREO: u32 = 2;

const LOG_INFO: i32 = 300;

#[repr(C)]
struct ObsSourceAudio {
    data: [*const u8; 8],
    frames: u32,
    speakers: u32,
    format: u32,
    samples_per_sec: u32,
    timestamp: u64,
}

#[repr(C)]
struct ObsSourceInfo {
    id: *const c_char,
    type_: u32,
    output_flags: u32,
    get_name: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
    create: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    destroy: Option<unsafe extern "C" fn(*mut c_void)>,
    get_width: Option<unsafe extern "C" fn(*mut c_void) -> u32>,
    get_height: Option<unsafe extern "C" fn(*mut c_void) -> u32>,
    get_defaults: Option<unsafe extern "C" fn(*mut c_void)>,
    get_properties: Option<unsafe extern "C" fn(*mut c_void) -> *mut c_void>,
    update: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    activate: Option<unsafe extern "C" fn(*mut c_void)>,
    deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
    show: Option<unsafe extern "C" fn(*mut c_void)>,
    hide: Option<unsafe extern "C" fn(*mut c_void)>,
    video_tick: Option<unsafe extern "C" fn(*mut c_void, f32)>,
    video_render: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    filter_video: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    filter_audio: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    enum_active_sources: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
    save: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    load: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    mouse_click: Option<unsafe extern "C" fn(*mut c_void, *const c_void, i32, bool, u32)>,
    mouse_move: Option<unsafe extern "C" fn(*mut c_void, *const c_void, bool)>,
    mouse_wheel: Option<unsafe extern "C" fn(*mut c_void, *const c_void, i32, i32)>,
    focus: Option<unsafe extern "C" fn(*mut c_void, bool)>,
    key_click: Option<unsafe extern "C" fn(*mut c_void, *const c_void, bool)>,
    filter_remove: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    type_data: *mut c_void,
    free_type_data: Option<unsafe extern "C" fn(*mut c_void)>,
    audio_render: Option<
        unsafe extern "C" fn(*mut c_void, *mut u64, *mut *mut f32, *mut u32, usize, *mut u32) -> bool,
    >,
    enum_all_sources: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
    transition_start: Option<unsafe extern "C" fn(*mut c_void)>,
    transition_stop: Option<unsafe extern "C" fn(*mut c_void)>,
    get_defaults2: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    get_properties2: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    audio_mix: Option<
        unsafe extern "C" fn(*mut c_void, *mut u64, *mut c_void, usize, usize, usize) -> bool,
    >,
    icon_type: u32,
    _pad_icon: u32,
}

struct ObsApi {
    obs_register_source_s: unsafe extern "C" fn(*const ObsSourceInfo, usize),
    obs_source_output_audio: unsafe extern "C" fn(*mut c_void, *const ObsSourceAudio),
    obs_properties_create: unsafe extern "C" fn() -> *mut c_void,
    obs_properties_add_int:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, i32, i32, i32) -> *mut c_void,
    obs_properties_add_text:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, i32) -> *mut c_void,
    obs_properties_add_list:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, i32, i32) -> *mut c_void,
    obs_property_list_add_int:
        unsafe extern "C" fn(*mut c_void, *const c_char, i64) -> usize,
    obs_data_set_default_int: unsafe extern "C" fn(*mut c_void, *const c_char, i64),
    obs_data_set_default_string: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char),
    obs_data_get_int: unsafe extern "C" fn(*mut c_void, *const c_char) -> i64,
    obs_data_get_string: unsafe extern "C" fn(*mut c_void, *const c_char) -> *const c_char,
    os_gettime_ns: unsafe extern "C" fn() -> u64,
    blog: unsafe extern "C" fn(i32, *const c_char, ...),
}

unsafe impl Send for ObsApi {}
unsafe impl Sync for ObsApi {}

static OBS_API: OnceLock<ObsApi> = OnceLock::new();
static mut OBS_MODULE_PTR: *mut c_void = ptr::null_mut();

unsafe fn resolve_sym<T>(hmod: isize, name: &[u8]) -> Option<T> {
    let p = GetProcAddress(hmod, name.as_ptr())?;
    Some(std::mem::transmute_copy(&p))
}

unsafe fn init_obs_api() -> bool {
    let hmod = GetModuleHandleA(b"obs.dll\0".as_ptr());
    if hmod == 0 {
        return false;
    }
    let Some(obs_register_source_s) = resolve_sym(hmod, b"obs_register_source_s\0") else { return false };
    let Some(obs_source_output_audio) = resolve_sym(hmod, b"obs_source_output_audio\0") else { return false };
    let Some(obs_properties_create) = resolve_sym(hmod, b"obs_properties_create\0") else { return false };
    let Some(obs_properties_add_int) = resolve_sym(hmod, b"obs_properties_add_int\0") else { return false };
    let Some(obs_properties_add_text) = resolve_sym(hmod, b"obs_properties_add_text\0") else { return false };
    let Some(obs_properties_add_list) = resolve_sym(hmod, b"obs_properties_add_list\0") else { return false };
    let Some(obs_property_list_add_int) = resolve_sym(hmod, b"obs_property_list_add_int\0") else { return false };
    let Some(obs_data_set_default_int) = resolve_sym(hmod, b"obs_data_set_default_int\0") else { return false };
    let Some(obs_data_set_default_string) = resolve_sym(hmod, b"obs_data_set_default_string\0") else { return false };
    let Some(obs_data_get_int) = resolve_sym(hmod, b"obs_data_get_int\0") else { return false };
    let Some(obs_data_get_string) = resolve_sym(hmod, b"obs_data_get_string\0") else { return false };
    let Some(os_gettime_ns) = resolve_sym(hmod, b"os_gettime_ns\0") else { return false };
    let Some(blog) = resolve_sym(hmod, b"blog\0") else { return false };

    let _ = OBS_API.set(ObsApi {
        obs_register_source_s,
        obs_source_output_audio,
        obs_properties_create,
        obs_properties_add_int,
        obs_properties_add_text,
        obs_properties_add_list,
        obs_property_list_add_int,
        obs_data_set_default_int,
        obs_data_set_default_string,
        obs_data_get_int,
        obs_data_get_string,
        os_gettime_ns,
        blog,
    });
    true
}

struct SourceShared {
    stop: AtomicBool,
    port: AtomicU16,
    channel_filter: AtomicI64,
    jitter_ms: AtomicU32,
    sender_ip: Mutex<String>,
    rebind_needed: AtomicBool,
}

struct ReceiverSource {
    shared: Arc<SourceShared>,
    worker: Option<JoinHandle<()>>,
}

struct ObsSourcePtr(*mut c_void);
unsafe impl Send for ObsSourcePtr {}

fn bind_udp(port: u16) -> Option<UdpSocket> {
    let s = UdpSocket::bind(("0.0.0.0", port)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(10)));
    Some(s)
}

fn run_receiver_thread(source_ptr: ObsSourcePtr, shared: Arc<SourceShared>) {
    let Some(api) = OBS_API.get() else { return };
    let mut current_port = shared.port.load(Ordering::Relaxed);
    let mut jitter = JitterFecReceiver::new(shared.jitter_ms.load(Ordering::Relaxed));
    let mut sock: Option<UdpSocket> = bind_udp(current_port);
    let mut buf = [0u8; 2048];
    let mut latest_seq: u32 = 0;
    let mut audio_ts_ns: u64 = 0;
    let mut has_ts = false;
    let mut logged_active = false;
    let mut last_hello = Instant::now() - Duration::from_secs(5);

    while !shared.stop.load(Ordering::Relaxed) {
        if shared.rebind_needed.swap(false, Ordering::Relaxed) {
            let new_port = shared.port.load(Ordering::Relaxed);
            jitter.set_delay_ms(shared.jitter_ms.load(Ordering::Relaxed));
            if new_port != current_port || sock.is_none() {
                current_port = new_port;
                sock = bind_udp(current_port);
                jitter.reset();
                has_ts = false;
                logged_active = false;
            }
            last_hello = Instant::now() - Duration::from_secs(5);
        }

        let Some(ref s) = sock else {
            thread::sleep(Duration::from_millis(200));
            sock = bind_udp(current_port);
            continue;
        };

        // Send periodic 8-byte outbound UDP heartbeat to Gaming PC so Windows Public
        // Firewall automatically allows return audio packets (Moonlight-style punch-through)
        if last_hello.elapsed() >= Duration::from_secs(1) {
            last_hello = Instant::now();
            let ip = shared.sender_ip.lock().unwrap().trim().to_string();
            if !ip.is_empty() {
                let ch = shared.channel_filter.load(Ordering::Relaxed);
                let sid = if ch == 1 || current_port == 48101 { 1u8 } else { 0u8 };
                let hello = encode_hello(sid);
                let _ = s.send_to(&hello, format!("{ip}:{current_port}"));
            }
        }

        match s.recv(&mut buf) {
            Ok(n) if n > HEADER_SIZE => {
                let Some(hdr) = PacketHeader::decode(&buf[..n]) else {
                    continue;
                };
                let filter = shared.channel_filter.load(Ordering::Relaxed);
                if filter >= 0 && hdr.stream_id as i64 != filter {
                    continue;
                }
                if !logged_active {
                    logged_active = true;
                    unsafe {
                        (api.blog)(
                            LOG_INFO,
                            b"[ZeroLagAudio] Port %u receiving live audio (%u Hz, %u ch)\0".as_ptr()
                                as *const c_char,
                            current_port as u32,
                            hdr.sample_rate,
                            hdr.channels as u32,
                        );
                    }
                }

                let payload = &buf[HEADER_SIZE..n];
                jitter.push_packet(hdr, payload);
                if hdr.flags == lan_audio_proto::FLAG_PCM {
                    latest_seq = hdr.seq;
                }

                while let Some((channels, pcm_bytes)) = jitter.pop_frame(latest_seq) {
                    let bytes_per_frame = (channels as usize) * 2;
                    if bytes_per_frame == 0 || pcm_bytes.len() < bytes_per_frame {
                        continue;
                    }
                    let frames = (pcm_bytes.len() / bytes_per_frame) as u32;
                    let frame_ns = ((frames as u64) * 1_000_000_000) / (SAMPLE_RATE as u64);
                    let now_ns = unsafe { (api.os_gettime_ns)() };

                    if !has_ts || now_ns.abs_diff(audio_ts_ns) > 45_000_000 {
                        audio_ts_ns = now_ns;
                        has_ts = true;
                    } else {
                        audio_ts_ns = audio_ts_ns.wrapping_add(frame_ns);
                    }

                    let mut data_ptrs = [ptr::null(); 8];
                    data_ptrs[0] = pcm_bytes.as_ptr();

                    let audio = ObsSourceAudio {
                        data: data_ptrs,
                        frames,
                        speakers: if channels == 1 {
                            SPEAKERS_MONO
                        } else {
                            SPEAKERS_STEREO
                        },
                        format: AUDIO_FORMAT_16BIT,
                        samples_per_sec: SAMPLE_RATE,
                        timestamp: audio_ts_ns,
                    };

                    unsafe {
                        (api.obs_source_output_audio)(source_ptr.0, &audio);
                    }
                }
            }
            _ => {}
        }
    }
}

unsafe fn read_c_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

unsafe extern "C" fn source_get_name(_type_data: *mut c_void) -> *const c_char {
    b"ZeroLag Audio Receiver (Rust)\0".as_ptr() as *const c_char
}

unsafe extern "C" fn source_get_defaults(settings: *mut c_void) {
    if let Some(api) = OBS_API.get() {
        (api.obs_data_set_default_string)(
            settings,
            b"sender_ip\0".as_ptr() as *const c_char,
            b"192.168.1.39\0".as_ptr() as *const c_char,
        );
        (api.obs_data_set_default_int)(
            settings,
            b"udp_port\0".as_ptr() as *const c_char,
            DEFAULT_GAME_PORT as i64,
        );
        (api.obs_data_set_default_int)(
            settings,
            b"channel_filter\0".as_ptr() as *const c_char,
            -1,
        );
        (api.obs_data_set_default_int)(
            settings,
            b"jitter_ms\0".as_ptr() as *const c_char,
            10,
        );
    }
}

unsafe extern "C" fn source_get_properties(_data: *mut c_void) -> *mut c_void {
    let Some(api) = OBS_API.get() else {
        return ptr::null_mut();
    };
    let props = (api.obs_properties_create)();
    (api.obs_properties_add_text)(
        props,
        b"sender_ip\0".as_ptr() as *const c_char,
        b"Gaming PC IP (Auto Firewall Punch, e.g. 192.168.1.39)\0".as_ptr() as *const c_char,
        OBS_TEXT_DEFAULT,
    );
    (api.obs_properties_add_int)(
        props,
        b"udp_port\0".as_ptr() as *const c_char,
        b"UDP Port (48100 = Game, 48101 = Mic)\0".as_ptr() as *const c_char,
        1024,
        65535,
        1,
    );
    let ch_list = (api.obs_properties_add_list)(
        props,
        b"channel_filter\0".as_ptr() as *const c_char,
        b"Audio Channel\0".as_ptr() as *const c_char,
        OBS_COMBO_TYPE_LIST,
        OBS_COMBO_FORMAT_INT,
    );
    (api.obs_property_list_add_int)(
        ch_list,
        b"Auto (Match UDP Port)\0".as_ptr() as *const c_char,
        -1,
    );
    (api.obs_property_list_add_int)(
        ch_list,
        b"Game / Desktop Audio (0)\0".as_ptr() as *const c_char,
        0,
    );
    (api.obs_property_list_add_int)(
        ch_list,
        b"Gaming PC Mic (1)\0".as_ptr() as *const c_char,
        1,
    );
    (api.obs_properties_add_int)(
        props,
        b"jitter_ms\0".as_ptr() as *const c_char,
        b"Jitter Buffer (ms) [5=LAN, 10-15=Wi-Fi]\0".as_ptr() as *const c_char,
        5,
        50,
        5,
    );
    props
}

unsafe extern "C" fn source_create(settings: *mut c_void, source: *mut c_void) -> *mut c_void {
    let Some(api) = OBS_API.get() else {
        return ptr::null_mut();
    };
    let sender_ip = read_c_string((api.obs_data_get_string)(
        settings,
        b"sender_ip\0".as_ptr() as *const c_char,
    ));
    let port = (api.obs_data_get_int)(settings, b"udp_port\0".as_ptr() as *const c_char)
        .clamp(1024, 65535) as u16;
    let channel_filter =
        (api.obs_data_get_int)(settings, b"channel_filter\0".as_ptr() as *const c_char);
    let jitter_ms = (api.obs_data_get_int)(settings, b"jitter_ms\0".as_ptr() as *const c_char)
        .clamp(5, 50) as u32;

    let shared = Arc::new(SourceShared {
        stop: AtomicBool::new(false),
        port: AtomicU16::new(port),
        channel_filter: AtomicI64::new(channel_filter),
        jitter_ms: AtomicU32::new(jitter_ms),
        sender_ip: Mutex::new(sender_ip),
        rebind_needed: AtomicBool::new(false),
    });

    let sh_clone = shared.clone();
    let src_ptr = ObsSourcePtr(source);
    let worker = thread::spawn(move || {
        run_receiver_thread(src_ptr, sh_clone);
    });

    let boxed = Box::new(ReceiverSource {
        shared,
        worker: Some(worker),
    });
    Box::into_raw(boxed) as *mut c_void
}

unsafe extern "C" fn source_update(data: *mut c_void, settings: *mut c_void) {
    if data.is_null() {
        return;
    }
    let Some(api) = OBS_API.get() else { return };
    let src = &*(data as *const ReceiverSource);
    let sender_ip = read_c_string((api.obs_data_get_string)(
        settings,
        b"sender_ip\0".as_ptr() as *const c_char,
    ));
    let port = (api.obs_data_get_int)(settings, b"udp_port\0".as_ptr() as *const c_char)
        .clamp(1024, 65535) as u16;
    let channel_filter =
        (api.obs_data_get_int)(settings, b"channel_filter\0".as_ptr() as *const c_char);
    let jitter_ms = (api.obs_data_get_int)(settings, b"jitter_ms\0".as_ptr() as *const c_char)
        .clamp(5, 50) as u32;

    if let Ok(mut ip) = src.shared.sender_ip.lock() {
        *ip = sender_ip;
    }
    src.shared.port.store(port, Ordering::Relaxed);
    src.shared.channel_filter.store(channel_filter, Ordering::Relaxed);
    src.shared.jitter_ms.store(jitter_ms, Ordering::Relaxed);
    src.shared.rebind_needed.store(true, Ordering::Relaxed);
}

unsafe extern "C" fn source_destroy(data: *mut c_void) {
    if data.is_null() {
        return;
    }
    let mut boxed = Box::from_raw(data as *mut ReceiverSource);
    boxed.shared.stop.store(true, Ordering::Relaxed);
    if let Some(h) = boxed.worker.take() {
        let _ = h.join();
    }
}

#[no_mangle]
pub unsafe extern "C" fn obs_module_set_pointer(module: *mut c_void) {
    OBS_MODULE_PTR = module;
}

#[no_mangle]
pub extern "C" fn obs_module_ver() -> u32 {
    (31 << 24) | (0 << 16) | 0
}

#[no_mangle]
pub extern "C" fn obs_module_name() -> *const c_char {
    b"ZeroLagAudio Receiver v1.1.0\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn obs_module_description() -> *const c_char {
    b"Ultra-low-latency Rust LAN Audio Receiver with Per-App & Mic separation (v1.1.0)\0".as_ptr()
        as *const c_char
}

#[no_mangle]
pub unsafe extern "C" fn obs_module_load() -> bool {
    if !init_obs_api() {
        return false;
    }
    let Some(api) = OBS_API.get() else {
        return false;
    };

    let info = ObsSourceInfo {
        id: b"zero_lag_audio_receiver\0".as_ptr() as *const c_char,
        type_: OBS_SOURCE_TYPE_INPUT,
        output_flags: OBS_SOURCE_AUDIO,
        get_name: Some(source_get_name),
        create: Some(source_create),
        destroy: Some(source_destroy),
        get_width: None,
        get_height: None,
        get_defaults: Some(source_get_defaults),
        get_properties: Some(source_get_properties),
        update: Some(source_update),
        activate: None,
        deactivate: None,
        show: None,
        hide: None,
        video_tick: None,
        video_render: None,
        filter_video: None,
        filter_audio: None,
        enum_active_sources: None,
        save: None,
        load: None,
        mouse_click: None,
        mouse_move: None,
        mouse_wheel: None,
        focus: None,
        key_click: None,
        filter_remove: None,
        type_data: ptr::null_mut(),
        free_type_data: None,
        audio_render: None,
        enum_all_sources: None,
        transition_start: None,
        transition_stop: None,
        get_defaults2: None,
        get_properties2: None,
        audio_mix: None,
        icon_type: OBS_ICON_TYPE_AUDIO_OUTPUT,
        _pad_icon: 0,
    };

    (api.obs_register_source_s)(&info, size_of::<ObsSourceInfo>());
    (api.blog)(
        LOG_INFO,
        b"[ZeroLagAudio] v1.1.0 Rust OBS Audio Receiver loaded (48kHz 5ms PCM + XOR-FEC + Handshake)\0"
            .as_ptr() as *const c_char,
    );
    true
}

#[no_mangle]
pub extern "C" fn obs_module_unload() {}
