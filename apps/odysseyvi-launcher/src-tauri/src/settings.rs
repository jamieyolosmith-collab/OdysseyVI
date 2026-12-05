//! OdysseyVI launcher v3 profile (`%LOCALAPPDATA%\OdysseyVI\launcher.json`) and
//! environment builder for the OdysseyVI engine.
//!
//! Settings are split cleanly into:
//! - **Live settings** (Controls, Mouse Sensitivity/Invert Y, In-Game Hotkey,
//!   Launcher Audio): take effect immediately while the game runs.
//! - **Restart-required settings** (Graphics Mode, Resolution, Render Scale,
//!   DLSS, Texture Sharpness, Reflections, Engine Performance/Memory tuning):
//!   applied on launch; changing them while playing prompts to Save & Restart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/engine_switches.rs"));

/// The console model the title sees (`vertex-axx.exe run --console`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Console {
    #[default]
    SeriesX,
    SeriesS,
}

impl Console {
    pub fn arg(self) -> &'static str {
        match self {
            Console::SeriesX => "series-x",
            Console::SeriesS => "series-s",
        }
    }
}

/// Top-level Graphics / Performance mode backed by measured Vertex-AXX runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    #[serde(alias = "low")]
    Performance,
    #[default]
    Balanced,
    #[serde(alias = "high")]
    HighQuality,
    /// High Quality's settings at 3840x2160 rendered at full size (DLAA).
    #[serde(rename = "native-4k")]
    Native4k,
}

impl Preset {
    pub fn required_console(self) -> Option<Console> {
        match self {
            Self::Performance => Some(Console::SeriesS),
            Self::Balanced => None,
            Self::HighQuality | Self::Native4k => Some(Console::SeriesX),
        }
    }
}

/// NVIDIA DLSS Super Resolution mode (intercepts the game's FidelityFX upscale).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DlssMode {
    Off,
    #[default]
    Quality,
    Balanced,
    Performance,
    Dlaa,
}

impl DlssMode {
    pub fn ffx_scale(self) -> Option<&'static str> {
        match self {
            DlssMode::Off => None,
            DlssMode::Quality => Some("0.6667"),
            DlssMode::Balanced => Some("0.58"),
            DlssMode::Performance => Some("0.5"),
            DlssMode::Dlaa => Some("1.0"),
        }
    }

    pub fn default_lod_bias(self) -> Option<&'static str> {
        match self {
            DlssMode::Off => None,
            DlssMode::Quality => Some("-0.58"),
            DlssMode::Balanced => Some("-0.79"),
            DlssMode::Performance => Some("-1.0"),
            DlssMode::Dlaa => Some("0"),
        }
    }
}

/// NVIDIA DLSS Frame Generation multiplier (`VICTORY_DLSS_FG`).
/// RTX 40-series supports up to 2x; RTX 50-series (Blackwell) supports up to 6x
/// via Streamline 2.14+.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DlssFgMode {
    #[default]
    Off,
    X2,
    X3,
    X4,
    X6,
}

impl DlssFgMode {
    pub fn multiplier(self) -> Option<&'static str> {
        match self {
            DlssFgMode::Off => None,
            DlssFgMode::X2 => Some("2"),
            DlssFgMode::X3 => Some("3"),
            DlssFgMode::X4 => Some("4"),
            DlssFgMode::X6 => Some("6"),
        }
    }
}

/// Legacy compatibility enum kept for CLI/best.json parsing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Work {
    Cpu,
    #[default]
    Balanced,
    Gpu,
}

impl Work {
    pub fn arg(self) -> &'static str {
        match self {
            Work::Cpu => "cpu",
            Work::Balanced => "balanced",
            Work::Gpu => "gpu",
        }
    }
}

/// Lossless Scaling profile fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lossless {
    pub start_with_game: bool,
    pub multiplier: u32,
    pub flow_scale: u32,
    pub auto_scale: bool,
    pub auto_scale_delay: u32,
    pub max_frame_latency: u32,
    pub draw_fps: bool,
}

impl Default for Lossless {
    fn default() -> Self {
        Lossless {
            start_with_game: false,
            multiplier: 2,
            flow_scale: 75,
            auto_scale: true,
            auto_scale_delay: 10,
            max_frame_latency: 1,
            draw_fps: true,
        }
    }
}

impl Lossless {
    pub fn clamped(&self) -> Lossless {
        Lossless {
            multiplier: self.multiplier.clamp(2, 8),
            flow_scale: self.flow_scale.clamp(25, 100),
            auto_scale_delay: self.auto_scale_delay.min(120),
            max_frame_latency: self.max_frame_latency.clamp(1, 3),
            ..self.clone()
        }
    }
}

pub const PROFILE_VERSION: u32 = 10;

fn old_version() -> u32 {
    1
}

/// Valid output resolutions supported by the title's resolution patch (`VICTORY_OUTPUT`).
pub const OUTPUT_RESOLUTIONS: &[&str] = &[
    "1280x720",
    "1664x936",
    "1920x1080",
    "2560x1440",
    "3840x2160",
];

/// Everything the launcher remembers (`%LOCALAPPDATA%\OdysseyVI\launcher.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    #[serde(default = "old_version")]
    pub version: u32,
    pub victory_exe: String,
    pub game_exe: String,
    pub console: Console,
    /// Active graphics mode (Performance / Balanced / HighQuality).
    pub preset: Preset,
    /// Output resolution patched into the title (`VICTORY_OUTPUT`).
    pub output_resolution: String,
    /// Launch fullscreen (`VICTORY_FULLSCREEN=1`) vs windowed.
    pub fullscreen: bool,
    /// Optional client window resize when windowed (`"WxH"`).
    pub window_size: String,
    /// Show the built-in performance overlay (`VICTORY_PANEL=1`).
    pub perf_panel: bool,
    /// NVIDIA DLSS Super Resolution mode.
    pub dlss: DlssMode,
    /// NVIDIA DLSS Frame Generation multiplier (`Off`, `2x`, `3x`, `4x`, `6x`).
    pub dlss_fg: DlssFgMode,
    /// Internal render scale for the title's own upscaler (`VICTORY_RENDER_SCALE`, 0.5..=1.0),
    /// used when DLSS is off or no DLSS plugin is installed.
    pub render_scale: Option<f32>,
    /// Optional explicit texture LOD bias (`VICTORY_LOD_BIAS`, e.g. `-0.58`).
    pub lod_bias: Option<f32>,
    /// Native GTA V-style keyboard & mouse controls (`native-keys.txt`).
    pub native_controls: bool,
    /// In-game Scaleform prompt icons (`"auto"` follows active KB/M vs gamepad, `"keys"`, `"gamepad"`).
    pub prompt_glyphs: String,
    /// Legacy miss-only ray-traced reflection passes (`VICTORY_BVH_MISS` + resolve).
    pub reflections: bool,
    /// Experimental real BVH ray-tracing structure builder (`VICTORY_BVH_BUILDER=1`,
    /// `VICTORY_RT_RESOLVE=1`, `VICTORY_ACTIVATE_RAYS=1`, forced misses OFF).
    pub bvh_ray_tracing: bool,
    /// Safety switch while testing `bvh_ray_tracing`: keeps builder stores on GPU
    /// without copying back into title RAM (`VICTORY_BVH_QUARANTINE=1`).
    pub bvh_quarantine: bool,

    // --- Measured Texture Streaming & CPU/GPU Bottleneck Settings ---
    /// Share of DXGI VRAM budget available to textures (`VICTORY_TEXTURE_ROOM_PERCENT`, 50..97).
    pub texture_room_percent: u32,
    /// Cap on idle 64 MiB texture pool blocks (`VICTORY_TEXTURE_POOL_SPARES`, 2..64).
    pub texture_pool_spares: u32,
    /// Partial-mip recheck cadence in frames (`VICTORY_TEXTURE_PARTIAL_FRAMES`, 1..60).
    pub texture_partial_frames: u32,
    /// Per-frame texture staging budget in ms (`VICTORY_TEXTURE_STAGE_MS`, 4..40).
    pub texture_stage_ms: u32,
    /// OdysseyVI: keep textures' full-detail levels on disk so they are sharp
    /// at once when streamed in again, this run or a later one
    /// (`VICTORY_TEXTURE_STORE=<folder>`).
    pub texture_cache: bool,
    /// The cache's folder; empty for `D:\OdysseyCache\textures` when there is
    /// a D: drive, else `%LOCALAPPDATA%\OdysseyVI\texture-cache`.
    pub texture_cache_dir: String,
    /// The cache's size limit in GB (`VICTORY_TEXTURE_STORE_GB`); the least
    /// recently used go first.
    pub texture_cache_limit_gb: u32,
    /// OdysseyVI 1.0.2: smaller spare buffers the engine keeps in the PC's
    /// memory (for PCs with 24 GB or less, where memory runs out first).
    pub low_memory: bool,
    /// OdysseyVI 1.1: our own upscaler: "off", "fallback" (only where the game's refuses,
    /// so 720p works without DLSS) or "always" (the game's FidelityFX never runs: faster,
    /// a little softer in motion) (`VICTORY_OWN_UPSCALER`).
    pub own_upscaler: String,
    /// OdysseyVI 1.1: sharpening of our upscale, 0 to 100 (`VICTORY_UPSCALE_SHARP`).
    pub upscale_sharp: u32,
    /// OdysseyVI 1.1: Lite mode for low-end PCs: textures capped at 1024, smaller card
    /// buffers, the lowest safe render scale.
    pub lite_mode: bool,
    /// OdysseyVI 1.1: a steady frame-rate cap (0 = the game's own) (`VICTORY_FRAME_INTERVAL_MS`).
    pub fps_cap: u32,
    /// OdysseyVI 1.1.3B6 (Easy graphics → Texture quality): the largest texture size kept on
    /// the card (`VICTORY_TEXTURE_MAX_SIZE`): 0 as the mode says (2048 in Performance, 1024 in
    /// Lite), 512, 1024, 2048, or 16384 for every level the game has.
    pub texture_max: u32,
    /// OdysseyVI 1.1.3B11 (Easy graphics → Shadows): how much light shadows get from the
    /// stand-in for the game's traced bounce light ([`SHADOW_LIGHT`]): 0 as before, 1 lighter,
    /// 2 lightest.
    pub shadow_light: u32,
    /// OdysseyVI 1.1: AMD FidelityFX frame generation (FSR 3), experimental (`VICTORY_FSR_FG`).
    pub frame_gen: bool,
    /// OdysseyVI 1.1: fixes taken from other projects, each on or off ([`COMMUNITY`]).
    pub community: BTreeMap<String, bool>,
    /// Report honest title physical memory to `XMemGetWorkingSetStatistics` (`VICTORY_TITLE_USED_MB=title`).
    pub honest_title_memory: bool,
    /// Parallelize large 8+ MiB title copies across worker threads (`VICTORY_WIDE_COPY=1`).
    pub wide_copy: bool,
    /// 64-shard watch journal (`VICTORY_PORT_JOURNAL=1`, cuts lock waits).
    pub port_journal: bool,
    /// Coalesce adjacent D3D12 resource barriers (`VICTORY_JOIN_BARRIERS=1`, cuts GPU/CPU stall).
    pub join_barriers: bool,
    /// Lightweight DRED breadcrumbs (`VICTORY_D3D12_DRED=light` vs `0` for max FPS in Performance).
    pub dred_light: bool,
    /// Presents allowed in flight (`VICTORY_SUBMIT_FRAMES`, 1..3; 2 removes ~10 ms stall).
    pub submit_frames: u32,
    /// VRAM budget for card buffer copies (`VICTORY_CARD_BUFFERS_MB`).
    pub card_buffers_mb: u64,
    /// VRAM budget for card memory windows (`VICTORY_CARD_WINDOWS_MB`).
    pub card_windows_mb: u64,
    /// Max ms a frame waits for shaders still compiling (`VICTORY_PIPELINE_WAIT_MS`).
    pub pipeline_wait_ms: Option<u64>,

    // --- Live-Editable Settings (No Restart Needed) ---
    /// Global Windows hotkey to toggle the In-Game Menu (`Win+Alt+V`).
    pub ingame_hotkey: String,
    /// Mouse camera sensitivity (written live to `keys.txt` `[mouse]`).
    pub mouse_sensitivity: Option<f32>,
    /// Mouse Y-axis inversion (written live to `keys.txt` `[mouse]`).
    pub mouse_invert_y: bool,
    pub music_volume: u32,
    pub muted: bool,
    pub show_log: bool,

    // --- Folders & Extras ---
    pub prebuild_all: bool,
    pub cache_dir: String,
    pub data_dir: String,
    pub dlss_sdk_dir: String,
    /// Enable PC-side Microsoft GDKX `xg_xs.dll` for exact Scarlett texture tiling
    /// (`VICTORY_XG_DLL` + `VICTORY_XG_MODE=real`). Only emitted when GDKX is detected installed.
    pub use_gdkx: bool,
    /// Optional user-specified GDKX install directory or direct `xg_xs.dll` path.
    pub gdkx_path: String,
    pub extra_env: BTreeMap<String, String>,
    pub best_seen: String,
    pub lossless: Lossless,
    // Legacy compatibility field (kept for CLI `--work`).
    pub work: Work,
}

