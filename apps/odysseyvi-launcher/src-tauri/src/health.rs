//! OdysseyVI: checks before Play (memory, disk, where things run from), what
//! went wrong when a run ends early (read from its log), and a report zip
//! with what someone helping needs.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::launcher_dir;

type R<T> = Result<T, String>;

fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Hog {
    pub name: String,
    pub mb: u64,
}

#[derive(Serialize, Clone, Default)]
pub struct Preflight {
    pub free_ram_mb: u64,
    pub total_ram_mb: u64,
    /// The programs using the most memory (not Windows' own).
    pub hogs: Vec<Hog>,
    /// Free space on the drive of each path asked about, in MB (path, MB).
    pub free_disk_mb: Vec<(String, u64)>,
    /// Whether the launcher runs from a temporary folder (opened inside a zip).
    pub launcher_in_temp: bool,
    /// OdysseyVI 1.1: programs running that use the graphics card a lot (browsers, Discord, ...).
    pub gpu_apps: Vec<String>,
    /// OdysseyVI 1.1.3B7: the paths asked about that are on a hard drive (spinning disk).
    pub hard_drives: Vec<String>,
}

/// OdysseyVI 1.1: programs that commonly hold video memory and draw with the card while open.
const GPU_APPS: [(&str, &str); 12] = [
    ("chrome", "Chrome"),
    ("msedge", "Edge"),
    ("firefox", "Firefox"),
    ("opera", "Opera"),
    ("brave", "Brave"),
    ("Discord", "Discord"),
    ("Spotify", "Spotify"),
    ("wallpaper32", "Wallpaper Engine"),
    ("wallpaper64", "Wallpaper Engine"),
    ("obs64", "OBS"),
    ("Medal", "Medal"),
    ("NVIDIA Broadcast", "NVIDIA Broadcast"),
];

/// OdysseyVI 1.1: Windows and hardware settings worth checking (`None`: could not tell).
#[derive(Serialize, Clone, Default)]
pub struct PcTips {
    /// Hardware-accelerated GPU scheduling on.
    pub hags: Option<bool>,
    /// The page file is managed by Windows.
    pub pagefile_auto: Option<bool>,
    /// DDR generation (4 or 5) and the speed the memory runs at, MT/s.
    pub ram_ddr: Option<u32>,
    pub ram_mts: Option<u32>,
    /// Resizable BAR: the card's BAR1 size in MiB (256: off).
    pub bar_mb: Option<u64>,
}

pub fn pc_tips() -> PcTips {
    let script = r#"$h = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name HwSchMode -ErrorAction SilentlyContinue).HwSchMode;
$cs = Get-CimInstance Win32_ComputerSystem;
$m = Get-CimInstance Win32_PhysicalMemory | Select-Object -First 1;
$bar = $null;
$smi = Join-Path $env:SystemRoot 'System32\nvidia-smi.exe';
if (Test-Path $smi) { $o = (& $smi -q -d MEMORY) -join "`n"; if ($o -match 'BAR1 Memory Usage\s+Total\s+:\s+(\d+)\s+MiB') { $bar = [int64]$Matches[1] } }
[pscustomobject]@{ hags = $h; auto = $cs.AutomaticManagedPagefile; type = $m.SMBIOSMemoryType; mts = $m.ConfiguredClockSpeed; bar = $bar } | ConvertTo-Json -Compress"#;
    let mut out = PcTips::default();
    let Ok(o) = quiet(Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script])).output() else {
        return out;
    };
    let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) else {
        return out;
    };
    out.hags = v.get("hags").and_then(Value::as_u64).map(|x| x == 2);
    out.pagefile_auto = v.get("auto").and_then(Value::as_bool);
    out.ram_ddr = match v.get("type").and_then(Value::as_u64) {
        Some(26) => Some(4),
        Some(34) => Some(5),
        _ => None,
    };
    out.ram_mts = v.get("mts").and_then(Value::as_u64).filter(|&x| x > 0).map(|x| x as u32);
    out.bar_mb = v.get("bar").and_then(Value::as_u64);
    out
}

/// Programs that are Windows itself, not worth asking someone to close.
const SYSTEM: [&str; 14] = [
    "System",
    "Idle",
    "Memory Compression",
    "Registry",
    "svchost",
    "MsMpEng",
    "dwm",
    "csrss",
    "explorer",
    "lsass",
    "wininit",
    "services",
    "smss",
    "SearchHost",
];

pub fn in_temp(path: &str) -> bool {
    let p = path.to_ascii_lowercase().replace('/', "\\");
    p.contains("\\appdata\\local\\temp\\")
        || p.contains("\\rar$")
        || p.contains("\\7z") && p.contains("\\temp\\")
        || p.contains("\\windows\\temp\\")
}

