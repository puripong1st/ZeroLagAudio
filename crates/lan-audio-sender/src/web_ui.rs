use crate::config::{FilterMode, SharedState};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;

const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="th">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>ZeroLagAudio — Per-App & Mic LAN Sender</title>
<style>
  :root{--bg:#0d1117;--card:#161b22;--border:#30363d;--text:#e6edf3;--muted:#8b949e;--accent:#2f81f7;--ok:#238636;--danger:#da3633;--warn:#d29922;}
  *{box-sizing:border-box;font-family:"Segoe UI",system-ui,sans-serif}
  body{margin:0;background:var(--bg);color:var(--text);padding:14px;font-size:13px}
  .wrap{max-width:760px;margin:0 auto;display:flex;flex-direction:column;gap:12px}
  .card{background:var(--card);border:1px solid var(--border);border-radius:10px;padding:12px 14px}
  h1{margin:0;font-size:17px;display:flex;align-items:center;justify-content:space-between;gap:8px}
  h2{margin:0 0 10px 0;font-size:14px;color:#c9d1d9;display:flex;align-items:center;justify-content:space-between}
  .badge{font-size:11px;padding:3px 8px;border-radius:99px;font-weight:600}
  .badge.on{background:#123821;color:#3fb950;border:1px solid #238636}
  .badge.off{background:#2d1618;color:#f85149;border:1px solid #da3633}
  .row{display:flex;gap:8px;align-items:center;flex-wrap:wrap}
  input[type=text],input[type=number],select{background:#0d1117;border:1px solid var(--border);color:var(--text);border-radius:6px;padding:6px 8px;font-size:13px}
  input[type=text]{min-width:140px}
  button{border:none;border-radius:6px;padding:7px 12px;font-weight:600;cursor:pointer;color:#fff;background:var(--accent);font-size:12px}
  button:hover{filter:brightness(1.12)}
  button.ok{background:var(--ok)}
  button.danger{background:var(--danger)}
  button.ghost{background:#21262d;border:1px solid var(--border);color:var(--text)}
  .meter{height:8px;background:#0d1117;border:1px solid var(--border);border-radius:99px;overflow:hidden;flex:1;min-width:120px}
  .meter>div{height:100%;width:0%;background:linear-gradient(90deg,#238636,#d29922 75%,#da3633);transition:width 60ms linear}
  .app-list{display:flex;flex-direction:column;gap:6px;margin-top:8px}
  .app-item{display:flex;align-items:center;justify-content:space-between;gap:8px;padding:8px 10px;background:#0d1117;border:1px solid var(--border);border-radius:8px}
  .app-item.blocked{border-color:#6e2324;background:#1a1012}
  .app-item.allowed{border-color:#1f5c2e;background:#0f1d14}
  .app-name{font-weight:600;display:flex;align-items:center;gap:6px;word-break:break-all}
  .dot{width:8px;height:8px;border-radius:50%;background:#484f58;display:inline-block}
  .dot.play{background:#3fb950;box-shadow:0 0 6px #3fb950}
  .muted{color:var(--muted);font-size:12px}
  .tabs{display:flex;gap:6px}
  .tabs button.active{background:var(--accent);color:#fff;border-color:var(--accent)}
  .slider{width:95px}
  .kv{font-size:12px;color:var(--muted)}
</style>
</head>
<body>
<div class="wrap">
  <div class="card">
    <h1>
      <span>⚡ ZeroLagAudio (Rust LAN Bridge)</span>
      <span id="liveBadge" class="badge off">STOPPED</span>
    </h1>
    <div class="kv" style="margin-top:6px">
      โหมดปัจจุบัน: <b id="modeText" style="color:#79c0ff">-</b> &nbsp;|&nbsp;
      Packets: Game <span id="gPkt">0</span> / Mic <span id="mPkt">0</span>
    </div>
    <div class="row" style="margin-top:10px">
      <label class="kv">IP โน้ตบุ๊ก (OBS): <input id="targetIp" type="text" placeholder="192.168.1.x"/></label>
      <label class="kv">Game Port: <input id="gamePort" type="number" style="width:76px"/></label>
      <label class="kv">Mic Port: <input id="micPort" type="number" style="width:76px"/></label>
      <label class="kv"><input id="fecCheck" type="checkbox"/> กัน Wi-Fi หลุด (XOR-FEC)</label>
      <label class="kv"><input id="autoCheck" type="checkbox"/> Auto-Start</label>
    </div>
    <div class="row" style="margin-top:10px">
      <button id="toggleBtn" class="ok" onclick="toggleStream()">▶ เริ่มส่งเสียงเข้า OBS</button>
      <button class="ghost" onclick="saveNet()">💾 บันทึกค่า IP/Port</button>
    </div>
  </div>

  <div class="card">
    <h2>
      <span>🎮 เสียงเกม / โปรแกรม (Port <span id="gPortLbl">48100</span>)</span>
      <button id="gameMuteBtn" class="ghost" onclick="toggleGameMute()">🔊 เปิดอยู่</button>
    </h2>
    <div class="row">
      <span class="kv">ระดับเสียงรวม:</span>
      <input id="gameVol" type="range" min="0" max="200" value="100" oninput="setGameVol(this.value)"/>
      <span id="gameVolLbl" style="width:42px">100%</span>
      <div class="meter"><div id="gameMeter"></div></div>
    </div>
    <div class="row" style="margin-top:10px;justify-content:space-between">
      <div class="tabs">
        <button id="tabBlack" class="ghost" onclick="setMode('blacklist')">โหมดปิดบางแอป (แนะนำ)</button>
        <button id="tabWhite" class="ghost" onclick="setMode('whitelist')">โหมดเลือกเฉพาะแอป</button>
      </div>
      <div class="row">
        <input id="manualExe" type="text" placeholder="เช่น Discord.exe" style="min-width:130px"/>
        <button class="ghost" onclick="addManualApp()">+ เพิ่มชื่อ .exe</button>
      </div>
    </div>
    <div class="muted" id="modeHint" style="margin-top:6px"></div>
    <div id="appList" class="app-list"></div>
  </div>

  <div class="card">
    <h2>
      <span>🎙️ เสียงไมค์คอมเล่นเกม (Port <span id="mPortLbl">48101</span>)</span>
      <button id="micMuteBtn" class="ghost" onclick="toggleMicMute()">🎙️ เปิดอยู่</button>
    </h2>
    <div class="row">
      <select id="micSelect" style="flex:1;min-width:200px" onchange="setMicDevice(this.value)"></select>
      <span class="kv">Gain:</span>
      <input id="micGain" type="range" min="-12" max="18" step="0.5" value="0" oninput="setMicGain(this.value)"/>
      <span id="micGainLbl" style="width:48px">0 dB</span>
    </div>
    <div class="row" style="margin-top:8px">
      <span class="kv">Mic Level:</span>
      <div class="meter"><div id="micMeter"></div></div>
    </div>
  </div>
</div>

<script>
let state = null;
let loadedInputs = false;

async function post(path, body) {
  await fetch(path, {method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify(body)});
  await poll();
}

async function toggleStream(){ await post('/api/stream', {streaming: !(state && state.streaming)}); }
async function saveNet(){
  await post('/api/config', {
    target_ip: document.getElementById('targetIp').value.trim(),
    game_port: parseInt(document.getElementById('gamePort').value)||48100,
    mic_port: parseInt(document.getElementById('micPort').value)||48101,
    fec_enabled: document.getElementById('fecCheck').checked,
    auto_start: document.getElementById('autoCheck').checked
  });
}
async function toggleGameMute(){ await post('/api/config', {game_enabled: !state.config.game_enabled}); }
async function toggleMicMute(){ await post('/api/config', {mic_enabled: !state.config.mic_enabled}); }
async function setMode(m){ await post('/api/config', {filter_mode: m}); }
async function setMicDevice(id){ await post('/api/config', {mic_device_id: id}); }
let volTimer=null;
function setGameVol(v){
  document.getElementById('gameVolLbl').textContent = v + '%';
  clearTimeout(volTimer);
  volTimer = setTimeout(()=>post('/api/config', {game_volume: parseFloat(v)/100}), 80);
}
let gainTimer=null;
function setMicGain(v){
  document.getElementById('micGainLbl').textContent = (v>=0?'+':'')+v+' dB';
  clearTimeout(gainTimer);
  gainTimer = setTimeout(()=>post('/api/config', {mic_gain_db: parseFloat(v)}), 80);
}
async function toggleApp(exe){
  await post('/api/toggle_app', {exe_name: exe});
}
async function setAppVol(exe, v){
  await post('/api/app_vol', {exe_name: exe, volume: parseFloat(v)/100});
}
async function addManualApp(){
  const inp = document.getElementById('manualExe');
  let exe = inp.value.trim();
  if(!exe) return;
  if(!exe.toLowerCase().endsWith('.exe')) exe += '.exe';
  inp.value = '';
  await post('/api/toggle_app', {exe_name: exe});
}

function render(s){
  state = s;
  const badge = document.getElementById('liveBadge');
  const tbtn = document.getElementById('toggleBtn');
  if(s.streaming){
    badge.className='badge on'; badge.textContent='● STREAMING';
    tbtn.className='danger'; tbtn.textContent='⏹ หยุดส่งเสียง';
  } else {
    badge.className='badge off'; badge.textContent='STOPPED';
    tbtn.className='ok'; tbtn.textContent='▶ เริ่มส่งเสียงเข้า OBS';
  }
  document.getElementById('modeText').textContent = s.capture_mode;
  document.getElementById('gPkt').textContent = s.game_packets_sent;
  document.getElementById('mPkt').textContent = s.mic_packets_sent;
  document.getElementById('gPortLbl').textContent = s.config.game_port;
  document.getElementById('mPortLbl').textContent = s.config.mic_port;

  document.getElementById('gameMeter').style.width = Math.min(100, Math.round(s.game_peak * 100)) + '%';
  document.getElementById('micMeter').style.width = Math.min(100, Math.round(s.mic_peak * 100)) + '%';

  const gBtn = document.getElementById('gameMuteBtn');
  gBtn.className = s.config.game_enabled ? 'ok' : 'danger';
  gBtn.textContent = s.config.game_enabled ? '🔊 เปิดเสียงเกม' : '🔇 ปิดเสียงเกมอยู่';

  const mBtn = document.getElementById('micMuteBtn');
  mBtn.className = s.config.mic_enabled ? 'ok' : 'danger';
  mBtn.textContent = s.config.mic_enabled ? '🎙️ เปิดไมค์' : '🔇 ปิดไมค์อยู่';

  if(!loadedInputs){
    document.getElementById('targetIp').value = s.config.target_ip;
    document.getElementById('gamePort').value = s.config.game_port;
    document.getElementById('micPort').value = s.config.mic_port;
    document.getElementById('fecCheck').checked = s.config.fec_enabled;
    document.getElementById('autoCheck').checked = s.config.auto_start;
    document.getElementById('gameVol').value = Math.round(s.config.game_volume * 100);
    document.getElementById('gameVolLbl').textContent = Math.round(s.config.game_volume * 100) + '%';
    document.getElementById('micGain').value = s.config.mic_gain_db;
    document.getElementById('micGainLbl').textContent = (s.config.mic_gain_db>=0?'+':'')+s.config.mic_gain_db+' dB';
    loadedInputs = true;
  }

  // Mic dropdown
  const sel = document.getElementById('micSelect');
  const curVal = s.config.mic_device_id || '';
  const opts = [{id:'', name:'(ไมค์ค่าเริ่มต้นของ Windows)'}, ...s.mics];
  if(sel.options.length !== opts.length){
    sel.innerHTML = '';
    for(const m of opts){
      const o = document.createElement('option');
      o.value = m.id; o.textContent = m.name;
      sel.appendChild(o);
    }
  }
  sel.value = curVal;

  // Mode tabs
  const isBlack = s.config.filter_mode === 'blacklist';
  document.getElementById('tabBlack').className = isBlack ? 'active' : 'ghost';
  document.getElementById('tabWhite').className = !isBlack ? 'active' : 'ghost';
  document.getElementById('modeHint').textContent = isBlack
    ? 'รับเสียงจากทุกโปรแกรม ยกเว้นโปรแกรมที่กด "ปิดไม่ให้เข้าสตรีม" (หูฟังฝั่งคอมเล่นเกมยังได้ยินตามปกติ)'
    : 'รับเสียงเข้าสตรีม OBS เฉพาะโปรแกรมที่กด "เลือกให้เข้าสตรีม" เท่านั้น';

  // Build union of running apps + configured blocked/allowed apps
  const blocked = new Set(s.config.blocked_apps || []);
  const allowed = new Set(s.config.allowed_apps || []);
  const appMap = new Map();
  for(const a of s.apps){ appMap.set(a.exe_name.toLowerCase(), a); }
  const extra = isBlack ? blocked : allowed;
  for(const k of extra){
    if(!appMap.has(k)) appMap.set(k, {exe_name: k, pids: [], is_playing: false});
  }

  const list = document.getElementById('appList');
  list.innerHTML = '';
  if(appMap.size === 0){
    list.innerHTML = '<div class="muted">ยังไม่มีโปรแกรมที่กำลังเล่นเสียง (ลองเปิดเกมหรือเพลงแล้วจะขึ้นอัตโนมัติใน 1.5 วินาที)</div>';
    return;
  }
  for(const [key, app] of appMap.entries()){
    const isBlocked = blocked.has(key);
    const isAllowed = allowed.has(key);
    const vol = Math.round(((s.config.app_volumes && s.config.app_volumes[key]) ?? 1.0) * 100);
    const div = document.createElement('div');
    div.className = 'app-item ' + (isBlack ? (isBlocked ? 'blocked' : '') : (isAllowed ? 'allowed' : ''));
    const btnCls = isBlack ? (isBlocked ? 'danger' : 'ghost') : (isAllowed ? 'ok' : 'ghost');
    const btnTxt = isBlack
      ? (isBlocked ? '🚫 ปิดเข้าสตรีมอยู่ (คลิกเพื่อเปิด)' : '🔊 เข้าสตรีมอยู่ (คลิกเพื่อปิด)')
      : (isAllowed ? '✅ เข้าสตรีมอยู่ (คลิกเพื่อเอาออก)' : '⬜ ไม่เข้าสตรีม (คลิกเพื่อเลือก)');
    div.innerHTML = `
      <div class="app-name">
        <span class="dot ${app.is_playing?'play':''}"></span>
        <span>${app.exe_name}</span>
        ${app.pids.length===0?'<span class="muted">(ยังไม่เปิด)</span>':''}
      </div>
      <div class="row">
        <input class="slider" type="range" min="0" max="200" value="${vol}" title="ระดับเสียงเฉพาะแอปนี้ (${vol}%)" onchange="setAppVol('${key}', this.value)"/>
        <button class="${btnCls}" onclick="toggleApp('${key}')">${btnTxt}</button>
      </div>`;
    list.appendChild(div);
  }
}

async function poll(){
  try {
    const r = await fetch('/api/state');
    if(r.ok) render(await r.json());
  } catch(e){}
}
poll();
setInterval(poll, 350);
</script>
</body>
</html>
"##;

#[derive(Serialize)]
struct StateResponse {
    streaming: bool,
    status: String,
    capture_mode: String,
    game_packets_sent: u64,
    mic_packets_sent: u64,
    game_peak: f32,
    mic_peak: f32,
    config: crate::config::AppConfig,
    apps: Vec<crate::config::AudioAppInfo>,
    mics: Vec<crate::config::MicDeviceInfo>,
}

#[derive(Deserialize)]
struct StreamReq {
    streaming: bool,
}

#[derive(Deserialize)]
struct ToggleAppReq {
    exe_name: String,
}

#[derive(Deserialize)]
struct AppVolReq {
    exe_name: String,
    volume: f32,
}

#[derive(Deserialize)]
struct ConfigPatch {
    target_ip: Option<String>,
    game_port: Option<u16>,
    mic_port: Option<u16>,
    filter_mode: Option<FilterMode>,
    game_enabled: Option<bool>,
    game_volume: Option<f32>,
    mic_enabled: Option<bool>,
    mic_device_id: Option<String>,
    mic_gain_db: Option<f32>,
    fec_enabled: Option<bool>,
    auto_start: Option<bool>,
}

pub fn start_web_server(state: Arc<SharedState>) {
    let port = state.config.lock().unwrap().web_port;
    thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(("0.0.0.0", port)) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let st = state.clone();
            thread::spawn(move || handle_client(stream, st));
        }
    });
}

fn handle_client(mut stream: TcpStream, state: Arc<SharedState>) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let mut lines = req.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    let body = req.split("\r\n\r\n").nth(1).unwrap_or("");

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            send_response(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes());
        }
        ("GET", "/api/state") => {
            let resp = StateResponse {
                streaming: state.streaming.load(Ordering::Relaxed),
                status: state.status_text.lock().unwrap().clone(),
                capture_mode: state.capture_mode_text.lock().unwrap().clone(),
                game_packets_sent: state.game_packets_sent.load(Ordering::Relaxed),
                mic_packets_sent: state.mic_packets_sent.load(Ordering::Relaxed),
                game_peak: state.game_peak(),
                mic_peak: state.mic_peak(),
                config: state.config.lock().unwrap().clone(),
                apps: state.apps.lock().unwrap().clone(),
                mics: state.mics.lock().unwrap().clone(),
            };
            let json = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{}".to_vec());
            send_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("POST", "/api/stream") => {
            if let Ok(r) = serde_json::from_str::<StreamReq>(body) {
                state.streaming.store(r.streaming, Ordering::Relaxed);
                state.config_dirty.store(true, Ordering::Relaxed);
                state.set_status(if r.streaming { "Streaming" } else { "Stopped" });
            }
            send_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("POST", "/api/config") => {
            if let Ok(p) = serde_json::from_str::<ConfigPatch>(body) {
                let mut cfg = state.config.lock().unwrap();
                if let Some(v) = p.target_ip { cfg.target_ip = v; }
                if let Some(v) = p.game_port { cfg.game_port = v; }
                if let Some(v) = p.mic_port { cfg.mic_port = v; }
                if let Some(v) = p.filter_mode { cfg.filter_mode = v; }
                if let Some(v) = p.game_enabled { cfg.game_enabled = v; }
                if let Some(v) = p.game_volume { cfg.game_volume = v.clamp(0.0, 2.0); }
                if let Some(v) = p.mic_enabled { cfg.mic_enabled = v; }
                if let Some(v) = p.mic_device_id { cfg.mic_device_id = v; }
                if let Some(v) = p.mic_gain_db { cfg.mic_gain_db = v.clamp(-20.0, 24.0); }
                if let Some(v) = p.fec_enabled { cfg.fec_enabled = v; }
                if let Some(v) = p.auto_start { cfg.auto_start = v; }
                cfg.save();
                state.config_dirty.store(true, Ordering::Relaxed);
            }
            send_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("POST", "/api/toggle_app") => {
            if let Ok(r) = serde_json::from_str::<ToggleAppReq>(body) {
                let key = r.exe_name.trim().to_lowercase();
                if !key.is_empty() {
                    let mut cfg = state.config.lock().unwrap();
                    match cfg.filter_mode {
                        FilterMode::Blacklist => {
                            if !cfg.blocked_apps.remove(&key) {
                                cfg.blocked_apps.insert(key);
                            }
                        }
                        FilterMode::Whitelist => {
                            if !cfg.allowed_apps.remove(&key) {
                                cfg.allowed_apps.insert(key);
                            }
                        }
                    }
                    cfg.save();
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
            }
            send_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("POST", "/api/app_vol") => {
            if let Ok(r) = serde_json::from_str::<AppVolReq>(body) {
                let key = r.exe_name.trim().to_lowercase();
                if !key.is_empty() {
                    let mut cfg = state.config.lock().unwrap();
                    cfg.app_volumes.insert(key, r.volume.clamp(0.0, 2.0));
                    cfg.save();
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
            }
            send_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        _ => {
            send_response(&mut stream, "404 Not Found", "text/plain", b"Not Found");
        }
    }
}

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
}
