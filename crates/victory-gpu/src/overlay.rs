//! (Neptune) A performance overlay: a small rounded, translucent panel (per-pixel alpha through
//! `UpdateLayeredWindow`) in a click-through, topmost tool window at the game window's client-area
//! top-left, on a thread of its own, refreshed twice a second. The panel is drawn by [`render`],
//! which F12 screenshots ([`crate::screenshot`]) reuse to put the same panel into the saved
//! image. `VICTORY_OVERLAY=0`: off. F10 shows and hides it, F12 asks for a screenshot; both only
//! while one of this process's windows is in front. Not for exclusive fullscreen (the swap chain
//! is windowed, flip model, so a topmost window above it is composed as usual).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, Once};

use windows::Win32::Graphics::Dxgi::{
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3,
};
use windows_sys::Win32::Foundation::{FILETIME, HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetSystemTimes};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::cpucores::CpuMeter;
use crate::pixels::{Bitmap, short_cpu, short_gpu};

mod pools;
use pools::PoolFigures;
pub(crate) use pools::{Pool, set_pool, set_pool_off, set_pool_threads};

/// Frames per second and ms per frame, times 100, from the present path's one-second meter.
static FPS_X100: AtomicU64 = AtomicU64::new(0);
static MS_X100: AtomicU64 = AtomicU64::new(0);
/// The newest machine sample, for the window and for screenshots.
static STATS: Mutex<Option<Stats>> = Mutex::new(None);
/// Legacy Neptune top-left overlay stays off by default so it never overlaps
/// the compact F2 performance HUD (`host/panel.rs`). Set `VICTORY_DEV_OVERLAY=1`
/// to re-enable the legacy window and its F10 toggle.
static VISIBLE: AtomicBool = AtomicBool::new(false);
/// OdysseyVI: the window shows by itself while pipelines are being made (the
/// first minutes after a new build, when things can look wrong), and hides
/// again a few seconds after they're done, unless F10 was pressed
/// (`VICTORY_OVERLAY_AUTO=0`: never).
static AUTO_SHOWN: AtomicBool = AtomicBool::new(false);
static F10_USED: AtomicBool = AtomicBool::new(false);
static IDLE_TICKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn auto_show(making: u64) {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var("VICTORY_OVERLAY_AUTO").map_or(true, |v| v != "0"));
    if !*ON || F10_USED.load(Ordering::Relaxed) {
        return;
    }
    if making >= 8 {
        IDLE_TICKS.store(0, Ordering::Relaxed);
        if !VISIBLE.swap(true, Ordering::Relaxed) {
            AUTO_SHOWN.store(true, Ordering::Relaxed);
        }
    } else if AUTO_SHOWN.load(Ordering::Relaxed) {
        // About 6 seconds of quiet (the window refreshes a few times a second).
        if IDLE_TICKS.fetch_add(1, Ordering::Relaxed) > 12 {
            VISIBLE.store(false, Ordering::Relaxed);
            AUTO_SHOWN.store(false, Ordering::Relaxed);
        }
    }
}

fn dev_overlay_enabled() -> bool {
    std::env::var_os("VICTORY_DEV_OVERLAY").is_some_and(|v| v == "1")
        // OdysseyVI: where the F2 panel is built in and on, the two would overlap.
        && !(cfg!(feature = "diagnostics") && crate::switch::on("VICTORY_PANEL"))
}

const VK_F10: i32 = 0x79;
const VK_F12: i32 = 0x7B;
const REFRESH: usize = 1;
const KEYS: usize = 2;
/// OdysseyVI 1.1.3B49: the names over other players, moved with them about 30 times a second.
const TAGS: usize = 3;
/// At most this many names are drawn.
const MAX_TAGS: usize = 16;

/// What the panel shows.
#[derive(Clone, Default)]
pub(crate) struct Stats {
    fps: f64,
    ms: f64,
    cpu: f64,
    gpu: Option<f64>,
    /// This process's working set, system memory used and total, in GB.
    ram: (f64, f64, f64),
    /// Video memory used and budget, in GB.
    vram: Option<(f64, f64)>,
    cpu_name: String,
    gpu_name: String,
    /// Draws per frame, from the same meter.
    draws: f64,
    /// Of the last thirty seconds of that meter's frame rates: the highest, the lowest and the
    /// mean (none before there are two).
    half_minute: Option<(f64, f64, f64)>,
    /// Each logical CPU's busy percent (empty before the second sample).
    cores: Vec<f32>,
    /// Our worker pools (`pools::POOLS` order) and the pipelines being made now.
    pools: [PoolFigures; 4],
    making: u64,
}

/// Draws per frame, times 100, and the meter's last thirty frame rates (one a second).
static DRAWS_X100: AtomicU64 = AtomicU64::new(0);
static RATES: Mutex<std::collections::VecDeque<f64>> = Mutex::new(std::collections::VecDeque::new());

/// Called once a second by the present path's meter.
pub(crate) fn set_frame(fps: f64, ms: f64, draws: f64) {
    FPS_X100.store((fps * 100.0) as u64, Ordering::Relaxed);
    MS_X100.store((ms * 100.0) as u64, Ordering::Relaxed);
    DRAWS_X100.store((draws * 100.0) as u64, Ordering::Relaxed);
    let mut rates = RATES.lock().unwrap_or_else(|e| e.into_inner());
    rates.push_back(fps);
    while rates.len() > 30 {
        rates.pop_front();
    }
}

/// Draws per frame, and the highest, lowest and mean of the last thirty seconds' frame rates.
fn more_figures() -> (f64, Option<(f64, f64, f64)>) {
    let rates = RATES.lock().unwrap_or_else(|e| e.into_inner());
    let half_minute = (rates.len() >= 2).then(|| {
        let (high, low) = rates.iter().fold((f64::MIN, f64::MAX), |(h, l), &r| (h.max(r), l.min(r)));
        (high, low, rates.iter().sum::<f64>() / rates.len() as f64)
    });
    (DRAWS_X100.load(Ordering::Relaxed) as f64 / 100.0, half_minute)
}

/// The stats to draw into a screenshot now (`None` when the overlay is off or hidden): the newest
/// machine sample (at most half a second old) with the frame rate as it is at this moment.
pub(crate) fn snapshot() -> Option<Stats> {
    if !VISIBLE.load(Ordering::Relaxed) {
        return None;
    }
    let mut s = STATS.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    (s.fps, s.ms) = frame_figures();
    (s.draws, s.half_minute) = more_figures();
    Some(s)
}

/// Milliseconds per frame, from the present path's meter (0 before the first second).
pub(crate) fn frame_ms() -> f64 {
    MS_X100.load(Ordering::Relaxed) as f64 / 100.0
}

fn frame_figures() -> (f64, f64) {
    (FPS_X100.load(Ordering::Relaxed) as f64 / 100.0, MS_X100.load(Ordering::Relaxed) as f64 / 100.0)
}

/// Starts the overlay thread for the game window `hwnd` (the first call only).
pub(crate) fn start(hwnd: windows::Win32::Foundation::HWND, adapter: Option<IDXGIAdapter3>) {
    static ONCE: Once = Once::new();
    if std::env::var_os("VICTORY_OVERLAY").is_some_and(|v| v == "0") {
        return;
    }
    if dev_overlay_enabled() {
        VISIBLE.store(true, Ordering::Relaxed);
        tracing::info!("legacy developer overlay enabled (VICTORY_DEV_OVERLAY=1; F10 toggles)");
    } else {
        VISIBLE.store(false, Ordering::Relaxed);
    }
    let game = hwnd.0 as usize;
    ONCE.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("victory-overlay".into())
            .spawn(move || run(game as HWND, adapter));
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "overlay thread not started");
        }
    });
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn ft(t: FILETIME) -> u64 {
    u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)
}

/// System CPU load since the last call, in percent.
struct Cpu(u64, u64);
impl Cpu {
    fn read() -> (u64, u64) {
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut idle, mut kernel, mut user) = (z, z, z);
        // SAFETY: plain out-parameters.
        unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        // Kernel time includes idle.
        (ft(idle), ft(kernel) + ft(user))
    }
    fn percent(&mut self) -> f64 {
        let (idle, total) = Cpu::read();
        let (di, dt) = (idle.saturating_sub(self.0), total.saturating_sub(self.1));
        *self = Cpu(idle, total);
        if dt == 0 { 0.0 } else { (dt - di.min(dt)) as f64 * 100.0 / dt as f64 }
    }
}

/// The 3D engines' load summed over the instances (PDH, English names so any Windows language works).
struct Gpu3d {
    query: *mut std::ffi::c_void,
    counter: *mut std::ffi::c_void,
    /// Reusable 8-byte-aligned buffer for `PdhGetFormattedCounterArrayW`.
    buf: Vec<u64>,
}
impl Gpu3d {
    fn new() -> Option<Self> {
        use windows_sys::Win32::System::Performance::*;
        let (mut query, mut counter) = (std::ptr::null_mut(), std::ptr::null_mut());
        let path = wide(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
        // SAFETY: out handles and a NUL-terminated path.
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                return None;
            }
            PdhCollectQueryData(query);
        }
        Some(Gpu3d {
            query,
            counter,
            buf: Vec::new(),
        })
    }
    fn percent(&mut self) -> Option<f64> {
        use windows_sys::Win32::System::Performance::*;
        // SAFETY: the sizing call, then a buffer of the size it named (8-aligned).
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut size, mut count) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
            if size == 0 {
                return None;
            }
            let words = (size as usize).div_ceil(8);
            if self.buf.len() < words {
                self.buf.resize(words, 0);
            }
            let items = self.buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
                return None;
            }
            let sum = (0..count as usize)
                .map(|i| &*items.add(i))
                .filter(|item| item.FmtValue.CStatus == 0 || item.FmtValue.CStatus == 1)
                .map(|item| item.FmtValue.Anonymous.doubleValue)
                .sum::<f64>();
            Some(sum.clamp(0.0, 100.0))
        }
    }
}
impl Drop for Gpu3d {
    fn drop(&mut self) {
        if !self.query.is_null() {
            // SAFETY: query handle opened in `Gpu3d::new`.
            unsafe { windows_sys::Win32::System::Performance::PdhCloseQuery(self.query) };
        }
    }
}