pub fn preflight(paths: Vec<String>) -> Preflight {
    let letters: Vec<char> = paths
        .iter()
        .filter_map(|p| p.chars().next())
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let drives = letters
        .iter()
        .map(|c| format!("'{c}'"))
        .collect::<Vec<_>>()
        .join(",");
    let script = format!(
        "$os = Get-CimInstance Win32_OperatingSystem; \
         $p = Get-Process | Group-Object ProcessName | ForEach-Object {{ [pscustomobject]@{{ name = $_.Name; mb = [int64](($_.Group | Measure-Object WorkingSet64 -Sum).Sum / 1MB) }} }} | Sort-Object mb -Descending | Select-Object -First 14; \
         $d = @({drives}) | Where-Object {{ $_ }} | ForEach-Object {{ $x = Get-PSDrive -Name $_ -ErrorAction SilentlyContinue; if ($x) {{ [pscustomobject]@{{ drive = $_; mb = [int64]($x.Free / 1MB) }} }} }}; \
         $n = @(Get-Process | Select-Object -ExpandProperty ProcessName -Unique); \
         $k = @({drives}) | Where-Object {{ $_ }} | ForEach-Object {{ $l = $_; $dn = (Get-Partition -DriveLetter $l -ErrorAction SilentlyContinue | Select-Object -First 1).DiskNumber; if ($dn -ne $null) {{ $pd = Get-PhysicalDisk -ErrorAction SilentlyContinue | Where-Object {{ $_.DeviceId -eq [string]$dn }} | Select-Object -First 1; if ($pd) {{ [pscustomobject]@{{ drive = $l; media = [string]$pd.MediaType }} }} }} }}; \
         [pscustomobject]@{{ free = [int64]($os.FreePhysicalMemory / 1024); total = [int64]($os.TotalVisibleMemorySize / 1024); hogs = @($p); drives = @($d); names = $n; media = @($k) }} | ConvertTo-Json -Depth 4 -Compress"
    );
    let mut out = Preflight {
        launcher_in_temp: std::env::current_exe().is_ok_and(|e| in_temp(&e.display().to_string())),
        ..Preflight::default()
    };
    let Ok(o) = quiet(Command::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &script,
    ]))
    .output() else {
        return out;
    };
    let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) else {
        return out;
    };
    out.free_ram_mb = v.get("free").and_then(Value::as_u64).unwrap_or(0);
    out.total_ram_mb = v.get("total").and_then(Value::as_u64).unwrap_or(0);
    out.hogs = v
        .get("hogs")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|h| {
                    let name = h.get("name")?.as_str()?.to_string();
                    let mb = h.get("mb")?.as_u64()?;
                    let ours = ["victory", "Odyssey", "odysseyvi-launcher", "game_scarlett"]
                        .iter()
                        .any(|o| name.starts_with(o));
                    (!ours && !SYSTEM.iter().any(|s| s.eq_ignore_ascii_case(&name)) && mb >= 300)
                        .then_some(Hog { name, mb })
                })
                .take(5)
                .collect()
        })
        .unwrap_or_default();
    if let Some(names) = v.get("names").and_then(Value::as_array) {
        for (process, shown) in GPU_APPS {
            let running = names.iter().filter_map(Value::as_str).any(|n| n.eq_ignore_ascii_case(process));
            if running && !out.gpu_apps.iter().any(|x| x == shown) {
                out.gpu_apps.push(shown.to_string());
            }
        }
    }
    if let Some(ms) = v.get("media").and_then(Value::as_array) {
        for m in ms {
            let (Some(letter), Some(media)) = (
                m.get("drive").and_then(Value::as_str),
                m.get("media").and_then(Value::as_str),
            ) else {
                continue;
            };
            if !media.eq_ignore_ascii_case("HDD") {
                continue;
            }
            for p in &paths {
                if p.to_ascii_uppercase().starts_with(letter) && !out.hard_drives.contains(p) {
                    out.hard_drives.push(p.clone());
                }
            }
        }
    }
    if let Some(ds) = v.get("drives").and_then(Value::as_array) {
        for d in ds {
            let (Some(letter), Some(mb)) = (
                d.get("drive").and_then(Value::as_str),
                d.get("mb").and_then(Value::as_u64),
            ) else {
                continue;
            };
            for p in &paths {
                if p.to_ascii_uppercase().starts_with(letter) {
                    out.free_disk_mb.push((p.clone(), mb));
                }
            }
        }
    }
    out
}

/// What the last run's log says went wrong, as codes the launcher explains.
#[derive(Serialize, Clone, Default)]
pub struct Diagnosis {
    pub codes: Vec<String>,
    /// The log's last error line, if any (for "something else").
    pub last_error: String,
}

