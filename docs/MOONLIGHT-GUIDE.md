# 📖 คู่มือใช้งาน ZeroLagAudio คู่กับ Moonlight OBS แบบละเอียด (Dual-PC Streaming)

คู่มือนี้สรุปขั้นตอนการตั้งค่าสตรีม 2 เครื่องแบบ **ภาพคม-ลื่นสุด (Moonlight OBS)** คู่กับ **เสียงแยกแอปได้ + ไมค์แยกแทร็ก + ไม่มีดีเลย์ (ZeroLagAudio)**

---

## 🎯 ภาพรวมการทำงาน (ใครส่งอะไร)

| เส้นทาง | เครื่องมือ | ทำหน้าที่อะไร | พอร์ต |
|---|---|---|---|
| **ภาพเกม 1080p60 (HEVC)** | **Moonlight OBS** | ส่งเฉพาะ **ภาพ** จากการ์ดจอคอมเล่นเกม (NVENC) → เข้า OBS (Zero-Copy GPU Decode) | `47998–48010` |
| **เสียงเกม / เลือกปิดรายแอป** | **ZeroLagAudio (Game)** | ดึงเสียงเกมแบบ **เลือกปิด Discord/Spotify/Browser ไม่ให้เข้า OBS ได้** | `UDP 48100` |
| **เสียงไมค์คอมเล่นเกม** | **ZeroLagAudio (Mic)** | ส่งเสียงไมค์จากคอมเล่นเกมเข้า OBS แยกอีกแทร็ก ใส่ฟิลเตอร์พูดเฉพาะไมค์ | `UDP 48101` |
| **แผงคุมปิด/เปิดแอปสดๆ** | **OBS Custom Browser Dock** | เปิดหน้า Mixer ของคอมเล่นเกมมาแปะใน OBS บนเครื่องสตรีม | `TCP 48180` |

> **ข้อดีของสูตรนี้:** ไม่ต้องใช้ Capture Card, ไม่ต้องลง Virtual Audio Cable / VoiceMeeter / SonoBus, กิน CPU ฝั่งคอมเล่นเกมน้อยมาก (< 0.5%) เล่นเกมเฟรมนิ่ง!

---

## 1️⃣ เช็ก IP ของทั้ง 2 เครื่องก่อนเริ่ม (30 วินาที)

เปิด **Command Prompt (cmd)** บนแต่ละเครื่องแล้วพิมพ์ `ipconfig` ดูบรรทัด **IPv4 Address**:
- **IP คอมเล่นเกม (Gaming PC)** เช่น `192.168.1.39`
- **IP โน้ตบุ๊ก/เครื่องสตรีม (Streaming PC)** เช่น `192.168.1.41`

*(แนะนำตั้ง DHCP Reservation ในเราเตอร์ให้ IP ทั้ง 2 เครื่องคงที่ จะได้ไม่ต้องแก้ IP บ่อยๆ ครับ)*

---

## 2️⃣ ตั้งค่าฝั่งคอมเล่นเกม (Gaming PC)

### 2.1 ฝั่งส่งภาพ (Moonlight OBS Sender / Sunshine / Apollo)
1. เปิด **Moonlight OBS Sender** (หรือ Sunshine/Apollo) และ Pair กับ OBS บนเครื่องสตรีมตามปกติ
2. ไม่ต้องตั้ง Virtual Audio ใดๆ ใน Sunshine เพราะเราจะปิดเสียงฝั่ง Moonlight แล้วใช้ **ZeroLagAudio** แทนทั้งหมด

### 2.2 ฝั่งส่งเสียง + ไมค์ (ZeroLagSender.exe)
1. ก๊อปปี้ไฟล์ **`ZeroLagSender.exe`** และ **`Allow-Firewall-GamingPC.bat`** จากชุด `.zip` ไปวางบนคอมเล่นเกม
2. ดับเบิลคลิก **`Allow-Firewall-GamingPC.bat`** **1 ครั้ง** (กด Yes สิทธิ์ Admin) เพื่อเปิดพอร์ต UDP `48100–48101` และ Web Control `48180` ทั้งโปรไฟล์ Private และ Public
3. ดับเบิลคลิกเปิด **`ZeroLagSender.exe`**:
   - ช่อง **IP โน้ตบุ๊ก (OBS)**: ใส่ IP เครื่องสตรีม (เช่น `192.168.1.41`)
   - กดปุ่ม **▶ เริ่มส่งเสียง**
   - กดปุ่ม **🎛 เปิดหน้า Mixer เต็ม** (เปิดหน้า `http://127.0.0.1:48180`)
