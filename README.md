<div align="center">

<img src="assets/banner.svg" alt="ZeroLagAudio Banner" width="100%"/>

<br/>

[![Release](https://img.shields.io/github/v/release/puripong1st/ZeroLagAudio?style=for-the-badge&color=22c55e&label=Download)](https://github.com/puripong1st/ZeroLagAudio/releases/latest)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-f97316?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20x64-0284c7?style=for-the-badge&logo=windows)](https://github.com/puripong1st/ZeroLagAudio/releases/latest)
[![OBS Studio](https://img.shields.io/badge/OBS%20Studio-30%20--%2033%2B-302E31?style=for-the-badge&logo=obsstudio)](https://obsproject.com/)
[![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8?style=for-the-badge)](LICENSE)

<h3>
  <a href="https://github.com/puripong1st/ZeroLagAudio/releases/latest">⬇️ ดาวน์โหลดเวอร์ชันล่าสุด</a>
  &nbsp;•&nbsp;
  <a href="docs/MOONLIGHT-GUIDE.md">📖 คู่มือใช้คู่กับ Moonlight OBS แบบละเอียด</a>
  &nbsp;•&nbsp;
  <a href="#-วิธีคอมไพล์จากซอร์สโค้ด">🛠 Build เอง</a>
</h3>

</div>

---

## ✨ จุดเด่น (Why ZeroLagAudio?)

ระบบส่ง-รับเสียงผ่าน LAN สำหรับสตรีม **Dual-PC** เขียนด้วยภาษา **Rust แท้ 100%** ออกแบบให้คอมเล่นเกมลื่นสุด เฟรมไม่ตก และโน้ตบุ๊กสตรีมไม่หนักเครื่อง:

| คุณสมบัติ | รายละเอียด |
|---|---|
| 🔇 **เลือกปิดเสียงรายโปรแกรมได้สดๆ** | ปิด Discord / Spotify / Chrome ไม่ให้เข้า OBS ได้ทันที แต่หูฟังฝั่งคอมเล่นเกมยังได้ยินตามปกติ (Windows WASAPI Process Loopback) |
| 🎛️ **2 โหมดการกรองเสียง + ปรับวอลุ่มรายแอป** | **Blacklist Mode** (รับทุกเสียงยกเว้นแอปที่กดปิด) และ **Whitelist Mode** (รับเฉพาะเกมที่ติ๊กเลือก) พร้อมสไลเดอร์วอลุ่ม `0–200%` |
| 🎙️ **แยกแทร็กไมค์คอมเล่นเกม** | ส่งไมค์แยกพอร์ต (`48101`) เข้า OBS เป็นอีก Source อิสระ ใส่ฟิลเตอร์ RNNoise / Gate / Compressor / Limiter เฉพาะเสียงพูดได้เต็มที่ |
| ⚡ **ดีเลย์ต่ำมาก (~10–15 ms)** | Raw PCM 48 kHz 16-bit เฟรมละ 5 ms ไม่บีบอัด ไม่ต้องลง Virtual Audio Cable / VoiceMeeter / SonoBus |
| 🛡️ **กัน Wi-Fi หลุด + ทะลุ Public Firewall อัตโนมัติ** | กู้คืนแพ็กเก็ตที่หายด้วย **XOR-2 FEC** + ระบบ **UDP Handshake แบบเดียวกับ Moonlight** ทะลุ Windows Public Wi-Fi Firewall อัตโนมัติ |
| 🔄 **เช็กอัปเดตในตัว (Auto-Update Checker)** | ตรวจสอบเวอร์ชันล่าสุดจาก GitHub Releases อัตโนมัติ พร้อมแจ้งเตือนและปุ่มกดดาวน์โหลดในหน้าแอพและ OBS Dock |
| 🪶 **เบาเครื่องสุดๆ (Pure Rust)** | ฝั่งคอมเล่นเกมกิน CPU **< 0.5%**, RAM **~18 MB**, GPU **0%** — ปลั๊กอิน OBS โหลดใน **~0.05 ms** |

---

## ⬇️ ดาวน์โหลด (Download)

ไปที่หน้า **[GitHub Releases](https://github.com/puripong1st/ZeroLagAudio/releases/latest)** เพื่อดาวน์โหลดไฟล์พร้อมใช้งาน:

| ไฟล์ | ใช้สำหรับเครื่องไหน | ขนาดโดยประมาณ |
|---|---|---|
| **`ZeroLagAudio-v1.1.0-Windows-x64.zip`** | **ชุดครบพร้อมใช้งาน (แนะนำ)** รวม Sender + OBS Plugin + สคริปต์ติดตั้ง & Firewall + คู่มือ | ~470 KB |
| **`ZeroLagSender.exe`** | **คอมเล่นเกม (Gaming PC)** — ไฟล์เดียวจบ มีโลโก้แอพในตัว เปิดใช้งานได้ทันที | ~620 KB |
| **`lan-audio-obs.dll`** | **คอม/โน้ตบุ๊กสตรีม (OBS Studio 30–33+)** — ปลั๊กอิน OBS แท้ | ~325 KB |

---

## 📖 คู่มือใช้งานคู่กับ Moonlight OBS (แบบละเอียด)

👉 **[อ่านคู่มือเต็มทีละขั้นตอนที่ docs/MOONLIGHT-GUIDE.md](docs/MOONLIGHT-GUIDE.md)**

### สรุปการตั้งค่า 3 ขั้นตอนแบบไว:
1. **ฝั่งคอมเล่นเกม (Gaming PC)**:
   - เปิด **Moonlight OBS Sender** (หรือ Sunshine/Apollo) ส่งเฉพาะภาพ
   - รัน **`Allow-Firewall-GamingPC.bat`** 1 ครั้ง (สิทธิ์ Admin)
   - เปิด **`ZeroLagSender.exe`** → ใส่ IP เครื่องสตรีม OBS → กด **▶ เริ่มส่งเสียง** → กด **🎛 เปิดหน้า Mixer เต็ม** เพื่อเลือกปิดเสียงแอปที่ไม่ต้องการให้เข้าสตรีมและเลือกไมค์
2. **ฝั่งเครื่องสตรีม (OBS Studio 30–33+)**:
   - ปิด OBS → รัน **`Install-OBS-Plugin.bat`** + **`Allow-Firewall-OBS-Laptop.bat`**
   - เปิด OBS → ใน **`Moonlight Source`** ตั้ง Audio Channels เป็น **`Disabled (Video Only)`**
   - กด `+` เพิ่ม **`ZeroLag Audio Receiver (Rust)`** 2 ตัว:
     - ตัวที่ 1 (เสียงเกม): `Gaming PC IP = IP คอมเล่นเกม`, `UDP Port = 48100`, `Audio Channel = Game / Desktop Audio (0)`
     - ตัวที่ 2 (เสียงไมค์): `Gaming PC IP = IP คอมเล่นเกม`, `UDP Port = 48101`, `Audio Channel = Gaming PC Mic (1)`
3. **ติดแผงควบคุมใน OBS Dock (ไม่ต้องพับจอเกม)**:
   - เมนู **Docks → Custom Browser Docks...** → ใส่ URL `http://<IP-คอมเล่นเกม>:48180`

---

## 📂 โครงสร้างโปรเจกต์

```text
ZeroLagAudio/
├── assets/
│   ├── banner.svg          # แบนเนอร์ GitHub Hero Banner
│   ├── logo.svg            # โลโก้เวกเตอร์ ZeroLagAudio
│   └── logo.png            # โลโก้ PNG 256x256
├── docs/
│   └── MOONLIGHT-GUIDE.md  # คู่มือใช้งานคู่กับ Moonlight OBS แบบละเอียด
├── crates/
│   ├── lan-audio-proto/    # โปรโตคอล UDP 5ms PCM + XOR-2 FEC + Handshake
│   ├── lan-audio-sender/   # ZeroLagSender.exe (WASAPI Loopback + Mic + Dark Win32 + Studio Web UI + Updater)
│   └── lan-audio-obs/      # lan-audio-obs.dll (Native OBS Studio 30–33+ Audio Source Plugin)
├── .github/workflows/      # GitHub Actions อัตโนมัติสำหรับ Build & Release
├── Install-OBS-Plugin.bat
├── Allow-Firewall-OBS-Laptop.bat
├── Allow-Firewall-GamingPC.bat
└── LICENSE
```

### ไฟล์ที่ไม่ได้อัปโหลดเข้า Git Repository (`.gitignore`)
- `target/` — ไฟล์แคชจากการคอมไพล์ Rust (ขนาดใหญ่)
- `dist/` และ `release-assets/` — ไฟล์ `.exe` / `.dll` / `.zip` ที่คอมไพล์แล้ว *(ปล่อยในหน้า **[GitHub Releases](https://github.com/puripong1st/ZeroLagAudio/releases)** แทน)*
- `ZeroLagSender.json` — ไฟล์ตั้งค่าส่วนตัวในเครื่อง (IP LAN และรายชื่อแอปที่บล็อก)

---

## 🛠 วิธีคอมไพล์จากซอร์สโค้ด

```powershell
git clone https://github.com/puripong1st/ZeroLagAudio.git
cd ZeroLagAudio
cargo build --release
```

---

## 📄 License

เผยแพร่ภายใต้สัญญาอนุญาต [MIT License](LICENSE) — สร้างและดูแลโดย [@puripong1st](https://github.com/puripong1st)