impl Default for Profile {
    fn default() -> Self {
        let mut p = Profile {
            version: PROFILE_VERSION,
            victory_exe: String::new(),
            game_exe: default_game_exe(),
            console: Console::SeriesX,
            preset: Preset::Balanced,
            output_resolution: "2560x1440".into(),
            fullscreen: true,
            window_size: String::new(),
            perf_panel: true,
            dlss: DlssMode::Quality,
            dlss_fg: DlssFgMode::Off,
            render_scale: Some(0.6667),
            lod_bias: None,
            native_controls: true,
            prompt_glyphs: "auto".into(),
            reflections: false,
            bvh_ray_tracing: false,
            bvh_quarantine: false,
            texture_room_percent: 95,
            texture_pool_spares: 8,
            texture_partial_frames: 6,
            texture_stage_ms: 16,
            texture_cache: true,
            texture_cache_dir: String::new(),
            texture_cache_limit_gb: 200,
            low_memory: true,
            own_upscaler: "fallback".into(),
            upscale_sharp: 40,
            lite_mode: false,
            fps_cap: 0,
            texture_max: 0,
            shadow_light: 0,
            frame_gen: false,
            community: BTreeMap::new(),
            honest_title_memory: true,
            wide_copy: true,
            port_journal: true,
            join_barriers: true,
            dred_light: true,
            submit_frames: 2,
            card_buffers_mb: 1536,
            card_windows_mb: 1024,
            pipeline_wait_ms: Some(16),
            ingame_hotkey: crate::hotkey::DEFAULT_HOTKEY.into(),
            mouse_sensitivity: Some(1.0),
            mouse_invert_y: false,
            music_volume: 35,
            muted: false,
            show_log: false,
            prebuild_all: false,
            cache_dir: String::new(),
            data_dir: String::new(),
            dlss_sdk_dir: String::new(),
            use_gdkx: false,
            gdkx_path: String::new(),
            extra_env: BTreeMap::new(),
            best_seen: String::new(),
            lossless: Lossless::default(),
            work: Work::Balanced,
        };
        p.apply_preset(Preset::Balanced);
        p
    }
}

fn default_game_exe() -> String {
    String::new()
}

/// Optional portable install root beside the running launcher binary (if it holds
/// `cache/` or `data/` folders). Never hardcodes a user-specific drive path.
#[cfg(not(test))]
fn portable_root() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
}

#[cfg(test)]
fn portable_root() -> Option<PathBuf> {
    None
}

/// Managed env keys exposed for UI defaults and CLI validation.
pub const MANAGED: &[&str] = &[
    "VICTORY_OUTPUT",
    "VICTORY_FULLSCREEN",
    "VICTORY_PANEL",
    "VICTORY_DLSS_PLUGIN",
    "VICTORY_DLSS_SDK",
    "VICTORY_DLSS_FG",
    "VICTORY_UPSCALER",
    "VICTORY_FFX_SCALE",
    "VICTORY_RENDER_SCALE",
    "VICTORY_LOD_BIAS",
    "VICTORY_TEXTURE_ROOM_PERCENT",
    "VICTORY_TEXTURE_POOL_SPARES",
    "VICTORY_TEXTURE_PARTIAL_FRAMES",
    "VICTORY_TEXTURE_STAGE_MS",
    "VICTORY_TITLE_USED_MB",
    "VICTORY_WIDE_COPY",
    "VICTORY_PORT_JOURNAL",
    "VICTORY_JOIN_BARRIERS",
    "VICTORY_D3D12_DRED",
    "VICTORY_SUBMIT_FRAMES",
    "VICTORY_CARD_BUFFERS_MB",
    "VICTORY_CARD_WINDOWS_MB",
    "VICTORY_PIPELINE_WAIT_MS",
    "VICTORY_KEYBOARD_EVENTS",
    "VICTORY_NATIVE_INPUT",
    "VICTORY_NATIVE_KEYS",
    "VICTORY_PROMPTS",
    "VICTORY_BVH_BUILDER",
    "VICTORY_BVH_QUARANTINE",
    "VICTORY_BVH_MISS",
    "VICTORY_RT_RESOLVE",
    "VICTORY_ACTIVATE_RAYS",
    "VICTORY_MOUSE_SENSITIVITY",
    "VICTORY_CACHE_DIR",
    "VICTORY_DATA_DIR",
    "VICTORY_XG_DLL",
    "VICTORY_XG_MODE",
    "VICTORY_SEND_SPARE_MB",
    "VICTORY_STAGING_REST_MS",
    "VICTORY_STAGING_PACK",
    "VICTORY_COPY_BESIDE",
    "VICTORY_STORE_BESIDE",
    "VICTORY_GPU_BACK_MAX_KB",
    "VICTORY_DLSS_PRESET",
    "VICTORY_WATER_TILE_SLOTS",
    "VICTORY_THREAD_TICKET",
    "VICTORY_AMBIENT_AIR",
    "VICTORY_AMBIENT_MOST",
    "VICTORY_CONTROLS_MENU",
    "VICTORY_DPI_AWARE",
];

pub fn pick_dir(chosen: &str, found: &Path) -> Option<(PathBuf, &'static str)> {
    let chosen = chosen.trim();
    if !chosen.is_empty() {
        return Some((PathBuf::from(chosen), "chosen"));
    }
    found.is_dir().then(|| (found.to_path_buf(), "found"))
}

pub fn engine_dir(workdir: Option<&Path>, key: &str, name: &str) -> PathBuf {
    workdir
        .and_then(|w| toml_path(&w.join("victory.toml"), key))
        .unwrap_or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("victory")
                .join(name)
        })
}

pub fn toml_path(file: &Path, key: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut in_paths = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_paths = line == "[paths]";
            continue;
        }
        if !in_paths {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if k.trim() != key {
            continue;
        }
        let v = v.trim();
        let value = if let Some(s) = v.strip_prefix('\'') {
            s.split('\'').next()?.to_string()
        } else if let Some(s) = v.strip_prefix('"') {
            s.split('"').next()?.replace("\\\\", "\\")
        } else {
            continue;
        };
        if !value.is_empty() {
            return Some(PathBuf::from(value));
        }
    }
    None
}

#[derive(Clone, Debug, Serialize)]
pub struct Folder {
    pub path: String,
    pub how: &'static str,
}

pub fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.trim().split_once(['x', 'X'])?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

pub fn default_of(name: &str, _work: Work) -> Option<&'static str> {
    Some(match name {
        "VICTORY_OUTPUT" => "2560x1440",
        "VICTORY_RENDER_SCALE" => "0.6667",
        "VICTORY_TEXTURE_ROOM_PERCENT" => "95",
        "VICTORY_TEXTURE_POOL_SPARES" => "8",
        "VICTORY_TEXTURE_PARTIAL_FRAMES" => "6",
        "VICTORY_TEXTURE_STAGE_MS" => "16",
        "VICTORY_SUBMIT_FRAMES" => "2",
        "VICTORY_CARD_BUFFERS_MB" => "1536",
        "VICTORY_CARD_WINDOWS_MB" => "1024",
        "VICTORY_PIPELINE_WAIT_MS" => "16",
        "VICTORY_MOUSE_SENSITIVITY" => "1.00",
        _ => return None,
    })
}

/// Discovers optional `victory_dlss.dll` next to the engine binary or launcher.
pub fn find_dlss_plugin(victory_exe: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = victory_exe.and_then(Path::parent) {
        let beside = dir.join("victory_dlss.dll");
        if beside.is_file() {
            return Some(beside);
        }
    }
    if let Some(root) = portable_root() {
        for cand in [
            root.join("victory_dlss.dll"),
            root.join("bin").join("victory_dlss.dll"),
        ] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// Discovers optional NVIDIA DLSS SDK folder from profile, environment, or `<install>/../sdk/dlss`.
pub fn find_dlss_sdk(configured: &str, victory_exe: Option<&Path>) -> Option<PathBuf> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() && Path::new(trimmed).is_dir() {
        return Some(PathBuf::from(trimmed));
    }
    if let Some(env_sdk) = std::env::var_os("VICTORY_DLSS_SDK") {
        let p = PathBuf::from(env_sdk);
        if p.is_dir() {
            return Some(p);
        }
    }
    for base in [victory_exe.map(crate::runner::workdir), portable_root()]
        .into_iter()
        .flatten()
    {
        for cand in [
            base.join("sdk").join("dlss"),
            base.parent()
                .map(|p| p.join("sdk").join("dlss"))
                .unwrap_or_default(),
        ] {
            if !cand.as_os_str().is_empty() && cand.is_dir() {
                return Some(cand);
            }
        }
    }
    None
}

/// Detection result for a user-installed Microsoft GDKX (`xg_xs.dll`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GdkxStatus {
    pub installed: bool,
    pub xg_dll: Option<String>,
    pub version: Option<String>,
    pub source: &'static str,
}

