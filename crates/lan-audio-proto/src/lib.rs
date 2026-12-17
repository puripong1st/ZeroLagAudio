//! Ultra-low-latency LAN audio wire protocol (48 kHz 16-bit PCM + XOR-2 FEC).
//!
//! Frame size: 240 samples = 5.0 ms at 48,000 Hz.
//! Stereo payload: 240 * 2 * 2 = 960 bytes (+ 16-byte header = 976 bytes, well under 1500 MTU).
//! Mono payload:   240 * 1 * 2 = 480 bytes (+ 16-byte header = 496 bytes).

pub const MAGIC: [u8; 4] = *b"LAU1";
pub const HELLO_MAGIC: [u8; 4] = *b"LAUH";
pub const HELLO_SIZE: usize = 8;
pub const HEADER_SIZE: usize = 16;
pub const SAMPLE_RATE: u32 = 48_000;
pub const FRAME_SAMPLES: usize = 240; // 5.0 ms @ 48 kHz

pub const STREAM_GAME: u8 = 0;
pub const STREAM_MIC: u8 = 1;

pub const FLAG_PCM: u8 = 0;
pub const FLAG_XOR_PARITY: u8 = 1;

pub const DEFAULT_GAME_PORT: u16 = 48100;
pub const DEFAULT_MIC_PORT: u16 = 48101;
pub const DEFAULT_WEB_PORT: u16 = 48180;

/// Build an 8-byte OBS -> Sender UDP heartbeat ("LAUH" + stream_id + reserved)
/// Sending this outbound packet from OBS punches through Windows Public Firewall
/// automatically (just like Moonlight) and lets the Sender auto-detect the OBS PC IP.
#[inline]
pub fn encode_hello(stream_id: u8) -> [u8; HELLO_SIZE] {
    [
        HELLO_MAGIC[0],
        HELLO_MAGIC[1],
        HELLO_MAGIC[2],
        HELLO_MAGIC[3],
        stream_id,
        0,
        0,
        0,
    ]
}

#[inline]
pub fn is_hello_packet(buf: &[u8]) -> bool {
    buf.len() >= 4 && buf[0..4] == HELLO_MAGIC
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub stream_id: u8,
    pub channels: u8,
    pub flags: u8,
    pub sample_rate: u32,
    pub seq: u32,
}

impl PacketHeader {
    #[inline]
    pub fn encode(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= HEADER_SIZE);
        out[0..4].copy_from_slice(&MAGIC);
        out[4] = self.stream_id;
        out[5] = self.channels;
        out[6] = self.flags;
        out[7] = 0;
        out[8..12].copy_from_slice(&self.sample_rate.to_le_bytes());
        out[12..16].copy_from_slice(&self.seq.to_le_bytes());
    }

    #[inline]
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < HEADER_SIZE || buf[0..4] != MAGIC {
            return None;
        }
        let channels = buf[5];
        if channels != 1 && channels != 2 {
            return None;
        }
        let sample_rate = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let seq = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        Some(Self {
            stream_id: buf[4],
            channels,
            flags: buf[6],
            sample_rate,
            seq,
        })
    }
}

/// Encode float32 PCM samples [-1.0, 1.0] into a ready-to-send UDP packet (16-byte header + i16le payload).
pub fn encode_pcm_packet(
    stream_id: u8,
    channels: u8,
    seq: u32,
    samples_f32: &[f32],
    out_buf: &mut Vec<u8>,
) {
    let payload_bytes = samples_f32.len() * 2;
    out_buf.clear();
    out_buf.resize(HEADER_SIZE + payload_bytes, 0);
    let hdr = PacketHeader {
        stream_id,
        channels,
        flags: FLAG_PCM,
        sample_rate: SAMPLE_RATE,
        seq,
    };
    hdr.encode(&mut out_buf[..HEADER_SIZE]);

    let mut idx = HEADER_SIZE;
    for &s in samples_f32 {
        let clamped = s.clamp(-1.0, 1.0);
        let v = (clamped * 32767.0) as i16;
        let b = v.to_le_bytes();
        out_buf[idx] = b[0];
        out_buf[idx + 1] = b[1];
        idx += 2;
    }
}

/// Build an XOR parity packet for pair (even_seq = seq - 1, odd_seq = seq).
/// Header seq is set to `odd_seq` so receiver knows the pair is `(odd_seq - 1, odd_seq)`.
pub fn encode_xor_parity(
    stream_id: u8,
    channels: u8,
    odd_seq: u32,
    payload_a: &[u8],
    payload_b: &[u8],
    out_buf: &mut Vec<u8>,
) {
    let len = payload_a.len().min(payload_b.len());
    out_buf.clear();
    out_buf.resize(HEADER_SIZE + len, 0);
    let hdr = PacketHeader {
        stream_id,
        channels,
        flags: FLAG_XOR_PARITY,
        sample_rate: SAMPLE_RATE,
        seq: odd_seq,
    };
    hdr.encode(&mut out_buf[..HEADER_SIZE]);
    for i in 0..len {
        out_buf[HEADER_SIZE + i] = payload_a[i] ^ payload_b[i];
    }
}

/// Small, zero-allocation-after-warmup jitter buffer with XOR-2 packet recovery.
pub struct JitterFecReceiver {
    slots: [Slot; 64],
    parities: [ParitySlot; 32],
    next_play_seq: Option<u32>,
    target_delay_frames: u32,
    max_delay_frames: u32,
    pub packets_received: u64,
    pub packets_recovered: u64,
    pub packets_lost: u64,
}

#[derive(Clone)]
struct Slot {
    seq: u32,
    valid: bool,
    channels: u8,
    data: Vec<u8>,
}

#[derive(Clone)]
struct ParitySlot {
    odd_seq: u32,
    valid: bool,
    channels: u8,
    data: Vec<u8>,
}

