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
         [pscustomobject]@{{ free = [int64]($os.FreePhysicalMemory / 1024); total = [int64]($os.TotalVisibleMemorySize / 1024); hogs = @($p); drives = @($d) }} | ConvertTo-Json -Depth 4 -Compress"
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
