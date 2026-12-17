use crate::config::{AudioAppInfo, FilterMode, MicDeviceInfo, SharedState};
use lan_audio_proto::{
    encode_pcm_packet, encode_xor_parity, FRAME_SAMPLES, HEADER_SIZE, SAMPLE_RATE, STREAM_GAME,
    STREAM_MIC,
};
use std::collections::{HashMap, VecDeque};
use std::mem::size_of;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{implement, w, Interface, HSTRING, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, MMDeviceEnumerator, AudioSessionStateActive, AudioSessionStateExpired,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, DEVICE_STATE_ACTIVE,
    PROCESS_LOOPBACK_MODE, PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IAgileObject,
    IAgileObject_Impl, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, OpenProcess,
    QueryFullProcessImageNameW, SetEvent, WaitForSingleObject, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

// Raw WinMM timer precision (1 ms) for rock-solid 5 ms UDP packet pacing
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(uperiod: u32) -> u32;
    fn timeEndPeriod(uperiod: u32) -> u32;
}

struct ComGuard;
impl ComGuard {
    fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self
    }
}
impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

struct ProAudioGuard(Option<HANDLE>);
impl ProAudioGuard {
    fn enter() -> Self {
        unsafe {
            let mut idx = 0u32;
            let h = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut idx).ok();
            Self(h)
        }
    }
}
impl Drop for ProAudioGuard {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = AvRevertMmThreadCharacteristics(h);
            }
        }
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler, IAgileObject)]
struct ActivationHandler {
    event: HANDLE,
}

impl IAgileObject_Impl for ActivationHandler_Impl {}

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationHandler_Impl {
    fn ActivateCompleted(
        &self,
        _activateoperation: Option<&IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        unsafe {
            let _ = SetEvent(self.event);
        }
        Ok(())
    }
}

fn build_float_wfex(channels: u16) -> WAVEFORMATEX {
    let bits: u16 = 32;
    let block_align = channels * (bits / 8);
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
        nChannels: channels,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * block_align as u32,
        nBlockAlign: block_align,
        wBitsPerSample: bits,
        cbSize: 0,
    }
}

fn process_name_from_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(h);
        if ok.is_err() || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let name = full.rsplit('\\').next().unwrap_or(&full).to_string();
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    }
}

/// Enumerate all active Windows audio sessions on the default render device.
pub fn enumerate_audio_apps() -> Vec<AudioAppInfo> {
    let _com = ComGuard::new();
    let mut map: HashMap<String, AudioAppInfo> = HashMap::new();
    let self_pid = std::process::id();

    unsafe {
        let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            return Vec::new();
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return Vec::new();
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return Vec::new();
        };
        let Ok(session_enum) = mgr.GetSessionEnumerator() else {
            return Vec::new();
        };
        let count = session_enum.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = session_enum.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let state = ctrl.GetState().unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired {
                continue;
            }
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == 0 || pid == self_pid {
                continue;
            }
            let Some(exe_name) = process_name_from_pid(pid) else {
                continue;
            };
            let key = exe_name.to_lowercase();
            let playing = state == AudioSessionStateActive;
            let entry = map.entry(key).or_insert_with(|| AudioAppInfo {
                exe_name: exe_name.clone(),
                pids: Vec::new(),
                is_playing: false,
            });
            if !entry.pids.contains(&pid) {
                entry.pids.push(pid);
            }
            if playing {
                entry.is_playing = true;
            }
        }
    }

    let mut list: Vec<AudioAppInfo> = map.into_values().collect();
    list.sort_by(|a, b| {
        b.is_playing
            .cmp(&a.is_playing)
            .then_with(|| a.exe_name.to_lowercase().cmp(&b.exe_name.to_lowercase()))
    });
    list
}