impl JitterFecReceiver {
    pub fn new(target_delay_ms: u32) -> Self {
        let target_frames = (target_delay_ms.clamp(5, 60) + 2) / 5;
        let max_frames = (target_frames + 4).max(8);
        Self {
            slots: std::array::from_fn(|_| Slot {
                seq: 0,
                valid: false,
                channels: 2,
                data: Vec::with_capacity(FRAME_SAMPLES * 4),
            }),
            parities: std::array::from_fn(|_| ParitySlot {
                odd_seq: 0,
                valid: false,
                channels: 2,
                data: Vec::with_capacity(FRAME_SAMPLES * 4),
            }),
            next_play_seq: None,
            target_delay_frames: target_frames.max(1),
            max_delay_frames: max_frames,
            packets_received: 0,
            packets_recovered: 0,
            packets_lost: 0,
        }
    }

    pub fn set_delay_ms(&mut self, target_delay_ms: u32) {
        let target_frames = (target_delay_ms.clamp(5, 60) + 2) / 5;
        self.target_delay_frames = target_frames.max(1);
        self.max_delay_frames = (self.target_delay_frames + 4).max(8);
    }

    pub fn reset(&mut self) {
        for s in &mut self.slots {
            s.valid = false;
        }
        for p in &mut self.parities {
            p.valid = false;
        }
        self.next_play_seq = None;
    }

    pub fn push_packet(&mut self, hdr: PacketHeader, payload: &[u8]) {
        if payload.is_empty() || payload.len() > FRAME_SAMPLES * 4 {
            return;
        }
        if hdr.flags == FLAG_PCM {
            self.packets_received += 1;
            let idx = (hdr.seq as usize) & 63;
            let slot = &mut self.slots[idx];
            slot.seq = hdr.seq;
            slot.valid = true;
            slot.channels = hdr.channels;
            slot.data.clear();
            slot.data.extend_from_slice(payload);

            // Attempt FEC recovery if parity for this pair already arrived
            let odd_seq = hdr.seq | 1;
            self.try_recover_pair(odd_seq);

            // Sync playout pointer on first packet or large jump (sender restarted)
            match self.next_play_seq {
                None => {
                    self.next_play_seq = Some(hdr.seq);
                }
                Some(play) => {
                    let ahead = hdr.seq.wrapping_sub(play) as i32;
                    if ahead < -40 || ahead > 60 {
                        // Stream restarted or huge gap: snap cleanly
                        self.next_play_seq = Some(hdr.seq);
                    } else if ahead > self.max_delay_frames as i32 {
                        // Clock drift catch-up: skip excess buffered frames so latency never grows
                        self.next_play_seq = Some(hdr.seq.wrapping_sub(self.target_delay_frames));
                    }
                }
            }
        } else if hdr.flags == FLAG_XOR_PARITY {
            let odd_seq = hdr.seq;
            let pidx = ((odd_seq >> 1) as usize) & 31;
            let pslot = &mut self.parities[pidx];
            pslot.odd_seq = odd_seq;
            pslot.valid = true;
            pslot.channels = hdr.channels;
            pslot.data.clear();
            pslot.data.extend_from_slice(payload);

            self.try_recover_pair(odd_seq);
        }
    }

    fn try_recover_pair(&mut self, odd_seq: u32) {
        if odd_seq == 0 {
            return;
        }
        let even_seq = odd_seq - 1;
        let pidx = ((odd_seq >> 1) as usize) & 31;
        if !self.parities[pidx].valid || self.parities[pidx].odd_seq != odd_seq {
            return;
        }
        let eidx = (even_seq as usize) & 63;
        let oidx = (odd_seq as usize) & 63;
        let has_even = self.slots[eidx].valid && self.slots[eidx].seq == even_seq;
        let has_odd = self.slots[oidx].valid && self.slots[oidx].seq == odd_seq;

        if has_even && !has_odd {
            let len = self.parities[pidx].data.len().min(self.slots[eidx].data.len());
            let mut recovered = vec![0u8; len];
            for i in 0..len {
                recovered[i] = self.parities[pidx].data[i] ^ self.slots[eidx].data[i];
            }
            let ch = self.parities[pidx].channels;
            let dst = &mut self.slots[oidx];
            dst.seq = odd_seq;
            dst.valid = true;
            dst.channels = ch;
            dst.data = recovered;
            self.packets_recovered += 1;
        } else if !has_even && has_odd {
            let len = self.parities[pidx].data.len().min(self.slots[oidx].data.len());
            let mut recovered = vec![0u8; len];
            for i in 0..len {
                recovered[i] = self.parities[pidx].data[i] ^ self.slots[oidx].data[i];
            }
            let ch = self.parities[pidx].channels;
            let dst = &mut self.slots[eidx];
            dst.seq = even_seq;
            dst.valid = true;
            dst.channels = ch;
            dst.data = recovered;
            self.packets_recovered += 1;
        }
    }

    /// Pop the next ready frame in sequence if available (or advance past a missing frame
    /// once newer frames beyond `target_delay_frames` have already arrived).
    pub fn pop_frame(&mut self, latest_rx_seq: u32) -> Option<(u8, Vec<u8>)> {
        let play = self.next_play_seq?;
        let ahead = latest_rx_seq.wrapping_sub(play) as i32;
        if ahead < self.target_delay_frames as i32 {
            return None;
        }
        let idx = (play as usize) & 63;
        self.next_play_seq = Some(play.wrapping_add(1));

        if self.slots[idx].valid && self.slots[idx].seq == play {
            self.slots[idx].valid = false;
            return Some((self.slots[idx].channels, self.slots[idx].data.clone()));
        } else {
            self.packets_lost += 1;
            return None;
        }
    }
}