fn cpu_name() -> String {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let key = wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let value = wide("ProcessorNameString");
    let mut buf = [0u16; 128];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: a buffer of the size passed.
    let rc = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
    };
    if rc != 0 {
        return "CPU".into();
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

const MB: f64 = 1024.0 * 1024.0;
const GB: f64 = MB * 1024.0;

fn sample(cpu: &mut Cpu, cores: &mut CpuMeter, gpu: Option<&mut Gpu3d>, adapter: Option<&IDXGIAdapter3>, names: &(String, String)) -> Stats {
    // SAFETY: plain structs filled by the calls.
    let (working, used, total) = unsafe {
        let mut pm = std::mem::zeroed::<PROCESS_MEMORY_COUNTERS_EX>();
        pm.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        GetProcessMemoryInfo(GetCurrentProcess(), std::ptr::from_mut(&mut pm).cast(), pm.cb);
        let mut ms = std::mem::zeroed::<MEMORYSTATUSEX>();
        ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut ms);
        (pm.WorkingSetSize as f64, (ms.ullTotalPhys - ms.ullAvailPhys) as f64, ms.ullTotalPhys as f64)
    };
    let mut vram = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    // SAFETY: a plain query filling our struct.
    let vram = match adapter.map(|a| unsafe { a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut vram) }) {
        Some(Ok(())) => Some((vram.CurrentUsage as f64 / GB, vram.Budget as f64 / GB)),
        _ => None,
    };
    let (fps, ms) = frame_figures();
    let (draws, half_minute) = more_figures();
    cores.sample();
    Stats {
        cores: cores.cores_pct.clone(),
        pools: pools::read_all(),
        making: crate::pipeline::making(),
        draws,
        half_minute,
        fps,
        ms,
        cpu: cpu.percent(),
        gpu: gpu.and_then(Gpu3d::percent),
        ram: (working / GB, used / GB, total / GB),
        vram,
        cpu_name: names.0.clone(),
        gpu_name: names.1.clone(),
    }
}

/// Whether a window of this process is in front.
fn ours_in_front() -> bool {
    let mut pid = 0u32;
    // SAFETY: plain queries.
    unsafe {
        let front = GetForegroundWindow();
        GetWindowThreadProcessId(front, &mut pid);
        !front.is_null() && pid == GetCurrentProcessId()
    }
}

/// The panel's gap to the window corner, and its scale, for a frame `h` pixels tall (the design is
/// made for 1080).
pub(crate) fn scale(h: usize) -> f32 {
    (h as f32 / 1080.0).clamp(0.75, 4.0)
}

pub(crate) fn margin(h: usize) -> usize {
    (8.0 * scale(h)).round() as usize
}

const FACE: &str = "Segoe UI";
const BG: [u8; 3] = [12, 13, 16];
const DIM: [u8; 3] = [140, 146, 158];
const DIMMER: [u8; 3] = [104, 110, 122];
const WHITE: [u8; 3] = [240, 242, 246];
/// Font slots: big number, semibold value, regular row, small hardware line.
const BIG: usize = 0;
const VALUE: usize = 1;
const ROW: usize = 2;
const SMALL: usize = 3;

/// Encodes `text` as UTF-16 into a stack buffer for typical overlay strings,
/// falling back to a heap `Vec` only beyond 128 UTF-16 code units.
fn with_utf16<R>(text: &str, f: impl FnOnce(&[u16]) -> R) -> R {
    let mut stack = [0u16; 128];
    let mut len = 0usize;
    let mut iter = text.encode_utf16();
    while len < stack.len() {
        match iter.next() {
            Some(unit) => {
                stack[len] = unit;
                len += 1;
            }
            None => return f(&stack[..len]),
        }
    }
    let mut heap = Vec::with_capacity(len + iter.size_hint().0);
    heap.extend_from_slice(&stack[..len]);
    heap.extend(iter);
    f(&heap)
}

/// GDI as a glyph rasteriser only: each run is drawn white on black into a scratch DIB, and its
/// grey level becomes the coverage the pure canvas blends in the run's colour.
struct Gdi {
    dc: HDC,
    fonts: [HFONT; 4],
    /// Ascent of each font, in pixels.
    ascent: [i32; 4],
}

impl Gdi {
    fn new(s: f32) -> Option<Gdi> {
        let face = wide(FACE);
        let make = |px: f32, weight: i32| {
            // SAFETY: a plain font creation.
            unsafe { CreateFontW(-(px * s).round() as i32, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, ANTIALIASED_QUALITY as u32, 0, face.as_ptr()) }
        };
        // SAFETY: a memory DC compatible with the screen.
        let dc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
        let fonts = [make(34.0, 600), make(15.0, 600), make(14.0, 400), make(12.5, 400)];
        let mut g = Gdi { dc, fonts, ascent: [0; 4] };
        if dc.is_null() || fonts.iter().any(|f| f.is_null()) {
            return None; // Drop frees what exists.
        }
        for i in 0..4 {
            // SAFETY: live DC and font; a plain struct filled by the call.
            unsafe {
                SelectObject(dc, g.fonts[i]);
                let mut tm = std::mem::zeroed::<TEXTMETRICW>();
                GetTextMetricsW(dc, &mut tm);
                g.ascent[i] = tm.tmAscent;
            }
        }
        Some(g)
    }

    fn measure_wide(&self, font: usize, wide: &[u16]) -> (i32, i32) {
        let mut size = SIZE { cx: 0, cy: 0 };
        // SAFETY: live DC and font, a slice and its length.
        unsafe {
            SelectObject(self.dc, self.fonts[font]);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        (size.cx, size.cy)
    }

    fn measure(&self, font: usize, text: &str) -> (i32, i32) {
        with_utf16(text, |wide| self.measure_wide(font, wide))
    }

    /// Draws `text` with its top-left at (x, y) in `rgb`.
    fn draw(&self, canvas: &mut Bitmap, font: usize, text: &str, x: i32, y: i32, rgb: [u8; 3]) {
        with_utf16(text, |t| {
            let (w, h) = self.measure_wide(font, t);
            let (w, h) = (w + 2, h);
            if w <= 2 || h <= 0 {
                return;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 }],
            };
            let mut bits = std::ptr::null_mut();
            // SAFETY: a DIB section of w x h x 4 bytes (zeroed: black) selected for the text, read after
            // GdiFlush, and freed here.
            unsafe {
                let dib = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if dib.is_null() || bits.is_null() {
                    return;
                }
                let old = SelectObject(self.dc, dib);
                SelectObject(self.dc, self.fonts[font]);
                SetBkMode(self.dc, TRANSPARENT as i32);
                SetTextColor(self.dc, 0x00ff_ffff);
                TextOutW(self.dc, 0, 0, t.as_ptr(), t.len() as i32);
                GdiFlush();
                let grey = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h) as usize * 4);
                for row in 0..h {
                    for col in 0..w {
                        let (px, py) = (x + col, y + row);
                        if px >= 0 && py >= 0 {
                            // Green channel: grey-scale anti-aliasing leaves all three equal.
                            canvas.over(px as usize, py as usize, rgb, u32::from(grey[((row * w + col) * 4 + 1) as usize]));
                        }
                    }
                }
                SelectObject(self.dc, old);
                DeleteObject(dib);
            }
        });
    }
}