/// Enumerate all active Windows capture (microphone) endpoints.
pub fn enumerate_microphones() -> Vec<MicDeviceInfo> {
    let _com = ComGuard::new();
    let mut out = Vec::new();
    unsafe {
        let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            return out;
        };
        let Ok(collection) = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else {
            return out;
        };
        let count = collection.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(dev) = collection.Item(i) else {
                continue;
            };
            let id_str = match dev.GetId() {
                Ok(pwstr) => {
                    let s = pwstr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pwstr.0 as *const _));
                    s
                }
                Err(_) => continue,
            };
            let name = match dev.OpenPropertyStore(STGM_READ) {
                Ok(store) => match store.GetValue(&PKEY_Device_FriendlyName) {
                    Ok(pv) => pv.to_string(),
                    Err(_) => id_str.clone(),
                },
                Err(_) => id_str.clone(),
            };
            out.push(MicDeviceInfo { id: id_str, name });
        }
    }
    out
}

/// Activate a WASAPI Process Loopback IAudioClient for a given PID and mode (Include or Exclude).
fn activate_process_loopback(pid: u32, mode: PROCESS_LOOPBACK_MODE) -> Result<IAudioClient, String> {
    unsafe {
        let event = CreateEventW(None, false, false, None).map_err(|e| format!("CreateEvent: {e}"))?;
        let handler: IActivateAudioInterfaceCompletionHandler = ActivationHandler { event }.into();

        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: mode,
                },
            },
        };

        #[repr(C)]
        struct RawBlobPropVariant {
            vt: u16,
            w_reserved1: u16,
            w_reserved2: u16,
            w_reserved3: u16,
            cb_size: u32,
            _pad: u32,
            p_blob_data: *mut u8,
        }

        let raw_pv = RawBlobPropVariant {
            vt: 65, // VT_BLOB
            w_reserved1: 0,
            w_reserved2: 0,
            w_reserved3: 0,
            cb_size: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            _pad: 0,
            p_blob_data: &mut params as *mut _ as *mut u8,
        };

        let op_res = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw_pv as *const RawBlobPropVariant as *const windows_core::PROPVARIANT),
            &handler,
        );

        let op = match op_res {
            Ok(op) => op,
            Err(e) => {
                let _ = CloseHandle(event);
                return Err(format!("ActivateAudioInterfaceAsync: {e}"));
            }
        };

        let wait = WaitForSingleObject(event, 3000);
        let _ = CloseHandle(event);
        if wait != WAIT_OBJECT_0 {
            return Err("ActivateAudioInterfaceAsync timeout".to_string());
        }

        let mut hr = windows::core::HRESULT(0);
        let mut unk = None;
        op.GetActivateResult(&mut hr, &mut unk)
            .map_err(|e| format!("GetActivateResult: {e}"))?;
        hr.ok().map_err(|e| format!("ProcessLoopback HR: {e}"))?;
        let unk = unk.ok_or_else(|| "Activated interface is null".to_string())?;
        unk.cast::<IAudioClient>()
            .map_err(|e| format!("Cast IAudioClient: {e}"))
    }
}

/// Activate standard system-wide WASAPI loopback on the default render device.
fn activate_system_loopback() -> Result<IAudioClient, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("DefaultRender: {e}"))?;
        device
            .Activate::<IAudioClient>(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate IAudioClient: {e}"))
    }
}

/// Activate a Windows capture (mic) device by ID (or default if empty).
fn activate_mic_device(device_id: &str) -> Result<IAudioClient, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
        let device = if device_id.is_empty() {
            enumerator
                .GetDefaultAudioEndpoint(eCapture, eConsole)
                .map_err(|e| format!("DefaultMic: {e}"))?
        } else {
            let hstr = HSTRING::from(device_id);
            enumerator
                .GetDevice(&hstr)
                .or_else(|_| enumerator.GetDefaultAudioEndpoint(eCapture, eConsole))
                .map_err(|e| format!("GetMicDevice: {e}"))?
        };
        device
            .Activate::<IAudioClient>(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate Mic IAudioClient: {e}"))
    }
}