/// Locates `xg_xs.dll` inside `root` (either a direct DLL path, a GDKX edition
/// directory, or a Microsoft GDK parent folder containing versioned editions).
pub fn find_xg_dll_in(root: &Path) -> Option<PathBuf> {
    if root.is_file() {
        let is_xg = root
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("xg_xs.dll"));
        return is_xg.then(|| root.to_path_buf());
    }
    if !root.is_dir() {
        return None;
    }
    let direct_candidates = [
        root.join("xg_xs.dll"),
        root.join("bin").join("Scarlett").join("xg_xs.dll"),
        root.join("Microsoft GDK")
            .join("bin")
            .join("Scarlett")
            .join("xg_xs.dll"),
        root.join("gxdk").join("bin").join("xg_xs.dll"),
        root.join("xbox").join("bin").join("x64").join("xg_xs.dll"),
        root.join("xbox").join("bin").join("xg_xs.dll"),
        root.join("bin").join("x64").join("xg_xs.dll"),
        root.join("bin").join("xg_xs.dll"),
    ];
    for cand in direct_candidates {
        if cand.is_file() {
            return Some(cand);
        }
    }
    // Check 1-level versioned edition subdirectories (e.g. `261000\gxdk\bin\xg_xs.dll`
    // or `261000\Microsoft GDK\bin\Scarlett\xg_xs.dll`), preferring the highest edition first.
    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    for sub in subdirs {
        for rel in [
            PathBuf::from("bin").join("Scarlett").join("xg_xs.dll"),
            PathBuf::from("Microsoft GDK")
                .join("bin")
                .join("Scarlett")
                .join("xg_xs.dll"),
            PathBuf::from("gxdk").join("bin").join("xg_xs.dll"),
            PathBuf::from("xbox")
                .join("bin")
                .join("x64")
                .join("xg_xs.dll"),
            PathBuf::from("xbox").join("bin").join("xg_xs.dll"),
            PathBuf::from("bin").join("xg_xs.dll"),
            PathBuf::from("xg_xs.dll"),
        ] {
            let cand = sub.join(rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn extract_gdkx_version(dll: &Path) -> Option<String> {
    for comp in dll.components() {
        let s = comp.as_os_str().to_str()?;
        let looks_like_edition = (s.len() == 6 && s.chars().all(|c| c.is_ascii_digit()))
            || s.starts_with("10.0.")
            || (s.len() >= 6 && s.starts_with("202") && s.contains('.'));
        if looks_like_edition {
            return Some(s.to_string());
        }
    }
    None
}

#[cfg(all(windows, not(test)))]
fn registry_gdk_paths() -> Vec<PathBuf> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::PCWSTR;

    fn read_sz(subkey: &str, value: &str) -> Option<PathBuf> {
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
        let value_w: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
        let mut bytes: u32 = 0;
        // SAFETY: querying required buffer size for a registry string value.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(value_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut bytes),
            )
        };
        if status.is_err() || bytes < 2 {
            return None;
        }
        let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
        // SAFETY: `buf` is sized to at least `bytes`.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(value_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        if status.is_err() {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
        (!s.is_empty()).then(|| PathBuf::from(s))
    }

    let mut out = Vec::new();
    for key in [
        r"SOFTWARE\Microsoft\GDK",
        r"SOFTWARE\WOW6432Node\Microsoft\GDK",
    ] {
        for val in ["Latest", "InstallPath", "GameDK", "GameDKLatest"] {
            if let Some(p) = read_sz(key, val) {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(all(not(windows), not(test)))]
fn registry_gdk_paths() -> Vec<PathBuf> {
    Vec::new()
}

/// Checks whether Microsoft GDKX (`xg_xs.dll`) is installed on this PC.
/// Never bundles or ships any Microsoft binary; only detects a user's own install.
pub fn detect_gdkx(configured: &str, victory_exe: Option<&Path>) -> GdkxStatus {
    let found = |dll: PathBuf, source: &'static str| GdkxStatus {
        installed: true,
        version: extract_gdkx_version(&dll),
        xg_dll: Some(dll.display().to_string()),
        source,
    };

    let trimmed = configured.trim();
    if !trimmed.is_empty()
        && let Some(dll) = find_xg_dll_in(Path::new(trimmed))
    {
        return found(dll, "configured");
    }

    #[cfg(not(test))]
    {
        for var in ["VICTORY_XG_DLL", "GameDKLatest", "GameDK"] {
            if let Some(val) = std::env::var_os(var)
                && let Some(dll) = find_xg_dll_in(Path::new(&val))
            {
                return found(dll, "env");
            }
        }
        for reg_path in registry_gdk_paths() {
            if let Some(dll) = find_xg_dll_in(&reg_path) {
                return found(dll, "registry");
            }
        }
        for std_dir in [
            r"C:\Program Files (x86)\Microsoft GDK",
            r"C:\Program Files\Microsoft GDK",
            r"D:\Microsoft GDK",
        ] {
            if let Some(dll) = find_xg_dll_in(Path::new(std_dir)) {
                return found(dll, "standard");
            }
        }
    }

    for base in [victory_exe.map(crate::runner::workdir), portable_root()]
        .into_iter()
        .flatten()
    {
        for cand in [
            base.join("sdk").join("gdkx"),
            base.parent()
                .map(|p| p.join("sdk").join("gdkx"))
                .unwrap_or_default(),
        ] {
            if !cand.as_os_str().is_empty()
                && let Some(dll) = find_xg_dll_in(&cand)
            {
                return found(dll, "portable");
            }
        }
    }

    GdkxStatus {
        installed: false,
        xg_dll: None,
        version: None,
        source: "none",
    }
}

fn format_scale(s: f32) -> String {
    let clamped = s.clamp(0.5, 1.0);
    if (clamped - 1.0).abs() < 0.001 {
        return "1.0".into();
    }
    let raw = format!("{clamped:.4}");
    let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_string()
}

impl Profile {
    /// The shader and pipeline cache for the engine in use: `victory\\cache-odyssey`
    /// for this build's own, `victory\\cache-<name>-<hash>` for any other.
    pub fn port_cache_dir(&self) -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                launcher_dir()
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_default()
            })
            .join("victory");
        let exe = self.victory_exe.trim();
        if exe.is_empty() {
            return base.join("cache-odyssey");
        }
        let lower = exe.to_ascii_lowercase();
        // FNV-1a: a short stable name for the engine's path.
        let hash = lower.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
        let name: String = Path::new(exe)
            .ancestors()
            .skip(1)
            .filter_map(|a| a.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .find(|n| {
                !["bin", "release", "odyssey", "target", "debug"]
                    .contains(&n.to_ascii_lowercase().as_str())
            })
            .unwrap_or_default()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        base.join(format!("cache-{name}-{:08x}", hash as u32))
    }

    /// Where the texture cache goes (see `texture_cache_dir`).
    pub fn texture_cache_folder(&self) -> PathBuf {
        if !self.texture_cache_dir.trim().is_empty() {
            return PathBuf::from(self.texture_cache_dir.trim());
        }
        let d = PathBuf::from("D:\\OdysseyCache\\textures");
        if cfg!(windows) && std::fs::create_dir_all(&d).is_ok() {
            return d;
        }
        launcher_dir().join("texture-cache")
    }

    pub fn effective_console(&self) -> Console {
        self.preset.required_console().unwrap_or(self.console)
    }

    pub fn normalize_console(&mut self) -> bool {
        let console = self.effective_console();
        let changed = self.console != console;
        self.console = console;
        changed
    }

    /// Fingerprint of ONLY restart-required settings (excludes live settings
    /// like controls, mouse sensitivity/invert, hotkey, launcher audio/log).
    pub fn restart_signature(&self) -> String {
        serde_json::json!({
            "victory_exe": self.victory_exe,
            "game_exe": self.game_exe,
            "console": self.effective_console(),
            "preset": self.preset,
            "output_resolution": self.output_resolution,
            "fullscreen": self.fullscreen,
            "window_size": self.window_size,
            "perf_panel": self.perf_panel,
            "dlss": self.dlss,
            "dlss_fg": self.dlss_fg,
            "render_scale": self.render_scale,
            "lod_bias": self.lod_bias,
            "native_controls": self.native_controls,
            "prompt_glyphs": self.prompt_glyphs,
            "reflections": self.reflections,
            "bvh_ray_tracing": self.bvh_ray_tracing,
            "bvh_quarantine": self.bvh_quarantine,
            "texture_room_percent": self.texture_room_percent,
            "texture_pool_spares": self.texture_pool_spares,
            "texture_partial_frames": self.texture_partial_frames,
            "texture_stage_ms": self.texture_stage_ms,
            "honest_title_memory": self.honest_title_memory,
            "wide_copy": self.wide_copy,
            "port_journal": self.port_journal,
            "join_barriers": self.join_barriers,
            "dred_light": self.dred_light,
            "submit_frames": self.submit_frames,
            "card_buffers_mb": self.card_buffers_mb,
            "card_windows_mb": self.card_windows_mb,
            "pipeline_wait_ms": self.pipeline_wait_ms,
            "cache_dir": self.cache_dir,
            "data_dir": self.data_dir,
            "dlss_sdk_dir": self.dlss_sdk_dir,
            "use_gdkx": self.use_gdkx,
            "gdkx_path": self.gdkx_path,
            "extra_env": self.extra_env,
        })
        .to_string()
    }

    /// Complete unified Vertex environment map for launching or warming pipelines.
    pub fn env_for(
        &self,
        victory_exe: Option<&Path>,
        data_dir: Option<&Path>,
        cpu_threads: u32,
    ) -> Vec<(String, String)> {
        let plugin = find_dlss_plugin(victory_exe);
        let gdkx = detect_gdkx(&self.gdkx_path, victory_exe);
        let gdkx_path = gdkx.xg_dll.as_deref().map(Path::new);
        self.env_for_with_plugins(
            victory_exe,
            data_dir,
            cpu_threads,
            plugin.as_deref(),
            gdkx_path,
        )
    }

    /// Environment builder with an explicit DLSS plugin path (testable both with
    /// and without an installed `victory_dlss.dll`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn env_for_with_dlss(
        &self,
        victory_exe: Option<&Path>,
        data_dir: Option<&Path>,
        cpu_threads: u32,
        dlss_plugin: Option<&Path>,
    ) -> Vec<(String, String)> {
        let gdkx = detect_gdkx(&self.gdkx_path, victory_exe);
        let gdkx_path = gdkx.xg_dll.as_deref().map(Path::new);
        self.env_for_with_plugins(victory_exe, data_dir, cpu_threads, dlss_plugin, gdkx_path)
    }

    /// Environment builder with explicit DLSS and GDKX (`xg_xs.dll`) paths.
    pub fn env_for_with_plugins(
        &self,
        victory_exe: Option<&Path>,
        data_dir: Option<&Path>,
        cpu_threads: u32,
        dlss_plugin: Option<&Path>,
        gdkx_dll: Option<&Path>,
    ) -> Vec<(String, String)> {
        let console = self.effective_console();
        let mut map: BTreeMap<String, String> = BTreeMap::new();
        let mut put = |k: &str, v: &str| {
            map.insert(k.to_string(), v.to_string());
        };

        // --- Unified Vertex measured baseline ---
        put("VICTORY_DISCORD", "0");
        put("VICTORY_TEXTURE_NO_WAIT", "1");
        put("VICTORY_RELAY", "2");
        put("VICTORY_WIDE_BACK", "1");
        put("VICTORY_CARD_REHASH_RUNS", "1");
        put("VICTORY_JOIN_COPIES", "1");
        put("VICTORY_INDIRECT_WINDOW", "1");
        put("VICTORY_RELAY_COPY", "1");
        put("VICTORY_CARD_STEPS", "2");
        put("VICTORY_TITLE_PRIORITIES", "0");
        put("VICTORY_SHOW_AFTER", "1");
        put("VICTORY_AMBIENT", "0.8");
        // (1.1.3B18 left the 128x128 R16G16_UINT kind out of the copies back here, for the beach
        // ground; it was the water's: the player fell through it. Gone in 1.1.3B24, and the
        // "Test: missing ground on beaches" toggle with it: all four kinds are copied back again.)
        put(
            "VICTORY_D3D12_DRED",
            if self.dred_light { "light" } else { "0" },
        );
        put("VICTORY_THIN", "1");
        put("VICTORY_JOIN_PARTS", "8");
        put("VICTORY_UPLOAD_AHEAD", "1");
        put("VICTORY_INDIRECT_BATCH", "2");
        put("VICTORY_PLACED_ORDER", "1");
        put("VICTORY_PIPELINE_BOOK", "1");
        put("VICTORY_CARD_RESERVE_BUDGETS", "1");
        put("VICTORY_CARD_BUFFERS_MIN_KB", "64");
        put(
            "VICTORY_WAVE_WIDE_ONLY",
            "6f225b641c5b0708,5dc3b25986622949,369cbe906ea72764,2cc4c197ee29e291",
        );

        // --- Thread pools scaled to CPU ---
        let (thin, under, land, pipe) = if cpu_threads >= 24 {
            ("12", "8", "8", "8")
        } else if cpu_threads >= 16 {
            ("10", "6", "5", "6")
        } else {
            // OdysseyVI: four landing threads (was three). Landing what shaders wrote back
            // took 10-14 ms a frame in the Odyssey9 log; AnyXboxX #469 measured more
            // landing threads as 17.1 -> 22.0 fps on a larger CPU.
            ("6", "4", "4", "4")
        };
        put("VICTORY_THIN_THREADS", thin);
        put("VICTORY_UNDER_THREADS", under);
        put("VICTORY_LAND_THREADS", land);
        put("VICTORY_MAP_THREADS", "auto");
        put("VICTORY_PIPELINE_WORKERS", pipe);

        // --- Resolution, Fullscreen, Panel ---
        let output = if OUTPUT_RESOLUTIONS.contains(&self.output_resolution.as_str()) {
            self.output_resolution.as_str()
        } else {
            "2560x1440"
        };
        // OdysseyVI 1.0.5: without DLSS the game's own FidelityFX upscaler only has tables
        // for 1920x1080 and refuses a smaller output ("maxUpscaleSize must be 1920x1080"),
        // and the game then stops with a divide by zero right after the loading screen. So
        // below 1080p, without DLSS, the output stays 1080p (the render scale still lowers
        // the cost).
        let below_1080 = matches!(output, "1280x720" | "1664x936");
        let own_up = self.own_upscaler != "off";
        let output = if below_1080 && !own_up && (self.dlss == DlssMode::Off || dlss_plugin.is_none()) {
            "1920x1080"
        } else {
            output
        };
        put("VICTORY_OUTPUT", output);
        if self.fullscreen {
            put("VICTORY_FULLSCREEN", "1");
        }
        if self.perf_panel {
            put("VICTORY_PANEL", "1");
            // OdysseyVI: the engine's own stats window (FPS, frame time, 30 s low/high, CPU per
            // core, GPU, VRAM, RAM; F10 hides it). It needs no diagnostics, so the fast build
            // shows stats too. Engines built with the F2 panel leave it off.
            put("VICTORY_DEV_OVERLAY", "1");
        }
        // OdysseyVI: the trainer hotkeys, in engines built with `Build-OdysseyVI.cmd trainer`
        // (other engines do not read it).
        put("VICTORY_TRAINER", "1");

        // --- Upscaling: DLSS SR (only when plugin is present) vs Title's Native Upscaler ---
        // Important: on Series X, VICTORY_UPSCALER=7 (FidelityFX path) ONLY works at
        // 1440p/4K when victory_dlss.dll is loaded (otherwise the console FFX DLL refuses
        // non-1080p contexts and stops the title). When no DLSS plugin is available or DLSS
        // is off, we stay on the title's own upscaler and apply VICTORY_RENDER_SCALE so
        // Performance / Balanced / High Quality / 4K Native all work on every GPU.
        if self.dlss != DlssMode::Off
            && let Some(plugin) = dlss_plugin
        {
            let s = plugin.display().to_string();
            put("VICTORY_DLSS_PLUGIN", &s);
            // DLSS 4 Transformer model (Preset K): dramatically sharper textures & cleaner motion
            // than the legacy CNN preset 0, especially at 1080p/1440p Quality.
            put("VICTORY_DLSS_PRESET", "K");
            if let Some(sdk) = find_dlss_sdk(&self.dlss_sdk_dir, victory_exe) {
                let sdk_s = sdk.display().to_string();
                put("VICTORY_DLSS_SDK", &sdk_s);
            }
            if console == Console::SeriesX {
                put("VICTORY_UPSCALER", "7");
                if let Some(scale) = self.dlss.ffx_scale() {
                    put("VICTORY_FFX_SCALE", scale);
                }
            } else if let Some(scale) = self.dlss.ffx_scale() {
                // Series S divides by zero at FFX 0.5 (resolution.rs); keep >= 0.58.
                let safe = if scale == "0.5" { "0.58" } else { scale };
                put("VICTORY_FFX_SCALE", safe);
            }
            if let Some(bias) = self.lod_bias {
                let s = format!("{:.2}", bias.clamp(-3.0, 2.0));
                put("VICTORY_LOD_BIAS", &s);
            } else if let Some(def_bias) = self.dlss.default_lod_bias() {
                put("VICTORY_LOD_BIAS", def_bias);
            }
        } else {
            let mut scale = self.render_scale.unwrap_or(match self.preset {
                Preset::Performance | Preset::Balanced => 0.6667,
                Preset::HighQuality | Preset::Native4k => 1.0,
            });
            // Series S divides by zero below ~0.58 internal scale; clamp safely.
            if console == Console::SeriesS {
                scale = scale.max(0.58);
            }
            let s = format_scale(scale);
            put("VICTORY_RENDER_SCALE", &s);
            if let Some(bias) = self.lod_bias {
                let s = format!("{:.2}", bias.clamp(-3.0, 2.0));
                put("VICTORY_LOD_BIAS", &s);
            }
        }

        // --- Optional NVIDIA DLSS Frame Generation (Streamline 2.14+) ---
        if let Some(mult) = self.dlss_fg.multiplier() {
            put("VICTORY_DLSS_FG", mult);
        }

        // --- Texture Streaming & CPU/GPU Bottleneck Fixes ---
        let room_s = self.texture_room_percent.clamp(50, 97).to_string();
        put("VICTORY_TEXTURE_ROOM_PERCENT", &room_s);
        let spares_s = self.texture_pool_spares.clamp(2, 64).to_string();
        put("VICTORY_TEXTURE_POOL_SPARES", &spares_s);
        let partial_s = self.texture_partial_frames.clamp(1, 60).to_string();
        put("VICTORY_TEXTURE_PARTIAL_FRAMES", &partial_s);
        let stage_s = self.texture_stage_ms.clamp(4, 40).to_string();
        put("VICTORY_TEXTURE_STAGE_MS", &stage_s);
        // OdysseyVI: each port keeps its own shader and pipeline cache, so one
        // never picks up another's (or another launcher's) translations.
        let cache_s = self.port_cache_dir().display().to_string();
        put("VICTORY_CACHE_DIR", &cache_s);
        if self.texture_cache {
            let dir = self.texture_cache_folder().display().to_string();
            put("VICTORY_TEXTURE_STORE", &dir);
            let gb_s = self.texture_cache_limit_gb.clamp(5, 2000).to_string();
            put("VICTORY_TEXTURE_STORE_GB", &gb_s);
            // RAM is short on most PCs: hold little, read the rest from disk.
            put(
                "VICTORY_TEXTURE_STORE_KEPT_MB",
                if self.low_memory { "384" } else { "768" },
            );
        }
        // --- OdysseyVI 1.1: own upscaler, sharpening, Lite mode, frame cap ---
        match self.own_upscaler.as_str() {
            "fallback" => put("VICTORY_OWN_UPSCALER", "fallback"),
            "always" => put("VICTORY_OWN_UPSCALER", "always"),
            _ => {}
        }
        if self.own_upscaler != "off" && self.upscale_sharp > 0 {
            let s = format!("{:.2}", f64::from(self.upscale_sharp.min(100)) / 100.0);
            put("VICTORY_UPSCALE_SHARP", &s);
        }
        // Frame generation: a generated picture between rendered frames (any DX12 card). It
        // copies the depth and motion vectors at the game's upscale, whichever upscaler
        // takes it (the game's own keeps its temporal smoothing). Series S presents its interface as a plane
        // of its own ("1"); Series X presents one plane ("all": the interface is interpolated
        // with the scene).
        if self.frame_gen {
            put("VICTORY_FSR_FG", if console == Console::SeriesX { "all" } else { "1" });
            if let Some(dir) = victory_exe.and_then(Path::parent).map(|d| d.join("FidelityFX")) {
                let s = dir.display().to_string();
                put("VICTORY_FSR_FG_DIR", &s);
            }
        }
        // Community fixes: each switch's variable (the stats file goes to the launcher's folder).
        for (key, var, value) in COMMUNITY {
            if self.community.get(*key).copied().unwrap_or(false) {
                if *key == "stats_file" {
                    let path = launcher_dir().join("stats.csv").display().to_string();
                    put(*var, &path);
                } else if *key == "stream_record" {
                    let path = launcher_dir().join("streaming.log").display().to_string();
                    put(*var, &path);
                } else if *key == "decoded_cache" {
                    // Beside the texture cache: `...\decoded`, up to 100 GB.
                    let folder = self.texture_cache_folder();
                    let dir = folder.parent().map_or_else(|| folder.join("decoded"), |p| p.join("decoded"));
                    let s = dir.display().to_string();
                    put(*var, &s);
                    put("VICTORY_DECODED_CACHE_GB", "100");
                } else if *key == "water_fix" {
                    // Tiles with local lights lit by the plain program, and every lane writes its column.
                    put(*var, *value);
                    put("VICTORY_WATER_ALL_WRITE", "1");
                } else if *key == "shader_upgrades" {
                    // Faster maths forms on NVIDIA, and particle emitters translated instead of dropped.
                    put(*var, *value);
                    put("VICTORY_WIDE_MORE", "1");
                } else if *key == "ram_saver" {
                    // Textures kept in RAM from the disk cache 128 MB; idle copies of game memory 1 GB.
                    put(*var, *value);
                    put("VICTORY_WINDOW_BUDGET_MB", "1024");
                } else if *key == "squeeze_old" {
                    // Works with the smaller copies new textures get over the line.
                    put(*var, *value);
                    put("VICTORY_TEXTURE_PRESSURE_SKIP", "1");
                } else if *key == "wc_bar" {
                    // At most 512 MB of an 8 GB card; past it, copies as before.
                    put(*var, *value);
                    put("VICTORY_WC_BAR_MB", "512");
                } else {
                    put(*var, *value);
                }
            }
        }
        if self.fps_cap > 0 {
            let s = format!("{:.3}", 1000.0 / f64::from(self.fps_cap.clamp(20, 240)));
            put("VICTORY_FRAME_INTERVAL_MS", &s);
        }
        if self.low_memory {
            // Kept snapshots 128 MB, not 256; DirectStorage staging 128 MB, not 256;
            // spare upload buffers at most 256 MB (below, by preset).
            put("VICTORY_KEEP_SNAPSHOTS_MB", "128");
            put("VICTORY_DSTORAGE_STAGING_MB", "128");
        }
        let bufs_s = self.card_buffers_mb.min(8192).to_string();
        put("VICTORY_CARD_BUFFERS_MB", &bufs_s);
        let wins_s = self.card_windows_mb.min(8192).to_string();
        put("VICTORY_CARD_WINDOWS_MB", &wins_s);
        if self.honest_title_memory {
            put("VICTORY_TITLE_USED_MB", "title");
        }
        if self.wide_copy {
            put("VICTORY_WIDE_COPY", "1");
        }
        if self.port_journal {
            put("VICTORY_PORT_JOURNAL", "1");
        }
        if self.join_barriers {
            put("VICTORY_JOIN_BARRIERS", "1");
        }
        let sub_s = self.submit_frames.clamp(1, 3).to_string();
        put("VICTORY_SUBMIT_FRAMES", &sub_s);
        if let Some(ms) = self.pipeline_wait_ms {
            let s = ms.min(5_000).to_string();
            put("VICTORY_PIPELINE_WAIT_MS", &s);
        }

        // --- Unified GPU/VRAM optimizations (each overridable via extra_env) ---
        // OdysseyVI 1.1.3B4: "Copy every shader result back" (community `full_copy_back`) leaves
        // these two out: shader writes left on the card pulled faces and hair out of shape in
        // VIctory-NVIDIA (075750a4, #4028 #4055 and others).
        let full_back = self.community.get("full_copy_back").copied().unwrap_or(false);
        if !full_back {
            put("VICTORY_WC_NO_BACK", "1");
            put("VICTORY_WC_NO_BACK_MIN_KB", "1024");
        }
        put("VICTORY_SOFT_VIEWS", "copies");
        put("VICTORY_RIPE_BLOCKS", "0");
        put("VICTORY_TEXTURE_CATCHUP", "0");
        // Keep compute queue idle when menus/CPU are bottlenecked (CARD_AWAKE=1
        // pinned compute at 97-99% in menus with zero FPS gain).
        put("VICTORY_CARD_AWAKE", "0");
        put("VICTORY_SYNC_FINE", "1");
        // Pack texture staging blocks and trim idle send buffers per preset so
        // Performance/Balanced hold substantially less RAM & VRAM.
        put("VICTORY_STAGING_PACK", "1");
        let (send_spare_mb, staging_rest_ms) = match self.preset {
            Preset::Performance => ("128", "250"),
            Preset::Balanced => ("256", "350"),
            Preset::HighQuality | Preset::Native4k if self.low_memory => ("256", "500"),
            Preset::HighQuality | Preset::Native4k => ("512", "500"),
        };
        put("VICTORY_SEND_SPARE_MB", send_spare_mb);
        put("VICTORY_STAGING_REST_MS", staging_rest_ms);
        // Parallel copy/store beside guard locks (hotscarlett): cuts guard waits ~44 ms -> ~8 ms/frame.
        put("VICTORY_COPY_BESIDE", "1");
        put("VICTORY_STORE_BESIDE", "1");
        // Skip shader write copy-back above size threshold (hotscarlett): cuts copy-back ~23 -> 1 MB/frame.
        let back_max_kb = match self.preset {
            Preset::Performance | Preset::Balanced => "256",
            Preset::HighQuality | Preset::Native4k => "512",
        };
        if !full_back {
            put("VICTORY_GPU_BACK_MAX_KB", back_max_kb);
        }
        // OdysseyVI (24 GB RAM, 8 GB card). The memory-map walk of diagnostics builds asks Windows
        // about every region (0.9 s in a street, with the title's page faults waiting): off.
        put("VICTORY_MEMORY_MAP", "0");
        if self.preset == Preset::Performance {
            // Texture levels above 2048 texels are not kept on the card (a quarter of the card's
            // memory per level cut, and less to upload): meant for 8 GB and 12 GB cards.
            put("VICTORY_TEXTURE_MAX_SIZE", "2048");
            // A backlog of textures (thousands waiting) gets three times the
            // staging time and bytes until it drains; off in the other modes.
            put("VICTORY_TEXTURE_CATCHUP", "1");
            put("VICTORY_LIBRARY_SAMPLER_ORDER", "1");
            // Idle copies of title memory are capped at 2 GB (1 GB while RAM is tight, which it
            // always is on 24 GB): the engine's own RAM-pressure sweep, unused until a budget is set.
            put("VICTORY_WINDOW_BUDGET_MB", "2048");
            // A pass over the whole screen whose shaders are still compiling
            // held the frame up to 10 s; half a second at most here.
            put("VICTORY_SCREEN_WAIT_MS", "500");
            // Pipeline workers below normal instead of lowest: at 100 % CPU the
            // lowest ones starved, ~450 pipelines stayed queued for minutes and
            // their draws were missing (Odyssey8 run log).
            put("VICTORY_PIPELINE_LOWEST", "0");
            // OdysseyVI: half the file-reading/unpacking workers above normal, so the
            // game's streaming keeps up while driving with every core busy.
            put("VICTORY_DSTORAGE_PRIORITY", "above");
            // OdysseyVI (both measured by VIctoryUnified on an RTX 4060 8 GB):
            // R9G9B9E5 render targets as 32-bit R11G11B10 instead of 64-bit RGBA16F
            // (60.2 -> 51.2 ms a frame, no banding seen there), and up to 1 GB of the
            // game-memory windows shaders read kept in VRAM the CPU writes directly
            // (Resizable BAR; 59.8 -> 48.8 ms there). Without Resizable BAR the engine
            // keeps them where they were.
            // OdysseyVI: R9G9B9E5 targets stay RGBA16F: R11G11B10 left black patches
            // (airboat deck, water) in the Odyssey16 screenshots.
            put("VICTORY_WINDOWS_BAR_MB", "1024");
            // OdysseyVI: a texture whose memory was not there yet is looked at again at
            // least once a second (it backed off to about 4 s: the Odyssey12 log had a mean
            // of 5.2 s from the last such look to the upload, the memory long since there).
            put("VICTORY_TEXTURE_LOOK_MS", "1000");
        }
        // Water black-tile / Wave32 group-ticket fixes (hotscarlett 088c2d3 + 9093067).
        put("VICTORY_WATER_TILE_SLOTS", "1");
        put("VICTORY_THREAD_TICKET", "1");
        // Skip heat-haze pass that smears pixels and corrupts DLSS motion vectors.
        put("VICTORY_LEAVE_OUT", "731a39171b568298");
        put("VICTORY_DYNAMIC_SLOTS", "393216");
        // Balanced ambient lighting without clamping screen-space water reflections down to 0.5x.
        if !self.reflections && !self.bvh_ray_tracing {
            put("VICTORY_AMBIENT_AIR", "1.5");
            put("VICTORY_AMBIENT_MOST", "2");
        }

        // --- Optional Microsoft GDKX (`xg_xs.dll`) for exact Scarlett tiling ---
        // Strictly gated on verified installation so disabling/uninstalling GDKX
        // always falls back cleanly to built-in victory-formats.
        if self.use_gdkx
            && let Some(dll) = gdkx_dll
        {
            let dll_s = dll.display().to_string();
            put("VICTORY_XG_DLL", &dll_s);
            put("VICTORY_XG_MODE", "real");
        }

        // --- Native KB/M Controls & Scaleform Prompt Glyphs ---
        let prompts_mode = match self.prompt_glyphs.trim().to_ascii_lowercase().as_str() {
            "keys" => "keys",
            "gamepad" => "gamepad",
            _ => "auto",
        };
        put("VICTORY_PROMPTS", prompts_mode);
        put("VICTORY_CONTROLS_MENU", "1");
        put("VICTORY_DPI_AWARE", "1");
        if self.native_controls {
            put("VICTORY_KEYBOARD_EVENTS", "1");
            put("VICTORY_NATIVE_INPUT", "1");
            if let Some(dir) = data_dir {
                let s = crate::native_keys::native_keys_path(dir)
                    .display()
                    .to_string();
                put("VICTORY_NATIVE_KEYS", &s);
            }
        }

        // --- Experimental Ray Tracing ---
        if self.bvh_ray_tracing {
            // Real Xbox BVH structure builder + ray traversal (never force rays to miss).
            put("VICTORY_BVH_BUILDER", "1");
            put("VICTORY_RT_RESOLVE", "1");
            put("VICTORY_ACTIVATE_RAYS", "1");
            if self.bvh_quarantine {
                put("VICTORY_BVH_QUARANTINE", "1");
            }
        } else if self.reflections {
            // Legacy miss-only fallback passes.
            put("VICTORY_BVH_MISS", "1");
            put("VICTORY_RT_RESOLVE", "1");
            put("VICTORY_ACTIVATE_RAYS", "1");
        }

        if let Some(s) = self.mouse_sensitivity
            && s.is_finite()
            && s > 0.0
        {
            let v = format!("{:.2}", s.clamp(0.1, 10.0));
            put("VICTORY_MOUSE_SENSITIVITY", &v);
        }

        if let Some((dir, _)) = self.cache_override() {
            let s = dir.display().to_string();
            put("VICTORY_CACHE_DIR", &s);
        }
        if let Some((dir, _)) = self.data_override() {
            let s = dir.display().to_string();
            put("VICTORY_DATA_DIR", &s);
        }

        // OdysseyVI 1.1 Lite mode (low-end PCs, 4-6 GB cards): textures above 1024 texels
        // stay off the card, smaller card buffers, less kept in RAM, the lowest render scale
        // the game takes (0.58), and the backlog catch-up on.
        if self.lite_mode {
            put("VICTORY_TEXTURE_MAX_SIZE", "1024");
            put("VICTORY_CARD_BUFFERS_MB", "512");
            put("VICTORY_CARD_WINDOWS_MB", "512");
            put("VICTORY_TEXTURE_CATCHUP", "1");
            put("VICTORY_KEEP_SNAPSHOTS_MB", "128");
            put("VICTORY_DSTORAGE_STAGING_MB", "128");
            if self.texture_cache {
                put("VICTORY_TEXTURE_STORE_KEPT_MB", "256");
            }
        }

        // Easy graphics' shadows: the stand-in's share of the light around and its crease shade.
        if let Some(&(level, shade)) = SHADOW_LIGHT.get(self.shadow_light as usize).filter(|_| self.shadow_light > 0) {
            put("VICTORY_AMBIENT", level);
            put("VICTORY_AMBIENT_SHADE", shade);
        }

        // Easy graphics' texture quality, over the mode's and Lite mode's caps.
        if let Some(cap) = [512u32, 1024, 2048, 16384].into_iter().find(|&c| c == self.texture_max) {
            put("VICTORY_TEXTURE_MAX_SIZE", &cap.to_string());
        }

        // Community "Load textures faster" over the profile's and presets' figures: slots whose
        // memory wasn't there are looked at every 250 ms (not 1 s), up to 40 ms a frame staging
        // textures (not 16-24), and partly uploaded ones checked every frame.
        if self.community.get("fast_textures").copied().unwrap_or(false) {
            put("VICTORY_TEXTURE_LOOK_MS", "250");
            put("VICTORY_TEXTURE_STAGE_MS", "40");
            put("VICTORY_TEXTURE_PARTIAL_FRAMES", "1");
        }
        // Community "Use less RAM" over the presets' own figures.
        if self.community.get("ram_saver").copied().unwrap_or(false) {
            put("VICTORY_TEXTURE_STORE_KEPT_MB", "128");
            put("VICTORY_WINDOW_BUDGET_MB", "1024");
        }

        // User-supplied extra switches override everything above.
        for (name, value) in &self.extra_env {
            put(name, value);
        }

        // Lite mode: the lowest render scale the game takes.
        if self.lite_mode {
            for name in ["VICTORY_RENDER_SCALE", "VICTORY_FFX_SCALE"] {
                if let Some(value) = map.get_mut(name) {
                    *value = "0.58".to_string();
                }
            }
        }

        // Always enforce the Series S 58% scale floor even on manual overrides.
        if console == Console::SeriesS {
            for name in ["VICTORY_RENDER_SCALE", "VICTORY_FFX_SCALE"] {
                if let Some(value) = map.get_mut(name)
                    && value
                        .trim()
                        .parse::<f32>()
                        .is_ok_and(|scale| scale.is_finite() && scale > 0.0 && scale < 0.58)
                {
                    *value = "0.58".into();
                }
            }
        }

        map.into_iter().collect()
    }

    /// Compatibility helper used by tests & CLI.
    #[allow(dead_code)]
    pub fn env(&self) -> Vec<(&'static str, Option<String>)> {
        let built: BTreeMap<String, String> = self.env_for(None, None, 16).into_iter().collect();
        MANAGED
            .iter()
            .map(|&name| (name, built.get(name).cloned()))
            .collect()
    }

    pub fn extra(&self) -> impl Iterator<Item = (&str, &str)> {
        self.extra_env.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }

    pub fn set_env(&mut self, name: &str, value: &str) -> Result<(), String> {
        let name = name.trim();
        let value = value.trim();
        let clear = value.is_empty() || value.eq_ignore_ascii_case("default");
        if name == "VICTORY_GAME_DIR" {
            return Err("VICTORY_GAME_DIR comes from the game's path: use --game".into());
        }
        if !ENGINE_SWITCHES.contains(&name) && !MANAGED.contains(&name) {
            return Err(format!("{name} is not a switch the engine reads"));
        }
        let bad = || format!("{name}={value}: not a value the engine takes");
        let flag = || -> Result<bool, String> {
            match value.to_ascii_lowercase().as_str() {
                "1" | "on" | "true" | "yes" => Ok(true),
                "0" | "off" | "false" | "no" => Ok(false),
                _ => Err(bad()),
            }
        };
        match name {
            "VICTORY_OUTPUT" => {
                if clear {
                    self.output_resolution = "2560x1440".into();
                } else if OUTPUT_RESOLUTIONS.contains(&value) {
                    self.output_resolution = value.into();
                } else {
                    return Err(bad());
                }
            }
            "VICTORY_FULLSCREEN" => self.fullscreen = clear || flag()?,
            "VICTORY_PANEL" => self.perf_panel = clear || flag()?,
            "VICTORY_DLSS_FG" => {
                self.dlss_fg =
                    if clear || value.eq_ignore_ascii_case("off") || value == "0" || value == "1" {
                        DlssFgMode::Off
                    } else {
                        match value.trim_start_matches(['x', 'X']) {
                            "2" => DlssFgMode::X2,
                            "3" => DlssFgMode::X3,
                            "4" => DlssFgMode::X4,
                            "6" => DlssFgMode::X6,
                            _ => return Err(bad()),
                        }
                    };
            }
            "VICTORY_TEXTURE_ROOM_PERCENT" => {
                self.texture_room_percent = if clear {
                    95
                } else {
                    value.parse::<u32>().map_err(|_| bad())?.clamp(50, 97)
                };
            }
            "VICTORY_TEXTURE_POOL_SPARES" => {
                self.texture_pool_spares = if clear {
                    8
                } else {
                    value.parse::<u32>().map_err(|_| bad())?.clamp(2, 64)
                };
            }
            "VICTORY_TEXTURE_PARTIAL_FRAMES" => {
                self.texture_partial_frames = if clear {
                    6
                } else {
                    value.parse::<u32>().map_err(|_| bad())?.clamp(1, 60)
                };
            }
            "VICTORY_TEXTURE_STAGE_MS" => {
                self.texture_stage_ms = if clear {
                    16
                } else {
                    value.parse::<u32>().map_err(|_| bad())?.clamp(4, 40)
                };
            }
            "VICTORY_RENDER_SCALE" => {
                self.render_scale = if clear {
                    None
                } else {
                    let v: f32 = value.parse().map_err(|_| bad())?;
                    if !(v.is_finite() && (0.5..=1.0).contains(&v)) {
                        return Err(bad());
                    }
                    Some(v)
                };
            }
            "VICTORY_TITLE_USED_MB" => {
                self.honest_title_memory = clear || value.eq_ignore_ascii_case("title");
            }
            "VICTORY_WIDE_COPY" => self.wide_copy = clear || flag()?,
            "VICTORY_PORT_JOURNAL" => self.port_journal = clear || flag()?,
            "VICTORY_JOIN_BARRIERS" => self.join_barriers = clear || flag()?,
            "VICTORY_D3D12_DRED" => {
                self.dred_light = if clear || value.eq_ignore_ascii_case("light") {
                    true
                } else {
                    flag()?
                };
            }
            "VICTORY_SUBMIT_FRAMES" => {
                self.submit_frames = if clear {
                    2
                } else {
                    value.parse::<u32>().map_err(|_| bad())?.clamp(1, 3)
                };
            }
            "VICTORY_CARD_BUFFERS_MB" => {
                self.card_buffers_mb = if clear {
                    1536
                } else {
                    value.parse::<u64>().map_err(|_| bad())?.min(8192)
                };
            }
            "VICTORY_CARD_WINDOWS_MB" => {
                self.card_windows_mb = if clear {
                    1024
                } else {
                    value.parse::<u64>().map_err(|_| bad())?.min(8192)
                };
            }
            "VICTORY_PIPELINE_WAIT_MS" => {
                self.pipeline_wait_ms = if clear {
                    None
                } else {
                    Some(value.parse::<u64>().map_err(|_| bad())?.min(5000))
                };
            }
            "VICTORY_LOD_BIAS" => {
                self.lod_bias = if clear {
                    None
                } else {
                    let v: f32 = value.parse().map_err(|_| bad())?;
                    if !v.is_finite() {
                        return Err(bad());
                    }
                    Some(v.clamp(-3.0, 2.0))
                };
            }
            "VICTORY_MOUSE_SENSITIVITY" => {
                self.mouse_sensitivity = if clear {
                    None
                } else {
                    let v: f32 = value.parse().map_err(|_| bad())?;
                    if !(v.is_finite() && v > 0.0) {
                        return Err(bad());
                    }
                    Some(v.clamp(0.1, 10.0))
                };
            }
            "VICTORY_CACHE_DIR" => {
                self.cache_dir = if clear { String::new() } else { value.into() };
            }
            "VICTORY_DATA_DIR" => {
                self.data_dir = if clear { String::new() } else { value.into() };
            }
            "VICTORY_XG_DLL" => {
                self.gdkx_path = if clear { String::new() } else { value.into() };
                self.use_gdkx = !clear;
            }
            "VICTORY_XG_MODE" => {
                self.use_gdkx = !clear && !value.eq_ignore_ascii_case("builtin");
            }
            "VICTORY_BVH_BUILDER" => {
                self.bvh_ray_tracing = !clear && flag()?;
                if self.bvh_ray_tracing {
                    self.reflections = false;
                }
            }
            "VICTORY_BVH_QUARANTINE" => {
                self.bvh_quarantine = !clear && flag()?;
            }
            _ => {
                if clear {
                    self.extra_env.remove(name);
                } else {
                    self.extra_env.insert(name.to_string(), value.to_string());
                }
            }
        }
        Ok(())
    }

    pub fn set_key(&mut self, key: &str, value: &str) -> Result<(), String> {
        let key = key.trim();
        if key.is_empty() || key == "version" {
            return Err(format!("{key}: not a setting that can be set"));
        }
        let mut doc = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        let mut slot = &mut doc;
        for part in key.split('.') {
            slot = slot
                .as_object_mut()
                .and_then(|o| o.get_mut(part))
                .ok_or_else(|| format!("{key} is not a launcher setting"))?;
        }
        let parsed = serde_json::from_str(value.trim())
            .unwrap_or_else(|_| serde_json::Value::String(value.trim().to_string()));
        *slot = parsed;
        let next: Profile =
            serde_json::from_value(doc).map_err(|e| format!("{key}={value}: {e}"))?;
        *self = next;
        Ok(())
    }

    pub fn cache_override(&self) -> Option<(PathBuf, &'static str)> {
        let fallback = portable_root().map(|r| r.join("cache"));
        match fallback.as_deref() {
            Some(f) => pick_dir(&self.cache_dir, f),
            None => pick_dir(&self.cache_dir, Path::new("")),
        }
    }

    pub fn data_override(&self) -> Option<(PathBuf, &'static str)> {
        let fallback = portable_root().map(|r| r.join("data"));
        match fallback.as_deref() {
            Some(f) => pick_dir(&self.data_dir, f),
            None => pick_dir(&self.data_dir, Path::new("")),
        }
    }

    pub fn cache_folder(&self, workdir: Option<&Path>) -> Folder {
        let (path, how) = self.cache_override().unwrap_or_else(|| {
            let _ = workdir;
            (self.port_cache_dir(), "engine")
        });
        Folder {
            path: path.display().to_string(),
            how,
        }
    }

    pub fn data_folder(&self, workdir: Option<&Path>) -> Folder {
        let (path, how) = self
            .data_override()
            .unwrap_or_else(|| (engine_dir(workdir, "data_dir", "data"), "engine"));
        Folder {
            path: path.display().to_string(),
            how,
        }
    }

    /// Migrates v1/v2 profiles cleanly to v3 (Vertex-AXX defaults).
    pub fn upgrade(&mut self) -> bool {
        if self.version >= PROFILE_VERSION {
            return false;
        }
        let keep_game = self.game_exe.clone();
        let keep_sens = self.mouse_sensitivity;
        let keep_vol = self.music_volume;
        let keep_muted = self.muted;
        let keep_lossless = self.lossless.clone();
        // OdysseyVI: older saved profiles restart from the tuned Performance mode.
        *self = first_run();
        if !keep_game.trim().is_empty() && Path::new(&keep_game).is_file() {
            self.game_exe = keep_game;
        }
        self.mouse_sensitivity = keep_sens.or(Some(1.0));
        self.music_volume = keep_vol;
        self.muted = keep_muted;
        self.lossless = keep_lossless;
        self.lossless.start_with_game = false;
        self.version = PROFILE_VERSION;
        true
    }

    /// Arguments for `vertex-axx.exe run` (exact Vice-Tay/AnyXboxX CLI).
    pub fn run_args(&self, game: &Path) -> Vec<String> {
        vec![
            "run".into(),
            game.display().to_string(),
            "--execute".into(),
            "--console".into(),
            self.effective_console().arg().into(),
        ]
    }

    /// Arguments for `vertex-axx.exe warm` (pre-builds recorded host pipelines).
    pub fn prebuild_args(&self, _game: &Path) -> Vec<String> {
        let mut args = vec!["warm".into()];
        if !self.prebuild_all {
            args.push("--used".into());
        }
        args
    }

    /// Arguments for `vertex-axx.exe shaders <game_dir>` (pre-translates all shaders on disk).
    pub fn shader_prebuild_args(&self, game: &Path) -> Vec<String> {
        let dir = game.parent().unwrap_or(game);
        vec!["shaders".into(), dir.display().to_string()]
    }

    pub fn reset(&mut self) {
        let keep = self.clone();
        *self = Profile {
            victory_exe: keep.victory_exe,
            game_exe: keep.game_exe,
            lossless: keep.lossless,
            cache_dir: keep.cache_dir,
            data_dir: keep.data_dir,
            dlss_sdk_dir: keep.dlss_sdk_dir,
            gdkx_path: keep.gdkx_path,
            ingame_hotkey: keep.ingame_hotkey,
            music_volume: keep.music_volume,
            muted: keep.muted,
            show_log: keep.show_log,
            best_seen: keep.best_seen,
            ..Profile::default()
        };
    }

    /// Applies one of the 4 distinct, verified Graphics Modes.
    ///
    /// Every preset genuinely changes output resolution, internal render scale
    /// (for both DLSS SR and the title's own upscaler), texture LOD bias,
    /// streaming budgets, VRAM pool reserves, and GPU barrier / DRED tuning.
    pub fn apply_preset(&mut self, preset: Preset) {
        self.preset = preset;
        self.console = preset.required_console().unwrap_or(Console::SeriesX);
        // Proven bottleneck fixes active across all modes:
        self.honest_title_memory = true;
        self.wide_copy = true;
        self.port_journal = true;
        self.join_barriers = true;
        self.submit_frames = 2;
        self.reflections = false;
        self.bvh_ray_tracing = false;
        self.bvh_quarantine = false;
        self.extra_env.clear();
        match preset {
            Preset::Performance => {
                // 30+ FPS with sharp textures on Series S:
                // Series S console profile (fewer draw calls & lighter scene LODs) + unlocked
                // settings.xml (low shadows/LOD, AF 8x, VSync off), 1080p output, 67% DLSS Quality
                // (1280x720 internal with DLSS Preset K Transformer instead of mushy 1113x626 CNN),
                // fast 4-frame mip sharpening & generous texture staging so textures stay crisp,
                // DRED off (-1..2 ms), aggressive send/staging trims + beside copies + 256 KB back cap.
                //
                // OdysseyVI (RTX 3070 Ti 8 GB / Ryzen 5 7600X / 24 GB):
                // - LOD bias -0.58: log2(0.6667), the right amount for a 2/3 render scale (the old
                //   -0.79 belongs to the 0.58 scale and over-sharpens at 2/3).
                // - Room 90 %, 6 spares: the project's own 8 GB entry in best.json (room for
                //   Windows on 8 GB). Mip check every 6 frames and 16 ms of texture staging a
                //   frame (the Balanced values): v1's 12 frames / 12 ms made textures arrive
                //   late (blurry roads in play), so they are back near the original 4 / 18.
                // - Card buffers 1024 MB / windows 768 MB: the Performance row of the README. With
                //   `VICTORY_CARD_RESERVE_BUDGETS=1` these are reserved in full out of the texture
                //   room, so on 8 GB they are kept smaller than on a 12 GB card.
                self.output_resolution = "1920x1080".into();
                self.dlss = DlssMode::Quality;
                self.render_scale = Some(0.6667);
                self.lod_bias = Some(-0.58);
                self.texture_room_percent = 90;
                self.texture_pool_spares = 6;
                // OdysseyVI: half-streamed textures are read again every 3 frames (was 6),
                // so newly streamed levels show sooner while driving.
                self.texture_partial_frames = 3;
                // OdysseyVI: 24 ms (was 16): textures were queued by the thousand.
                self.texture_stage_ms = 24;
                self.card_buffers_mb = 1024;
                self.card_windows_mb = 768;
                self.pipeline_wait_ms = Some(6);
                self.dred_light = false;
            }
            Preset::Balanced => {
                // Best all-round for 12 GB GPUs at 1440p:
                // 2560x1440 output, 1707x960 internal (DLSS Quality or 2/3 native),
                // matched -0.58 LOD bias, fast 6-frame mip sharpening.
                self.output_resolution = "2560x1440".into();
                self.dlss = DlssMode::Quality;
                self.render_scale = Some(0.6667);
                self.lod_bias = Some(-0.58);
                self.texture_room_percent = 95;
                self.texture_pool_spares = 8;
                self.texture_partial_frames = 6;
                self.texture_stage_ms = 16;
                self.card_buffers_mb = 1536;
                self.card_windows_mb = 1024;
                self.pipeline_wait_ms = Some(16);
                self.dred_light = true;
            }
            Preset::HighQuality => {
                // Full native 1440p (1.0x internal, DLAA or native 1.0x render scale),
                // aggressive texture streaming & sharpening, larger buffer budgets.
                self.output_resolution = "2560x1440".into();
                self.dlss = DlssMode::Dlaa;
                self.render_scale = Some(1.0);
                self.lod_bias = Some(-0.50);
                self.texture_room_percent = 96;
                self.texture_pool_spares = 12;
                self.texture_partial_frames = 4;
                self.texture_stage_ms = 20;
                self.card_buffers_mb = 2048;
                self.card_windows_mb = 1280;
                self.pipeline_wait_ms = None;
                self.dred_light = true;
            }
            Preset::Native4k => {
                // Full native 4K (3840x2160 at 1.0x internal, DLAA or native 1.0x).
                // Automatically triggers 2.25x RT heap & pool expansion in resolution.rs.
                self.output_resolution = "3840x2160".into();
                self.dlss = DlssMode::Dlaa;
                self.render_scale = Some(1.0);
                self.lod_bias = Some(-0.25);
                self.texture_room_percent = 96;
                self.texture_pool_spares = 16;
                self.texture_partial_frames = 4;
                self.texture_stage_ms = 24;
                self.card_buffers_mb = 2048;
                self.card_windows_mb = 1280;
                self.pipeline_wait_ms = None;
                self.dred_light = true;
            }
        }
    }
}

