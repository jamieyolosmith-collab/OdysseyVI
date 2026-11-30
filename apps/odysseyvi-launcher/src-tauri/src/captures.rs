//! OdysseyVI 1.0.2: screenshots. The launcher takes them itself (the game
//! window, from the screen) into `Pictures\OdysseyVI`, and lists those with
//! Windows' own (Win+PrtScn into `Pictures\Screenshots`, Game Bar into
//! `Videos\Captures`), newest first, with small thumbnails it keeps in its
//! own folder.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::settings::launcher_dir;

type R<T> = Result<T, String>;

const MOST: usize = 30;
const EXTS: [&str; 3] = ["png", "jpg", "jpeg"];

fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn ps(script: &str) -> R<String> {
    let out = quiet(Command::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-STA",
        "-Command",
        script,
    ]))
    .output()
    .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .trim()
            .chars()
            .take(300)
            .collect());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn quote(p: &Path) -> String {
    p.display().to_string().replace('\'', "''")
}

/// Folders screenshots are looked for in: ours first.
pub fn folders() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        home.join("Pictures").join("OdysseyVI"),
        home.join("Pictures").join("Screenshots"),
        home.join("Videos").join("Captures"),
    ]
}

fn ours() -> PathBuf {
    folders()
        .into_iter()
        .next()
        .unwrap_or_else(|| launcher_dir().join("captures"))
}

#[derive(Serialize, Clone)]
pub struct Capture {
    pub path: String,
    pub name: String,
    /// Seconds since 1970.
    pub at: u64,
    /// A small JPEG as a data URL ("" when it could not be made).
    pub thumb: String,
    pub ours: bool,
}

fn thumb_path(image: &Path, at: u64) -> PathBuf {
    let lower = image.display().to_string().to_ascii_lowercase();
    let hash = lower.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    launcher_dir()
        .join("thumbs")
        .join(format!("{hash:016x}-{at}.jpg"))
}

pub fn list() -> Vec<Capture> {
    let mut found: Vec<(u64, PathBuf, bool)> = Vec::new();
    for (i, dir) in folders().into_iter().enumerate() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            let ext = p
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !EXTS.contains(&ext.as_str()) {
                continue;
            }
            let at = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            found.push((at, p, i == 0));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.truncate(MOST);
    // Thumbnails still to make, in one PowerShell run.
    let missing: Vec<(PathBuf, PathBuf)> = found
        .iter()
        .map(|(at, p, _)| (p.clone(), thumb_path(p, *at)))
        .filter(|(_, t)| !t.is_file())
        .collect();
    if !missing.is_empty() {
        let _ = std::fs::create_dir_all(launcher_dir().join("thumbs"));
        let pairs: Vec<String> = missing
            .iter()
            .map(|(p, t)| format!("@('{}','{}')", quote(p), quote(t)))
            .collect();
        let script = format!(
            "Add-Type -AssemblyName System.Drawing; foreach ($x in @({})) {{ try {{ $i = [Drawing.Image]::FromFile($x[0]); $w = 360; $h = [int]($i.Height * $w / $i.Width); $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.InterpolationMode = 'HighQualityBicubic'; $g.DrawImage($i, 0, 0, $w, $h); $b.Save($x[1], [Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $b.Dispose(); $i.Dispose() }} catch {{ }} }}",
            pairs.join(",")
        );
        let _ = ps(&script);
    }
    found
        .into_iter()
        .map(|(at, p, ours)| {
            let thumb = std::fs::read(thumb_path(&p, at))
                .map(|b| format!("data:image/jpeg;base64,{}", base64(&b)))
                .unwrap_or_default();
            Capture {
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                path: p.display().to_string(),
                at,
                thumb,
                ours,
            }
        })
        .collect()
}

/// Takes a screenshot of the screen the game is on (the primary one) into
/// `Pictures\OdysseyVI`.
pub fn take() -> R<String> {
    let dir = ours();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.Location, [Drawing.Point]::Empty, $s.Size); $f = Join-Path '{}' ('OdysseyVI-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.png'); $b.Save($f, [Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose(); $f",
        quote(&dir)
    );
    let path = ps(&script)?;
    if path.is_empty() {
        return Err("The screenshot could not be saved.".into());
    }
    Ok(path)
}

fn allowed(path: &str) -> bool {
    let p = Path::new(path);
    p.is_file() && folders().iter().any(|f| p.starts_with(f))
}

pub fn copy(path: &str) -> R<()> {
    if !allowed(path) {
        return Err("not a screenshot".into());
    }
    ps(&format!(
        "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $i = [Drawing.Image]::FromFile('{}'); [Windows.Forms.Clipboard]::SetImage($i); $i.Dispose()",
        quote(Path::new(path))
    ))
    .map(|_| ())
}

pub fn open(path: &str) -> R<()> {
    if !allowed(path) {
        return Err("not a screenshot".into());
    }
    crate::system::open(path)
}

pub fn open_folder() -> R<()> {
    let dir = ours();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::system::open(&dir.display().to_string())
}

pub fn delete(path: &str) -> R<()> {
    if !allowed(path) {
        return Err("not a screenshot".into());
    }
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