struct CaptureRing {
    samples: VecDeque<f32>,
    gain: f32,
}

impl CaptureRing {
    fn new(gain: f32) -> Self {
        Self {
            samples: VecDeque::with_capacity(FRAME_SAMPLES * 2 * 8),
            gain,
        }
    }

    fn push_stereo(&mut self, data: &[f32]) {
        // Bound latency strictly to <= 30 ms (6 frames = 1440 stereo pairs = 2880 floats)
        let max_len = FRAME_SAMPLES * 2 * 6;
        if self.samples.len() + data.len() > max_len {
            let drop_count = (self.samples.len() + data.len()).saturating_sub(FRAME_SAMPLES * 2 * 2);
            let drop_even = drop_count & !1;
            let actual = drop_even.min(self.samples.len());
            self.samples.drain(..actual);
        }
        self.samples.extend(data.iter().copied());
    }
}

struct CaptureWorker {
    stop: Arc<AtomicBool>,
    ring: Arc<Mutex<CaptureRing>>,
    exe_key: String,
    _handle: Option<thread::JoinHandle<()>>,
}

impl CaptureWorker {
    fn stop_now(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self._handle.take() {
            let _ = h.join();
        }
    }
}

enum LoopbackKind {
    SystemAll,
    ExcludePid(u32),
    IncludePid(u32),
}

fn spawn_loopback_worker(kind: LoopbackKind, exe_key: String, gain: f32) -> CaptureWorker {
    let stop = Arc::new(AtomicBool::new(false));
    let ring = Arc::new(Mutex::new(CaptureRing::new(gain)));

    let stop_c = stop.clone();
    let ring_c = ring.clone();

    let handle = thread::spawn(move || {
        let _com = ComGuard::new();
        let _mm = ProAudioGuard::enter();

        let client_res = match kind {
            LoopbackKind::SystemAll => activate_system_loopback(),
            LoopbackKind::ExcludePid(pid) => {
                activate_process_loopback(pid, PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE)
                    .or_else(|_| activate_system_loopback())
            }
            LoopbackKind::IncludePid(pid) => {
                activate_process_loopback(pid, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE)
            }
        };

        let Ok(client) = client_res else {
            return;
        };

        let wfex = build_float_wfex(2);
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;

        unsafe {
            // 20 ms shared buffer
            if client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 200_000, 0, &wfex, None)
                .is_err()
            {
                return;
            }
            let Ok(event) = CreateEventW(None, false, false, None) else {
                return;
            };
            if client.SetEventHandle(event).is_err() {
                let _ = CloseHandle(event);
                return;
            }
            let Ok(cap) = client.GetService::<IAudioCaptureClient>() else {
                let _ = CloseHandle(event);
                return;
            };
            if client.Start().is_err() {
                let _ = CloseHandle(event);
                return;
            }

            let mut temp = Vec::<f32>::with_capacity(2048);

            while !stop_c.load(Ordering::Relaxed) {
                let _ = WaitForSingleObject(event, 15);
                if stop_c.load(Ordering::Relaxed) {
                    break;
                }
                loop {
                    let pkt_len = match cap.GetNextPacketSize() {
                        Ok(n) if n > 0 => n,
                        _ => break,
                    };
                    let mut ptr: *mut u8 = std::ptr::null_mut();
                    let mut num_frames = 0u32;
                    let mut buf_flags = 0u32;
                    if cap
                        .GetBuffer(&mut ptr, &mut num_frames, &mut buf_flags, None, None)
                        .is_err()
                    {
                        break;
                    }
                    let floats = (num_frames as usize) * 2;
                    temp.clear();
                    if (buf_flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || ptr.is_null() {
                        temp.resize(floats, 0.0);
                    } else {
                        let slice = std::slice::from_raw_parts(ptr as *const f32, floats);
                        temp.extend_from_slice(slice);
                    }
                    let _ = cap.ReleaseBuffer(num_frames);

                    if let Ok(mut r) = ring_c.lock() {
                        r.push_stereo(&temp);
                    }
                    if pkt_len == 0 {
                        break;
                    }
                }
            }

            let _ = client.Stop();
            let _ = CloseHandle(event);
        }
    });

    CaptureWorker {
        stop,
        ring,
        exe_key,
        _handle: Some(handle),
    }
}

