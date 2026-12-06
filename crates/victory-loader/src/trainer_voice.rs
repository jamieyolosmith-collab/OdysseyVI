//! OdysseyVI 1.1.3B61: proximity voice chat.
//!
//! Hold N to talk (not while typing in the chat). The microphone is read at 16 kHz, mono, in 40 ms pieces,
//! each squeezed to a quarter (IMA ADPCM: 323 bytes) and sent to the server, which passes it to the
//! players within [`super::proto::VOICE_METRES`]. Here, each player's voice waits a moment (so a late
//! piece doesn't break it up), is turned down with their distance and mixed into one sound out.
//!
//! The microphone is opened when N is first held and closed after 10 seconds without it; the sound out
//! is opened when someone talks and closed after 30 seconds of quiet. Windows' own sound devices
//! (`winmm`): the ones chosen as the default in Windows' sound settings.

// The sound devices are Windows' only: elsewhere (tests), some of this goes unused.
#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Samples a second, and in each piece (40 ms).
pub(crate) const RATE: u32 = 16_000;
pub(crate) const FRAME: usize = 640;
/// A piece's bytes: its first sample and step (3), then a nibble a sample.
pub(crate) const FRAME_BYTES: usize = 3 + FRAME / 2;
/// Pieces a voice waits for before it plays (80 ms), and the most kept (a longer wait drops the oldest).
const START_AFTER: usize = 2;
const MOST_KEPT: usize = 8;
/// The push-to-talk key (N, as in GTA Online).
pub(crate) const TALK_KEY: u16 = 0x4E;

// ---------------------------------------------------------------------------------------------------------
// IMA ADPCM: 16-bit samples to 4 bits each.

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173,
    190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818,
    18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX_MOVE: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Where the squeezing is (carried from piece to piece, and written at each piece's start so each can be
/// heard on its own).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Adpcm {
    sample: i32,
    index: i32,
}

impl Adpcm {
    fn step(&mut self, nibble: u8) {
        let step = STEPS[self.index as usize];
        let mut diff = step >> 3;
        if nibble & 4 != 0 {
            diff += step;
        }
        if nibble & 2 != 0 {
            diff += step >> 1;
        }
        if nibble & 1 != 0 {
            diff += step >> 2;
        }
        self.sample = if nibble & 8 != 0 { self.sample - diff } else { self.sample + diff }.clamp(-32768, 32767);
        self.index = (self.index + INDEX_MOVE[usize::from(nibble & 7)]).clamp(0, 88);
    }

    fn nibble(&mut self, sample: i16) -> u8 {
        let step = STEPS[self.index as usize];
        let mut diff = i32::from(sample) - self.sample;
        let mut n = 0u8;
        if diff < 0 {
            n = 8;
            diff = -diff;
        }
        if diff >= step {
            n |= 4;
            diff -= step;
        }
        if diff >= step >> 1 {
            n |= 2;
            diff -= step >> 1;
        }
        if diff >= step >> 2 {
            n |= 1;
        }
        self.step(n);
        n
    }

    /// A piece squeezed: where the squeezing was, then two samples a byte (the first in the low half).
    pub(crate) fn encode(&mut self, samples: &[i16]) -> Vec<u8> {
        let mut out = Vec::with_capacity(3 + samples.len().div_ceil(2));
        out.extend_from_slice(&(self.sample as i16).to_le_bytes());
        out.push(self.index as u8);
        for pair in samples.chunks(2) {
            let lo = self.nibble(pair[0]);
            let hi = pair.get(1).map_or(0, |s| self.nibble(*s));
            out.push(lo | (hi << 4));
        }
        out
    }
}