4. ตั้งค่าในหน้า Mixer:
   - ติ๊ก **กัน Wi-Fi สะดุด (XOR-FEC)** = **เปิด** *(แนะนำมากถ้าใช้ Wi-Fi)*
   - ติ๊ก **Auto-Start เมื่อเปิดแอพ** = **เปิด** *(รอบหน้าเปิดโปรแกรมแล้วส่งเสียงทันที)*
   - กด **💾 บันทึกค่า**
   - เลือก **ไมค์คอมเล่นเกม** ในช่องอุปกรณ์ไมโครโฟน แล้วลองพูดดูว่าแถบ **MIC** วิ่งเขียว
   - ลองเปิดเกมหรือเปิดเพลงในเบราว์เซอร์ แล้วดูว่าแถบ **เสียงเกม** วิ่งเขียว และชื่อโปรแกรมขึ้นมาในรายการด้านล่าง
   - เลือกโหมดกรองเสียง:
     - **🚫 โหมดปิดบางแอป (Blacklist — แนะนำ)**: คลิกปุ่มลัด `Discord.exe`, `Spotify.exe`, `chrome.exe` หรือคลิกปิดที่ตัวโปรแกรม → เสียงแอปนั้นจะ **ไม่เข้า OBS** แต่หูฟังฝั่งคอมเล่นเกมยังได้ยินตามปกติ!
     - **✅ โหมดเลือกเฉพาะแอป (Whitelist)**: ติ๊กเลือกเฉพาะตัวเกม เสียงอื่นทั้งหมดจะไม่เข้า OBS

---

## 3️⃣ ตั้งค่าฝั่งเครื่องสตรีม (OBS Studio 30–33+)