/// Start the background audio engine (App scanner + Game/App Audio Sender + Mic Audio Sender).
pub fn start_audio_engine(state: Arc<SharedState>) {
    // 1. Periodic App & Mic Scanner thread (every 1.5s, minimal CPU)
    {
        let st = state.clone();
        thread::spawn(move || loop {
            let apps = enumerate_audio_apps();
            if let Ok(mut guard) = st.apps.lock() {
                *guard = apps;
            }
            let mics = enumerate_microphones();
            if let Ok(mut guard) = st.mics.lock() {
                *guard = mics;
            }
            thread::sleep(Duration::from_millis(1500));
        });
    }

    // 2. Game / Per-App Audio Master Mixer & UDP Sender thread
    {
        let st = state.clone();
        thread::spawn(move || {
            run_game_sender_loop(st);
        });
    }

    // 3. Gaming PC Microphone Dedicated UDP Sender thread
    {
        let st = state.clone();
        thread::spawn(move || {
            run_mic_sender_loop(st);
        });
    }
}

#[derive(PartialEq, Eq, Clone)]
enum ActiveTopology {
    Idle,
    SystemAll,
    ExcludeSingle(u32),
    IncludePids(Vec<(u32, String)>),
}

fn compute_topology(state: &SharedState) -> (ActiveTopology, String) {
    let cfg = state.config.lock().unwrap().clone();
    if !cfg.game_enabled {
        return (ActiveTopology::Idle, "Game Audio Muted".to_string());
    }
    let apps = state.apps.lock().unwrap().clone();

    match cfg.filter_mode {
        FilterMode::Blacklist => {
            if cfg.blocked_apps.is_empty() {
                return (
                    ActiveTopology::SystemAll,
                    "All Desktop Audio (Zero-Overhead Loopback)".to_string(),
                );
            }
            // Find active PIDs matching blocked apps
            let mut blocked_pids: Vec<u32> = Vec::new();
            let mut blocked_names: Vec<String> = Vec::new();
            for app in &apps {
                let k = app.exe_name.to_lowercase();
                if cfg.blocked_apps.contains(&k) {
                    blocked_names.push(app.exe_name.clone());
                    blocked_pids.extend(app.pids.iter().copied());
                }
            }
            if blocked_pids.is_empty() {
                return (
                    ActiveTopology::SystemAll,
                    "All Desktop Audio (Blocked apps not running)".to_string(),
                );
            }
            if blocked_pids.len() == 1 {
                let pid = blocked_pids[0];
                return (
                    ActiveTopology::ExcludeSingle(pid),
                    format!("All Except: {} (Native Exclude)", blocked_names.join(", ")),
                );
            }
            // 2+ blocked PIDs: include every active audio session NOT in blocked_apps
            let mut included: Vec<(u32, String)> = Vec::new();
            for app in &apps {
                let k = app.exe_name.to_lowercase();
                if !cfg.blocked_apps.contains(&k) {
                    for &pid in &app.pids {
                        included.push((pid, k.clone()));
                    }
                }
            }
            included.sort_by_key(|x| x.0);
            let desc = format!(
                "Multi-App Mix ({} streams, blocking {})",
                included.len(),
                blocked_names.join(", ")
            );
            (ActiveTopology::IncludePids(included), desc)
        }
        FilterMode::Whitelist => {
            let mut included: Vec<(u32, String)> = Vec::new();
            let mut names: Vec<String> = Vec::new();
            for app in &apps {
                let k = app.exe_name.to_lowercase();
                if cfg.allowed_apps.contains(&k) {
                    names.push(app.exe_name.clone());
                    for &pid in &app.pids {
                        included.push((pid, k.clone()));
                    }
                }
            }
            included.sort_by_key(|x| x.0);
            let desc = if names.is_empty() {
                "Whitelist Mode (No selected apps running)".to_string()
            } else {
                format!("Only: {}", names.join(", "))
            };
            (ActiveTopology::IncludePids(included), desc)
        }
    }
}