/// A piece heard (none: not one).
pub(crate) fn decode(bytes: &[u8]) -> Option<Vec<i16>> {
    if bytes.len() < 4 || bytes[2] > 88 {
        return None;
    }
    let mut a = Adpcm { sample: i32::from(i16::from_le_bytes([bytes[0], bytes[1]])), index: i32::from(bytes[2]) };
    let mut out = Vec::with_capacity((bytes.len() - 3) * 2);
    for b in &bytes[3..] {
        for n in [b & 15, b >> 4] {
            a.step(n);
            out.push(a.sample as i16);
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------------------------------------
// The voices heard: each waits a moment, then all are mixed.

/// How loud a player is at this distance: in full within 5 m, then less, to nothing at the edge.
pub(crate) fn loudness(metres: f32) -> f32 {
    let edge = super::proto::VOICE_METRES;
    if !metres.is_finite() {
        return 0.0;
    }
    let near = ((edge - metres) / (edge - 5.0)).clamp(0.0, 1.0);
    near * near
}

#[derive(Default)]
struct Voice {
    pieces: VecDeque<Vec<i16>>,
    last_seq: Option<u16>,
    playing: bool,
}

#[derive(Default)]
pub(crate) struct Mixer {
    voices: HashMap<u16, Voice>,
    gains: HashMap<u16, f32>,
}

impl Mixer {
    /// A piece of a player's voice (late and repeated ones dropped).
    pub(crate) fn push(&mut self, from: u16, seq: u16, samples: Vec<i16>) {
        let v = self.voices.entry(from).or_default();
        if let Some(last) = v.last_seq {
            let ahead = seq.wrapping_sub(last);
            // Behind (or the same): dropped; far ahead (they started again): taken.
            if ahead == 0 || (ahead > 0x8000 && last.wrapping_sub(seq) < 100) {
                return;
            }
        }
        v.last_seq = Some(seq);
        v.pieces.push_back(samples);
        while v.pieces.len() > MOST_KEPT {
            v.pieces.pop_front();
        }
    }

    /// How loud each player is now (by their distance); players not given are silent.
    pub(crate) fn set_gains(&mut self, gains: HashMap<u16, f32>) {
        self.gains = gains;
    }

    /// The next 40 ms of sound out: every playing voice, as loud as their distance makes them.
    pub(crate) fn fill(&mut self, out: &mut [i16]) {
        let mut sum = vec![0f32; out.len()];
        for (id, v) in self.voices.iter_mut() {
            if !v.playing && v.pieces.len() >= START_AFTER {
                v.playing = true;
            }
            if !v.playing {
                continue;
            }
            let Some(piece) = v.pieces.pop_front() else {
                // Ran dry: wait for a little again.
                v.playing = false;
                continue;
            };
            let gain = self.gains.get(id).copied().unwrap_or(0.0);
            if gain <= 0.0 {
                continue;
            }
            for (s, p) in sum.iter_mut().zip(piece) {
                *s += f32::from(p) * gain;
            }
        }
        for (o, s) in out.iter_mut().zip(sum) {
            *o = s.clamp(-32768.0, 32767.0) as i16;
        }
        self.voices.retain(|_, v| v.playing || !v.pieces.is_empty());
    }

    /// The players heard talking now.
    pub(crate) fn talking(&self) -> Vec<u16> {
        self.voices.iter().filter(|(_, v)| v.playing || !v.pieces.is_empty()).map(|(id, _)| *id).collect()
    }

    pub(crate) fn any(&self) -> bool {
        !self.voices.is_empty()
    }
}

// ---------------------------------------------------------------------------------------------------------
// Between the game, the network and the sound devices.

static MIXER: Mutex<Option<Mixer>> = Mutex::new(None);
/// This player's voice, squeezed, waiting for the network.
static OUT: Mutex<VecDeque<Vec<u8>>> = Mutex::new(VecDeque::new());
/// Joined to a server (voice runs only then); the sound thread started; this player talking now.
static ON: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
static TALKING: AtomicBool = AtomicBool::new(false);

fn mixer<R>(f: impl FnOnce(&mut Mixer) -> R) -> R {
    f(MIXER.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Mixer::default))
}

/// Joined (the sound thread started the first time) or not (voices dropped, the microphone closed).
pub(crate) fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
    if !on {
        OUT.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *MIXER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        TALKING.store(false, Ordering::Relaxed);
    } else if !STARTED.swap(true, Ordering::Relaxed) {
        device::start();
    }
}

/// A piece of another player's voice, from the server.
pub(crate) fn receive(from: u16, seq: u16, bytes: &[u8]) {
    if !ON.load(Ordering::Relaxed) || bytes.len() != FRAME_BYTES {
        return;
    }
    if let Some(samples) = decode(bytes) {
        mixer(|m| m.push(from, seq, samples));
    }
}

/// This player's voice to send.
pub(crate) fn take_out() -> Vec<Vec<u8>> {
    OUT.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect()
}

/// Each frame: how loud each player near is.
pub(crate) fn set_gains(gains: HashMap<u16, f32>) {
    if ON.load(Ordering::Relaxed) {
        mixer(|m| m.set_gains(gains));
    }
}

/// The players heard talking, and whether this one is.
pub(crate) fn talking() -> (Vec<u16>, bool) {
    if !ON.load(Ordering::Relaxed) {
        return (Vec::new(), false);
    }
    (mixer(|m| m.talking()), TALKING.load(Ordering::Relaxed))
}

#[cfg(windows)]
mod device {
    //! The sound devices, by `winmm`'s wave functions: four 40 ms buffers each way, looked at every 5 ms.

    use super::{FRAME, MIXER, ON, OUT, RATE, TALKING, TALK_KEY};
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    type Handle = *mut c_void;

    #[allow(dead_code)] // read by Windows
    #[repr(C, packed(1))]
    struct WaveFormat {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        size: u16,
    }

    #[allow(dead_code)] // read by Windows
    #[repr(C)]
    struct WaveHdr {
        data: *mut u8,
        buffer_length: u32,
        bytes_recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut WaveHdr,
        reserved: usize,
    }

    const WAVE_MAPPER: u32 = u32::MAX;
    const WAVE_FORMAT_PCM: u16 = 1;
    const CALLBACK_NULL: u32 = 0;
    const WHDR_DONE: u32 = 1;
    const HDR_SIZE: u32 = std::mem::size_of::<WaveHdr>() as u32;
    const BUFFERS: usize = 4;

    #[link(name = "winmm", kind = "raw-dylib")]
    unsafe extern "system" {
        fn waveInOpen(h: *mut Handle, device: u32, format: *const WaveFormat, callback: usize, instance: usize, flags: u32) -> u32;
        fn waveInPrepareHeader(h: Handle, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveInUnprepareHeader(h: Handle, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveInAddBuffer(h: Handle, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveInStart(h: Handle) -> u32;
        fn waveInReset(h: Handle) -> u32;
        fn waveInClose(h: Handle) -> u32;
        fn waveOutOpen(h: *mut Handle, device: u32, format: *const WaveFormat, callback: usize, instance: usize, flags: u32) -> u32;
        fn waveOutPrepareHeader(h: Handle, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveOutUnprepareHeader(h: Handle, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveOutWrite(h: Handle, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveOutReset(h: Handle) -> u32;
        fn waveOutClose(h: Handle) -> u32;
    }

    fn format() -> WaveFormat {
        WaveFormat { format_tag: WAVE_FORMAT_PCM, channels: 1, samples_per_sec: RATE, avg_bytes_per_sec: RATE * 2, block_align: 2, bits_per_sample: 16, size: 0 }
    }

    /// Buffers the device fills or plays, and their headers (kept in place while the device has them).
    struct Buffers {
        samples: Vec<Box<[i16; FRAME]>>,
        headers: Vec<Box<WaveHdr>>,
    }

    impl Buffers {
        fn new() -> Buffers {
            let mut samples: Vec<Box<[i16; FRAME]>> = (0..BUFFERS).map(|_| Box::new([0i16; FRAME])).collect();
            let headers = samples
                .iter_mut()
                .map(|s| {
                    Box::new(WaveHdr {
                        data: s.as_mut_ptr().cast(),
                        buffer_length: (FRAME * 2) as u32,
                        bytes_recorded: 0,
                        user: 0,
                        flags: 0,
                        loops: 0,
                        next: std::ptr::null_mut(),
                        reserved: 0,
                    })
                })
                .collect();
            Buffers { samples, headers }
        }

        /// Whether the device is done with buffer `i` (it writes the flag from its own thread).
        fn done(&self, i: usize) -> bool {
            // SAFETY: the header lives (boxed) as long as `self`; a volatile read of a u32 the device sets.
            unsafe { std::ptr::addr_of!(self.headers[i].flags).read_volatile() & WHDR_DONE != 0 }
        }

        fn hdr(&mut self, i: usize) -> *mut WaveHdr {
            let h: &mut WaveHdr = &mut self.headers[i];
            h.flags &= !WHDR_DONE;
            h
        }
    }

    struct Mic {
        h: Handle,
        b: Buffers,
        encoder: super::Adpcm,
        last_held: Instant,
    }

    impl Mic {
        fn open() -> Option<Mic> {
            let mut h: Handle = std::ptr::null_mut();
            // SAFETY: winmm with a format and handle that live through the call.
            let r = unsafe { waveInOpen(&mut h, WAVE_MAPPER, &format(), 0, 0, CALLBACK_NULL) };
            if r != 0 || h.is_null() {
                super::super::log(&format!("voice: the microphone couldn't be opened (winmm {r}): is one plugged in, and allowed for desktop apps in Windows' privacy settings?"));
                return None;
            }
            let mut m = Mic { h, b: Buffers::new(), encoder: super::Adpcm::default(), last_held: Instant::now() };
            for i in 0..BUFFERS {
                let hdr = m.b.hdr(i);
                // SAFETY: the boxed header and its buffer stay put until `close` takes them back.
                unsafe {
                    waveInPrepareHeader(h, hdr, HDR_SIZE);
                    waveInAddBuffer(h, hdr, HDR_SIZE);
                }
            }
            // SAFETY: an open device.
            unsafe { waveInStart(h) };
            super::super::log("voice: microphone open");
            Some(m)
        }

        /// The pieces recorded: sent while talking, then given back to the device.
        fn poll(&mut self, talking: bool) {
            for i in 0..BUFFERS {
                if !self.b.done(i) {
                    continue;
                }
                let got = (self.b.headers[i].bytes_recorded as usize / 2).min(FRAME);
                if talking && got == FRAME {
                    let piece = self.encoder.encode(&self.b.samples[i][..]);
                    let mut out = OUT.lock().unwrap_or_else(|e| e.into_inner());
                    if out.len() < 25 {
                        out.push_back(piece);
                    }
                }
                let hdr = self.b.hdr(i);
                // SAFETY: as in `open`.
                unsafe { waveInAddBuffer(self.h, hdr, HDR_SIZE) };
            }
        }

        fn close(mut self) {
            // SAFETY: reset hands every buffer back, then they're let go and the device closed.
            unsafe {
                waveInReset(self.h);
                for i in 0..BUFFERS {
                    let hdr = self.b.hdr(i);
                    waveInUnprepareHeader(self.h, hdr, HDR_SIZE);
                }
                waveInClose(self.h);
            }
            super::super::log("voice: microphone closed");
        }
    }

    struct Speakers {
        h: Handle,
        b: Buffers,
        last_heard: Instant,
    }

    impl Speakers {
        fn open() -> Option<Speakers> {
            let mut h: Handle = std::ptr::null_mut();
            // SAFETY: as for the microphone.
            let r = unsafe { waveOutOpen(&mut h, WAVE_MAPPER, &format(), 0, 0, CALLBACK_NULL) };
            if r != 0 || h.is_null() {
                super::super::log(&format!("voice: the sound out couldn't be opened (winmm {r})"));
                return None;
            }
            let mut s = Speakers { h, b: Buffers::new(), last_heard: Instant::now() };
            // Silence to start (the first voices wait behind it).
            for i in 0..BUFFERS {
                let hdr = s.b.hdr(i);
                // SAFETY: the boxed header and its buffer stay put until `close`.
                unsafe {
                    waveOutPrepareHeader(h, hdr, HDR_SIZE);
                    waveOutWrite(h, hdr, HDR_SIZE);
                }
            }
            Some(s)
        }

        /// Each buffer played: filled with the next 40 ms of voices and played again.
        fn poll(&mut self) {
            for i in 0..BUFFERS {
                if !self.b.done(i) {
                    continue;
                }
                {
                    let mut m = MIXER.lock().unwrap_or_else(|e| e.into_inner());
                    match m.as_mut() {
                        Some(m) if m.any() => {
                            self.last_heard = Instant::now();
                            m.fill(&mut self.b.samples[i][..]);
                        }
                        _ => self.b.samples[i].fill(0),
                    }
                }
                let hdr = self.b.hdr(i);
                // SAFETY: as in `open`.
                unsafe { waveOutWrite(self.h, hdr, HDR_SIZE) };
            }
        }

        fn close(mut self) {
            // SAFETY: reset hands every buffer back, then they're let go and the device closed.
            unsafe {
                waveOutReset(self.h);
                for i in 0..BUFFERS {
                    let hdr = self.b.hdr(i);
                    waveOutUnprepareHeader(self.h, hdr, HDR_SIZE);
                }
                waveOutClose(self.h);
            }
        }
    }

    /// N held, in the game's own window.
    fn talk_key_held() -> bool {
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
        // SAFETY: plain queries.
        unsafe {
            let window = GetForegroundWindow();
            if window.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, &mut pid);
            pid == GetCurrentProcessId() && (GetAsyncKeyState(i32::from(TALK_KEY)) as u16 & 0x8000) != 0
        }
    }

    pub(super) fn start() {
        if let Err(e) = std::thread::Builder::new().name("odyssey-voice".into()).spawn(run) {
            super::super::log(&format!("voice: no sound thread: {e}"));
        }
    }

    /// The sound thread: the microphone and the sound out opened, fed and closed as needed.
    fn run() {
        let (mut mic, mut out): (Option<Mic>, Option<Speakers>) = (None, None);
        // A microphone that wouldn't open isn't tried again until N is let go and held again; the sound out,
        // not for 10 seconds.
        let mut tried = false;
        let mut out_tried: Option<Instant> = None;
        loop {
            std::thread::sleep(Duration::from_millis(5));
            let on = ON.load(Ordering::Relaxed);
            let held = on && talk_key_held() && !victory_core::chat::is_typing();
            if held && mic.is_none() && !tried {
                tried = true;
                mic = Mic::open();
            }
            if !held {
                tried = false;
            }
            TALKING.store(held && mic.is_some(), Ordering::Relaxed);
            let mut close_mic = false;
            if let Some(m) = mic.as_mut() {
                if held {
                    m.last_held = Instant::now();
                }
                m.poll(held);
                close_mic = !on || m.last_held.elapsed() > Duration::from_secs(10);
            }
            if close_mic && let Some(m) = mic.take() {
                m.close();
            }
            let voices = on && MIXER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(super::Mixer::any);
            if voices && out.is_none() && out_tried.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
                out_tried = Some(Instant::now());
                out = Speakers::open();
            }
            let mut close_out = false;
            if let Some(s) = out.as_mut() {
                s.poll();
                close_out = !on || s.last_heard.elapsed() > Duration::from_secs(30);
            }
            if close_out && let Some(s) = out.take() {
                s.close();
            }
        }
    }
}

#[cfg(not(windows))]
mod device {
    pub(super) fn start() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_squeezes_to_a_quarter_and_comes_back_close() {
        assert_eq!(STEPS.len(), 89);
        // A 440 Hz tone, then a quieter 200 Hz one, piece by piece.
        let tone: Vec<i16> = (0..FRAME * 4)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let (f, a) = if i < FRAME * 2 { (440.0, 12000.0) } else { (200.0, 3000.0) };
                (a * (2.0 * std::f32::consts::PI * f * t).sin()) as i16
            })
            .collect();
        let mut enc = Adpcm::default();
        let mut back = Vec::new();
        for piece in tone.chunks(FRAME) {
            let bytes = enc.encode(piece);
            assert_eq!(bytes.len(), FRAME_BYTES);
            back.extend(decode(&bytes).unwrap());
        }
        assert_eq!(back.len(), tone.len());
        // Past the first few samples of each tone (where it finds its step), within a few percent of full scale.
        let worst = |from: usize, to: usize| (from..to).map(|i| (i32::from(tone[i]) - i32::from(back[i])).abs()).max().unwrap();
        let (loud, quiet) = (worst(40, FRAME * 2), worst(FRAME * 2 + 40, FRAME * 4));
        assert!(loud < 1200 && quiet < 300, "{loud} {quiet}");
        assert!(decode(&[0, 0, 89, 0]).is_none() && decode(&[0, 0, 0]).is_none());
    }

    #[test]
    fn voices_wait_a_moment_are_mixed_by_distance_and_late_pieces_dropped() {
        assert_eq!(loudness(2.0), 1.0);
        assert!(loudness(20.0) > 0.3 && loudness(20.0) < 0.6);
        assert_eq!(loudness(super::super::proto::VOICE_METRES), 0.0);
        assert_eq!(loudness(f32::NAN), 0.0);
        let mut m = Mixer::default();
        m.set_gains(HashMap::from([(1, 1.0), (2, 0.5)]));
        let mut out = [0i16; FRAME];
        m.push(1, 10, vec![1000; FRAME]);
        m.fill(&mut out);
        assert!(out.iter().all(|s| *s == 0), "waits for a second piece");
        m.push(1, 11, vec![1000; FRAME]);
        m.push(1, 11, vec![9999; FRAME]);
        m.push(1, 9, vec![9999; FRAME]);
        m.push(2, 500, vec![2000; FRAME]);
        m.push(2, 501, vec![2000; FRAME]);
        m.fill(&mut out);
        assert!(out.iter().all(|s| *s == 2000), "{}", out[0]);
        assert_eq!(m.talking().len(), 2);
        m.fill(&mut out);
        assert!(out.iter().all(|s| *s == 2000));
        // Both ran dry: quiet, and forgotten.
        m.fill(&mut out);
        assert!(out.iter().all(|s| *s == 0) && !m.any());
        // Too loud together: held at full scale; someone with no distance given is silent.
        for seq in [1, 2] {
            m.push(1, seq, vec![30000; FRAME]);
            m.push(3, seq, vec![30000; FRAME]);
        }
        m.set_gains(HashMap::from([(1, 1.0), (2, 1.0)]));
        m.fill(&mut out);
        assert!(out.iter().all(|s| *s == 30000));
        m.set_gains(HashMap::from([(1, 1.0), (3, 1.0)]));
        m.fill(&mut out);
        assert!(out.iter().all(|s| *s == 32767));
        // A player who started again (their count from the start) is heard.
        let mut m = Mixer::default();
        m.push(4, 60000, vec![1; FRAME]);
        m.push(4, 3, vec![1; FRAME]);
        assert_eq!(m.voices[&4].pieces.len(), 2);
    }
}
