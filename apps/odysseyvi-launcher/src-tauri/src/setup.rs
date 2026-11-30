//! OdysseyVI: the home screen's Setup card. Says whether the things a PC
//! needs are there (Microsoft's Direct3D 12 runtime on Windows 10; Git, Rust
//! and the Visual Studio C++ Build Tools for building forks from the Market),
//! and installs them: winget in an administrator PowerShell window the user
//! can watch, and the Direct3D 12 runtime with the fork-tested script
//! (`scripts/get-d3d12.ps1`, built in), into the engine's `D3D12` folder.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::settings::launcher_dir;

type R<T> = Result<T, String>;

/// The script that fetches and checks Microsoft's D3D12 Agility SDK runtime
/// (from tiadiff/VIctory-NVIDIA-LowStutter).
const GET_D3D12: &str = include_str!("../../../../scripts/get-d3d12.ps1");

#[derive(Serialize, Clone)]
pub struct Item {
    /// "d3d12", "git", "rust", "vs", "webview".
    pub id: &'static str,
    pub installed: bool,
    /// Whether this PC needs it to play (not only to build forks).
    pub needed_to_play: bool,
    pub detail: String,
}

#[derive(Serialize, Clone)]
pub struct Status {
    pub windows_build: u32,
    pub windows_10: bool,
    pub has_winget: bool,
    pub items: Vec<Item>,
}

fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn on_path(exe: &str) -> bool {
    quiet(Command::new("where.exe").arg(exe))
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Windows' build number (19045: Windows 10 22H2; 22000 and up: Windows 11).
fn windows_build() -> u32 {
    let out = quiet(Command::new("cmd.exe").args(["/c", "ver"])).output();
    let text = out
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    // "Microsoft Windows [Version 10.0.19045.5131]"
    text.split("Version ")
        .nth(1)
        .and_then(|v| v.split('.').nth(2))
        .and_then(|b| b.trim_end_matches(']').trim().parse().ok())
        .unwrap_or(0)
}

/// The engine's folder (where `D3D12\D3D12Core.dll` goes).
fn engine_dir(victory_exe: &str) -> Option<PathBuf> {
    let found = crate::runner::find_victory(victory_exe).path?;
    Path::new(&found).parent().map(Path::to_path_buf)
}

fn has_cargo() -> bool {
    on_path("cargo")
        || std::env::var_os("USERPROFILE").is_some_and(|h| {
            Path::new(&h)
                .join(".cargo")
                .join("bin")
                .join("cargo.exe")
                .is_file()
        })
}

fn has_vs_cpp() -> bool {
    let Some(pf) = std::env::var_os("ProgramFiles(x86)") else {
        return false;
    };
    let vswhere = Path::new(&pf)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    if !vswhere.is_file() {
        return false;
    }
    quiet(Command::new(vswhere).args([
        "-products",
        "*",
        "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-property",
        "installationPath",
    ]))
    .output()
    .is_ok_and(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
}

pub fn status(victory_exe: &str) -> Status {
    let build = windows_build();
    let windows_10 = build > 0 && build < 22000;
    let d3d12 = engine_dir(victory_exe).map(|d| d.join("D3D12").join("D3D12Core.dll"));
    let d3d12_there = d3d12.as_ref().is_some_and(|p| p.is_file());
    let items = vec![
        Item {
            id: "d3d12",
            installed: d3d12_there || !windows_10,
            needed_to_play: windows_10,
            detail: if d3d12_there {
                "in the engine's D3D12 folder".into()
            } else if windows_10 {
                format!("Windows 10 (build {build}) needs it")
            } else {
                "Windows 11 has it built in".into()
            },
        },
        Item {
            id: "git",
            installed: on_path("git"),
            needed_to_play: false,
            detail: String::new(),
        },
        Item {
            id: "rust",
            installed: has_cargo(),
            needed_to_play: false,
            detail: String::new(),
        },
        Item {
            id: "vs",
            installed: has_vs_cpp(),
            needed_to_play: false,
            detail: String::new(),
        },
    ];
    Status {
        windows_build: build,
        windows_10,
        has_winget: on_path("winget"),
        items,
    }
}

/// The PowerShell that installs `id`.
fn script(id: &str, victory_exe: &str) -> R<String> {
    const W: &str = "--accept-source-agreements --accept-package-agreements";
    let winget = |pkg: &str, extra: &str| format!("winget install -e --id {pkg} {W} {extra}\n");
    let refresh = "$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')\n";
    let vs = winget(
        "Microsoft.VisualStudio.2022.BuildTools",
        "--override \"--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --add Microsoft.VisualStudio.Component.Windows11SDK.22621 --includeRecommended\"",
    );
    let body = match id {
        "git" => winget("Git.Git", ""),
        "rust" => format!(
            "{}{refresh}rustup default stable\n",
            winget("Rustlang.Rustup", "")
        ),
        "vs" => vs,
        "build-all" => format!(
            "{}{}{}{refresh}rustup default stable\n",
            winget("Git.Git", ""),
            winget("Rustlang.Rustup", ""),
            vs
        ),
        "d3d12" => {
            let dir = engine_dir(victory_exe)
                .ok_or("The engine (victory.exe) wasn't found.")?
                .join("D3D12");
            let path = launcher_dir().join("setup").join("get-d3d12.ps1");
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&path, GET_D3D12).map_err(|e| e.to_string())?;
            format!(
                "& '{}' -To '{}'\n",
                path.display().to_string().replace('\'', "''"),
                dir.display().to_string().replace('\'', "''")
            )
        }
        _ => return Err("unknown item".into()),
    };
    Ok(format!(
        "$Host.UI.RawUI.WindowTitle = 'Odyssey setup'\n\
         Write-Host 'Odyssey setup: installing. This window shows what happens.' -ForegroundColor Cyan\n\
         {body}\
         Write-Host ''\n\
         Write-Host 'Done. Close this window and press Check again in the launcher.' -ForegroundColor Green\n\
         Write-Host '(Rust and the Build Tools may need a restart of Windows before building.)'\n"
    ))
}

/// Opens an administrator PowerShell window that installs `id` (Windows
/// asks the user to allow it). Returns at once.
pub fn install(id: &str, victory_exe: &str) -> R<()> {
    if id != "d3d12" && !on_path("winget") {
        return Err("winget (App Installer) is missing: get \"App Installer\" from the Microsoft Store first.".into());
    }
    let text = script(id, victory_exe)?;
    let dir = launcher_dir().join("setup");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("install-{id}.ps1"));
    // A BOM so Windows PowerShell 5 reads it as UTF-8.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(text.as_bytes());
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    // The elevated window runs `& '<file>'`, passed base64-encoded (UTF-16)
    // so no quoting of the path (spaces, quotes) can go wrong.
    let inner = format!("& '{}'", file.display().to_string().replace('\'', "''"));
    let utf16: Vec<u8> = inner.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let start = format!(
        "Start-Process powershell.exe -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-NoExit','-EncodedCommand','{}'",
        base64(&utf16)
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &start]);
    quiet(&mut cmd);
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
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