impl Drop for Gdi {
    fn drop(&mut self) {
        // SAFETY: objects this value made.
        unsafe {
            for f in self.fonts {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

fn fps_colour(fps: f64) -> [u8; 3] {
    if fps >= 55.0 {
        [96, 220, 130]
    } else if fps >= 30.0 {
        [250, 204, 70]
    } else {
        [255, 98, 88]
    }
}

/// One line of the panel's body (the panel before B21; kept for its tests).
#[cfg_attr(not(test), allow(dead_code))]
enum Item {
    Row(&'static str, String),
    /// One thin bar per logical CPU, as tall as its busy percent.
    Cores,
    /// A small heading over a group of rows.
    Header(&'static str),
}

/// A bar's colour by load.
fn load_colour(pct: f32) -> [u8; 3] {
    if pct < 50.0 {
        [96, 220, 130]
    } else if pct < 80.0 {
        [250, 204, 70]
    } else {
        [255, 98, 88]
    }
}

/// The bar's filled height in pixels out of `h`: at least one pixel for any load above zero.
fn bar_height(pct: f32, h: i32) -> i32 {
    if pct <= 0.0 || h <= 0 {
        return 0;
    }
    ((pct.min(100.0) / 100.0 * h as f32).round() as i32).clamp(1, h)
}

/// The panel's rows, in order: the figures, the per-core bars under CPU, then the pools.
#[cfg_attr(not(test), allow(dead_code))]
fn body_items(stats: &Stats, figures: Vec<(&'static str, String)>) -> Vec<Item> {
    let mut items = Vec::new();
    for (label, value) in figures {
        items.push(Item::Row(label, value));
        if label == "CPU" && !stats.cores.is_empty() {
            items.push(Item::Cores);
        }
    }
    items.push(Item::Header("Threads"));
    for pool in pools::POOLS {
        let figures = stats.pools[pool as usize];
        items.push(Item::Row(pools::pool_label(pool), pools::pool_value(pool, figures, stats.making)));
    }
    items
}

/// OdysseyVI 1.1.1B21: the panel's look. A dark glass card with a thin border and the launcher's
/// sunset accent along the top; the frame rate large, a 30-second frame-rate graph under it, the
/// half-minute high / low / average as three chips, CPU, GPU, RAM and VRAM as smooth gauges, the
/// cores as rounded pills, then the worker pools and the hardware. Everything is anti-aliased.
const ACCENT: [[u8; 3]; 2] = [[255, 79, 139], [255, 176, 59]];
const CARD: [u8; 3] = [14, 15, 20];

/// Linear mix of two colours, `t` in 0..1.
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

/// A rounded rectangle at `(x, y)` (`w` x `h`) filled with a left-to-right gradient `c0` -> `c1`.
fn fill_grad(bm: &mut Bitmap, (x, y, w, h): (i32, i32, i32, i32), radius: f32, (c0, c1): ([u8; 3], [u8; 3]), a: u32) {
    if w <= 0 || h <= 0 {
        return;
    }
    for dy in 0..h {
        for dx in 0..w {
            let c = crate::pixels::round_coverage(dx as f32 + 0.5, dy as f32 + 0.5, w as f32, h as f32, radius);
            let (px, py) = (x + dx, y + dy);
            if c > 0.0 && px >= 0 && py >= 0 {
                let rgb = mix(c0, c1, dx as f32 / (w.max(2) - 1) as f32);
                bm.over(px as usize, py as usize, rgb, (c * a as f32 + 0.5) as u32);
            }
        }
    }
}

/// A rounded rectangle's 1-pixel outline.
fn outline(bm: &mut Bitmap, (w, h): (i32, i32), radius: f32, rgb: [u8; 3], a: u32) {
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let outer = crate::pixels::round_coverage(fx, fy, w as f32, h as f32, radius);
            let inner = crate::pixels::round_coverage(fx - 1.0, fy - 1.0, w as f32 - 2.0, h as f32 - 2.0, (radius - 1.0).max(0.0));
            let c = (outer - inner).clamp(0.0, 1.0);
            if c > 0.0 {
                bm.over(x as usize, y as usize, rgb, (c * a as f32 + 0.5) as u32);
            }
        }
    }
}

/// A gauge: a faint track and the share `frac` filled in its load's colour.
fn gauge(bm: &mut Bitmap, (x, y, w, h): (i32, i32, i32, i32), frac: f32) {
    let r = h as f32 / 2.0;
    fill_grad(bm, (x, y, w, h), r, ([255, 255, 255], [255, 255, 255]), 26);
    let frac = frac.clamp(0.0, 1.0);
    let fw = ((w as f32 * frac).round() as i32).max(if frac > 0.0 { h } else { 0 });
    let end = load_colour(frac * 100.0);
    fill_grad(bm, (x, y, fw.min(w), h), r, (mix(end, [255, 255, 255], 0.25), end), 255);
}

/// The last half minute's frame rates as a filled line graph, with a faint guide at 30 fps.
fn graph(bm: &mut Bitmap, (x, y, w, h): (i32, i32, i32, i32), rates: &[f64]) {
    fill_grad(bm, (x, y, w, h), 6.0, ([255, 255, 255], [255, 255, 255]), 10);
    if rates.len() < 2 || w < 4 || h < 4 {
        return;
    }
    let top = rates.iter().copied().fold(30.0_f64, f64::max) * 1.15;
    let value_at = |px: f32| {
        let t = px / (w - 1) as f32 * (rates.len() - 1) as f32;
        let i = (t.floor() as usize).min(rates.len() - 2);
        let f = t - i as f32;
        let v = rates[i] as f32 * (1.0 - f) + rates[i + 1] as f32 * f;
        (h - 2) as f32 * (1.0 - v / top as f32) + 1.0
    };
    // The 30 fps guide, dashed.
    let guide = ((h - 2) as f32 * (1.0 - 30.0 / top as f32) + 1.0).round() as i32;
    for dx in (0..w).filter(|dx| (dx / 3) % 2 == 0) {
        bm.over((x + dx) as usize, (y + guide) as usize, [255, 255, 255], 46);
    }
    for dx in 0..w {
        let line_y = value_at(dx as f32);
        let rgb = mix(ACCENT[0], ACCENT[1], dx as f32 / (w - 1) as f32);
        for dy in 0..h {
            let fy = dy as f32 + 0.5;
            // The area under the line, fading towards the bottom.
            if fy > line_y {
                let fade = 1.0 - (fy - line_y) / (h as f32 - line_y).max(1.0);
                bm.over((x + dx) as usize, (y + dy) as usize, rgb, (70.0 * fade) as u32);
            }
            // The line itself, about 1.6 px thick with soft edges.
            let d = (fy - line_y).abs();
            let c = (1.3 - d).clamp(0.0, 1.0);
            if c > 0.0 {
                bm.over((x + dx) as usize, (y + dy) as usize, rgb, (255.0 * c) as u32);
            }
        }
    }
}

/// Draws the panel for a frame `frame_h` pixels tall: a premultiplied RGBA bitmap, sized to its
/// content. The overlay window and the screenshot both call this, so they look alike.
pub(crate) fn render(stats: &Stats, frame_h: usize) -> Option<Bitmap> {
    let s = scale(frame_h);
    let px = |v: f32| (v * s).round() as i32;
    let g = Gdi::new(s)?;
    let (pad, gap) = (px(14.0), px(10.0));
    let pct = |p: f64| format!("{p:.0}%");
    let rate = |r: f64| if r < 10.0 { format!("{r:.1}") } else { format!("{r:.0}") };
    let meters: Vec<(&'static str, String, Option<f32>)> = vec![
        ("CPU", pct(stats.cpu), Some(stats.cpu as f32 / 100.0)),
        ("GPU", stats.gpu.map_or("n/a".into(), pct), stats.gpu.map(|p| p as f32 / 100.0)),
        (
            "RAM",
            format!("{:.1} / {:.0} GB", stats.ram.1, stats.ram.2),
            Some((stats.ram.1 / stats.ram.2.max(0.1)) as f32),
        ),
        (
            "VRAM",
            stats.vram.map_or("n/a".into(), |(u, b)| format!("{u:.1} / {b:.1} GB")),
            stats.vram.map(|(u, b)| (u / b.max(0.1)) as f32),
        ),
    ];
    let chips: [(&str, String); 3] = match stats.half_minute {
        Some((high, low, mean)) => [("HIGH", rate(high)), ("LOW", rate(low)), ("AVG", format!("{mean:.1}"))],
        None => [("HIGH", "...".into()), ("LOW", "...".into()), ("AVG", "...".into())],
    };
    let draws = format!("{:.0} / frame", stats.draws);
    let pools: Vec<(&'static str, String)> = pools::POOLS
        .iter()
        .map(|&pool| (pools::pool_label(pool), pools::pool_value(pool, stats.pools[pool as usize], stats.making)))
        .collect();
    let hardware = [
        short_cpu(&stats.cpu_name),
        short_gpu(&stats.gpu_name),
        format!("{:.0} GB RAM  \u{b7}  build {}", stats.ram.2.round(), option_env!("VICTORY_BUILD").unwrap_or("?")),
    ];
    let fps_text = format!("{:.0}", stats.fps);
    let ms_text = format!("{:.1} ms", stats.ms);

    // Width: the widest line, at least a comfortable card.
    let top = g.measure(BIG, &fps_text).0 + px(6.0) + g.measure(SMALL, "FPS").0 + gap * 2 + g.measure(VALUE, &ms_text).0;
    let rows = meters
        .iter()
        .map(|(l, v, _)| (*l, v.as_str()))
        .chain([("Draws", draws.as_str())])
        .chain(pools.iter().map(|(l, v)| (*l, v.as_str())))
        .map(|(l, v)| g.measure(ROW, l).0 + gap * 2 + g.measure(ROW, v).0);
    let foot = hardware.iter().map(|t| g.measure(SMALL, t).0);
    let inner = rows.chain(foot).chain([top]).max().unwrap_or(0).max(px(220.0));
    let w = inner + 2 * pad;
    let row_h = g.measure(ROW, "Ag").1;
    let small_h = g.measure(SMALL, "Ag").1;
    let value_h = g.measure(VALUE, "Ag").1;
    let big_h = g.measure(BIG, "0").1;
    let (graph_h, chip_h, gauge_h, cores_h) = (px(34.0), small_h + value_h + px(10.0), px(5.0), px(16.0));
    let meter_h = row_h + px(3.0) + gauge_h + px(9.0);
    let h = px(3.0)
        + pad
        + big_h
        + px(6.0)
        + graph_h
        + gap
        + chip_h
        + gap
        + meters.len() as i32 * meter_h
        + if stats.cores.is_empty() { 0 } else { cores_h + px(10.0) }
        + row_h
        + gap
        + small_h
        + px(4.0)
        + pools.len() as i32 * row_h
        + gap
        + hardware.len() as i32 * small_h
        + pad;

    let mut bm = Bitmap::new(w as usize, h as usize);
    let radius = 12.0 * s;
    bm.fill_round((0, 0, w as usize, h as usize), radius, CARD, 226);
    // A faint lift towards the top.
    fill_grad(&mut bm, (0, 0, w, h / 3), radius, ([255, 255, 255], [255, 255, 255]), 6);
    outline(&mut bm, (w, h), radius, [255, 255, 255], 30);
    // The accent along the top edge.
    fill_grad(&mut bm, (px(10.0), 0, w - px(20.0), px(3.0)), 1.5 * s, (ACCENT[0], ACCENT[1]), 255);

    let right = |font, text: &str| w - pad - g.measure(font, text).0;
    let mut y = px(3.0) + pad;
    // The frame rate, large, with FPS beside it; the frame time at the right.
    g.draw(&mut bm, BIG, &fps_text, pad, y, fps_colour(stats.fps));
    let nx = pad + g.measure(BIG, &fps_text).0 + px(6.0);
    g.draw(&mut bm, SMALL, "FPS", nx, y + g.ascent[BIG] - g.ascent[SMALL], DIM);
    g.draw(&mut bm, VALUE, &ms_text, right(VALUE, &ms_text), y + g.ascent[BIG] - g.ascent[VALUE], WHITE);
    y += big_h + px(6.0);
    let history = RATES.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect::<Vec<f64>>();
    graph(&mut bm, (pad, y, inner, graph_h), &history);
    y += graph_h + gap;
    // High, low and average as three chips.
    let chip_gap = px(6.0);
    let chip_w = (inner - 2 * chip_gap) / 3;
    for (i, (label, value)) in chips.iter().enumerate() {
        let cx = pad + i as i32 * (chip_w + chip_gap);
        fill_grad(&mut bm, (cx, y, chip_w, chip_h), 7.0 * s, ([255, 255, 255], [255, 255, 255]), 14);
        let lw = g.measure(SMALL, label).0;
        g.draw(&mut bm, SMALL, label, cx + (chip_w - lw) / 2, y + px(4.0), DIMMER);
        let vw = g.measure(VALUE, value).0;
        g.draw(&mut bm, VALUE, value, cx + (chip_w - vw) / 2, y + px(4.0) + small_h + px(1.0), WHITE);
    }
    y += chip_h + gap;
    for (label, value, frac) in &meters {
        g.draw(&mut bm, ROW, label, pad, y, DIM);
        g.draw(&mut bm, ROW, value, right(ROW, value), y, WHITE);
        y += row_h + px(3.0);
        gauge(&mut bm, (pad, y, inner, gauge_h), frac.unwrap_or(0.0));
        y += gauge_h + px(9.0);
        if *label == "CPU" && !stats.cores.is_empty() {
            draw_cores(&mut bm, &stats.cores, (pad, y), (inner, cores_h), (px(3.0), px(3.0)));
            y += cores_h + px(10.0);
        }
    }
    g.draw(&mut bm, ROW, "Draws", pad, y, DIM);
    g.draw(&mut bm, ROW, &draws, right(ROW, &draws), y, WHITE);
    y += row_h + gap;
    g.draw(&mut bm, SMALL, "Threads", pad, y, DIMMER);
    y += small_h + px(4.0);
    for (label, value) in &pools {
        g.draw(&mut bm, ROW, label, pad, y, DIM);
        g.draw(&mut bm, ROW, value, right(ROW, value), y, WHITE);
        y += row_h;
    }
    y += gap / 2;
    for dx in pad..w - pad {
        bm.over(dx as usize, y as usize, [255, 255, 255], 22);
    }
    y += gap / 2;
    for (i, t) in hardware.iter().enumerate() {
        g.draw(&mut bm, SMALL, t, pad, y, if i < 2 { DIM } else { DIMMER });
        y += small_h;
    }
    Some(bm)
}

/// OdysseyVI 1.1.3B25: an in-game menu ([`victory_core::menu`]) as a card: its title, its rows (the
/// selected one lit), what the last action did, and the keys.
pub(crate) fn render_menu(view: &victory_core::menu::View, frame_h: usize) -> Option<Bitmap> {
    // OdysseyVI 1.1.3B35: Txcizware's look. A gradient banner with the name, a bar with the page and
    // where the selection is, rows (at most MENU_ROWS at a time, scrolled with the selection and a thin
    // scrollbar beside them) with the selected one lit and marked at its left, On/Off as switches,
    // pages as chevrons, then the status and the keys.
    const MENU_ROWS: usize = 10;
    let s = scale(frame_h);
    let px = |v: f32| (v * s).round() as i32;
    let g = Gdi::new(s)?;
    let (pad, gap) = (px(16.0), px(10.0));
    let row_h = g.measure(ROW, "Ag").1 + px(12.0);
    let value_h = g.measure(VALUE, "Ag").1;
    let small_h = g.measure(SMALL, "Ag").1;
    let (switch_w, switch_h) = (px(34.0), px(18.0));
    let is_switch = |v: &str| v == "On" || v == "Off";
    let value_w = |v: &str| if is_switch(v) { switch_w } else { g.measure(ROW, v).0 };
    let brand = "TXCIZWARE";
    let page = if view.title.eq_ignore_ascii_case(brand) { "Main menu" } else { view.title.as_str() };
    let count = if view.rows.is_empty() { String::new() } else { format!("{} / {}", view.selected + 1, view.rows.len()) };
    let rows_w = view.rows.iter().map(|r| g.measure(ROW, &r.label).0 + gap * 3 + value_w(&r.value)).max().unwrap_or(0);
    let inner = rows_w
        .max(g.measure(BIG, brand).0)
        .max(g.measure(VALUE, page).0 + gap * 2 + g.measure(SMALL, &count).0)
        .max(g.measure(SMALL, &view.status).0 + px(14.0))
        .max(g.measure(SMALL, &view.hint).0)
        .max(px(320.0));
    let w = inner + 2 * pad;
    let banner_h = g.measure(BIG, brand).1 + px(18.0);
    let bar_h = value_h + px(12.0);
    let shown = view.rows.len().min(MENU_ROWS);
    let first = if view.selected >= MENU_ROWS { view.selected + 1 - MENU_ROWS } else { 0 }.min(view.rows.len().saturating_sub(shown));
    let list_h = shown as i32 * row_h;
    let status_h = if view.status.is_empty() { 0 } else { small_h + px(6.0) };
    let h = banner_h + bar_h + px(8.0) + list_h + px(8.0) + px(1.0) + gap + status_h + small_h + pad;
    let mut bm = Bitmap::new(w as usize, h as usize);
    let radius = 14.0 * s;
    bm.fill_round((0, 0, w as usize, h as usize), radius, CARD, 242);
    // The banner: the accent gradient over the card's top, its lower corners hidden under the bar.
    fill_grad(&mut bm, (0, 0, w, banner_h + px(14.0)), radius, (ACCENT[0], ACCENT[1]), 255);
    let brand_size = g.measure(BIG, brand);
    g.draw(&mut bm, BIG, brand, (w - brand_size.0) / 2, (banner_h - brand_size.1) / 2, [255, 255, 255]);
    // The bar: the page and the selection's place.
    let mut y = banner_h;
    bm.fill_round((0, y as usize, w as usize, bar_h as usize), 0.0, [24, 25, 33], 255);
    g.draw(&mut bm, VALUE, page, pad, y + (bar_h - value_h) / 2, WHITE);
    let cw = g.measure(SMALL, &count).0;
    g.draw(&mut bm, SMALL, &count, w - pad - cw, y + (bar_h - small_h) / 2, DIM);
    y += bar_h + px(8.0);
    // The rows.
    let list_top = y;
    for (i, row) in view.rows.iter().enumerate().skip(first).take(shown) {
        let lit = i == view.selected;
        if lit {
            fill_grad(&mut bm, (pad - px(8.0), y + px(1.0), inner + px(16.0), row_h - px(2.0)), 8.0 * s, (ACCENT[0], ACCENT[1]), 64);
            fill_grad(&mut bm, (pad - px(8.0), y + px(5.0), px(3.0), row_h - px(10.0)), 1.5 * s, (ACCENT[0], ACCENT[0]), 255);
        }
        let ty = y + (row_h - g.measure(ROW, "Ag").1) / 2;
        g.draw(&mut bm, ROW, &row.label, pad + px(4.0), ty, if lit { WHITE } else { DIM });
        if is_switch(&row.value) {
            let on = row.value == "On";
            let (sx, sy) = (w - pad - switch_w, y + (row_h - switch_h) / 2);
            let r = switch_h as f32 / 2.0;
            if on {
                fill_grad(&mut bm, (sx, sy, switch_w, switch_h), r, (ACCENT[0], ACCENT[1]), 255);
            } else {
                fill_grad(&mut bm, (sx, sy, switch_w, switch_h), r, ([255, 255, 255], [255, 255, 255]), 40);
            }
            let knob = switch_h - px(4.0);
            let kx = if on { sx + switch_w - px(2.0) - knob } else { sx + px(2.0) };
            let kc = if on { [255, 255, 255] } else { [170, 175, 186] };
            fill_grad(&mut bm, (kx, sy + px(2.0), knob, knob), knob as f32 / 2.0, (kc, kc), 255);
        } else {
            let vw = g.measure(ROW, &row.value).0;
            let colour = if row.value == "›" { if lit { WHITE } else { DIMMER } } else if lit { WHITE } else { DIM };
            g.draw(&mut bm, ROW, &row.value, w - pad - vw, ty, colour);
        }
        y += row_h;
    }
    // A thin scrollbar when not every row fits.
    if view.rows.len() > shown && shown > 0 {
        let track = (w - px(6.0), list_top, px(3.0), list_h);
        fill_grad(&mut bm, track, 1.5 * s, ([255, 255, 255], [255, 255, 255]), 22);
        let thumb_h = (list_h * shown as i32 / view.rows.len() as i32).max(px(12.0));
        let span = (list_h - thumb_h).max(0);
        let thumb_y = list_top + span * first as i32 / (view.rows.len() - shown).max(1) as i32;
        fill_grad(&mut bm, (track.0, thumb_y, track.2, thumb_h), 1.5 * s, (ACCENT[0], ACCENT[1]), 200);
    }
    y += px(8.0);
    bm.fill_round((pad as usize, y as usize, inner as usize, px(1.0).max(1) as usize), 0.0, [255, 255, 255], 26);
    y += px(1.0) + gap;
    if !view.status.is_empty() {
        let dot = px(6.0);
        fill_grad(&mut bm, (pad, y + (small_h - dot) / 2, dot, dot), dot as f32 / 2.0, ([250, 204, 70], [250, 204, 70]), 255);
        g.draw(&mut bm, SMALL, &view.status, pad + px(14.0), y, [250, 204, 70]);
        y += small_h + px(6.0);
    }
    g.draw(&mut bm, SMALL, &view.hint, pad, y, DIMMER);
    Some(bm)
}

/// Draws one rounded pill per core in a `(width, height)` box at `(x, y)`: a faint track and the
/// load filled from the bottom in its colour. Pills are as wide as fit (at least `min_w`), `gap` apart.
fn draw_cores(bm: &mut Bitmap, cores: &[f32], (x, y): (i32, i32), (w, h): (i32, i32), (min_w, gap): (i32, i32)) {
    let n = cores.len() as i32;
    if n == 0 {
        return;
    }
    let bar_w = ((w - gap * (n - 1)) / n).max(min_w).max(1);
    let r = (bar_w as f32 / 2.0).min(4.0);
    for (i, &pct) in cores.iter().enumerate() {
        let bx = x + i as i32 * (bar_w + gap);
        fill_grad(bm, (bx, y, bar_w, h), r, ([255, 255, 255], [255, 255, 255]), 22);
        let filled = bar_height(pct, h);
        if filled > 0 {
            let c = load_colour(pct);
            fill_grad(bm, (bx, y + h - filled, bar_w, filled), r.min(filled as f32 / 2.0), (c, c), 255);
        }
    }
}

/// Sets the layered window's picture and position in one go.
///
/// # Safety
/// `window` is a live layered window of this thread.
/// OdysseyVI 1.1.3B49: a name over another player: the name in white on a small dark pill with the accent
/// along its foot.
pub(crate) fn render_tag(text: &str, frame_h: usize) -> Option<Bitmap> {
    let s = scale(frame_h);
    let px = |v: f32| (v * s).round().max(1.0) as i32;
    let g = Gdi::new(s)?;
    let (tw, th) = g.measure(VALUE, text);
    let (pad_x, pad_y) = (px(9.0), px(3.0));
    let (w, h) = (tw + 2 * pad_x, th + 2 * pad_y + px(2.0));
    let mut bm = Bitmap::new(w as usize, h as usize);
    bm.fill_round((0, 0, w as usize, h as usize), h as f32 / 2.0, CARD, 200);
    fill_grad(&mut bm, (px(6.0), h - px(2.0), w - 2 * px(6.0), px(2.0)), 1.0, (ACCENT[0], ACCENT[1]), 255);
    g.draw(&mut bm, VALUE, text, pad_x, pad_y, WHITE);
    Some(bm)
}

/// OdysseyVI 1.1.3B51: a line of `text` split into lines no wider than `max` (at spaces where it can).
fn wrap(g: &Gdi, font: usize, text: &str, max: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let tried = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if g.measure(font, &tried).0 <= max {
            cur = tried;
            continue;
        }
        if !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        // A word wider than the line on its own is cut where it must be.
        let mut piece = String::new();
        for ch in word.chars() {
            piece.push(ch);
            if g.measure(font, &piece).0 > max && piece.chars().count() > 1 {
                let last = piece.pop().unwrap_or(' ');
                lines.push(std::mem::take(&mut piece));
                piece.push(last);
            }
        }
        cur = piece;
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

/// OdysseyVI 1.1.3B51: the chat: the last lines said (each "Name  text", the name in the accent colour,
/// this player's in amber), and while typing, the line being typed with a caret and the keys.
pub(crate) fn render_chat(lines: &[victory_core::chat::Line], typing: Option<&str>, frame_h: usize) -> Option<Bitmap> {
    if lines.is_empty() && typing.is_none() {
        return None;
    }
    let s = scale(frame_h);
    let px = |v: f32| (v * s).round() as i32;
    let g = Gdi::new(s)?;
    let (pad, w) = (px(12.0), px(460.0));
    let inner = w - 2 * pad;
    let line_h = g.measure(ROW, "Ag").1 + px(3.0);
    let small_h = g.measure(SMALL, "Ag").1;
    // Each said line laid out first: the name, then the text wrapped after it.
    let mut rows: Vec<(Option<(String, [u8; 3])>, String)> = Vec::new();
    for l in lines {
        let (name, colour) = if l.from.is_empty() {
            (String::new(), DIM)
        } else {
            (format!("{}  ", l.from), if l.mine { ACCENT[1] } else { ACCENT[0] })
        };
        let name_w = if name.is_empty() { 0 } else { g.measure(ROW, &name).0 };
        let wrapped = wrap(&g, ROW, &l.text, (inner - name_w).max(px(80.0)));
        for (k, part) in wrapped.into_iter().enumerate() {
            rows.push((if k == 0 && !name.is_empty() { Some((name.clone(), colour)) } else { None }, part));
        }
    }
    // At most 10 rows of what was said (the newest).
    let first = rows.len().saturating_sub(10);
    let rows = &rows[first..];
    let typed = typing.map(|t| wrap(&g, ROW, &format!("Say: {t}_"), inner));
    let typing_h = typed.as_ref().map_or(0, |t| t.len() as i32 * line_h + px(8.0) + small_h + px(4.0));
    let h = pad + rows.len() as i32 * line_h + if typed.is_some() && !rows.is_empty() { px(6.0) } else { 0 } + typing_h + pad;
    let mut bm = Bitmap::new(w as usize, h as usize);
    bm.fill_round((0, 0, w as usize, h as usize), 10.0 * s, CARD, if typing.is_some() { 225 } else { 165 });
    let mut y = pad;
    for (name, text) in rows {
        let mut x = pad;
        if let Some((name, colour)) = name {
            g.draw(&mut bm, ROW, name, x, y, *colour);
            x += g.measure(ROW, name).0;
        } else if !lines.is_empty() {
            // A wrapped line continues under the text, not the name.
            x = pad + px(14.0);
        }
        g.draw(&mut bm, ROW, text, x, y, WHITE);
        y += line_h;
    }
    if let Some(typed) = typed {
        if !rows.is_empty() {
            y += px(6.0);
        }
        fill_grad(&mut bm, (pad, y, inner, px(2.0)), 1.0, (ACCENT[0], ACCENT[1]), 255);
        y += px(8.0);
        for part in &typed {
            g.draw(&mut bm, ROW, part, pad, y, WHITE);
            y += line_h;
        }
        g.draw(&mut bm, SMALL, "Enter sends   Esc cancels", pad, y + px(4.0) - px(2.0), DIMMER);
    }
    Some(bm)
}

/// OdysseyVI 1.1.3B51: how far the radar reaches, in metres, from the middle to its edge.
pub(crate) const RADAR_RANGE: f32 = 300.0;

/// Where a player is drawn on a radar `size` pixels across: (x, y) from its top-left, and whether they're
/// beyond its edge (then they're drawn on the edge).
pub(crate) fn radar_spot(dot: &victory_core::menu::Dot, size: f32) -> (f32, f32, bool) {
    let r = size / 2.0 - size * 0.07;
    let (mut x, mut y) = (dot.right / RADAR_RANGE * r, -dot.ahead / RADAR_RANGE * r);
    let d = (x * x + y * y).sqrt();
    let beyond = d > r;
    if beyond {
        x *= r / d;
        y *= r / d;
    }
    (size / 2.0 + x, size / 2.0 + y, beyond)
}

/// OdysseyVI 1.1.3B51: the radar: a dark disc, this player in the middle pointing up (the way they face),
/// rings at half and full range, and each other player as a dot with their name (pink on foot, amber in a
/// vehicle; on the edge, fainter, when further than its range).
pub(crate) fn render_radar(dots: &[victory_core::menu::Dot], frame_h: usize) -> Option<Bitmap> {
    let s = scale(frame_h);
    let g = Gdi::new(s)?;
    let size = (190.0 * s).round() as usize;
    let label_h = g.measure(SMALL, "Ag").1;
    let mut bm = Bitmap::new(size, size + label_h as usize);
    let c = size as f32 / 2.0;
    bm.fill_round((0, 0, size, size), c, CARD, 175);
    let ring = |bm: &mut Bitmap, r: f32, a: u32| {
        for y in 0..size {
            for x in 0..size {
                let d = ((x as f32 + 0.5 - c).powi(2) + (y as f32 + 0.5 - c).powi(2)).sqrt();
                let cover = (1.0 - (d - r).abs()).clamp(0.0, 1.0);
                if cover > 0.0 {
                    bm.over(x, y, WHITE, (cover * a as f32) as u32);
                }
            }
        }
    };
    let edge = c - size as f32 * 0.07;
    ring(&mut bm, edge, 60);
    ring(&mut bm, edge / 2.0, 35);
    // This player: a small arrow pointing up.
    let arrow = 7.0 * s;
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            // Inside a triangle with its tip `arrow` above the middle and its base `arrow` / 1.5 below.
            let t = (dy + arrow) / (arrow * 1.66);
            if (0.0..=1.0).contains(&t) && dx.abs() <= t * arrow * 0.8 {
                bm.over(x, y, WHITE, 235);
            }
        }
    }
    let dot_r = (4.5 * s).max(3.0);
    for dot in dots {
        let (x, y, beyond) = radar_spot(dot, size as f32);
        let colour = if dot.driving { ACCENT[1] } else { ACCENT[0] };
        if dot.marker {
            // 1.1.3B55: a ping or waypoint: a white diamond.
            let r = dot_r * 1.3;
            for py in (y - r) as i32..=(y + r) as i32 {
                for px in (x - r) as i32..=(x + r) as i32 {
                    let d = (px as f32 + 0.5 - x).abs() + (py as f32 + 0.5 - y).abs();
                    let cover = (r - d + 0.5).clamp(0.0, 1.0);
                    if cover > 0.0 && px >= 0 && py >= 0 {
                        bm.over(px as usize, py as usize, WHITE, (cover * if beyond { 160.0 } else { 255.0 }) as u32);
                    }
                }
            }
        } else {
            let d = (dot_r * 2.0).round() as usize;
            let (x0, y0) = ((x - dot_r).max(0.0) as usize, (y - dot_r).max(0.0) as usize);
            bm.fill_round((x0, y0, d, d), dot_r, colour, if beyond { 150 } else { 255 });
        }
        let (tw, _) = g.measure(SMALL, &dot.label);
        let lx = (x as i32 - tw / 2).clamp(0, (size as i32 - tw).max(0));
        let ly = (y + dot_r) as i32 + 1;
        g.draw(&mut bm, SMALL, &dot.label, lx, ly, if beyond { DIM } else { WHITE });
    }
    Some(bm)
}

/// OdysseyVI 1.1.3B59: the scoreboard (PageUp held): the server and its count, then each player's number,
/// name and delay, this player's in amber.
pub(crate) fn render_board(title: &str, rows: &[victory_core::menu::BoardRow], frame_h: usize) -> Option<Bitmap> {
    let s = scale(frame_h);
    let px = |v: f32| (v * s).round() as i32;
    let g = Gdi::new(s)?;
    let (pad, w) = (px(16.0), px(420.0));
    let line_h = g.measure(ROW, "Ag").1 + px(6.0);
    let head_h = g.measure(VALUE, "Ag").1 + px(10.0);
    let shown = rows.len().min(32);
    let h = pad + head_h + px(4.0) + shown as i32 * line_h + pad;
    let mut bm = Bitmap::new(w as usize, h as usize);
    bm.fill_round((0, 0, w as usize, h as usize), 12.0 * s, CARD, 215);
    let count = format!("{} playing", rows.len());
    g.draw(&mut bm, VALUE, title, pad, pad, WHITE);
    let (cw, _) = g.measure(SMALL, &count);
    g.draw(&mut bm, SMALL, &count, w - pad - cw, pad + px(4.0), DIM);
    let rule_y = (pad + head_h) as usize;
    bm.fill_round((pad as usize, rule_y, (w - 2 * pad) as usize, px(1.0).max(1) as usize), 0.0, WHITE, 40);
    let mut y = pad + head_h + px(6.0);
    for r in rows.iter().take(shown) {
        let colour = if r.me { ACCENT[1] } else { WHITE };
        let id = format!("{}", r.id);
        g.draw(&mut bm, ROW, &id, pad, y, DIM);
        let name: String = r.name.chars().take(24).collect();
        g.draw(&mut bm, ROW, &name, pad + px(44.0), y, colour);
        let ping = r.ping.map_or("-".to_string(), |p| format!("{p} ms"));
        let (pw, _) = g.measure(ROW, &ping);
        let ping_colour = match r.ping {
            Some(p) if p > 150 => [242, 84, 91],
            Some(p) if p > 80 => ACCENT[1],
            Some(_) => [60, 207, 145],
            None => DIM,
        };
        g.draw(&mut bm, ROW, &ping, w - pad - pw, y, ping_colour);
        y += line_h;
    }
    Some(bm)
}

/// The chat keys (1.1.3B51): while the chat's typing line is open, every key goes to it and none to the
/// game (or anything else); T opens it while the game is in front and chat is on. A low-level keyboard
/// hook on the overlay's thread, which runs its message loop.
mod chat_keys {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ToUnicode, VK_BACK, VK_CAPITAL, VK_ESCAPE, VK_LSHIFT, VK_RETURN, VK_RSHIFT, VK_SHIFT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CallNextHookEx, HC_ACTION, KBDLLHOOKSTRUCT, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP};

    /// Keys pressed while typing whose release must be kept from the game too.
    static HELD: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    static SHIFT: AtomicBool = AtomicBool::new(false);
    const VK_T: u32 = 0x54;

    /// What a key does while typing, as decided from its code (for the tests).
    #[derive(Debug, PartialEq)]
    pub(crate) enum Key {
        Send,
        Cancel,
        Back,
        Letter,
    }

    pub(crate) fn key_of(vk: u32) -> Key {
        match vk {
            v if v == u32::from(VK_RETURN) => Key::Send,
            v if v == u32::from(VK_ESCAPE) => Key::Cancel,
            v if v == u32::from(VK_BACK) => Key::Back,
            _ => Key::Letter,
        }
    }

    fn is_shift(vk: u32) -> bool {
        [VK_SHIFT, VK_LSHIFT, VK_RSHIFT].iter().any(|s| u32::from(*s) == vk)
    }

    /// The hook. SAFETY of its callers: Windows, with a KBDLLHOOKSTRUCT for HC_ACTION.
    pub(crate) unsafe extern "system" fn hook(code: i32, wparam: usize, lparam: isize) -> isize {
        // SAFETY: the next hook in the chain, as every hook must call when it doesn't take the key.
        let pass = || unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        if code != HC_ACTION as i32 || lparam == 0 {
            return pass();
        }
        // SAFETY: for HC_ACTION, lparam points at the key's KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let down = wparam == WM_KEYDOWN as usize || wparam == WM_SYSKEYDOWN as usize;
        let up = wparam == WM_KEYUP as usize || wparam == WM_SYSKEYUP as usize;
        let vk = k.vkCode;
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if up && let Some(at) = held.iter().position(|h| *h == vk) {
            held.swap_remove(at);
            if is_shift(vk) {
                SHIFT.store(false, Ordering::Relaxed);
            }
            return 1;
        }
        // 1.1.3B53: the trainer menu's search line takes the keys the same way, before the chat.
        let search = victory_core::menu::search_is_typing();
        if !search && !victory_core::chat::is_typing() {
            // T opens the typing line: only in the game, in a room, with no Alt or Ctrl.
            if down && vk == VK_T && victory_core::chat::enabled() && super::ours_in_front() && wparam == WM_KEYDOWN as usize {
                // SAFETY: a plain query.
                let ctrl = unsafe { GetKeyState(0x11) } < 0;
                if !ctrl && victory_core::chat::open() {
                    held.push(vk);
                    return 1;
                }
            }
            return pass();
        }
        // Typing: every key is ours, but only while the game is in front (never anyone else's keys).
        if !super::ours_in_front() {
            if search {
                victory_core::menu::search_cancel();
            } else {
                victory_core::chat::close();
            }
            return pass();
        }
        if down {
            if !held.contains(&vk) {
                held.push(vk);
            }
            if is_shift(vk) {
                SHIFT.store(true, Ordering::Relaxed);
                return 1;
            }
            match key_of(vk) {
                Key::Send if search => victory_core::menu::search_submit(),
                Key::Cancel if search => victory_core::menu::search_cancel(),
                Key::Back if search => victory_core::menu::search_back(),
                Key::Send => {
                    victory_core::chat::submit();
                }
                Key::Cancel => victory_core::chat::close(),
                Key::Back => victory_core::chat::backspace(),
                Key::Letter => {
                    let mut state = [0u8; 256];
                    if SHIFT.load(Ordering::Relaxed) {
                        state[usize::from(VK_SHIFT)] = 0x80;
                    }
                    // SAFETY: a plain query.
                    if unsafe { GetKeyState(i32::from(VK_CAPITAL)) } & 1 != 0 {
                        state[usize::from(VK_CAPITAL)] = 0x01;
                    }
                    let mut out = [0u16; 8];
                    // SAFETY: the key, a 256-byte state and an 8-wide buffer; flag 4 leaves the keyboard's
                    // own state (dead keys) as it was.
                    let n = unsafe { ToUnicode(vk, k.scanCode, state.as_ptr(), out.as_mut_ptr(), out.len() as i32, 4) };
                    if n > 0 {
                        for ch in char::decode_utf16(out[..n as usize].iter().copied()).flatten() {
                            if search {
                                victory_core::menu::search_type(ch);
                            } else {
                                victory_core::chat::type_char(ch);
                            }
                        }
                    }
                }
            }
        }
        1
    }
}

/// Where a name's window goes: its bottom middle at the spot on the game's picture (`x`, `y` from 0 to 1),
/// or None when that's off the picture.
pub(crate) fn tag_spot(origin: (i32, i32), client: (i32, i32), (x, y): (f32, f32), (w, h): (usize, usize)) -> Option<(i32, i32)> {
    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return None;
    }
    let cx = origin.0 + (x * client.0 as f32).round() as i32;
    let cy = origin.1 + (y * client.1 as f32).round() as i32;
    Some((cx - w as i32 / 2, cy - h as i32))
}

unsafe fn present(window: HWND, bm: &Bitmap, at: POINT) {
    // SAFETY: a 32-bit top-down DIB the size of the bitmap, filled with its premultiplied pixels
    // as BGRA, handed to UpdateLayeredWindow, then freed.
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bm.w as i32,
                biHeight: -(bm.h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 }],
        };
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !dib.is_null() && !bits.is_null() {
            let dst = std::slice::from_raw_parts_mut(bits.cast::<u8>(), bm.px.len());
            for (d, s) in dst.chunks_exact_mut(4).zip(bm.px.chunks_exact(4)) {
                d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
            }
            let old = SelectObject(dc, dib);
            let size = SIZE { cx: bm.w as i32, cy: bm.h as i32 };
            let from = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(window, screen, &at, &size, dc, &from, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(dib);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    // SAFETY: the standard handlers; the picture is set by `present`, not by painting.
    unsafe {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as isize,
            WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn run(game: HWND, adapter: Option<IDXGIAdapter3>) {
    let gpu_name = adapter
        .as_ref()
        // SAFETY: a plain query.
        .and_then(|a| unsafe { a.GetDesc().ok() })
        .map(|d| String::from_utf16_lossy(&d.Description).trim_end_matches('\0').trim().to_string())
        .unwrap_or_else(|| "GPU".into());
    let names = (cpu_name(), gpu_name.clone());
    let class = wide("NeptuneOverlay");
    // SAFETY: window class and window made and used on this thread only.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            10,
            10,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if window.is_null() {
            tracing::warn!("overlay window not created");
            return;
        }
        tracing::info!(gpu = %gpu_name, "overlay on (VICTORY_OVERLAY=0 turns it off)");
        // OdysseyVI 1.1.3B25: the in-game menu's window, beside the panel's.
        let menu_class = wide("OdysseyMenu");
        let menu_wc = WNDCLASSW { lpszClassName: menu_class.as_ptr(), ..wc };
        RegisterClassW(&menu_wc);
        let menu_window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            menu_class.as_ptr(),
            menu_class.as_ptr(),
            WS_POPUP,
            0,
            0,
            10,
            10,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        let mut menu_seen = (u64::MAX, false);
        let menu_refresh = |seen: &mut (u64, bool)| {
            if menu_window.is_null() {
                return;
            }
            let (changes, view) = victory_core::menu::current();
            let mut client = std::mem::zeroed::<RECT>();
            let mut origin = POINT { x: 0, y: 0 };
            let up = view.is_some()
                && IsWindow(game) != 0
                && IsIconic(game) == 0
                && ours_in_front()
                && GetClientRect(game, &mut client) != 0
                && ClientToScreen(game, &mut origin) != 0;
            if (changes, up) == *seen {
                return;
            }
            *seen = (changes, up);
            let Some(bm) = view.filter(|_| up).and_then(|v| render_menu(&v, client.bottom.max(1) as usize)) else {
                ShowWindow(menu_window, SW_HIDE);
                return;
            };
            // At the right of the game's picture, a little down from the top.
            let m = margin(client.bottom.max(1) as usize) as i32;
            let at = POINT { x: origin.x + client.right - bm.w as i32 - m, y: origin.y + m * 3 };
            present(menu_window, &bm, at);
            SetWindowPos(menu_window, HWND_TOPMOST, at.x, at.y, bm.w as i32, bm.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        };
        // OdysseyVI 1.1.3B51: the chat's and the radar's windows, and the chat's keys.
        let make_card = || {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                menu_class.as_ptr(),
                menu_class.as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            )
        };
        let chat_window = make_card();
        let radar_window = make_card();
        // OdysseyVI 1.1.3B59: the scoreboard's window (while PageUp is held).
        let board_window = make_card();
        let chat_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(chat_keys::hook), instance, 0);
        if chat_hook.is_null() {
            tracing::warn!("overlay: the chat's keyboard hook wasn't set; chat can't be typed");
        }
        // What the chat window last showed: (changes, lines shown, typing, up).
        let mut chat_seen = (u64::MAX, usize::MAX, false, false);
        let chat_refresh = |seen: &mut (u64, usize, bool, bool)| {
            if chat_window.is_null() {
                return;
            }
            let (lines, typing) = victory_core::chat::view(10);
            let mut client = std::mem::zeroed::<RECT>();
            let mut origin = POINT { x: 0, y: 0 };
            let up = (!lines.is_empty() || typing.is_some())
                && IsWindow(game) != 0
                && IsIconic(game) == 0
                && ours_in_front()
                && GetClientRect(game, &mut client) != 0
                && ClientToScreen(game, &mut origin) != 0;
            let now = (victory_core::chat::changes(), lines.len(), typing.is_some(), up);
            if now == *seen {
                return;
            }
            *seen = now;
            let frame_h = client.bottom.max(1) as usize;
            let Some(bm) = up.then(|| render_chat(&lines, typing.as_deref(), frame_h)).flatten() else {
                ShowWindow(chat_window, SW_HIDE);
                return;
            };
            // At the left, its foot a little above the middle of the picture.
            let m = margin(frame_h) as i32;
            let at = POINT { x: origin.x + m * 2, y: origin.y + (client.bottom as f32 * 0.62) as i32 - bm.h as i32 };
            present(chat_window, &bm, at);
            SetWindowPos(chat_window, HWND_TOPMOST, at.x, at.y, bm.w as i32, bm.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        };
        let radar_refresh = || {
            if radar_window.is_null() {
                return;
            }
            let dots = victory_core::menu::radar();
            let mut client = std::mem::zeroed::<RECT>();
            let mut origin = POINT { x: 0, y: 0 };
            let up = dots.is_some()
                && IsWindow(game) != 0
                && IsIconic(game) == 0
                && ours_in_front()
                && GetClientRect(game, &mut client) != 0
                && ClientToScreen(game, &mut origin) != 0;
            let frame_h = client.bottom.max(1) as usize;
            let Some(bm) = up.then(|| render_radar(dots.as_deref().unwrap_or(&[]), frame_h)).flatten() else {
                ShowWindow(radar_window, SW_HIDE);
                return;
            };
            // At the bottom right of the picture.
            let m = margin(frame_h) as i32;
            let at = POINT { x: origin.x + client.right - bm.w as i32 - m * 3, y: origin.y + client.bottom - bm.h as i32 - m * 6 };
            present(radar_window, &bm, at);
            SetWindowPos(radar_window, HWND_TOPMOST, at.x, at.y, bm.w as i32, bm.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        };
        // What the scoreboard last showed (nothing: hidden).
        let mut board_seen: Option<(String, Vec<victory_core::menu::BoardRow>, i32)> = None;
        let board_refresh = |seen: &mut Option<(String, Vec<victory_core::menu::BoardRow>, i32)>| {
            if board_window.is_null() {
                return;
            }
            const VK_PRIOR: i32 = 0x21;
            let held = GetAsyncKeyState(VK_PRIOR) as u16 & 0x8000 != 0;
            let mut client = std::mem::zeroed::<RECT>();
            let mut origin = POINT { x: 0, y: 0 };
            let board = victory_core::menu::board();
            let up = held
                && board.is_some()
                && IsWindow(game) != 0
                && IsIconic(game) == 0
                && ours_in_front()
                && GetClientRect(game, &mut client) != 0
                && ClientToScreen(game, &mut origin) != 0;
            let Some((title, rows)) = board.filter(|_| up) else {
                if seen.take().is_some() {
                    ShowWindow(board_window, SW_HIDE);
                }
                return;
            };
            let now = Some((title.clone(), rows.clone(), client.bottom));
            if now == *seen {
                return;
            }
            *seen = now;
            let frame_h = client.bottom.max(1) as usize;
            let Some(bm) = render_board(&title, &rows, frame_h) else {
                ShowWindow(board_window, SW_HIDE);
                return;
            };
            // Across the top middle of the picture.
            let m = margin(frame_h) as i32;
            let at = POINT { x: origin.x + (client.right - bm.w as i32) / 2, y: origin.y + m * 6 };
            present(board_window, &bm, at);
            SetWindowPos(board_window, HWND_TOPMOST, at.x, at.y, bm.w as i32, bm.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        };
        let mut radar_tick = 0u32;
        // OdysseyVI 1.1.3B49: a small window for each name over another player, made when first needed;
        // each remembers its name and size so it's only drawn again when they change.
        let mut tag_windows: Vec<(HWND, String, usize, (usize, usize))> = Vec::new();
        let tags_refresh = |windows: &mut Vec<(HWND, String, usize, (usize, usize))>| {
            let tags = victory_core::menu::tags();
            let mut client = std::mem::zeroed::<RECT>();
            let mut origin = POINT { x: 0, y: 0 };
            let up = !tags.is_empty()
                && IsWindow(game) != 0
                && IsIconic(game) == 0
                && IsWindowVisible(game) != 0
                && ours_in_front()
                && GetClientRect(game, &mut client) != 0
                && ClientToScreen(game, &mut origin) != 0;
            let frame_h = client.bottom.max(1) as usize;
            let mut used = 0;
            if up {
                for tag in tags.iter().take(MAX_TAGS) {
                    if used == windows.len() {
                        let made = CreateWindowExW(
                            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                            menu_class.as_ptr(),
                            menu_class.as_ptr(),
                            WS_POPUP,
                            0,
                            0,
                            10,
                            10,
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                            instance,
                            std::ptr::null(),
                        );
                        if made.is_null() {
                            break;
                        }
                        windows.push((made, String::new(), 0, (0, 0)));
                    }
                    let slot = &mut windows[used];
                    let size = if slot.1 == tag.text && slot.2 == frame_h { Some(slot.3) } else { None };
                    let size = match size {
                        Some(size) => size,
                        None => match render_tag(&tag.text, frame_h) {
                            Some(bm) => {
                                present(slot.0, &bm, POINT { x: -10_000, y: -10_000 });
                                *slot = (slot.0, tag.text.clone(), frame_h, (bm.w, bm.h));
                                (bm.w, bm.h)
                            }
                            None => continue,
                        },
                    };
                    let Some((x, y)) = tag_spot((origin.x, origin.y), (client.right, client.bottom), (tag.x, tag.y), size) else {
                        continue;
                    };
                    SetWindowPos(slot.0, HWND_TOPMOST, x, y, size.0 as i32, size.1 as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    used += 1;
                }
            }
            for slot in windows.iter().skip(used) {
                ShowWindow(slot.0, SW_HIDE);
            }
        };
        let mut cpu = Cpu(0, 0);
        cpu.percent();
        let mut gpu = Gpu3d::new();
        let mut cores = CpuMeter::default();
        cores.sample();
        let (mut f10, mut f12) = (false, false);
        SetTimer(window, REFRESH, 500, None);
        SetTimer(window, KEYS, 40, None);
        SetTimer(window, TAGS, 33, None);
        let refresh = |cpu: &mut Cpu, cores: &mut CpuMeter, gpu: &mut Option<Gpu3d>| {
            let stats = sample(cpu, cores, gpu.as_mut(), adapter.as_ref(), &names);
            *STATS.lock().unwrap_or_else(|e| e.into_inner()) = Some(stats.clone());
            // (local) The panel's figures in the log every 5 s, so they can be read without the screen.
            static TICKS: AtomicU64 = AtomicU64::new(0);
            if TICKS.fetch_add(1, Ordering::Relaxed) % 10 == 0 {
                let s = &stats;
                tracing::info!(
                    "overlay: {:.1} fps {:.1} ms, cpu {:.0}%, gpu {}, ram {:.1}/{:.1} GB (process {:.1}), vram {}, {:.0} draws, 30 s {}, threads: {}",
                    s.fps, s.ms, s.cpu,
                    s.gpu.map_or("?".into(), |g| format!("{g:.0}%")),
                    s.ram.1, s.ram.2, s.ram.0,
                    s.vram.map_or("?".into(), |(u, b)| format!("{u:.1}/{b:.1} GB")),
                    s.draws,
                    s.half_minute.map_or("...".into(), |(h, l, m)| format!("high {h:.1} low {l:.1} avg {m:.1}")),
                    pools::threads_summary(&s.pools, s.making, &s.cores),
                );
            }
            let mut client = std::mem::zeroed::<RECT>();
            let mut origin = POINT { x: 0, y: 0 };
            let show = VISIBLE.load(Ordering::Relaxed)
                && IsWindow(game) != 0
                && IsIconic(game) == 0
                && IsWindowVisible(game) != 0
                && ours_in_front()
                && GetClientRect(game, &mut client) != 0
                && ClientToScreen(game, &mut origin) != 0;
            let Some(bm) = show.then(|| render(&stats, client.bottom.max(1) as usize)).flatten() else {
                ShowWindow(window, SW_HIDE);
                return;
            };
            let m = margin(client.bottom.max(1) as usize) as i32;
            let at = POINT { x: origin.x + m, y: origin.y + m };
            present(window, &bm, at);
            SetWindowPos(window, HWND_TOPMOST, at.x, at.y, bm.w as i32, bm.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        };
        refresh(&mut cpu, &mut cores, &mut gpu);
        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_TIMER && msg.hwnd == window {
                if msg.wParam == REFRESH {
                    if dev_overlay_enabled() {
                        auto_show(crate::pipeline::making());
                    }
                    refresh(&mut cpu, &mut cores, &mut gpu);
                } else if msg.wParam == TAGS {
                    tags_refresh(&mut tag_windows);
                    // The radar ten times a second.
                    radar_tick = radar_tick.wrapping_add(1);
                    // 1.1.3B59: the scoreboard as often as the timer runs (so PageUp shows it at once).
                    board_refresh(&mut board_seen);
                    if radar_tick % 3 == 0 {
                        radar_refresh();
                    }
                } else {
                    chat_refresh(&mut chat_seen);
                    menu_refresh(&mut menu_seen);
                    // Edge-triggered: acts on the press, not the hold.
                    let down = |vk| GetAsyncKeyState(vk) < 0;
                    let (d10, d12) = (down(VK_F10), down(VK_F12));
                    let front = ours_in_front();
                    if front && d10 && !f10 && dev_overlay_enabled() {
                        VISIBLE.fetch_xor(true, Ordering::Relaxed);
                        F10_USED.store(true, Ordering::Relaxed);
                        refresh(&mut cpu, &mut cores, &mut gpu);
                    }
                    if front && d12 && !f12 {
                        crate::screenshot::request();
                    }
                    (f10, f12) = (d10, d12);
                }
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_card_has_room_for_every_row() {
        let view = victory_core::menu::View {
            title: "Trainer".into(),
            rows: vec![victory_core::menu::Row { label: "God mode".into(), value: "On".into() }; 5],
            selected: 1,
            status: "done".into(),
            hint: "keys".into(),
        };
        let Some(bm) = render_menu(&view, 1080) else { return };
        assert!(bm.w > 0 && bm.h > 5 * 20, "{}x{}", bm.w, bm.h);
        // A long page scrolls: no taller than ten rows, whichever is selected.
        let long = victory_core::menu::View {
            rows: vec![victory_core::menu::Row { label: "Vehicle".into(), value: "Spawn".into() }; 40],
            selected: 33,
            ..view.clone()
        };
        let ten = victory_core::menu::View { rows: long.rows[..10].to_vec(), selected: 0, ..view.clone() };
        let (Some(a), Some(b)) = (render_menu(&long, 1080), render_menu(&ten, 1080)) else { return };
        assert_eq!(a.h, b.h);
    }

    #[test]
    fn the_radar_puts_players_round_the_middle_and_far_ones_on_the_edge() {
        let dot = |right: f32, ahead: f32| victory_core::menu::Dot { label: String::new(), right, ahead, driving: false, marker: false };
        let (x, y, beyond) = radar_spot(&dot(0.0, 0.0), 200.0);
        assert_eq!((x, y, beyond), (100.0, 100.0, false));
        // Ahead is up, right is right.
        let (x, y, _) = radar_spot(&dot(0.0, RADAR_RANGE / 2.0), 200.0);
        assert!((x - 100.0).abs() < 1e-3 && y < 100.0);
        let (x, _, _) = radar_spot(&dot(RADAR_RANGE / 2.0, 0.0), 200.0);
        assert!(x > 100.0);
        let (x, y, beyond) = radar_spot(&dot(0.0, -RADAR_RANGE * 5.0), 200.0);
        assert!(beyond && (x - 100.0).abs() < 1e-3 && (y - (200.0 - 14.0)).abs() < 1e-3);
    }

    #[test]
    fn chat_keys_send_cancel_and_delete() {
        use chat_keys::{Key, key_of};
        assert_eq!(key_of(0x0D), Key::Send);
        assert_eq!(key_of(0x1B), Key::Cancel);
        assert_eq!(key_of(0x08), Key::Back);
        assert_eq!(key_of(0x41), Key::Letter);
    }

    #[test]
    fn a_name_sits_over_its_spot_and_goes_off_the_picture() {
        // A 100 x 40 name at the middle of a 1920 x 1080 picture whose corner is at (10, 20).
        assert_eq!(tag_spot((10, 20), (1920, 1080), (0.5, 0.5), (100, 40)), Some((10 + 960 - 50, 20 + 540 - 40)));
        assert_eq!(tag_spot((0, 0), (1920, 1080), (1.2, 0.5), (100, 40)), None);
        assert_eq!(tag_spot((0, 0), (1920, 1080), (0.5, -0.1), (100, 40)), None);
    }

    #[test]
    fn bar_height_is_proportional_with_a_one_pixel_floor() {
        assert_eq!(bar_height(0.0, 18), 0);
        assert_eq!(bar_height(0.4, 18), 1);
        assert_eq!(bar_height(50.0, 18), 9);
        assert_eq!(bar_height(100.0, 18), 18);
        assert_eq!(bar_height(250.0, 18), 18);
        assert_eq!(bar_height(50.0, 0), 0);
    }

    #[test]
    fn bars_are_coloured_by_load() {
        assert_eq!(load_colour(10.0), [96, 220, 130]);
        assert_eq!(load_colour(60.0), [250, 204, 70]);
        assert_eq!(load_colour(95.0), [255, 98, 88]);
    }

    #[test]
    fn cores_row_sits_under_cpu_and_threads_rows_follow() {
        let stats = Stats { cores: vec![10.0; 24], ..Stats::default() };
        let figures = vec![("CPU", "5%".to_owned()), ("GPU", "n/a".to_owned())];
        let items = body_items(&stats, figures);
        assert!(matches!(items[0], Item::Row("CPU", _)));
        assert!(matches!(items[1], Item::Cores));
        assert!(matches!(items[2], Item::Row("GPU", _)));
        assert!(matches!(items[3], Item::Header("Threads")));
        assert_eq!(items.len(), 4 + pools::POOLS.len());
    }

    #[test]
    fn no_core_sample_means_no_bars_row() {
        let items = body_items(&Stats::default(), vec![("CPU", "5%".to_owned())]);
        assert!(!items.iter().any(|i| matches!(i, Item::Cores)));
    }

    #[test]
    fn draw_cores_fills_from_the_bottom() {
        let mut bm = Bitmap::new(20, 10);
        draw_cores(&mut bm, &[100.0, 0.0], (0, 0), (20, 10), (3, 2));
        let alpha = |x: usize, y: usize| bm.px[(y * bm.w + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 255);
        assert_eq!(alpha(0, 9), 255);
        // The second bar is only a faint track.
        let second = alpha(9 + 2, 9);
        assert!(second > 0 && second < 100, "{second}");
    }

    #[test]
    fn with_utf16_matches_encode_utf16_for_stack_and_heap_paths() {
        let cases = [
            String::new(),
            "60 FPS".to_owned(),
            "12.3 GB  \u{b7}  24.0 / 32 GB".to_owned(),
            "x".repeat(128),
            "x".repeat(129),
            format!("{}🚀{}", "a".repeat(127), "b".repeat(10)),
        ];
        for text in &cases {
            let expected: Vec<u16> = text.encode_utf16().collect();
            let got = with_utf16(text, |wide| wide.to_vec());
            assert_eq!(got, expected, "mismatch for len {}", text.len());
        }
    }
}