### 3.1 ติดตั้งปลั๊กอิน + เปิด Firewall (ทำครั้งเดียว)
1. ปิด OBS Studio ให้สนิทก่อน
2. แตกไฟล์ `ZeroLagAudio-v1.1.0-Windows-x64.zip`
3. ดับเบิลคลิก **`Install-OBS-Plugin.bat`** (ติดตั้ง `lan-audio-obs.dll` ลง `C:\ProgramData\obs-studio\plugins\lan-audio-obs\bin\64bit\`)
4. ดับเบิลคลิก **`Allow-Firewall-OBS-Laptop.bat`** (กด Yes สิทธิ์ Admin เพื่อเปิด UDP `48100–48101` ทั้ง Private & Public Wi-Fi)

### 3.2 ปิดเสียงใน Moonlight Source (เพื่อไม่ให้เสียงเกมซ้อนกัน!)
1. เปิด OBS Studio → ดับเบิลคลิกที่ **`Moonlight Source`**
2. ตั้งค่าที่แนะนำสำหรับภาพคมและลื่นสุด:
   - **Resolution**: `1920x1080`
   - **Framerate (FPS)**: `60`
   - **Bitrate (Mbps)**: `30` (Wi-Fi) หรือ `50–80` (สาย LAN)
   - **Video Codec**: `HEVC (H.265)`
   - **Color Range**: `Limited (Standard)` *(ตรงกับ OBS 709 Partial)*
   - **Use GPU Hardware Decoding**: ✅ เปิด
   - **Latency Mode**: `Smooth (Buffered)` *(นิ่งมากบน Wi-Fi)*
   - **Audio Channels**: เลือก **`Disabled (Video Only)`** ← **สำคัญมาก!** เพื่อไม่ให้เสียงซ้อนกับ ZeroLagAudio

### 3.3 เพิ่ม Source เสียงเกม + เสียงไมค์จาก ZeroLagAudio (2 ตัว)
กดปุ่ม **`+`** ในช่อง Sources → เลือก **`ZeroLag Audio Receiver (Rust)`**

#### ตัวที่ 1: ตั้งชื่อว่า `ZeroLag เสียงเกม`
- **Gaming PC IP (Auto Firewall Punch)**: ใส่ IP คอมเล่นเกม เช่น `192.168.1.39`
- **UDP Port**: **`48100`**
- **Audio Channel**: `Game / Desktop Audio (0)`
- **Jitter Buffer (ms)**: `10` *(Wi-Fi ใช้ `10–15 ms` / สาย LAN ใช้ `5 ms`)*

#### ตัวที่ 2: ตั้งชื่อว่า `ZeroLag ไมค์เล่นเกม`
- **Gaming PC IP (Auto Firewall Punch)**: ใส่ IP คอมเล่นเกม เช่น `192.168.1.39`
- **UDP Port**: **`48101`**
- **Audio Channel**: `Gaming PC Mic (1)`
- **Jitter Buffer (ms)**: `10`
- *(แนะนำ)* คลิกขวาที่ `ZeroLag ไมค์เล่นเกม` → **ฟิลเตอร์ (Filters)** → เพิ่มตามลำดับนี้:
  1. **การลดเสียงรบกวน** (`RNNoise`)
  2. **เกตเสียงรบกวน** (Close `-42 dB` / Open `-36 dB`)
  3. **ตัวบีบอัด** (Ratio `3:1`, Threshold `-18 dB`, Output Gain `+2 dB`)
  4. **ตัวจำกัด** (Threshold `-2 dB`)

---

## 4️⃣ ติดแผงควบคุม ZeroLagAudio ไว้ใน OBS (ไม่ต้องพับหน้าจอเกม!)

1. ใน OBS บนเครื่องสตรีม ไปที่เมนูด้านบน **แถบเครื่องมือ (Docks) → Custom Browser Docks...**
2. ช่อง **Dock Name**: พิมพ์ `ZeroLag Mixer`
3. ช่อง **URL**: พิมพ์ `http://192.168.1.39:48180` *(เปลี่ยนเป็น IP คอมเล่นเกมของคุณ)*
4. กด **Apply** → ลากแผงไปวางด้านข้าง OBS ได้เลย ตอนสตรีมสามารถกดปิดเสียง Discord / เพลง / ไมค์ หรือปรับวอลุ่มรายแอปได้สดๆ จากหน้าจอ OBS ทันที!

---

## 5️⃣ การซิงค์ภาพ Moonlight กับเสียง ZeroLagAudio (กรณีภาพมาช้ากว่าเสียงเล็กน้อย)

เนื่องจาก ZeroLagAudio ส่งเสียงเร็วมาก (~10–15 ms) ขณะที่ภาพจาก Moonlight (โหมด Smooth Buffered) อาจมีดีเลย์ประมาณ `20–45 ms`:
- ถ้าสังเกตว่า **เสียงยิงปืนมาก่อนภาพขยับนิดเดียว**:
  1. ใน OBS คลิกไอคอนฟันเฟืองตรง Audio Mixer → **คุณสมบัติเสียงขั้นสูง (Advanced Audio Properties)**
  2. ปรับค่า **Sync Offset (ms)** ของทั้ง `ZeroLag เสียงเกม` และ `ZeroLag ไมค์เล่นเกม` เป็น **`+25` ถึง `+40 ms`** จนกว่าเสียงและภาพจะตรงกันเป๊ะครับ

---

## 🔧 วิธีแก้ปัญหาที่พบบ่อย (Troubleshooting)

| อาการ | สาเหตุ & วิธีแก้ |
|---|---|
| **เสียงไม่เข้า OBS เลย (แถบไม่ขยับ)** | 1) เช็กว่าใส่ **Gaming PC IP** ใน `ZeroLag Audio Receiver (Rust)` ตรงกับคอมเล่นเกมแล้ว (ระบบจะส่ง Handshake ทะลุ Public Firewall ให้อัตโนมัติ)<br>2) รัน `Allow-Firewall-OBS-Laptop.bat` บนเครื่องสตรีม และ `Allow-Firewall-GamingPC.bat` บนคอมเล่นเกม (v1.1.0 เปิดทั้ง Private + Public แล้ว)<br>3) เช็กว่าแถบ VU Meter บนหน้า `ZeroLagSender` วิ่งเขียวอยู่ |
| **เปิด OBS Dock `http://192.168.1.39:48180` ไม่ขึ้น** | รัน `Allow-Firewall-GamingPC.bat` บนคอมเล่นเกม 1 ครั้ง (เปิด TCP `48180` ทั้ง Private & Public) |
| **ปิดเสียงรายแอปไม่ได้ (เสียงยังรวมกัน)** | ตรวจสอบว่าคอมเล่นเกมเป็น **Windows 10 Build 20348+ (21H2/22H2) หรือ Windows 11** และชื่อไฟล์ `.exe` ตรงกับในรายการ (เช่น `Discord.exe` ไม่ใช่ชื่อหน้าต่าง) |
| **เสียงสะดุดเป็นช่วงๆ บน Wi-Fi** | 1) เปิด **XOR-FEC** ใน `ZeroLagSender`<br>2) เพิ่ม **Jitter Buffer** ใน OBS Source จาก `10 ms` เป็น `15–20 ms`<br>3) ปิด Windows Wi-Fi Background Scan ก่อนสตรีม (หรือต่อสาย LAN) |