fn run_game_sender_loop(state: Arc<SharedState>) {
    unsafe {
        timeBeginPeriod(1);
    }
    let _mm = ProAudioGuard::enter();

    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        state.set_status("UDP bind error");
        return;
    };
    let _ = socket.set_nonblocking(true);

    let mut workers: Vec<CaptureWorker> = Vec::new();
    let mut active_topo = ActiveTopology::Idle;
    let mut last_topo_check = Instant::now() - Duration::from_secs(5);

    let mut seq: u32 = 0;
    let mut mix_buf = vec![0.0f32; FRAME_SAMPLES * 2];
    let mut pkt_buf = Vec::<u8>::with_capacity(HEADER_SIZE + FRAME_SAMPLES * 4);
    let mut prev_payload = Vec::<u8>::with_capacity(FRAME_SAMPLES * 4);
    let mut fec_buf = Vec::<u8>::with_capacity(HEADER_SIZE + FRAME_SAMPLES * 4);

    let frame_dur = Duration::from_micros(5000); // exact 5.0 ms (240 samples @ 48 kHz)
    let mut next_tick = Instant::now();

    loop {
        if !state.streaming.load(Ordering::Relaxed) {
            if !workers.is_empty() {
                for w in workers.drain(..) {
                    w.stop_now();
                }
                active_topo = ActiveTopology::Idle;
                state.set_capture_mode("Idle");
                state.set_game_peak(0.0);
            }
            thread::sleep(Duration::from_millis(50));
            next_tick = Instant::now();
            continue;
        }

        // Rebuild WASAPI workers if topology or config changed (checked every 1.2s or immediately on dirty flag)
        let dirty = state.config_dirty.swap(false, Ordering::Relaxed);
        if dirty || last_topo_check.elapsed() >= Duration::from_millis(1200) {
            last_topo_check = Instant::now();
            let (new_topo, mode_desc) = compute_topology(&state);
            state.set_capture_mode(mode_desc);

            if new_topo != active_topo {
                for w in workers.drain(..) {
                    w.stop_now();
                }
                let app_vols = state.config.lock().unwrap().app_volumes.clone();
                match &new_topo {
                    ActiveTopology::Idle => {}
                    ActiveTopology::SystemAll => {
                        workers.push(spawn_loopback_worker(
                            LoopbackKind::SystemAll,
                            String::new(),
                            1.0,
                        ));
                    }
                    ActiveTopology::ExcludeSingle(pid) => {
                        workers.push(spawn_loopback_worker(
                            LoopbackKind::ExcludePid(*pid),
                            String::new(),
                            1.0,
                        ));
                    }
                    ActiveTopology::IncludePids(pids) => {
                        for (pid, exe_key) in pids {
                            let g = app_vols.get(exe_key).copied().unwrap_or(1.0);
                            workers.push(spawn_loopback_worker(
                                LoopbackKind::IncludePid(*pid),
                                exe_key.clone(),
                                g,
                            ));
                        }
                    }
                }
                active_topo = new_topo;
            } else {
                // Live-update per-app volumes without restarting capture threads
                let app_vols = state.config.lock().unwrap().app_volumes.clone();
                for w in &workers {
                    if !w.exe_key.is_empty() {
                        let g = app_vols.get(&w.exe_key).copied().unwrap_or(1.0);
                        if let Ok(mut r) = w.ring.lock() {
                            r.gain = g;
                        }
                    }
                }
            }
        }

        // Sleep precisely until next 5 ms frame boundary
        next_tick += frame_dur;
        let now = Instant::now();
        if next_tick > now {
            let rem = next_tick - now;
            if rem > Duration::from_millis(2) {
                thread::sleep(rem - Duration::from_millis(1));
            }
            while Instant::now() < next_tick {
                std::hint::spin_loop();
            }
        } else if now - next_tick > Duration::from_millis(25) {
            next_tick = now;
        }

        let (target_ip, game_port, game_enabled, game_vol, fec) = {
            let c = state.config.lock().unwrap();
            (
                c.target_ip.clone(),
                c.game_port,
                c.game_enabled,
                c.game_volume,
                c.fec_enabled,
            )
        };

        if !game_enabled {
            state.set_game_peak(0.0);
            continue;
        }

        // Sum 240 stereo samples from all active capture rings
        mix_buf.fill(0.0);
        for w in &workers {
            if let Ok(mut r) = w.ring.lock() {
                let avail = (r.samples.len() & !1).min(mix_buf.len());
                let g = r.gain;
                for i in 0..avail {
                    if let Some(s) = r.samples.pop_front() {
                        mix_buf[i] += s * g;
                    }
                }
            }
        }

        // Apply master game volume + soft-clip + peak metering
        let mut peak = 0.0f32;
        for s in &mut mix_buf {
            let v = (*s * game_vol).clamp(-1.0, 1.0);
            *s = v;
            let a = v.abs();
            if a > peak {
                peak = a;
            }
        }
        state.set_game_peak(peak);

        // Encode & send UDP packet
        encode_pcm_packet(STREAM_GAME, 2, seq, &mix_buf, &mut pkt_buf);
        let dest = format!("{}:{}", target_ip.trim(), game_port);
        if socket.send_to(&pkt_buf, &dest).is_ok() {
            state.game_packets_sent.fetch_add(1, Ordering::Relaxed);
        }

        // Optional XOR-2 FEC parity packet on every odd seq
        if fec {
            if (seq & 1) == 0 {
                prev_payload.clear();
                prev_payload.extend_from_slice(&pkt_buf[HEADER_SIZE..]);
            } else if !prev_payload.is_empty() {
                encode_xor_parity(
                    STREAM_GAME,
                    2,
                    seq,
                    &prev_payload,
                    &pkt_buf[HEADER_SIZE..],
                    &mut fec_buf,
                );
                let _ = socket.send_to(&fec_buf, &dest);
            }
        }

        seq = seq.wrapping_add(1);
    }

    #[allow(unreachable_code)]
    unsafe {
        timeEndPeriod(1);
    }
}