/// OdysseyVI 1.1: the community fixes the launcher can switch: key, variable, value when on.
/// (Timed screenshots are the launcher's own and set nothing.)
/// OdysseyVI 1.1.3B11: Easy graphics' shadow levels, `(VICTORY_AMBIENT, VICTORY_AMBIENT_SHADE)`:
/// the share of the light around that the stand-in for the traced bounce light gives a point
/// (0.8 in the baseline), and how much creases darken it (strength, radius in metres; 1, 0.6).
/// Only without ray tracing, where the stand-in is on; with it, the game's own light.
pub const SHADOW_LIGHT: [(&str, &str); 3] = [("0.8", "1,0.6"), ("1.15", "0.75,0.6"), ("1.5", "0.5,0.6")];

pub const COMMUNITY: &[(&str, &str, &str)] = &[
    ("bcpack_fixes", "VICTORY_BCPACK_FIXES", "1"),
    ("oom_retry", "VICTORY_TEXTURE_OOM_RETRY", "1"),
    ("residency_priority", "VICTORY_RESIDENCY_PRIORITY", "1"),
    ("early_exposure", "VICTORY_EARLY_EXPOSURE", "1"),
    ("srgb_view_cast", "VICTORY_SRGB_VIEW_CAST", "1"),
    ("xma_priority", "VICTORY_XMA_PRIORITY", "1"),
    ("stats_file", "VICTORY_FRAMETIME_DUMP", ""),
    ("map_group", "VICTORY_MAP_GROUP", "1"),
    ("budget_low", "VICTORY_BUDGET_LOW", "1"),
    ("pressure_skip", "VICTORY_TEXTURE_PRESSURE_SKIP", "1"),
    ("fresh_first", "VICTORY_QUEUE_FRESH_FIRST", "1"),
    ("shrink", "VICTORY_TEXTURE_SHRINK", "1"),
    ("defrag", "VICTORY_TEXTURE_DEFRAG", "1"),
    // OdysseyVI 1.1.1B4: shared memory (the console's CPU and card share one memory; a PC's don't).
    ("wc_bar", "VICTORY_WC_BAR", "1"),
    ("inplace_readonly", "VICTORY_INPLACE_READONLY", "1"),
    ("windows_bar", "VICTORY_WINDOWS_BAR_MB", "1024"),
    // OdysseyVI 1.1.1B5: the freezes when driving.
    ("buffer_pool", "VICTORY_BUFFER_POOL", "1"),
    // OdysseyVI 1.1.1B16: textures sharpen sooner (set below, over the profile's own figures).
    ("fast_textures", "VICTORY_TEXTURE_LOOK_MS", "250"),
    // OdysseyVI 1.1.1B17: from readmet3xt-lab/foxhound and trustno1-coder/VIctory-NVIDIA (GPL-3.0).
    ("card_batch", "VICTORY_CARD_BATCH", "1"),
    ("terrain_fix", "VICTORY_UNORDERED_NOW_KB", "1024"),
    // OdysseyVI 1.1.3B42: beach sand's mesh draws run one-dimensional (on by default); this turns it off.
    ("sand_draws_off", "VICTORY_MESH_ONE_DIM", "0"),
    ("shader_upgrades", "VICTORY_HOST_FLOAT", "23"),
    // OdysseyVI 1.1.1B18: the water's dark blocks (foxhound 85b56b9).
    ("water_fix", "VICTORY_WATER_LOCAL_PLAIN", "1"),
    // OdysseyVI 1.1.1B19: decoded textures and data kept on disk (the folder is set below).
    ("decoded_cache", "VICTORY_DECODED_CACHE", ""),
    // OdysseyVI 1.1.1B20: a log of every streaming read, to work out the texture packs' layout.
    ("stream_record", "VICTORY_DSTORAGE_LOG", ""),
    ("ram_saver", "VICTORY_TEXTURE_STORE_KEPT_MB", "128"),
    // OdysseyVI 1.1.3B1: the graphics card's memory (an 8 GB card was 1.4 GB over its budget).
    ("empty_blocks", "VICTORY_TEXTURE_EMPTY_BLOCKS", "1"),
    ("sweep_fast", "VICTORY_SWEEP_FAST", "1"),
    ("squeeze_old", "VICTORY_TEXTURE_SQUEEZE_OLD", "1"),
    // OdysseyVI 1.1.3B2: black ground (VIctory-NVIDIA c9c53541).
    ("neutral_slots", "VICTORY_NEUTRAL_SLOTS", "1"),
    // OdysseyVI 1.1.3B3: the keyboard's steering eased in (off by default now: see keyboard_events.rs).
    ("smooth_steer", "VICTORY_STEER_RAMP_MS", "110"),
    ("mouse_with_pads", "VICTORY_MOUSE_WITH_PADS", "1"),
    // OdysseyVI 1.1.3B4: every shader write copied back (and the two size limits left out, above).
    ("full_copy_back", "VICTORY_WC_NO_BACK", "0"),
    // OdysseyVI 1.1.3B10: holding R mashes it (hotwiring).
    ("mash_r", "VICTORY_MASH_KEYS", "R"),
    // OdysseyVI 1.1.3B11: F6 switches precise sticks (lockpicking, hotwiring).
    ("precise_sticks", "VICTORY_PRECISE_KEY", "F6"),
    // OdysseyVI 1.1.3B15: textures streamed in through a second view of their pages (black sand).
    ("alias_textures", "VICTORY_ALIAS_TEXTURES", "1"),
    // OdysseyVI 1.1.3B20: frame generation waits a little for the frame's depth and motion.
    ("fg_wait", "VICTORY_FSR_FG_WAIT_MS", "8"),
    // OdysseyVI 1.1.3B28: the trainer holds every spawn group empty from the start (Trainer page).
    ("trainer_empty", "VICTORY_TRAINER_EMPTY", "1"),
    // OdysseyVI 1.1.3B33: no traffic, and no pedestrians, on their own (Trainer page).
    ("trainer_no_traffic", "VICTORY_TRAINER_NO_TRAFFIC", "1"),
    ("trainer_no_people", "VICTORY_TRAINER_NO_PEOPLE", "1"),
    // OdysseyVI 1.1.3B39: the script-command recorder (Trainer page).
    ("trainer_record", "VICTORY_TRAINER_RECORD", "1"),
    // OdysseyVI 1.1.3B43: the trainer's features inside the game's scripts are on unless this is (Trainer page).
    ("trainer_script_off", "VICTORY_TRAINER_SCRIPT", "0"),
];

