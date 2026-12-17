<div align="center">

# ⚡ ZeroLagAudio

**ระบบส่ง-รับเสียงผ่าน LAN สำหรับสตรีม Dual-PC ด้วยภาษา Rust แท้ 100%**
เลือกปิดเสียงบางโปรแกรมไม่ให้เข้า OBS ได้ทันที + ส่งเสียงไมค์แยกแทร็ก + ดีเลย์ต่ำสุด ~10–15 ms + ไม่ต้องลง Virtual Audio Cable

[![Release](https://img.shields.io/github/v/release/puripong1st/ZeroLagAudio?style=for-the-badge&color=238636&label=Download)](https://github.com/puripong1st/ZeroLagAudio/releases/latest)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6?style=for-the-badge&logo=windows)](https://github.com/puripong1st/ZeroLagAudio/releases/latest)
[![OBS Studio](https://img.shields.io/badge/OBS%20Studio-30%20--%2033%2B-302E31?style=for-the-badge&logo=obsstudio)](https://obsproject.com/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=for-the-badge)](LICENSE)

<h3>
  <a href="https://github.com/puripong1st/ZeroLagAudio/releases/latest">⬇️ ดาวน์โหลดเวอร์ชันล่าสุด (Latest Release)</a>
  &nbsp;•&nbsp;
  <a href="#-วิธีติดตั้งและใช้งาน-3-ขั้นตอน">📖 วิธีใช้งาน</a>
  &nbsp;•&nbsp;
  <a href="#-วิธีคอมไพล์จากซอร์สโค้ด">🛠 Build เอง</a>
</h3>

</div>

---

## ✨ จุดเด่น (Why ZeroLagAudio?)

ออกแบบมาโดยเฉพาะสำหรับสายสตรีม Dual-PC ที่ต้องการให้ **คอมเล่นเกมลื่นสุด เฟรมไม่ตก** และ **โน้ตบุ๊กสตรีม RAM น้อยไม่หนักเครื่อง**:

| คุณสมบัติ | รายละเอียด |
|---|---|
| 🔇 **เลือกปิดเสียงรายโปรแกรมได้สดๆ** | ปิด Discord / Spotify / Chrome ไม่ให้เข้า OBS ได้ทันที แต่หูฟังฝั่งคอมเล่นเกมยังได้ยินตามปกติ (Windows WASAPI Process Loopback) |
| 🎛️ **2 โหมดการกรองเสียง** | **Blacklist Mode** (รับทุกเสียงยกเว้นแอปที่กดปิด) และ **Whitelist Mode** (รับเฉพาะเกม/แอปที่ติ๊กเลือก) พร้อมปรับวอลุ่มแยกแต่ละแอป `0–200%` |
| 🎙️ **แยกแทร็กไมค์คอมเล่นเกม** | ส่งไมค์แยกพอร์ต (`48101`) เข้า OBS เป็นอีก Source อิสระ ใส่ฟิลเตอร์ RNNoise / Gate / Compressor / Limiter เฉพาะเสียงพูดได้เต็มที่ |
| ⚡ **ดีเลย์ต่ำมาก (~10–15 ms)** | ส่ง Raw PCM 48 kHz 16-bit เฟรมละ 5 ms ไม่ต้องเสียเวลาบีบอัด/ถอดรหัส |
| 🛡️ **กัน Wi-Fi หลุด/สะดุด (XOR-2 FEC)** | กู้คืนแพ็กเก็ตเสียงที่ตกหล่นบน Wi-Fi ได้ทันทีโดยเสียงไม่ขาด |
| 🪶 **เบาเครื่องสุดๆ (Pure Rust)** | ฝั่งคอมเล่นเกมกิน CPU **< 0.5%**, RAM **~18 MB**, GPU **0%** — ปลั๊กอิน OBS โหลดใน **0.05 ms** ไม่ต้องลง Virtual Audio Cable หรือ VoiceMeeter |
| 🖥️ **คุมจากหน้า OBS Dock ได้เลย** | มีแผงควบคุม Web UI ในตัว (`:48180`) เอาไปติดเป็น Custom Browser Dock ใน OBS บนโน้ตบุ๊กเพื่อกดปิดเสียงแอปได้โดยไม่ต้องพับหน้าจอเกม |

---

## ⬇️ ดาวน์โหลด (Download)

ไปที่หน้า **[GitHub Releases](https://github.com/puripong1st/ZeroLagAudio/releases/latest)** แล้วเลือกโหลดไฟล์ที่ต้องการ:

| ไฟล์ | ใช้สำหรับเครื่องไหน | ขนาดโดยประมาณ |
|---|---|---|
| **`ZeroLagAudio-v1.0.0-Windows-x64.zip`** | **ชุดครบพร้อมใช้งาน** (รวม Sender + OBS Plugin + สคริปต์ติดตั้ง & เปิด Firewall) | ~400 KB |
| **`ZeroLagSender.exe`** | **คอมเล่นเกม (Gaming PC)** — ไฟล์เดียวจบ เปิดใช้งานได้ทันที | ~600 KB |
| **`lan-audio-obs.dll`** | **คอม/โน้ตบุ๊กสตรีม (OBS Studio 30–33+)** — ปลั๊กอิน OBS แท้ | ~320 KB |

> **ข้อกำหนดระบบ (Requirements)**
> - **คอมเล่นเกม**: Windows 10 (Build 20348 / 21H2 / 22H2 ขึ้นไป) หรือ Windows 11 x64 *(สำหรับฟีเจอร์ปิดเสียงรายโปรแกรม)*
> - **คอมสตรีม**: Windows 10/11 x64 + OBS Studio 30 / 31 / 32 / 33+

---

## 🔌 สถาปัตยกรรมระบบ (Architecture)

```text
[Gaming PC — ZeroLagSender.exe (Rust + Native Win32)]
  ├── Per-App WASAPI Process Loopback (48kHz Stereo, 5ms PCM + XOR-FEC) ──UDP:48100──┐
  ├── WASAPI Low-Latency Mic Capture  (48kHz Mono,   5ms PCM + XOR-FEC) ──UDP:48101──┤
  └── Built-in Web Control Panel      (TCP:48180 -> Pin in OBS Dock!)                │
                                                                                     ▼
[Streaming PC — OBS Studio + lan-audio-obs.dll (Native Rust Plugin)]
  ├── Moonlight Source (Video Only — Audio Disabled)
  ├── ZeroLag Audio Receiver (Rust) : Port 48100 ──► Game / App Audio Track
  └── ZeroLag Audio Receiver (Rust) : Port 48101 ──► Gaming PC Mic Track
```

---

## 📖 วิธีติดตั้งและใช้งาน (3 ขั้นตอน)

### ขั้นตอนที่ 1: ฝั่งคอม/โน้ตบุ๊กสตรีม (OBS Studio)
1. แตกไฟล์ `ZeroLagAudio-v1.0.0-Windows-x64.zip` แล้วรัน **`Install-OBS-Plugin.bat`** *(หรือก๊อปปี้ `lan-audio-obs.dll` ไปวางที่ `C:\ProgramData\obs-studio\plugins\lan-audio-obs\bin\64bit\lan-audio-obs.dll`)*
2. รัน **`Allow-Firewall-OBS-Laptop.bat`** 1 ครั้ง (เปิด UDP `48100–48101` ใน Private LAN)
3. เปิด OBS Studio → กด **`+`** เพิ่ม Source **`ZeroLag Audio Receiver (Rust)`** 2 ตัว:
   - **ตัวที่ 1 (เสียงเกม)**: `UDP Port = 48100`, `Audio Channel = Game / Desktop Audio (0)`, `Jitter Buffer = 10 ms` *(สาย LAN ตั้ง `5 ms` ได้)*
   - **ตัวที่ 2 (เสียงไมค์)**: `UDP Port = 48101`, `Audio Channel = Gaming PC Mic (1)`, `Jitter Buffer = 10 ms`
4. ถ้าใช้ **Moonlight OBS** ดึงภาพ ให้ตั้ง Audio Channels ใน Moonlight Source เป็น **`Disabled (Video Only)`** เพื่อไม่ให้เสียงซ้อน

### ขั้นตอนที่ 2: ฝั่งคอมเล่นเกม (Gaming PC)
1. ก๊อปปี้ **`ZeroLagSender.exe`** ไปวางบนคอมเล่นเกมแล้วดับเบิลคลิกเปิดได้เลย *(ไม่ต้องติดตั้งโปรแกรมเสริมใดๆ)*
2. ใส่ **IP ของเครื่องสตรีม OBS** (เช่น `192.168.1.41`) แล้วกด **▶ Start Streaming**
3. กด **⚙ เลือกปิด/เปิดแอป & ไมค์** เพื่อเลือกปิดเสียงโปรแกรมที่ไม่ให้เข้าสตรีมและเลือกไมค์ที่ต้องการ *(บันทึกค่าอัตโนมัติลง `ZeroLagSender.json`)*

### ขั้นตอนที่ 3: (แนะนำ) ติดแผงควบคุมไว้ใน OBS Dock
1. รัน **`Allow-Firewall-GamingPC.bat`** 1 ครั้งบนคอมเล่นเกม (เปิดพอร์ต `48180`)
2. ใน OBS บนเครื่องสตรีม ไปที่ **Docks → Custom Browser Docks...**
3. ใส่ URL: `http://<IP-คอมเล่นเกม>:48180` — สามารถคลิกปิด/เปิดเสียง Discord, Chrome, Spotify หรือไมค์ได้สดๆ จากหน้าจอ OBS ทันที!

---

## 📂 โครงสร้างโปรเจกต์

```text
ZeroLagAudio/
├── crates/
│   ├── lan-audio-proto/    # โปรโตคอล UDP 5ms PCM + XOR-2 FEC + Jitter Buffer
│   ├── lan-audio-sender/   # ZeroLagSender.exe (WASAPI Process Loopback + Mic + Win32 & Web UI)
│   └── lan-audio-obs/      # lan-audio-obs.dll (Native OBS Studio 30-33+ Audio Source Plugin)
├── .github/workflows/      # GitHub Actions อัตโนมัติสำหรับ Build & Release เมื่อ Push Tag
├── Install-OBS-Plugin.bat
├── Allow-Firewall-OBS-Laptop.bat
├── Allow-Firewall-GamingPC.bat
└── LICENSE
```

### ไฟล์ที่ไม่ได้อัปโหลดเข้า Git Repository (`.gitignore`)
- `target/` — ไฟล์แคชจากการคอมไพล์ Rust (ขนาดใหญ่หลายร้อย MB)
- `dist/` และ `release-assets/` — ไฟล์ `.exe` / `.dll` / `.zip` ที่คอมไพล์แล้ว *(นำไปปล่อยบนหน้า **[GitHub Releases](https://github.com/puripong1st/ZeroLagAudio/releases)** แทนเพื่อไม่ให้ Git บวม)*
- `ZeroLagSender.json` — ไฟล์ตั้งค่าส่วนตัวในเครื่อง (เก็บ IP LAN และรายชื่อแอปที่บล็อกของแต่ละคน)

---

## 🛠 วิธีคอมไพล์จากซอร์สโค้ด

```powershell
git clone https://github.com/puripong1st/ZeroLagAudio.git
cd ZeroLagAudio
cargo build --release
```

ไฟล์ที่ได้จะอยู่ที่:
- `target/release/ZeroLagSender.exe`
- `target/release/lan_audio_obs.dll` *(เปลี่ยนชื่อเป็น `lan-audio-obs.dll`)*

---

## 📄 License

เผยแพร่ภายใต้สัญญาอนุญาต [MIT License](LICENSE) — สร้างและดูแลโดย [@puripong1st](https://github.com/puripong1st)