fn run_mic_sender_loop(state: Arc<SharedState>) {
    let _com = ComGuard::new();
    let _mm = ProAudioGuard::enter();

    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return;
    };
    let _ = socket.set_nonblocking(true);

    let mut seq: u32 = 0;
    let mut fifo = VecDeque::<f32>::with_capacity(FRAME_SAMPLES * 8);
    let mut frame = vec![0.0f32; FRAME_SAMPLES];
    let mut pkt_buf = Vec::<u8>::with_capacity(HEADER_SIZE + FRAME_SAMPLES * 2);
    let mut prev_payload = Vec::<u8>::with_capacity(FRAME_SAMPLES * 2);
    let mut fec_buf = Vec::<u8>::with_capacity(HEADER_SIZE + FRAME_SAMPLES * 2);

    loop {
        if !state.streaming.load(Ordering::Relaxed) {
            state.set_mic_peak(0.0);
            thread::sleep(Duration::from_millis(50));
            continue;
        }

        let (mic_enabled, selected_dev) = {
            let c = state.config.lock().unwrap();
            (c.mic_enabled, c.mic_device_id.clone())
        };
        if !mic_enabled {
            state.set_mic_peak(0.0);
            thread::sleep(Duration::from_millis(50));
            continue;
        }

        let Ok(client) = activate_mic_device(&selected_dev) else {
            thread::sleep(Duration::from_millis(500));
            continue;
        };

        let wfex = build_float_wfex(1); // 48 kHz Mono float32 (auto-converted cleanly by Windows)
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;

        unsafe {
            if client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 100_000, 0, &wfex, None)
                .is_err()
            {
                thread::sleep(Duration::from_millis(500));
                continue;
            }
            let Ok(event) = CreateEventW(None, false, false, None) else {
                thread::sleep(Duration::from_millis(500));
                continue;
            };
            if client.SetEventHandle(event).is_err() {
                let _ = CloseHandle(event);
                thread::sleep(Duration::from_millis(500));
                continue;
            }
            let Ok(cap) = client.GetService::<IAudioCaptureClient>() else {
                let _ = CloseHandle(event);
                thread::sleep(Duration::from_millis(500));
                continue;
            };
            if client.Start().is_err() {
                let _ = CloseHandle(event);
                thread::sleep(Duration::from_millis(500));
                continue;
            }

            fifo.clear();

            while state.streaming.load(Ordering::Relaxed) {
                let (enabled_now, dev_now, target_ip, mic_port, gain_db, fec) = {
                    let c = state.config.lock().unwrap();
                    (
                        c.mic_enabled,
                        c.mic_device_id.clone(),
                        c.target_ip.clone(),
                        c.mic_port,
                        c.mic_gain_db,
                        c.fec_enabled,
                    )
                };
                if !enabled_now || dev_now != selected_dev {
                    break;
                }

                let _ = WaitForSingleObject(event, 20);
                let gain = 10.0f32.powf(gain_db / 20.0);

                loop {
                    let pkt_len = match cap.GetNextPacketSize() {
                        Ok(n) if n > 0 => n,
                        _ => break,
                    };
                    let mut ptr: *mut u8 = std::ptr::null_mut();
                    let mut num_frames = 0u32;
                    let mut buf_flags = 0u32;
                    if cap
                        .GetBuffer(&mut ptr, &mut num_frames, &mut buf_flags, None, None)
                        .is_err()
                    {
                        break;
                    }
                    let count = num_frames as usize;
                    if (buf_flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || ptr.is_null() {
                        for _ in 0..count {
                            fifo.push_back(0.0);
                        }
                    } else {
                        let slice = std::slice::from_raw_parts(ptr as *const f32, count);
                        for &s in slice {
                            fifo.push_back((s * gain).clamp(-1.0, 1.0));
                        }
                    }
                    let _ = cap.ReleaseBuffer(num_frames);
                    if pkt_len == 0 {
                        break;
                    }
                }

                let dest = format!("{}:{}", target_ip.trim(), mic_port);
                while fifo.len() >= FRAME_SAMPLES {
                    let mut peak = 0.0f32;
                    for slot in &mut frame {
                        let v = fifo.pop_front().unwrap_or(0.0);
                        *slot = v;
                        let a = v.abs();
                        if a > peak {
                            peak = a;
                        }
                    }
                    state.set_mic_peak(peak);

                    encode_pcm_packet(STREAM_MIC, 1, seq, &frame, &mut pkt_buf);
                    if socket.send_to(&pkt_buf, &dest).is_ok() {
                        state.mic_packets_sent.fetch_add(1, Ordering::Relaxed);
                    }
                    if fec {
                        if (seq & 1) == 0 {
                            prev_payload.clear();
                            prev_payload.extend_from_slice(&pkt_buf[HEADER_SIZE..]);
                        } else if !prev_payload.is_empty() {
                            encode_xor_parity(
                                STREAM_MIC,
                                1,
                                seq,
                                &prev_payload,
                                &pkt_buf[HEADER_SIZE..],
                                &mut fec_buf,
                            );
                            let _ = socket.send_to(&fec_buf, &dest);
                        }
                    }
                    seq = seq.wrapping_add(1);
                }
            }

            let _ = client.Stop();
            let _ = CloseHandle(event);
        }
    }
}
