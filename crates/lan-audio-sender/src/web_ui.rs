use crate::config::{FilterMode, SharedState, APP_VERSION};
use crate::updater;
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
<title>ZeroLagAudio — Studio LAN Mixer</title>
<link rel="icon" type="image/svg+xml" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'%3E%3Crect width='64' height='64' rx='16' fill='%230b0f17'/%3E%3Crect x='10' y='26' width='5' height='12' rx='2.5' fill='%2338bdf8'/%3E%3Crect x='18' y='19' width='5' height='26' rx='2.5' fill='%2338bdf8'/%3E%3Cpath d='M36 10L24 34h9l-4 20 15-26h-9l5-18z' fill='%2322c55e'/%3E%3Crect x='46' y='19' width='5' height='26' rx='2.5' fill='%2338bdf8'/%3E%3Crect x='54' y='26' width='5' height='12' rx='2.5' fill='%2338bdf8'/%3E%3C/svg%3E"/>
<style>
  :root{
    --bg:#080c14; --surface:#0f1623; --surface2:#141e2e; --border:#1f2d44; --border-hi:#2d4366;
    --text:#eef4ff; --muted:#8ea0bd; --cyan:#38bdf8; --green:#22c55e; --amber:#f59e0b; --red:#ef4444;
    --radius:14px;
  }
  *{box-sizing:border-box;font-family:"Segoe UI Variable","Segoe UI",system-ui,sans-serif}
  body{
    margin:0;color:var(--text);font-size:13px;min-height:100vh;padding:14px;
    background:
      radial-gradient(600px 260px at 10% -10%, rgba(56,189,248,.14), transparent 65%),
      radial-gradient(500px 260px at 90% 0%, rgba(34,197,94,.10), transparent 65%),
      var(--bg);
  }
  .shell{max-width:860px;margin:0 auto;display:flex;flex-direction:column;gap:12px}

  /* Header */
  .topbar{
    display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;
    background:linear-gradient(180deg, rgba(20,30,46,.95), rgba(15,22,35,.95));
    border:1px solid var(--border);border-radius:var(--radius);padding:12px 16px;
    box-shadow:0 8px 30px rgba(0,0,0,.35);
  }
  .brand{display:flex;align-items:center;gap:10px}
  .brand-logo{
    width:36px;height:36px;border-radius:10px;background:#0a101b;border:1px solid #223552;
    display:grid;place-items:center;box-shadow:0 0 18px rgba(56,189,248,.22);flex-shrink:0;
  }
  .brand-title{font-size:16px;font-weight:700;letter-spacing:.2px;display:flex;align-items:center;gap:8px}
  .brand-title span{background:linear-gradient(90deg,#38bdf8,#22c55e);-webkit-background-clip:text;color:transparent}
  .ver-pill{font-size:11px;font-weight:600;padding:2px 8px;border-radius:99px;background:#132033;border:1px solid #263c5e;color:#93c5fd}
  .sub{font-size:11.5px;color:var(--muted);margin-top:2px}

  .status-group{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
  .pill{display:inline-flex;align-items:center;gap:6px;padding:5px 11px;border-radius:99px;font-size:11.5px;font-weight:700;border:1px solid transparent}
  .pill.on{background:rgba(34,197,94,.14);color:#4ade80;border-color:rgba(34,197,94,.4)}
  .pill.off{background:rgba(239,68,68,.14);color:#f87171;border-color:rgba(239,68,68,.38)}
  .pulse{width:8px;height:8px;border-radius:50%;background:currentColor}
  .pill.on .pulse{box-shadow:0 0 10px #4ade80;animation:blink 1.4s infinite}
  @keyframes blink{0%,100%{opacity:1}50%{opacity:.35}}

  /* Update Banner */
  .update-bar{
    display:none;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;
    padding:10px 14px;border-radius:12px;border:1px solid rgba(56,189,248,.45);
    background:linear-gradient(90deg, rgba(56,189,248,.16), rgba(34,197,94,.12));
  }
  .update-bar.show{display:flex}
  .err-bar{
    display:none;padding:9px 14px;border-radius:10px;border:1px solid rgba(239,68,68,.45);
    background:rgba(239,68,68,.12);color:#fca5a5;font-size:12px;
  }
  .err-bar.show{display:block}

  /* Grid */
  .grid{display:grid;grid-template-columns:1fr 1fr;gap:12px}
  @media (max-width:700px){.grid{grid-template-columns:1fr}}

  .card{
    background:var(--surface);border:1px solid var(--border);border-radius:var(--radius);
    padding:14px 16px;box-shadow:0 6px 22px rgba(0,0,0,.25);
  }
  .card-head{display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:10px}
  .card-title{font-size:13.5px;font-weight:700;color:#dbeafe;display:flex;align-items:center;gap:7px}
  .row{display:flex;gap:8px;align-items:center;flex-wrap:wrap}

  /* Controls */
  input[type=text],input[type=number],select{
    background:#090e18;border:1px solid var(--border);color:var(--text);
    border-radius:8px;padding:7px 10px;font-size:12.5px;outline:none;transition:border-color .15s;
  }
  input:focus,select:focus{border-color:var(--cyan)}
  input[type=range]{accent-color:var(--cyan);cursor:pointer}
  label.fld{display:flex;flex-direction:column;gap:4px;font-size:11px;color:var(--muted)}
  label.chk{display:inline-flex;align-items:center;gap:6px;font-size:12px;color:#cbd5e1;cursor:pointer;user-select:none}

  button{
    border:none;border-radius:8px;padding:7px 13px;font-weight:600;font-size:12px;
    cursor:pointer;color:#fff;background:var(--cyan);transition:transform .06s,filter .15s;
    display:inline-flex;align-items:center;gap:6px;
  }
  button:hover{filter:brightness(1.12)}
  button:active{transform:scale(.98)}
  button.ok{background:linear-gradient(135deg,#16a34a,#22c55e)}
  button.danger{background:linear-gradient(135deg,#dc2626,#ef4444)}
  button.primary{background:linear-gradient(135deg,#0284c7,#38bdf8);color:#041320}
  button.ghost{background:#141e30;border:1px solid var(--border-hi);color:#dbeafe}
  button.sm{padding:5px 9px;font-size:11.5px;border-radius:7px}

  /* LED VU Meter */
  .vu-wrap{display:flex;align-items:center;gap:8px;margin-top:8px}
  .vu-track{
    position:relative;flex:1;height:12px;border-radius:99px;background:#070b12;
    border:1px solid var(--border);overflow:hidden;
  }
  .vu-fill{
    height:100%;width:0%;border-radius:99px;
    background:linear-gradient(90deg,#22c55e 0%,#4ade80 55%,#f59e0b 80%,#ef4444 100%);
    transition:width 55ms linear;
  }
  .vu-db{width:42px;text-align:right;font-size:11px;color:var(--muted);font-variant-numeric:tabular-nums}

  /* Mode Switch & Chips */
  .seg{display:inline-flex;background:#090e18;border:1px solid var(--border);border-radius:9px;padding:3px;gap:3px}
  .seg button{background:transparent;color:var(--muted);padding:5px 10px;border-radius:6px;border:none}
  .seg button.active{background:linear-gradient(135deg,#0284c7,#38bdf8);color:#041320}

  .chips{display:flex;gap:6px;flex-wrap:wrap;margin-top:8px}
  .chip{
    font-size:11px;padding:3px 9px;border-radius:99px;background:#101929;
    border:1px solid var(--border);color:#93c5fd;cursor:pointer;
  }
  .chip:hover{border-color:var(--cyan);color:#fff}

  /* App List */
  .app-list{display:flex;flex-direction:column;gap:7px;margin-top:10px}
  .app-item{
    display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;
    padding:9px 11px;background:#090f19;border:1px solid var(--border);border-radius:10px;
    transition:border-color .15s,background .15s;
  }
  .app-item.blocked{border-color:rgba(239,68,68,.55);background:rgba(239,68,68,.07)}
  .app-item.allowed{border-color:rgba(34,197,94,.5);background:rgba(34,197,94,.07)}
  .app-left{display:flex;align-items:center;gap:8px;min-width:150px}
  .dot{width:9px;height:9px;border-radius:50%;background:#334155;flex-shrink:0}
  .dot.play{background:#22c55e;box-shadow:0 0 8px #22c55e}
  .app-name{font-weight:600;color:#f1f5f9;word-break:break-all}
  .tag{font-size:10px;padding:2px 6px;border-radius:5px;font-weight:700}
  .tag.live{background:rgba(34,197,94,.16);color:#4ade80}
  .tag.idle{background:#182234;color:#64748b}

  .stat-strip{
    display:flex;gap:14px;flex-wrap:wrap;font-size:11.5px;color:var(--muted);
    padding-top:8px;margin-top:10px;border-top:1px solid var(--border);
  }
  .stat-strip b{color:#e2e8f0}
  .footer{display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px;font-size:11.5px;color:var(--muted);padding:2px 4px}
  a{color:var(--cyan);text-decoration:none}
  a:hover{text-decoration:underline}
</style>
</head>
<body>
<div class="shell">
  <!-- Top Bar -->
  <div class="topbar">
    <div class="brand">
      <div class="brand-logo">
        <svg width="24" height="24" viewBox="0 0 64 64" fill="none">
          <rect x="6" y="24" width="6" height="16" rx="3" fill="#38bdf8"/>
          <rect x="16" y="16" width="6" height="32" rx="3" fill="#38bdf8"/>
          <path d="M37 8L24 34h10l-4 22 16-28h-10l5-20z" fill="#22c55e"/>
          <rect x="46" y="16" width="6" height="32" rx="3" fill="#38bdf8"/>
          <rect x="56" y="24" width="6" height="16" rx="3" fill="#38bdf8"/>
        </svg>
      </div>
      <div>
        <div class="brand-title"><span>ZeroLagAudio</span> <span class="ver-pill" id="verPill">v1.1.0</span></div>
        <div class="sub">Rust Dual-PC LAN Audio Bridge • 48 kHz 5 ms PCM + XOR-FEC</div>
      </div>
    </div>
    <div class="status-group">
      <span id="liveBadge" class="pill off"><span class="pulse"></span>STOPPED</span>
      <button id="toggleBtn" class="ok" onclick="toggleStream()">▶ เริ่มส่งเสียง</button>
      <button class="ghost sm" id="updBtn" onclick="checkUpdate()">🔄 เช็กอัปเดต</button>
    </div>
  </div>

  <!-- Update Notification Banner -->
  <div id="updateBar" class="update-bar">
    <div>
      <b id="updTitle" style="color:#7dd3fc">✨ มีเวอร์ชันใหม่พร้อมให้ดาวน์โหลด!</b>
      <div id="updMsg" class="sub" style="color:#cbd5e1"></div>
    </div>
    <div class="row">
      <a id="updDownload" href="#" target="_blank"><button class="primary sm">⬇ ดาวน์โหลดเวอร์ชันใหม่</button></a>
      <a id="updRelease" href="#" target="_blank"><button class="ghost sm">ดูรายละเอียด</button></a>
    </div>
  </div>

  <!-- Error Banner (only if WASAPI/network error occurs) -->
  <div id="errBar" class="err-bar"></div>

  <!-- Connection & Audio Meters -->
  <div class="grid">
    <!-- Connection Card -->
    <div class="card">
      <div class="card-head">
        <div class="card-title">📡 การเชื่อมต่อ (LAN / Wi-Fi)</div>
        <button class="ghost sm" onclick="saveNet()">💾 บันทึกค่า</button>
      </div>
      <div class="row">
        <label class="fld" style="flex:1;min-width:130px">IP โน้ตบุ๊ก (OBS)
          <input id="targetIp" type="text" placeholder="192.168.1.41"/>
        </label>
        <label class="fld" style="width:78px">Game Port
          <input id="gamePort" type="number"/>
        </label>
        <label class="fld" style="width:78px">Mic Port
          <input id="micPort" type="number"/>
        </label>
      </div>
      <div class="row" style="margin-top:10px;justify-content:space-between">
        <label class="chk"><input id="fecCheck" type="checkbox"/> กัน Wi-Fi สะดุด (XOR-FEC)</label>
        <label class="chk"><input id="autoCheck" type="checkbox"/> Auto-Start เมื่อเปิดแอพ</label>
      </div>
      <div class="stat-strip">
        <span>OBS Peer: <b id="peerText">-</b></span>
        <span>TX: <b id="gPkt">0</b> / <b id="mPkt">0</b></span>
      </div>
    </div>

    <!-- Gaming PC Mic Card -->
    <div class="card">
      <div class="card-head">
        <div class="card-title">🎙️ ไมค์คอมเล่นเกม (Port <span id="mPortLbl">48101</span>)</div>
        <button id="micMuteBtn" class="ok sm" onclick="toggleMicMute()">🎙️ เปิดอยู่</button>
      </div>
      <label class="fld">อุปกรณ์ไมโครโฟน
        <select id="micSelect" onchange="setMicDevice(this.value)"></select>
      </label>
      <div class="row" style="margin-top:10px">
        <span class="sub">Mic Gain:</span>
        <input id="micGain" type="range" min="-12" max="18" step="0.5" value="0" style="flex:1" oninput="setMicGain(this.value)"/>
        <span id="micGainLbl" style="width:52px;text-align:right;font-weight:600">0 dB</span>
      </div>
      <div class="vu-wrap">
        <span class="sub" style="width:36px">MIC</span>
        <div class="vu-track"><div id="micMeter" class="vu-fill"></div></div>
        <span id="micPct" class="vu-db">0%</span>
      </div>
    </div>
  </div>

  <!-- Game / Per-App Audio Mixer Card -->
  <div class="card">
    <div class="card-head">
      <div>
        <div class="card-title">🎮 เสียงเกม &amp; ตัวกรองรายโปรแกรม (Port <span id="gPortLbl">48100</span>)</div>
        <div class="sub">โหมดจับเสียง: <b id="modeText" style="color:#7dd3fc">-</b></div>
      </div>
      <button id="gameMuteBtn" class="ok sm" onclick="toggleGameMute()">🔊 เปิดเสียงเกม</button>
    </div>

    <div class="row">
      <span class="sub">ระดับเสียงรวม:</span>
      <input id="gameVol" type="range" min="0" max="200" value="100" style="width:150px" oninput="setGameVol(this.value)"/>
      <span id="gameVolLbl" style="width:42px;font-weight:600">100%</span>
      <div class="vu-track" style="min-width:140px"><div id="gameMeter" class="vu-fill"></div></div>
      <span id="gamePct" class="vu-db">0%</span>
    </div>

    <div class="row" style="margin-top:12px;justify-content:space-between">
      <div class="seg">
        <button id="tabBlack" onclick="setMode('blacklist')">🚫 ปิดบางแอป (แนะนำ)</button>
        <button id="tabWhite" onclick="setMode('whitelist')">✅ เลือกเฉพาะแอป</button>
      </div>
      <div class="row">
        <input id="manualExe" type="text" placeholder="เพิ่มชื่อ .exe เช่น Discord.exe" style="width:190px"/>
        <button class="ghost sm" onclick="addManualApp()">+ เพิ่ม</button>
      </div>
    </div>

    <div class="chips">
      <span class="sub" style="align-self:center">ปุ่มลัดปิด/เลือกไว:</span>
      <span class="chip" onclick="toggleApp('discord.exe')">Discord.exe</span>
      <span class="chip" onclick="toggleApp('spotify.exe')">Spotify.exe</span>
      <span class="chip" onclick="toggleApp('chrome.exe')">chrome.exe</span>
      <span class="chip" onclick="toggleApp('brave.exe')">brave.exe</span>
      <span class="chip" onclick="toggleApp('msedge.exe')">msedge.exe</span>
    </div>

    <div class="sub" id="modeHint" style="margin-top:8px"></div>
    <div id="appList" class="app-list"></div>
  </div>

  <!-- Footer -->
  <div class="footer">
    <span id="updFoot">สถานะอัปเดต: กำลังเช็ก...</span>
    <span><a href="https://github.com/puripong1st/ZeroLagAudio" target="_blank">GitHub: puripong1st/ZeroLagAudio</a></span>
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
async function checkUpdate(){
  document.getElementById('updBtn').textContent = '⏳ กำลังเช็ก...';
  await post('/api/check_update', {});
}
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
  volTimer = setTimeout(()=>post('/api/config', {game_volume: parseFloat(v)/100}), 70);
}
let gainTimer=null;
function setMicGain(v){
  document.getElementById('micGainLbl').textContent = (v>=0?'+':'')+v+' dB';
  clearTimeout(gainTimer);
  gainTimer = setTimeout(()=>post('/api/config', {mic_gain_db: parseFloat(v)}), 70);
}
async function toggleApp(exe){ await post('/api/toggle_app', {exe_name: exe}); }
async function setAppVol(exe, v){ await post('/api/app_vol', {exe_name: exe, volume: parseFloat(v)/100}); }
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
  document.getElementById('verPill').textContent = 'v' + s.version;

  const badge = document.getElementById('liveBadge');
  const tbtn = document.getElementById('toggleBtn');
  if(s.streaming){
    badge.className='pill on'; badge.innerHTML='<span class="pulse"></span>STREAMING';
    tbtn.className='danger'; tbtn.textContent='⏹ หยุดส่งเสียง';
  } else {
    badge.className='pill off'; badge.innerHTML='<span class="pulse"></span>STOPPED';
    tbtn.className='ok'; tbtn.textContent='▶ เริ่มส่งเสียง';
  }

  // Update status
  const u = s.update_info;
  document.getElementById('updBtn').textContent = u.state === 'checking' ? '⏳ กำลังเช็ก...' : '🔄 เช็กอัปเดต';
  document.getElementById('updFoot').textContent = 'อัปเดต: ' + u.message;
  const ubar = document.getElementById('updateBar');
  if(u.state === 'available'){
    ubar.classList.add('show');
    document.getElementById('updTitle').textContent = `✨ มีเวอร์ชันใหม่ ${u.latest_version} (ปัจจุบัน ${u.current_version})`;
    document.getElementById('updMsg').textContent = u.message;
    document.getElementById('updDownload').href = u.download_url || u.release_url;
    document.getElementById('updRelease').href = u.release_url;
  } else {
    ubar.classList.remove('show');
  }

  // Error bar
  const ebar = document.getElementById('errBar');
  if(s.last_error){
    ebar.textContent = '⚠️ ' + s.last_error;
    ebar.classList.add('show');
  } else {
    ebar.classList.remove('show');
  }

  document.getElementById('modeText').textContent = s.capture_mode;
  document.getElementById('peerText').textContent = s.obs_peer;
  document.getElementById('gPkt').textContent = s.game_packets_sent;
  document.getElementById('mPkt').textContent = s.mic_packets_sent;
  document.getElementById('gPortLbl').textContent = s.config.game_port;
  document.getElementById('mPortLbl').textContent = s.config.mic_port;

  const gp = Math.min(100, Math.round(Math.sqrt(s.game_peak) * 100));
  const mp = Math.min(100, Math.round(Math.sqrt(s.mic_peak) * 100));
  document.getElementById('gameMeter').style.width = gp + '%';
  document.getElementById('gamePct').textContent = gp + '%';
  document.getElementById('micMeter').style.width = mp + '%';
  document.getElementById('micPct').textContent = mp + '%';

  const gBtn = document.getElementById('gameMuteBtn');
  gBtn.className = (s.config.game_enabled ? 'ok' : 'danger') + ' sm';
  gBtn.textContent = s.config.game_enabled ? '🔊 เปิดเสียงเกม' : '🔇 ปิดเสียงเกมอยู่';

  const mBtn = document.getElementById('micMuteBtn');
  mBtn.className = (s.config.mic_enabled ? 'ok' : 'danger') + ' sm';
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

  const isBlack = s.config.filter_mode === 'blacklist';
  document.getElementById('tabBlack').className = isBlack ? 'active' : '';
  document.getElementById('tabWhite').className = !isBlack ? 'active' : '';
  document.getElementById('modeHint').textContent = isBlack
    ? 'รับเสียงทุกโปรแกรมเข้าสตรีม OBS ยกเว้นโปรแกรมที่กด "ปิดไม่ให้เข้าสตรีม" (หูฟังฝั่งคอมเล่นเกมยังได้ยินตามปกติ)'
    : 'รับเสียงเข้าสตรีม OBS เฉพาะโปรแกรมที่กด "เลือกให้เข้าสตรีม" เท่านั้น';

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
    list.innerHTML = '<div class="sub" style="padding:8px 0">ยังไม่มีโปรแกรมกำลังเล่นเสียง — เปิดเกมหรือเบราว์เซอร์แล้วจะขึ้นอัตโนมัติใน 1.5 วินาที</div>';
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
      ? (isBlocked ? '🚫 ปิดเข้าสตรีมอยู่' : '🔊 เข้าสตรีมอยู่')
      : (isAllowed ? '✅ เลือกเข้าสตรีม' : '⬜ ไม่เข้าสตรีม');
    div.innerHTML = `
      <div class="app-left">
        <span class="dot ${app.is_playing?'play':''}"></span>
        <span class="app-name">${app.exe_name}</span>
        ${app.is_playing ? '<span class="tag live">LIVE</span>' : (app.pids.length===0 ? '<span class="tag idle">SAVED</span>' : '<span class="tag idle">IDLE</span>')}
      </div>
      <div class="row">
        <input type="range" min="0" max="200" value="${vol}" style="width:92px" title="วอลุ่มเฉพาะแอป (${vol}%)" onchange="setAppVol('${key}', this.value)"/>
        <span class="sub" style="width:34px;text-align:right">${vol}%</span>
        <button class="${btnCls} sm" onclick="toggleApp('${key}')">${btnTxt}</button>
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
setInterval(poll, 220);
</script>
</body>
</html>
"##;

#[derive(Serialize)]
struct StateResponse {
    version: String,
    streaming: bool,
    status: String,
    capture_mode: String,
    obs_peer: String,
    last_error: String,
    game_packets_sent: u64,
    mic_packets_sent: u64,
    game_peak: f32,
    mic_peak: f32,
    update_info: crate::config::UpdateInfo,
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
            send_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                INDEX_HTML.as_bytes(),
            );
        }
        ("GET", "/api/state") => {
            let resp = StateResponse {
                version: APP_VERSION.to_string(),
                streaming: state.streaming.load(Ordering::Relaxed),
                status: state.status_text.lock().unwrap().clone(),
                capture_mode: state.capture_mode_text.lock().unwrap().clone(),
                obs_peer: state.obs_peer_text.lock().unwrap().clone(),
                last_error: state.last_error.lock().unwrap().clone(),
                game_packets_sent: state.game_packets_sent.load(Ordering::Relaxed),
                mic_packets_sent: state.mic_packets_sent.load(Ordering::Relaxed),
                game_peak: state.game_peak(),
                mic_peak: state.mic_peak(),
                update_info: state.update_info.lock().unwrap().clone(),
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
        ("POST", "/api/check_update") => {
            updater::check_for_updates_async(state.clone());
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