pub fn launcher_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("OdysseyVI");
    // OdysseyVI 1.0.4: the folder was `Vertex`; moved once, so nothing is lost.
    static MOVED: std::sync::Once = std::sync::Once::new();
    MOVED.call_once(|| {
        let old = base.join("Vertex");
        if !dir.exists() && old.is_dir() {
            let _ = std::fs::rename(&old, &dir);
        }
    });
    dir
}

pub fn profile_path() -> PathBuf {
    launcher_dir().join("launcher.json")
}

/// The profile of a first launch (no saved profile yet, or one that cannot be read).
/// OdysseyVI starts in Performance mode, the one made for an 8 GB card, with the
/// performance panel on (shown by engines built with the HUD), instead of the
/// 12 GB Balanced default.
pub fn first_run() -> Profile {
    let mut p = Profile::default();
    p.apply_preset(Preset::Performance);
    p.perf_panel = true;
    p
}

pub fn load() -> Profile {
    let mut p: Profile = std::fs::read_to_string(profile_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(first_run);
    let upgraded = p.upgrade();
    if p.normalize_console() || upgraded {
        let _ = save(&p);
    }
    p
}

pub fn save(profile: &Profile) -> Result<(), String> {
    let dir = launcher_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?;
    let path = profile_path();
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text).map_err(|e| format!("{}: {e}", temp.display()))?;
    std::fs::rename(&temp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

fn replace_xml_value(xml: &mut String, tag: &str, value: &str) -> bool {
    let needle = format!("<{tag} value=\"");
    let Some(start) = xml.find(&needle) else {
        return false;
    };
    let val_start = start + needle.len();
    let Some(rel_end) = xml[val_start..].find('"') else {
        return false;
    };
    let val_end = val_start + rel_end;
    if &xml[val_start..val_end] == value {
        return false;
    }
    xml.replace_range(val_start..val_end, value);
    true
}

fn replace_xml_block_wh(xml: &mut String, block: &str, w: &str, h: &str) -> bool {
    let open = format!("<{block}>");
    let close = format!("</{block}>");
    let Some(start) = xml.find(&open) else {
        return false;
    };
    let inner_start = start + open.len();
    let Some(rel_close) = xml[inner_start..].find(&close) else {
        return false;
    };
    let inner_end = inner_start + rel_close;
    let mut inner = xml[inner_start..inner_end].to_string();
    let changed_w = replace_xml_value(&mut inner, "width", w);
    let changed_h = replace_xml_value(&mut inner, "height", h);
    if !changed_w && !changed_h {
        return false;
    }
    xml.replace_range(inner_start..inner_end, &inner);
    true
}

fn replace_xml_inner_text(xml: &mut String, tag: &str, text: &str) -> bool {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let Some(start) = xml.find(&open) else {
        return false;
    };
    let inner_start = start + open.len();
    let Some(rel_close) = xml[inner_start..].find(&close) else {
        return false;
    };
    let inner_end = inner_start + rel_close;
    if &xml[inner_start..inner_end] == text {
        return false;
    }
    xml.replace_range(inner_start..inner_end, text);
    true
}

/// Syncs every title `settings.xml` under `<data_dir>\<title_id>\storage\settings\settings.xml`
/// to match the active Vertex profile:
/// - Matches `<resolutionFullscreen>` and `<uiResolution>` to `profile.output_resolution`
///   (fixes oversized 1.33x-2x menus per hotscarlett 0f6d106 + 2e58075).
/// - Unlocks console 30 FPS half-VSync (`vSync=0`, `frameRateLimit=0`, `desiredFPS=60`).
/// - Applies genuine per-preset graphics quality settings (anisotropic filtering, texture
///   mip upgrade rate, LOD/grass scale, RT dynamic shadows, shadow detail, SSRO, water
///   reflection resolution, decoration shift, motion blur, and video card description).
/// Creates a one-time `settings.xml.bak` backup before the first modification.
pub fn sync_title_settings_xml(data_dir: &Path, profile: &Profile) -> Vec<String> {
    let mut updated = Vec::new();
    let Ok(entries) = std::fs::read_dir(data_dir) else {
        return updated;
    };
    let (w_num, h_num) = parse_size(&profile.output_resolution).unwrap_or((2560, 1440));
    let w = w_num.to_string();
    let h = h_num.to_string();
    let card_desc = match profile.effective_console() {
        Console::SeriesS => "Xbox Series S",
        Console::SeriesX => "Xbox Series X",
    };

    // Per-preset real in-game graphics tuning (written to settings.xml).
    let (
        af,
        max_tex_up,
        lod_scale,
        grass_lod,
        rt_dyn_shadows,
        particle_shadows,
        alpha_shadows,
        ssro_samples,
        water_rx,
        water_ry,
        deco_shift,
        fsr_quality,
        quality_preset,
    ) = match profile.preset {
        Preset::Performance => (
            "16", "32", "0.650000", "0.250000", "false", "false", "false", "1", "256", "128", "1",
            "2", "0.000000",
        ),
        Preset::Balanced => (
            "16", "12", "1.000000", "0.850000", "false", "true", "true", "2", "512", "256", "0",
            "2", "1.000000",
        ),
        Preset::HighQuality => (
            "16", "16", "1.000000", "1.000000", "true", "true", "true", "2", "512", "256", "0",
            "3", "2.000000",
        ),
        Preset::Native4k => (
            "16", "16", "1.000000", "1.000000", "true", "true", "true", "2", "1024", "512", "0",
            "3", "2.000000",
        ),
    };

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let xml_path = dir.join("storage").join("settings").join("settings.xml");
        if !xml_path.is_file() {
            continue;
        }
        let Ok(mut text) = std::fs::read_to_string(&xml_path) else {
            continue;
        };
        let mut changed = false;
        changed |= replace_xml_block_wh(&mut text, "resolutionFullscreen", &w, &h);
        changed |= replace_xml_block_wh(&mut text, "uiResolution", &w, &h);
        changed |= replace_xml_value(&mut text, "vSync", "0");
        changed |= replace_xml_value(&mut text, "frameRateLimit", "0");
        changed |= replace_xml_value(&mut text, "desiredFPS", "60");
        changed |= replace_xml_value(&mut text, "anisotropicFiltering", af);
        changed |= replace_xml_value(&mut text, "maxTexUpgradesPerFrame", max_tex_up);
        changed |= replace_xml_value(&mut text, "lodScale", lod_scale);
        changed |= replace_xml_value(&mut text, "grassLod", grass_lod);
        changed |= replace_xml_value(&mut text, "rtDynamicShadows", rt_dyn_shadows);
        changed |= replace_xml_value(&mut text, "shadowParticleShadows", particle_shadows);
        changed |= replace_xml_value(&mut text, "shadowAlphaTintedShadows", alpha_shadows);
        changed |= replace_xml_value(&mut text, "ssroSampleCount", ssro_samples);
        changed |= replace_xml_value(&mut text, "waterReflectionResX", water_rx);
        changed |= replace_xml_value(&mut text, "waterReflectionResY", water_ry);
        changed |= replace_xml_value(&mut text, "motionBlur", "false");
        changed |= replace_xml_value(&mut text, "decorationResolutionShift", deco_shift);
        changed |= replace_xml_value(&mut text, "fsrQuality", fsr_quality);
        changed |= replace_xml_value(&mut text, "graphicsQualityPreset", quality_preset);
        changed |= replace_xml_inner_text(&mut text, "videoCardDescription", card_desc);

        if !changed {
            continue;
        }
        let bak_path = xml_path.with_extension("xml.bak");
        if !bak_path.exists() {
            let _ = std::fs::copy(&xml_path, &bak_path);
        }
        let tmp_path = xml_path.with_extension("xml.vertex-new");
        let write_ok = if std::fs::write(&tmp_path, text.as_bytes()).is_ok() {
            std::fs::rename(&tmp_path, &xml_path)
                .or_else(|_| std::fs::write(&xml_path, text.as_bytes()))
                .is_ok()
        } else {
            std::fs::write(&xml_path, text.as_bytes()).is_ok()
        };
        if write_ok {
            updated.push(xml_path.display().to_string());
        }
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;

    fn val_with_dlss(p: &Profile, name: &str, with_dlss: bool) -> Option<String> {
        let plugin = with_dlss.then(|| Path::new(r"C:\Vertex\bin\victory_dlss.dll"));
        p.env_for_with_dlss(None, None, 32, plugin)
            .into_iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    #[test]
    fn own_upscaler_lets_720p_through_and_lite_caps_textures() {
        let mut p = Profile::default();
        p.apply_preset(Preset::Performance);
        p.output_resolution = "1280x720".into();
        p.own_upscaler = "fallback".into();
        p.lite_mode = true;
        assert_eq!(val_with_dlss(&p, "VICTORY_OUTPUT", false).as_deref(), Some("1280x720"));
        assert_eq!(val_with_dlss(&p, "VICTORY_OWN_UPSCALER", false).as_deref(), Some("fallback"));
        assert_eq!(val_with_dlss(&p, "VICTORY_TEXTURE_MAX_SIZE", false).as_deref(), Some("1024"));
    }

    #[test]
    fn every_texture_kind_is_copied_back_again() {
        let mut p = Profile::default();
        p.community.insert("ocean_maps_only".into(), true);
        assert_eq!(val_with_dlss(&p, "VICTORY_TEXTURE_BACK", true), None);
    }

    #[test]
    fn easy_shadows_light_the_stand_in() {
        let mut p = Profile::default();
        assert_eq!(val_with_dlss(&p, "VICTORY_AMBIENT", true).as_deref(), Some("0.8"));
        assert_eq!(val_with_dlss(&p, "VICTORY_AMBIENT_SHADE", true), None);
        p.shadow_light = 2;
        assert_eq!(val_with_dlss(&p, "VICTORY_AMBIENT", true).as_deref(), Some("1.5"));
        assert_eq!(val_with_dlss(&p, "VICTORY_AMBIENT_SHADE", true).as_deref(), Some("0.5,0.6"));
        p.shadow_light = 9;
        assert_eq!(val_with_dlss(&p, "VICTORY_AMBIENT", true).as_deref(), Some("0.8"));
    }

    #[test]
    fn easy_texture_quality_wins_over_the_mode_and_lite() {
        let mut p = Profile::default();
        p.apply_preset(Preset::Performance);
        assert_eq!(val_with_dlss(&p, "VICTORY_TEXTURE_MAX_SIZE", true).as_deref(), Some("2048"));
        p.texture_max = 512;
        assert_eq!(val_with_dlss(&p, "VICTORY_TEXTURE_MAX_SIZE", true).as_deref(), Some("512"));
        p.lite_mode = true;
        p.texture_max = 16384;
        assert_eq!(val_with_dlss(&p, "VICTORY_TEXTURE_MAX_SIZE", true).as_deref(), Some("16384"));
        p.texture_max = 777;
        assert_eq!(val_with_dlss(&p, "VICTORY_TEXTURE_MAX_SIZE", true).as_deref(), Some("1024"));
    }

    #[test]
    fn below_1080p_without_dlss_stays_1080p() {
        let mut p = Profile::default();
        p.apply_preset(Preset::Performance);
        p.output_resolution = "1280x720".into();
        p.own_upscaler = "off".into();
        assert_eq!(val_with_dlss(&p, "VICTORY_OUTPUT", false).as_deref(), Some("1920x1080"));
        assert_eq!(val_with_dlss(&p, "VICTORY_OUTPUT", true).as_deref(), Some("1280x720"));
    }

    #[test]
    fn mismatched_profiles_use_the_presets_console_for_args_and_scales() {
        let mut p = Profile::default();
        p.apply_preset(Preset::Performance);
        p.console = Console::SeriesX;
        p.extra_env.insert("VICTORY_FFX_SCALE".into(), "0.5".into());
        assert_eq!(
            p.run_args(Path::new("game.exe")).last().unwrap(),
            "series-s"
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_FFX_SCALE", true).as_deref(),
            Some("0.58")
        );
        p.extra_env
            .insert("VICTORY_RENDER_SCALE".into(), "0.4".into());
        assert_eq!(
            val_with_dlss(&p, "VICTORY_RENDER_SCALE", false).as_deref(),
            Some("0.58")
        );
        assert!(p.normalize_console());
        assert_eq!(p.console, Console::SeriesS);

        for preset in [Preset::HighQuality, Preset::Native4k] {
            p.apply_preset(preset);
            p.console = Console::SeriesS;
            assert_eq!(
                p.run_args(Path::new("game.exe")).last().unwrap(),
                "series-x"
            );
        }

        p.apply_preset(Preset::Balanced);
        p.console = Console::SeriesS;
        assert!(!p.normalize_console());
        assert_eq!(
            p.run_args(Path::new("game.exe")).last().unwrap(),
            "series-s"
        );
    }

    #[test]
    fn presets_produce_distinct_working_configs_with_dlss() {
        let mut p = Profile::default();

        p.apply_preset(Preset::Performance);
        assert_eq!(p.console, Console::SeriesS);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", true).as_deref(),
            Some("1920x1080")
        );
        assert_eq!(val_with_dlss(&p, "VICTORY_UPSCALER", true), None);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_FFX_SCALE", true).as_deref(),
            Some("0.6667")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_DLSS_PRESET", true).as_deref(),
            Some("K")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_LOD_BIAS", true).as_deref(),
            Some("-0.58")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_D3D12_DRED", true).as_deref(),
            Some("0")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_JOIN_BARRIERS", true).as_deref(),
            Some("1")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_ROOM_PERCENT", true).as_deref(),
            Some("90")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_PARTIAL_FRAMES", true).as_deref(),
            Some("3")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_STAGE_MS", true).as_deref(),
            Some("24")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_DSTORAGE_PRIORITY", true).as_deref(),
            Some("above")
        );
        assert_eq!(val_with_dlss(&p, "VICTORY_E5_TARGETS", true), None);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_WINDOWS_BAR_MB", true).as_deref(),
            Some("1024")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_LOOK_MS", true).as_deref(),
            Some("1000")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_MAX_SIZE", true).as_deref(),
            Some("2048")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_CATCHUP", true).as_deref(),
            Some("1")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_WINDOW_BUDGET_MB", true).as_deref(),
            Some("2048")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_SCREEN_WAIT_MS", true).as_deref(),
            Some("500")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_PIPELINE_LOWEST", true).as_deref(),
            Some("0")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_DEV_OVERLAY", true).as_deref(),
            Some("1")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_MEMORY_MAP", true).as_deref(),
            Some("0")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_CARD_BUFFERS_MB", true).as_deref(),
            Some("1024")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_CARD_WINDOWS_MB", true).as_deref(),
            Some("768")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_PIPELINE_WAIT_MS", true).as_deref(),
            Some("6")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_SUBMIT_FRAMES", true).as_deref(),
            Some("2")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TITLE_USED_MB", true).as_deref(),
            Some("title")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_SEND_SPARE_MB", true).as_deref(),
            Some("128")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_STAGING_REST_MS", true).as_deref(),
            Some("250")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_STAGING_PACK", true).as_deref(),
            Some("1")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_COPY_BESIDE", true).as_deref(),
            Some("1")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_STORE_BESIDE", true).as_deref(),
            Some("1")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_GPU_BACK_MAX_KB", true).as_deref(),
            Some("256")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_WATER_TILE_SLOTS", true).as_deref(),
            Some("1")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_THREAD_TICKET", true).as_deref(),
            Some("1")
        );
        assert_eq!(val_with_dlss(&p, "VICTORY_REFLECT_SCREEN", true), None);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_AMBIENT_AIR", true).as_deref(),
            Some("1.5")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_CARD_AWAKE", true).as_deref(),
            Some("0")
        );

        p.apply_preset(Preset::Balanced);
        assert_eq!(p.console, Console::SeriesX);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", true).as_deref(),
            Some("2560x1440")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_UPSCALER", true).as_deref(),
            Some("7")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_FFX_SCALE", true).as_deref(),
            Some("0.6667")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_LOD_BIAS", true).as_deref(),
            Some("-0.58")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_D3D12_DRED", true).as_deref(),
            Some("light")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_ROOM_PERCENT", true).as_deref(),
            Some("95")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_STAGE_MS", true).as_deref(),
            Some("16")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_CARD_BUFFERS_MB", true).as_deref(),
            Some("1536")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_SEND_SPARE_MB", true).as_deref(),
            Some("256")
        );
        assert_eq!(val_with_dlss(&p, "VICTORY_TEXTURE_MAX_SIZE", true), None);
        assert_eq!(val_with_dlss(&p, "VICTORY_WINDOW_BUDGET_MB", true), None);
        assert_eq!(val_with_dlss(&p, "VICTORY_SCREEN_WAIT_MS", true), None);

        p.apply_preset(Preset::HighQuality);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", true).as_deref(),
            Some("2560x1440")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_FFX_SCALE", true).as_deref(),
            Some("1.0")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_LOD_BIAS", true).as_deref(),
            Some("-0.50")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_PARTIAL_FRAMES", true).as_deref(),
            Some("4")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_POOL_SPARES", true).as_deref(),
            Some("12")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_STAGE_MS", true).as_deref(),
            Some("20")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_CARD_BUFFERS_MB", true).as_deref(),
            Some("2048")
        );

        p.apply_preset(Preset::Native4k);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", true).as_deref(),
            Some("3840x2160")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_FFX_SCALE", true).as_deref(),
            Some("1.0")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_UPSCALER", true).as_deref(),
            Some("7")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_LOD_BIAS", true).as_deref(),
            Some("-0.25")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_ROOM_PERCENT", true).as_deref(),
            Some("96")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_POOL_SPARES", true).as_deref(),
            Some("16")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_TEXTURE_STAGE_MS", true).as_deref(),
            Some("24")
        );
        assert_eq!(
            serde_json::to_string(&Preset::Native4k).unwrap(),
            "\"native-4k\""
        );
    }

    #[test]
    fn presets_work_safely_without_dlss_plugin() {
        let mut p = Profile::default();

        // Without victory_dlss.dll, VICTORY_UPSCALER=7 MUST NOT be emitted on Series X
        // (the console FFX DLL rejects 1440p/4K contexts). Instead VICTORY_RENDER_SCALE
        // drives real internal resolution differences across all 4 presets.
        p.apply_preset(Preset::Performance);
        assert_eq!(val_with_dlss(&p, "VICTORY_UPSCALER", false), None);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", false).as_deref(),
            Some("1920x1080")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_RENDER_SCALE", false).as_deref(),
            Some("0.6667")
        );

        p.apply_preset(Preset::Balanced);
        assert_eq!(val_with_dlss(&p, "VICTORY_UPSCALER", false), None);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", false).as_deref(),
            Some("2560x1440")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_RENDER_SCALE", false).as_deref(),
            Some("0.6667")
        );

        p.apply_preset(Preset::HighQuality);
        assert_eq!(val_with_dlss(&p, "VICTORY_UPSCALER", false), None);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", false).as_deref(),
            Some("2560x1440")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_RENDER_SCALE", false).as_deref(),
            Some("1.0")
        );

        p.apply_preset(Preset::Native4k);
        assert_eq!(val_with_dlss(&p, "VICTORY_UPSCALER", false), None);
        assert_eq!(
            val_with_dlss(&p, "VICTORY_OUTPUT", false).as_deref(),
            Some("3840x2160")
        );
        assert_eq!(
            val_with_dlss(&p, "VICTORY_RENDER_SCALE", false).as_deref(),
            Some("1.0")
        );
    }

    #[test]
    fn first_run_is_the_performance_mode() {
        let p = first_run();
        assert_eq!(p.preset, Preset::Performance);
        assert_eq!(p.console, Console::SeriesS);
        assert_eq!(p.output_resolution, "1920x1080");
        assert_eq!(p.lod_bias, Some(-0.58));
        assert!(p.perf_panel);
        assert_eq!(p.version, PROFILE_VERSION);
    }

    #[test]
    fn restart_signature_ignores_live_settings() {
        let mut p = Profile::default();
        let before = p.restart_signature();
        p.mouse_sensitivity = Some(2.5);
        p.mouse_invert_y = true;
        p.ingame_hotkey = "Win+F1".into();
        p.muted = true;
        assert_eq!(before, p.restart_signature());

        p.output_resolution = "1920x1080".into();
        assert_ne!(before, p.restart_signature());
    }

    #[test]
    fn run_and_warm_args_match_engine_cli() {
        let p = Profile::default();
        let game = Path::new(r"C:\Games\Title\master.exe");
        assert_eq!(
            p.run_args(game),
            [
                "run",
                r"C:\Games\Title\master.exe",
                "--execute",
                "--console",
                "series-x"
            ]
        );
        assert_eq!(p.prebuild_args(game), ["warm", "--used"]);
    }

    #[test]
    fn gdkx_env_only_emitted_when_enabled_and_installed() {
        let mut p = Profile::default();
        let fake_dll = Path::new(r"C:\Microsoft GDK\261000\gxdk\bin\xg_xs.dll");

        let find = |env: Vec<(String, String)>, key: &str| {
            env.into_iter().find(|(k, _)| k == key).map(|(_, v)| v)
        };

        // Disabled -> never emitted even when DLL is installed.
        p.use_gdkx = false;
        assert_eq!(
            find(
                p.env_for_with_plugins(None, None, 16, None, Some(fake_dll)),
                "VICTORY_XG_DLL"
            ),
            None
        );
        assert_eq!(
            find(
                p.env_for_with_plugins(None, None, 16, None, Some(fake_dll)),
                "VICTORY_XG_MODE"
            ),
            None
        );

        // Enabled but NOT installed -> must not emit broken paths.
        p.use_gdkx = true;
        assert_eq!(
            find(
                p.env_for_with_plugins(None, None, 16, None, None),
                "VICTORY_XG_DLL"
            ),
            None
        );
        assert_eq!(
            find(
                p.env_for_with_plugins(None, None, 16, None, None),
                "VICTORY_XG_MODE"
            ),
            None
        );

        // Enabled AND installed -> emits both VICTORY_XG_DLL and VICTORY_XG_MODE=real.
        let env = p.env_for_with_plugins(None, None, 16, None, Some(fake_dll));
        assert_eq!(
            find(env.clone(), "VICTORY_XG_DLL").as_deref(),
            Some(r"C:\Microsoft GDK\261000\gxdk\bin\xg_xs.dll")
        );
        assert_eq!(find(env, "VICTORY_XG_MODE").as_deref(), Some("real"));
    }

    #[test]
    fn detect_gdkx_finds_versioned_xg_xs_dll() {
        let dir = std::env::temp_dir().join(format!("vertex-gdkx-test-{}", std::process::id()));
        let bin = dir.join("261000").join("gxdk").join("bin");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&bin).unwrap();
        let dll = bin.join("xg_xs.dll");
        std::fs::write(&dll, b"stub").unwrap();

        let status = detect_gdkx(dir.to_str().unwrap(), None);
        assert!(status.installed);
        assert_eq!(status.source, "configured");
        assert_eq!(status.version.as_deref(), Some("261000"));
        assert_eq!(status.xg_dll.as_deref(), dll.to_str());

        let missing = detect_gdkx(dir.join("missing").to_str().unwrap(), None);
        assert!(!missing.installed);
        assert_eq!(missing.xg_dll, None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_title_settings_xml_applies_preset_and_unlocks_fps() {
        let dir = std::env::temp_dir().join(format!("vertex-xml-test-{}", std::process::id()));
        let settings_dir = dir.join("7952987A").join("storage").join("settings");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&settings_dir).unwrap();
        let xml_path = settings_dir.join("settings.xml");
        let sample = r#"<?xml version="1.0" encoding="UTF-8"?>
<rage__fwSystemSettingsCollection>
  <graphics>
    <anisotropicFiltering value="0" />
    <desiredFPS value="30" />
    <fsrQuality value="2" />
    <graphicsQualityPreset value="0.000000" />
  </graphics>
  <advancedGraphics>
    <decorationResolutionShift value="0" />
    <grassLod value="1.000000" />
    <lodScale value="1.000000" />
    <maxTexUpgradesPerFrame value="5" />
    <motionBlur value="true" />
    <rtDynamicShadows value="true" />
    <shadowAlphaTintedShadows value="true" />
    <shadowParticleShadows value="true" />
    <ssroSampleCount value="2" />
    <waterReflectionResX value="512" />
    <waterReflectionResY value="256" />
  </advancedGraphics>
  <video>
    <uiResolution>
      <width value="0" />
      <height value="0" />
    </uiResolution>
    <resolutionFullscreen>
      <width value="2560" />
      <height value="1440" />
    </resolutionFullscreen>
    <frameRateLimit value="30" />
    <vSync value="2" />
  </video>
  <videoCardDescription>Xbox Series X</videoCardDescription>
</rage__fwSystemSettingsCollection>"#;
        std::fs::write(&xml_path, sample).unwrap();

        let mut p = Profile::default();
        p.apply_preset(Preset::Performance);
        let updated = sync_title_settings_xml(&dir, &p);
        assert_eq!(updated.len(), 1);
        assert!(xml_path.with_extension("xml.bak").is_file());

        let perf_xml = std::fs::read_to_string(&xml_path).unwrap();
        assert!(perf_xml.contains("<vSync value=\"0\" />"));
        assert!(perf_xml.contains("<frameRateLimit value=\"0\" />"));
        assert!(perf_xml.contains("<desiredFPS value=\"60\" />"));
        assert!(perf_xml.contains("<anisotropicFiltering value=\"16\" />"));
        assert!(perf_xml.contains("<maxTexUpgradesPerFrame value=\"32\" />"));
        assert!(perf_xml.contains("<lodScale value=\"0.650000\" />"));
        assert!(perf_xml.contains("<grassLod value=\"0.250000\" />"));
        assert!(perf_xml.contains("<rtDynamicShadows value=\"false\" />"));
        assert!(perf_xml.contains("<ssroSampleCount value=\"1\" />"));
        assert!(perf_xml.contains("<waterReflectionResX value=\"256\" />"));
        assert!(perf_xml.contains("<motionBlur value=\"false\" />"));
        assert!(perf_xml.contains("<width value=\"1920\" />"));
        assert!(perf_xml.contains("<height value=\"1080\" />"));
        assert!(perf_xml.contains("<videoCardDescription>Xbox Series S</videoCardDescription>"));

        p.apply_preset(Preset::HighQuality);
        let updated2 = sync_title_settings_xml(&dir, &p);
        assert_eq!(updated2.len(), 1);
        let hq_xml = std::fs::read_to_string(&xml_path).unwrap();
        assert!(hq_xml.contains("<anisotropicFiltering value=\"16\" />"));
        assert!(hq_xml.contains("<maxTexUpgradesPerFrame value=\"16\" />"));
        assert!(hq_xml.contains("<rtDynamicShadows value=\"true\" />"));
        assert!(hq_xml.contains("<lodScale value=\"1.000000\" />"));
        assert!(hq_xml.contains("<width value=\"2560\" />"));
        assert!(hq_xml.contains("<height value=\"1440\" />"));
        assert!(hq_xml.contains("<videoCardDescription>Xbox Series X</videoCardDescription>"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bvh_ray_tracing_emits_builder_without_forced_misses() {
        let mut p = Profile::default();
        p.bvh_ray_tracing = true;
        p.reflections = true; // BVH takes precedence and never forces misses
        let env = p.env_for_with_plugins(None, None, 16, None, None);
        let get = |k: &str| env.iter().find(|(ek, _)| ek == k).map(|(_, v)| v.as_str());
        assert_eq!(get("VICTORY_BVH_BUILDER"), Some("1"));
        assert_eq!(get("VICTORY_RT_RESOLVE"), Some("1"));
        assert_eq!(get("VICTORY_ACTIVATE_RAYS"), Some("1"));
        assert_eq!(get("VICTORY_BVH_MISS"), None);
        assert_eq!(get("VICTORY_BVH_QUARANTINE"), None);
        assert_eq!(get("VICTORY_AMBIENT_AIR"), None);

        p.bvh_quarantine = true;
        let env2 = p.env_for_with_plugins(None, None, 16, None, None);
        assert!(
            env2.iter()
                .any(|(k, v)| k == "VICTORY_BVH_QUARANTINE" && v == "1")
        );
    }

    #[test]
    fn dlss_frame_gen_and_lossless_multipliers_validate() {
        let mut p = Profile::default();
        assert_eq!(p.dlss_fg, DlssFgMode::Off);
        assert_eq!(val_with_dlss(&p, "VICTORY_DLSS_FG", true), None);

        p.dlss_fg = DlssFgMode::X4;
        assert_eq!(
            val_with_dlss(&p, "VICTORY_DLSS_FG", true).as_deref(),
            Some("4")
        );
        p.dlss_fg = DlssFgMode::X6;
        assert_eq!(
            val_with_dlss(&p, "VICTORY_DLSS_FG", true).as_deref(),
            Some("6")
        );

        p.set_env("VICTORY_DLSS_FG", "2").unwrap();
        assert_eq!(p.dlss_fg, DlssFgMode::X2);
        p.set_env("VICTORY_DLSS_FG", "off").unwrap();
        assert_eq!(p.dlss_fg, DlssFgMode::Off);

        let ls = Lossless {
            multiplier: 8,
            ..Lossless::default()
        }
        .clamped();
        assert_eq!(ls.multiplier, 8);
    }
}
