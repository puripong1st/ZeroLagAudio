use lan_audio_proto::{DEFAULT_GAME_PORT, DEFAULT_MIC_PORT, DEFAULT_WEB_PORT};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "puripong1st/ZeroLagAudio";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterMode {
    Blacklist,
    Whitelist,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub target_ip: String,
    pub game_port: u16,
    pub mic_port: u16,
    pub web_port: u16,
    pub filter_mode: FilterMode,
    pub blocked_apps: HashSet<String>,
    pub allowed_apps: HashSet<String>,
    pub app_volumes: HashMap<String, f32>,
    pub game_enabled: bool,
    pub game_volume: f32,
    pub mic_enabled: bool,
    pub mic_device_id: String,
    pub mic_gain_db: f32,
    pub fec_enabled: bool,
    pub auto_start: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            target_ip: "192.168.1.41".to_string(),
            game_port: DEFAULT_GAME_PORT,
            mic_port: DEFAULT_MIC_PORT,
            web_port: DEFAULT_WEB_PORT,
            filter_mode: FilterMode::Blacklist,
            blocked_apps: HashSet::new(),
            allowed_apps: HashSet::new(),
            app_volumes: HashMap::new(),
            game_enabled: true,
            game_volume: 1.0,
            mic_enabled: true,
            mic_device_id: String::new(),
            mic_gain_db: 0.0,
            fec_enabled: true,
            auto_start: false,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("ZeroLagSender.json")))
            .unwrap_or_else(|| PathBuf::from("ZeroLagSender.json"))
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&text) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioAppInfo {
    pub exe_name: String,
    pub pids: Vec<u32>,
    pub is_playing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MicDeviceInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub state: String, // "idle" | "checking" | "up_to_date" | "available" | "error"
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub download_url: String,
    pub notes_preview: String,
    pub message: String,
}

impl Default for UpdateInfo {
    fn default() -> Self {
        Self {
            state: "idle".to_string(),
            current_version: format!("v{APP_VERSION}"),
            latest_version: String::new(),
            release_url: format!("https://github.com/{GITHUB_REPO}/releases/latest"),
            download_url: String::new(),
            notes_preview: String::new(),
            message: "ยังไม่ได้ตรวจสอบอัปเดต".to_string(),
        }
    }
}

pub struct SharedState {
    pub config: Mutex<AppConfig>,
    pub apps: Mutex<Vec<AudioAppInfo>>,
    pub mics: Mutex<Vec<MicDeviceInfo>>,
    pub streaming: AtomicBool,
    pub config_dirty: AtomicBool,
    pub game_packets_sent: AtomicU64,
    pub mic_packets_sent: AtomicU64,
    pub game_peak_bits: AtomicU32,
    pub mic_peak_bits: AtomicU32,
    pub status_text: Mutex<String>,
    pub capture_mode_text: Mutex<String>,
    pub obs_peer_text: Mutex<String>,
    pub last_error: Mutex<String>,
    pub update_info: Mutex<UpdateInfo>,
}

impl SharedState {
    pub fn new(cfg: AppConfig) -> Arc<Self> {
        Arc::new(Self {
            config: Mutex::new(cfg),
            apps: Mutex::new(Vec::new()),
            mics: Mutex::new(Vec::new()),
            streaming: AtomicBool::new(false),
            config_dirty: AtomicBool::new(false),
            game_packets_sent: AtomicU64::new(0),
            mic_packets_sent: AtomicU64::new(0),
            game_peak_bits: AtomicU32::new(0),
            mic_peak_bits: AtomicU32::new(0),
            status_text: Mutex::new("Ready (Stopped)".to_string()),
            capture_mode_text: Mutex::new("Idle".to_string()),
            obs_peer_text: Mutex::new("Waiting for OBS heartbeat...".to_string()),
            last_error: Mutex::new(String::new()),
            update_info: Mutex::new(UpdateInfo::default()),
        })
    }

    pub fn set_status(&self, msg: impl Into<String>) {
        if let Ok(mut s) = self.status_text.lock() {
            *s = msg.into();
        }
    }

    pub fn set_capture_mode(&self, msg: impl Into<String>) {
        if let Ok(mut s) = self.capture_mode_text.lock() {
            *s = msg.into();
        }
    }

    pub fn set_obs_peer(&self, msg: impl Into<String>) {
        if let Ok(mut s) = self.obs_peer_text.lock() {
            *s = msg.into();
        }
    }

    pub fn set_last_error(&self, msg: impl Into<String>) {
        if let Ok(mut s) = self.last_error.lock() {
            *s = msg.into();
        }
    }

    pub fn set_game_peak(&self, peak: f32) {
        self.game_peak_bits.store(peak.to_bits(), Ordering::Relaxed);
    }

    pub fn set_mic_peak(&self, peak: f32) {
        self.mic_peak_bits.store(peak.to_bits(), Ordering::Relaxed);
    }

    pub fn game_peak(&self) -> f32 {
        f32::from_bits(self.game_peak_bits.load(Ordering::Relaxed))
    }

    pub fn mic_peak(&self) -> f32 {
        f32::from_bits(self.mic_peak_bits.load(Ordering::Relaxed))
    }
}