fn tail(path: &Path, bytes: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map_or(0, |m| m.len());
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(bytes)));
    let mut buf = Vec::new();
    let _ = f.take(bytes).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

fn head(path: &Path, bytes: u64) -> String {
    use std::io::Read;
    let Ok(f) = std::fs::File::open(path) else {
        return String::new();
    };
    let mut buf = Vec::new();
    let _ = f.take(bytes).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

/// OdysseyVI 1.1.3B7: what a session was like in the world, from its log's overlay lines (one
/// every 5 s) and texture queue lines. A line counts as in the world with 500 draws or more and
/// no pipelines being made (menus, loading and warm-ups left out).
#[derive(Serialize, Clone, Default)]
pub struct Summary {
    /// Minutes in the world.
    pub minutes: f64,
    pub avg_fps: Option<f64>,
    /// The lowest 30-second low the overlay gave.
    pub low_fps: Option<f64>,
    /// Share of the time in the world the card was over its budget, 0..100.
    pub over_vram_pct: Option<f64>,
    /// The most graphics memory used, and the budget then, in GB.
    pub vram_peak: Option<(f64, f64)>,
    /// The least of the PC's memory free, in GB.
    pub ram_free_low: Option<f64>,
    /// The most textures waiting for room at once.
    pub textures_waiting_most: Option<u64>,
}

fn number_after(line: &str, key: &str) -> Option<f64> {
    let rest = &line[line.find(key)? + key.len()..];
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn pair_after(line: &str, key: &str) -> Option<(f64, f64)> {
    let rest = &line[line.find(key)? + key.len()..];
    let (a, b) = rest.split_once('/')?;
    let end = b.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(b.len());
    Some((a.trim().parse().ok()?, b[..end].parse().ok()?))
}

pub fn summary(log: &Path) -> Summary {
    let Ok(text) = std::fs::read(log) else {
        return Summary::default();
    };
    let text = String::from_utf8_lossy(&text);
    let mut out = Summary::default();
    let (mut lines, mut fps_sum, mut over) = (0u32, 0.0, 0u32);
    for line in text.lines() {
        if let Some(at) = line.find(" waiting for their memory")
            && line.contains("textures picked by index, the queue:")
        {
            let head = &line[..at];
            if let Some(n) = head.rsplit(", ").next().and_then(|x| x.trim().parse::<u64>().ok()) {
                out.textures_waiting_most = Some(out.textures_waiting_most.unwrap_or(0).max(n));
            }
            continue;
        }
        // (The target is `victory_gpu::overlay: `, the message `overlay: ...`: the last one.)
        let Some(at) = line.rfind("overlay: ") else { continue };
        let line = &line[at + "overlay: ".len()..];
        let Some(fps) = line.split(' ').next().and_then(|x| x.parse::<f64>().ok()) else { continue };
        let draws = line.split(", ").find(|x| x.ends_with(" draws")).and_then(|x| x.trim_end_matches(" draws").parse::<u32>().ok());
        let making = number_after(line, "pipelines ").and_then(|_| {
            let rest = &line[line.find("pipelines ")?..];
            number_after(rest, "(")
        });
        if !(draws.is_some_and(|d| d >= 500) && making.is_some_and(|m| m == 0.0) && fps > 0.0) {
            continue;
        }
        lines += 1;
        fps_sum += fps;
        if let Some(low) = number_after(line, " low ") {
            out.low_fps = Some(out.low_fps.map_or(low, |x: f64| x.min(low)));
        }
        if let Some((used, budget)) = pair_after(line, "vram ") {
            if used > budget {
                over += 1;
            }
            if out.vram_peak.is_none_or(|(u, _)| used > u) {
                out.vram_peak = Some((used, budget));
            }
        }
        if let Some((used, total)) = pair_after(line, "ram ") {
            let free = (total - used).max(0.0);
            out.ram_free_low = Some(out.ram_free_low.map_or(free, |x: f64| x.min(free)));
        }
    }
    if lines > 0 {
        out.minutes = f64::from(lines) * 5.0 / 60.0;
        out.avg_fps = Some(fps_sum / f64::from(lines));
        out.over_vram_pct = Some(f64::from(over) * 100.0 / f64::from(lines));
    }
    out
}

pub fn diagnose(log: &Path) -> Diagnosis {
    let start = head(log, 256 << 10);
    let end = tail(log, 512 << 10);
    let all = format!("{start}\n{end}");
    let mut codes: Vec<String> = Vec::new();
    let mut add = |c: &str| {
        if !codes.iter().any(|x| x == c) {
            codes.push(c.to_string());
        }
    };
    if all.contains("Unsupported bit-flag")
        || all.contains("D3D12SDKVersion") && all.contains("refused")
    {
        add("win10_runtime");
    }
    if all.contains("does not support AVX2") {
        add("avx2");
    }
    if all.contains("host GPU failure")
        || all.contains("DEVICE_REMOVED")
        || all.contains("0x887a0005")
    {
        add("gpu_lost");
    }
    if all.contains("host memory pressure")
        || all.contains("out of memory")
        || all.contains("E_OUTOFMEMORY")
    {
        add("ram");
    }
    if all.lines().any(|l| l.contains("victory.exe") && in_temp(l))
        || all
            .lines()
            .any(|l| l.starts_with("VICTORY_GAME_DIR=") && in_temp(l))
    {
        add("temp_folder");
    }
    if all.contains("maxUpscaleSize must be") {
        add("fsr_size");
    }
    if all.contains("unhandled exception") || all.contains("EXCEPTION_ACCESS_VIOLATION") {
        add("crash");
    }
    let last_error = end
        .lines()
        .rev()
        .find(|l| l.contains(" ERROR ") || l.contains("unhandled exception"))
        .map(|l| l.chars().take(300).collect())
        .unwrap_or_default();
    Diagnosis { codes, last_error }
}

/// Puts the last log, the launcher's settings (without any token) and
/// `about` into a zip in Downloads, and returns its path.
pub fn report(log: &Path, about: &str) -> R<String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let tmp = launcher_dir().join(format!("report-{stamp}"));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = Vec::new();
    if log.is_file() {
        std::fs::copy(log, tmp.join("last-run.log")).map_err(|e| e.to_string())?;
        names.push("last-run.log".into());
    }
    let settings = launcher_dir().join("launcher.json");
    if settings.is_file() {
        let _ = std::fs::copy(&settings, tmp.join("launcher.json"));
        names.push("launcher.json".into());
    }
    std::fs::write(tmp.join("about.txt"), about).map_err(|e| e.to_string())?;
    names.push("about.txt".into());
    let home = std::env::var("USERPROFILE").map_err(|_| "no user folder")?;
    let downloads = PathBuf::from(home).join("Downloads");
    let _ = std::fs::create_dir_all(&downloads);
    let zip = downloads.join(format!("Odyssey-report-{stamp}.zip"));
    let ok = quiet(
        Command::new("tar.exe")
            .arg("-a")
            .arg("-cf")
            .arg(&zip)
            .arg("-C")
            .arg(&tmp)
            .args(&names),
    )
    .status()
    .is_ok_and(|s| s.success());
    let _ = std::fs::remove_dir_all(&tmp);
    if !ok {
        return Err("The report could not be made.".into());
    }
    Ok(zip.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_counts_the_world_from_overlay_lines() {
        let dir = std::env::temp_dir().join(format!("odyssey-summary-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("last-run.log");
        let line = |fps: &str, vram: &str, draws: u32, making: u32, low: &str| {
            format!(
                "2026-12-01T23:02:04.827805Z  INFO victory_gpu::overlay: overlay: {fps} fps 61.5 ms, cpu 99%, gpu 73%, ram 22.5/23.1 GB (process 14.0), vram {vram} GB, {draws} draws, 30 s high 24.9 low {low} avg 16.2, threads: lists x4.4/6, land x1.5/4, submit 77%, pipelines 4 ({making} making), cores busy>50%: 12/12\n"
            )
        };
        let text = [
            line("5.0", "3.0/6.8", 120, 0, "4.0"),
            line("20.0", "7.4/6.8", 7000, 0, "13.1"),
            line("30.0", "6.0/6.8", 6000, 0, "20.0"),
            line("12.0", "6.0/6.8", 6000, 300, "2.0"),
            "2026-12-01T23:02:05Z  INFO victory_gpu::host: textures picked by index, the queue: 14290 slots, 6852 of them due (the oldest written 5512 frames ago), 154 waiting for their memory, 0 uploaded in part\n".to_string(),
        ]
        .concat();
        std::fs::write(&log, text).unwrap();
        let s = summary(&log);
        let _ = std::fs::remove_dir_all(&dir);
        assert!((s.minutes - 10.0 / 60.0).abs() < 1e-9);
        assert_eq!(s.avg_fps, Some(25.0));
        assert_eq!(s.low_fps, Some(13.1));
        assert_eq!(s.over_vram_pct, Some(50.0));
        assert_eq!(s.vram_peak, Some((7.4, 6.8)));
        assert!(s.ram_free_low.is_some_and(|x| (x - 0.6).abs() < 1e-9));
        assert_eq!(s.textures_waiting_most, Some(154));
    }
}
