//! OdysseyVI launcher: unified desktop frontend for the Vertex engine with
//! Performance / Balanced / High Quality / 4K Native modes, GTA VI PC
//! Controls & Scaleform vector prompt glyphs, shader cache warmer, and a
//! global `Win+Alt+V` (customizable) In-Game Menu overlay.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod best;
mod captures;
// OdysseyVI 1.1.3B52: the multiplayer messages (shared with the trainer and the server) and the server
// finder, for the server list.
#[path = "../../../../crates/victory-loader/src/mp_proto.rs"]
#[allow(dead_code)]
mod proto;
#[path = "../../../../crates/victory-loader/src/mp_find.rs"]
mod mp_find;
mod cli;
mod discord;
// 1.1.3B59: the game folder checked before playing.
mod gamefiles;
mod health;
mod hotkey;
mod keys;
mod lossless;
mod market;
mod native_keys;
mod runner;
mod settings;
mod setup;
mod system;
mod tune;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use settings::{Preset, Profile};

struct App {
    profile: Mutex<Profile>,
    run: runner::Shared,
    system: Mutex<Option<system::SystemInfo>>,
    launch: Mutex<Option<cli::Launch>>,
    cli_applied: AtomicBool,
    hotkey: Mutex<Option<hotkey::HotkeyManager>>,
    overlay_open: AtomicBool,
}

impl App {
    fn profile(&self) -> Profile {
        self.profile.lock().unwrap().clone()
    }

    fn system(&self) -> system::SystemInfo {
        let mut cached = self.system.lock().unwrap();
        cached.get_or_insert_with(system::read).clone()
    }

    fn cpu_threads(&self) -> u32 {
        std::thread::available_parallelism().map_or(16, |n| n.get() as u32)
    }

    fn victory(&self) -> Result<PathBuf, String> {
        runner::find_victory(&self.profile().victory_exe)
            .path
            .map(PathBuf::from)
            .ok_or_else(|| "no_victory".into())
    }
}

type R<T> = Result<T, String>;

#[derive(Serialize)]
struct Paths {
    profile: String,
    keys: String,
    native_keys: String,
    log: String,
    lossless_settings: String,
    cache: settings::Folder,
    data: settings::Folder,
}

#[derive(Serialize)]
struct Defaults {
    cpu: Vec<(&'static str, &'static str)>,
    balanced: Vec<(&'static str, &'static str)>,
    gpu: Vec<(&'static str, &'static str)>,
}

#[derive(Serialize)]
struct HotkeyStatus {
    spec: String,
    error: Option<String>,
}

#[derive(Serialize)]
struct Start {
    profile: Profile,
    victory: runner::Found,
    dlss_available: bool,
    gdkx: settings::GdkxStatus,
    paths: Paths,
    defaults: Defaults,
    key_names: Vec<String>,
    native_key_names: Vec<String>,
    hotkey: HotkeyStatus,
}

fn workdir(app: &App) -> Option<PathBuf> {
    app.victory().ok().map(|v| runner::workdir(&v))
}

fn resolved_data_dir(app: &App) -> PathBuf {
    let profile = app.profile();
    let wd = workdir(app);
    PathBuf::from(profile.data_folder(wd.as_deref()).path)
}

fn keys_path(app: &App) -> PathBuf {
    let data = app.profile().data_override().map(|(dir, _)| dir);
    keys::file_path(data.as_deref(), workdir(app).as_deref())
}

fn paths(app: &App) -> Paths {
    let profile = app.profile();
    let vpath = app.victory().ok();
    let wd = vpath.as_deref().map(runner::workdir);
    let data = profile.data_folder(wd.as_deref());
    let native = native_keys::native_keys_path(Path::new(&data.path));
    Paths {
        profile: settings::profile_path().display().to_string(),
        keys: keys_path(app).display().to_string(),
        native_keys: native.display().to_string(),
        log: runner::log_path().display().to_string(),
        lossless_settings: lossless::settings_path().display().to_string(),
        cache: profile.cache_folder(wd.as_deref()),
        data,
    }
}

fn hotkey_status(app: &App) -> HotkeyStatus {
    if let Some(mgr) = app.hotkey.lock().unwrap().as_ref() {
        let (spec, error) = mgr.status();
        HotkeyStatus { spec, error }
    } else {
        HotkeyStatus {
            spec: app.profile().ingame_hotkey,
            error: None,
        }
    }
}

/// Brings the launcher window up over the game (In-Game Menu) or dismisses it
/// back to the game window. Dispatches window activation onto the Tauri main
/// thread so `AttachThreadInput` + `HWND_TOPMOST` reliably lifts over fullscreen.
fn set_ingame_overlay(handle: &tauri::AppHandle, open: bool) {
    let state = handle.state::<App>();
    state.overlay_open.store(open, Ordering::Relaxed);
    let (tracked_hwnd, tracked_running) = {
        let r = state.run.lock().unwrap();
        (r.game_hwnd, r.running && r.kind == Some(runner::Kind::Play))
    };
    let game_hwnd = tracked_hwnd.or_else(system::find_running_game_hwnd);
    let game_running = tracked_running || game_hwnd.is_some();

    let h2 = handle.clone();
    let _ = handle.run_on_main_thread(move || {
        if let Some(w) = h2.get_webview_window("main") {
            if open {
                system::release_cursor_clip();
                let _ = w.set_always_on_top(true);
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
                if let Ok(hwnd) = w.hwnd() {
                    system::focus_window_with_z(hwnd.0 as isize, Some(true));
                }
            } else {
                let _ = w.set_always_on_top(false);
                if game_running {
                    let _ = w.minimize();
                    if let Some(gh) = game_hwnd {
                        system::focus_window(gh);
                    }
                }
            }
        }
    });
    let _ = handle.emit(
        "ingame-overlay",
        serde_json::json!({ "open": open, "game_running": game_running }),
    );
}

#[tauri::command]
fn get_start(app: State<App>) -> Start {
    let names = settings::MANAGED;
    let table = |work| {
        names
            .iter()
            .filter_map(|&n| settings::default_of(n, work).map(|v| (n, v)))
            .collect()
    };
    let profile = app.profile();
    let victory = runner::find_victory(&profile.victory_exe);
    let vpath = victory.path.as_deref().map(Path::new);
    let dlss_available = settings::find_dlss_plugin(vpath).is_some();
    let gdkx = settings::detect_gdkx(&profile.gdkx_path, vpath);
    let mut native_key_names: Vec<String> = ('A'..='Z')
        .chain('0'..='9')
        .map(|c| c.to_string())
        .collect();
    native_key_names.extend(
        native_keys::NATIVE_KEY_NAMES
            .iter()
            .map(|s| (*s).to_string()),
    );
    Start {
        profile,
        victory,
        dlss_available,
        gdkx,
        paths: paths(&app),
        defaults: Defaults {
            cpu: table(settings::Work::Cpu),
            balanced: table(settings::Work::Balanced),
            gpu: table(settings::Work::Gpu),
        },
        key_names: keys::all_key_names(),
        native_key_names,
        hotkey: hotkey_status(&app),
    }
}

fn handle_line(app: &App, args: Vec<String>, base: &Path) -> cli::Launch {
    let mut launch = cli::Launch::default();
    let line = match cli::parse(args) {
        Ok(line) => line,
        Err(e) => {
            launch.error = Some(e);
            return launch;
        }
    };
    if line.changes_profile() {
        let mut p = app.profile();
        match cli::apply(&line, &mut p, base, || best::load().file, || app.system()) {
            Ok(notes) => {
                launch.notes = notes;
                launch.applied = true;
                if !line.no_save {
                    match settings::save(&p) {
                        Ok(()) => launch.saved = true,
                        Err(e) => launch.error = Some(e),
                    }
                }
                *app.profile.lock().unwrap() = p;
                app.cli_applied.store(true, Ordering::Relaxed);
            }
            Err(e) => {
                launch.error = Some(e);
                return launch;
            }
        }
    }
    (launch.start, launch.prebuild, launch.no_music) = (line.start, line.prebuild, line.no_music);
    launch
}

#[tauri::command]
fn take_launch(app: State<App>) -> Option<cli::Launch> {
    app.launch.lock().unwrap().take()
}

#[derive(Serialize)]
struct Offer {
    pick: best::Pick,
    source: &'static str,
    problem: Option<String>,
    updated: String,
    due: bool,
}

#[tauri::command]
async fn best_offer(app: State<'_, App>) -> R<Offer> {
    let loaded = best::load();
    let pick = best::pick(&loaded.file, &app.system());
    let due = !app.cli_applied.load(Ordering::Relaxed)
        && app.profile().best_seen.as_str() < loaded.file.updated.as_str();
    Ok(Offer {
        pick,
        source: loaded.source,
        problem: loaded.problem,
        updated: loaded.file.updated,
        due,
    })
}

#[tauri::command]
async fn best_apply(app: State<'_, App>) -> R<Profile> {
    let loaded = best::load();
    let pick = best::pick(&loaded.file, &app.system());
    let mut p = app.profile();
    best::apply(&mut p, &pick.entry)?;
    p.best_seen = loaded.file.updated;
    settings::save(&p)?;
    *app.profile.lock().unwrap() = p.clone();
    Ok(p)
}

#[tauri::command]
fn best_decline(app: State<App>) -> R<Profile> {
    let mut p = app.profile();
    p.best_seen = best::load().file.updated;
    settings::save(&p)?;
    *app.profile.lock().unwrap() = p.clone();
    Ok(p)
}

#[tauri::command]
async fn get_system(app: State<'_, App>) -> R<system::SystemInfo> {
    Ok(app.system())
}

#[derive(Serialize)]
struct Saved {
    victory: runner::Found,
    dlss_available: bool,
    gdkx: settings::GdkxStatus,
    paths: Paths,
    restart_needed: bool,
}

#[tauri::command]
fn save_profile(app: State<App>, mut profile: Profile) -> R<Saved> {
    profile.normalize_console();
    let victory = runner::find_victory(&profile.victory_exe);
    let vpath = victory.path.as_deref().map(Path::new);
    let dlss_available = settings::find_dlss_plugin(vpath).is_some();
    let gdkx = settings::detect_gdkx(&profile.gdkx_path, vpath);
    if !gdkx.installed {
        profile.use_gdkx = false;
    }
    settings::save(&profile)?;
    let wd = victory
        .path
        .as_deref()
        .map(|p| runner::workdir(Path::new(p)));
    let data_dir = PathBuf::from(profile.data_folder(wd.as_deref()).path);
    let _ = settings::sync_title_settings_xml(&data_dir, &profile);
    let restart_needed = {
        let run = app.run.lock().unwrap();
        run.running
            && run.kind == Some(runner::Kind::Play)
            && run
                .launch_signature
                .as_deref()
                .is_some_and(|sig| sig != profile.restart_signature())
    };
    *app.profile.lock().unwrap() = profile;
    Ok(Saved {
        victory,
        dlss_available,
        gdkx,
        paths: paths(&app),
        restart_needed,
    })
}

#[tauri::command]
fn check_gdkx(app: State<App>) -> settings::GdkxStatus {
    let profile = app.profile();
    let victory = runner::find_victory(&profile.victory_exe);
    settings::detect_gdkx(&profile.gdkx_path, victory.path.as_deref().map(Path::new))
}

#[tauri::command]
fn apply_preset(app: State<App>, preset: Preset) -> R<Profile> {
    let mut p = app.profile();
    p.apply_preset(preset);
    settings::save(&p)?;
    *app.profile.lock().unwrap() = p.clone();
    let data_dir = resolved_data_dir(&app);
    let _ = settings::sync_title_settings_xml(&data_dir, &p);
    Ok(p)
}

#[tauri::command]
fn reset_profile(app: State<App>) -> R<Profile> {
    let mut p = app.profile();
    p.reset();
    settings::save(&p)?;
    *app.profile.lock().unwrap() = p.clone();
    Ok(p)
}

#[tauri::command]
fn set_ingame_hotkey(app: State<App>, spec: String) -> R<HotkeyStatus> {
    let canonical = {
        let guard = app.hotkey.lock().unwrap();
        match guard.as_ref() {
            Some(mgr) => mgr.update(&spec)?,
            None => hotkey::parse_hotkey(&spec)?.1,
        }
    };
    let mut p = app.profile();
    p.ingame_hotkey = canonical;
    settings::save(&p)?;
    *app.profile.lock().unwrap() = p;
    // Brief moment for the hotkey thread to finish RegisterHotKey.
    std::thread::sleep(Duration::from_millis(25));
    Ok(hotkey_status(&app))
}

#[tauri::command]
fn resume_game(handle: tauri::AppHandle) {
    set_ingame_overlay(&handle, false);
}

#[tauri::command]
async fn pick_exe(window: tauri::Window, label: String) -> Option<String> {
    window
        .dialog()
        .file()
        .add_filter(label, &["exe"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.display().to_string())
}

/// OdysseyVI 1.1.3B52: the multiplayer servers: those on the OdysseyVI server list, those on the home
/// network, and the addresses the player added; each with its name, players and delay.
#[tauri::command]
async fn mp_servers(extra: Vec<String>) -> R<Vec<serde_json::Value>> {
    let search = mp_find::Search { extra: extra.into_iter().take(16).collect(), ..mp_find::Search::default() };
    let found = tauri::async_runtime::spawn_blocking(move || mp_find::find(&search)).await.map_err(|e| e.to_string())?;
    Ok(found
        .into_iter()
        .map(|f| {
            serde_json::json!({
                "name": f.name,
                "address": f.address,
                "players": f.players,
                "max": f.max,
                "ping": f.ping_ms,
                "lan": f.lan,
                "locked": f.locked,
            })
        })
        .collect())
}

#[tauri::command]
async fn pc_tips() -> R<health::PcTips> {
    tauri::async_runtime::spawn_blocking(health::pc_tips).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_zip(window: tauri::Window, label: String) -> Option<String> {
    window
        .dialog()
        .file()
        .add_filter(label, &["zip"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.display().to_string())
}

/// OdysseyVI 1.1: this port's shader cache folder.
fn shader_cache_of(app: &App) -> PathBuf {
    let profile = app.profile();
    let victory = app.victory().ok();
    let wd = victory.as_deref().map(runner::workdir);
    PathBuf::from(profile.cache_folder(wd.as_deref()).path)
}

#[tauri::command]
async fn shader_pack_info(app: State<'_, App>, online: bool) -> R<market::ShaderPackInfo> {
    let cache = shader_cache_of(&app);
    Ok(tauri::async_runtime::spawn_blocking(move || market::shader_pack_info(&cache, online))
        .await
        .map_err(|e| e.to_string())?)
}

#[tauri::command]
async fn shader_pack_export(app: State<'_, App>) -> R<String> {
    let cache = shader_cache_of(&app);
    tauri::async_runtime::spawn_blocking(move || market::shader_pack_export(&cache))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn shader_pack_import(app: State<'_, App>, path: String) -> R<u64> {
    if app.run.lock().unwrap().running {
        return Err("Close the game first.".into());
    }
    let cache = shader_cache_of(&app);
    tauri::async_runtime::spawn_blocking(move || market::shader_pack_import(&cache, std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn shader_pack_download(app: State<'_, App>) -> R<u64> {
    if app.run.lock().unwrap().running {
        return Err("Close the game first.".into());
    }
    let cache = shader_cache_of(&app);
    tauri::async_runtime::spawn_blocking(move || market::shader_pack_download(&cache))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pick_dll(window: tauri::Window, label: String) -> Option<String> {
    window
        .dialog()
        .file()
        .add_filter(label, &["dll"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.display().to_string())
}

/// OdysseyVI: the launcher's background picture, chosen by the user (any image of
/// their own), kept as `background.<ext>` in the launcher's folder.
const BACKGROUND_EXTS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

fn background_path() -> Option<PathBuf> {
    let dir = settings::launcher_dir();
    BACKGROUND_EXTS
        .iter()
        .map(|e| dir.join(format!("background.{e}")))
        .find(|p| p.is_file())
}

/// Standard base64 of `bytes`.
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

/// The picture at `path` as a data URL the page can show.
fn background_url(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!("data:{mime};base64,{}", base64(&bytes)))
}

#[tauri::command]
async fn get_background() -> Option<String> {
    background_url(&background_path()?)
}

#[tauri::command]
async fn pick_background(window: tauri::Window) -> R<Option<String>> {
    let Some(picked) = window
        .dialog()
        .file()
        .add_filter("Pictures", &BACKGROUND_EXTS)
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
    else {
        return Ok(None);
    };
    let ext = picked
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("jpg")
        .to_ascii_lowercase();
    if !BACKGROUND_EXTS.contains(&ext.as_str()) {
        return Err("Choose a JPG, PNG or WebP picture.".into());
    }
    if std::fs::metadata(&picked).map_or(0, |m| m.len()) > 25 << 20 {
        return Err("That picture is over 25 MB: choose a smaller one.".into());
    }
    let dir = settings::launcher_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for e in BACKGROUND_EXTS {
        let _ = std::fs::remove_file(dir.join(format!("background.{e}")));
    }
    let to = dir.join(format!("background.{ext}"));
    std::fs::copy(&picked, &to).map_err(|e| e.to_string())?;
    Ok(background_url(&to))
}

#[tauri::command]
async fn clear_background() -> bool {
    let dir = settings::launcher_dir();
    let mut any = false;
    for e in BACKGROUND_EXTS {
        any |= std::fs::remove_file(dir.join(format!("background.{e}"))).is_ok();
    }
    any
}

#[tauri::command]
async fn pick_folder(window: tauri::Window) -> Option<String> {
    window
        .dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.display().to_string())
}

/// OdysseyVI 1.1.2: whether `dir` holds a shader & pipeline cache (one the
/// player moved there whole), so choosing it for the texture cache can take
/// the shader cache along.
#[tauri::command]
async fn has_shader_cache(dir: String) -> bool {
    let dir = PathBuf::from(dir);
    dir.join("pipelines").join("host-pipelines.bin").is_file() || dir.join("shaders").is_dir()
}

#[tauri::command]
async fn cache_check(app: State<'_, App>) -> R<runner::CacheCheck> {
    let profile = app.profile();
    let victory = app.victory().ok();
    let wd = victory.as_deref().map(runner::workdir);
    let cache = PathBuf::from(profile.cache_folder(wd.as_deref()).path);
    Ok(runner::check_cache(&cache, victory.as_deref()))
}

/// Non-blocking shader & pipeline cache clear (klbf-lab `0d20cb8` pattern):
/// immediately renames cache subdirectories aside so the UI stays responsive,
/// then deletes them on a background thread.
#[tauri::command]
async fn clear_shader_cache(app: State<'_, App>) -> R<usize> {
    if app.run.lock().unwrap().running {
        return Err("busy".into());
    }
    let profile = app.profile();
    let victory = app.victory().ok();
    let wd = victory.as_deref().map(runner::workdir);
    let cache = PathBuf::from(profile.cache_folder(wd.as_deref()).path);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());

    let mut moved: Vec<PathBuf> = Vec::new();
    for name in ["shaders", "pipelines", "d3d12"] {
        let src = cache.join(name);
        if !src.exists() {
            continue;
        }
        let aside = cache.join(format!("{name}.old-{stamp}"));
        if std::fs::rename(&src, &aside).is_ok() {
            moved.push(aside);
        } else {
            moved.push(src);
        }
    }
    // Also sweep any leftover `.old-*` directories from an earlier interrupted delete.
    if let Ok(entries) = std::fs::read_dir(&cache) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.contains(".old-"))
                && !moved.contains(&p)
            {
                moved.push(p);
            }
        }
    }
    let cleared = moved.len();
    if !moved.is_empty() {
        std::thread::spawn(move || {
            for dir in moved {
                let _ = std::fs::remove_dir_all(&dir);
            }
        });
    }
    Ok(cleared)
}

fn game_of(profile: &Profile) -> R<PathBuf> {
    let game = PathBuf::from(profile.game_exe.trim());
    if profile.game_exe.trim().is_empty() || !game.is_file() {
        return Err("no_game".into());
    }
    Ok(game)
}

#[derive(Serialize)]
struct Started {
    command: String,
    lossless_error: Option<String>,
}

fn launch_play_now(app: &App) -> R<Started> {
    let profile = app.profile();
    let game = game_of(&profile)?;
    let victory = app.victory()?;
    let data_dir = resolved_data_dir(app);
    // Sync the title's saved settings.xml (resolution, uiResolution, unlocked FPS/VSync,
    // anisotropic filtering, and preset graphics toggles) before launching.
    let _ = settings::sync_title_settings_xml(&data_dir, &profile);
    // Ensure native-keys.txt exists before launching in native controls mode.
    if profile.native_controls && !native_keys::native_keys_path(&data_dir).is_file() {
        let _ = native_keys::reset(&data_dir);
    }
    let mut lossless_error = None;
    if profile.lossless.start_with_game
        && lossless::find_exe().is_some()
        && let Err(e) = lossless::start()
    {
        lossless_error = Some(e);
    }
    // OdysseyVI 1.1.3B31: with the trainer on, its engine is brought up to this build before the
    // game starts (a trainer engine from an older build ran newer fixes' absence silently).
    if profile.community.get("trainer").copied().unwrap_or(false) {
        trainer_fresh(&victory);
    }
    let args = profile.run_args(&game);
    let threads = app.cpu_threads();
    runner::start_then(
        &app.run,
        runner::Kind::Play,
        &victory,
        args.clone(),
        &profile,
        &game,
        &data_dir,
        threads,
        |_| {},
    )?;
    Ok(Started {
        command: runner::describe(&victory, &args, &profile, Some(&game), &data_dir, threads),
        lossless_error,
    })
}

#[tauri::command]
async fn start_play(app: State<'_, App>) -> R<Started> {
    launch_play_now(&app)
}

#[tauri::command]
async fn restart_game(handle: tauri::AppHandle, app: State<'_, App>) -> R<Started> {
    set_ingame_overlay(&handle, false);
    let _ = runner::stop(&app.run);
    for _ in 0..40 {
        if !app.run.lock().unwrap().running {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    launch_play_now(&app)
}

/// The settings a warm is made for: the graphics mode and what changes render sizes, the upscaler
/// or the passes run, and the engine it was made with (its size and time: a new engine translates
/// shaders anew). Play warms again first whenever these differ from the last warm's.
fn warm_signature(p: &Profile, victory: &std::path::Path) -> String {
    let engine = std::fs::metadata(victory)
        .map(|m| {
            let secs = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            format!("{}:{secs}", m.len())
        })
        .unwrap_or_default();
    serde_json::json!({
        "engine": engine,
        "preset": p.preset,
        "output_resolution": p.output_resolution,
        "dlss": p.dlss,
        "render_scale": p.render_scale,
        "console": p.console,
        "reflections": p.reflections,
        "bvh_ray_tracing": p.bvh_ray_tracing,
    })
    .to_string()
}

/// `<cache>\pipelines\warm-mode.txt`: the signature of the last warm that ended well.
fn warm_mark(profile: &Profile, victory: &std::path::Path) -> PathBuf {
    let wd = runner::workdir(victory);
    PathBuf::from(profile.cache_folder(Some(&wd)).path)
        .join("pipelines")
        .join("warm-mode.txt")
}

/// Whether the current mode has not been warmed yet (the last warm was for another mode, or none).
#[tauri::command]
async fn warm_needed(app: State<'_, App>) -> R<bool> {
    let profile = app.profile();
    let victory = app.victory()?;
    let last = std::fs::read_to_string(warm_mark(&profile, &victory)).unwrap_or_default();
    Ok(last.trim() != warm_signature(&profile, &victory))
}

#[tauri::command]
async fn start_prebuild(app: State<'_, App>) -> R<Started> {
    let profile = app.profile();
    let game = game_of(&profile)?;
    let victory = app.victory()?;
    let data_dir = resolved_data_dir(&app);
    let args = profile.prebuild_args(&game);
    let threads = app.cpu_threads();
    // A warm that ends well is written down for its mode.
    let (mark, signature) = (
        warm_mark(&profile, &victory),
        warm_signature(&profile, &victory),
    );
    runner::start_then(
        &app.run,
        runner::Kind::Prebuild,
        &victory,
        args.clone(),
        &profile,
        &game,
        &data_dir,
        threads,
        move |finish| {
            if finish.exit_code == Some(0) {
                let _ = std::fs::write(&mark, &signature);
            }
        },
    )?;
    Ok(Started {
        command: runner::describe(&victory, &args, &profile, Some(&game), &data_dir, threads),
        lossless_error: None,
    })
}

#[tauri::command]
async fn start_translate_shaders(app: State<'_, App>) -> R<Started> {
    let profile = app.profile();
    let game = game_of(&profile)?;
    let victory = app.victory()?;
    let data_dir = resolved_data_dir(&app);
    let args = profile.shader_prebuild_args(&game);
    let threads = app.cpu_threads();
    runner::start_then(
        &app.run,
        runner::Kind::TranslateShaders,
        &victory,
        args.clone(),
        &profile,
        &game,
        &data_dir,
        threads,
        |_| {},
    )?;
    Ok(Started {
        command: runner::describe(&victory, &args, &profile, Some(&game), &data_dir, threads),
        lossless_error: None,
    })
}

#[tauri::command]
fn stop_run(app: State<App>) -> R<()> {
    runner::stop(&app.run)
}

#[tauri::command]
async fn run_status(app: State<'_, App>, since: u64) -> R<runner::Status> {
    Ok(runner::status(&app.run, since))
}

#[tauri::command]
fn command_preview(app: State<App>) -> R<String> {
    let profile = app.profile();
    let victory = app
        .victory()
        .unwrap_or_else(|_| PathBuf::from("victory.exe"));
    let data_dir = resolved_data_dir(&app);
    let game = PathBuf::from(if profile.game_exe.trim().is_empty() {
        "master.exe"
    } else {
        profile.game_exe.trim()
    });
    Ok(runner::describe(
        &victory,
        &profile.run_args(&game),
        &profile,
        Some(&game),
        &data_dir,
        app.cpu_threads(),
    ))
}

#[derive(Serialize)]
struct Doctor {
    ok: bool,
    text: String,
}

#[tauri::command]
async fn doctor(app: State<'_, App>) -> R<Doctor> {
    let victory = app.victory()?;
    let data_dir = resolved_data_dir(&app);
    let (ok, text) = runner::doctor(&victory, &app.profile(), &data_dir, app.cpu_threads())?;
    Ok(Doctor { ok, text })
}

// --- Native Controls (live reload in game within 1 s) ---

#[tauri::command]
fn read_native_keys(app: State<App>) -> native_keys::NativeControlsData {
    native_keys::load(&resolved_data_dir(&app))
}

#[tauri::command]
fn write_native_keys(app: State<App>, actions: Vec<native_keys::NativeAction>) -> R<String> {
    native_keys::save(&resolved_data_dir(&app), &actions)
}

#[tauri::command]
fn preview_prompt_glyphs(
    actions: Vec<native_keys::NativeAction>,
) -> Vec<native_keys::PromptPreviewItem> {
    native_keys::compute_prompt_preview(&actions)
}

#[tauri::command]
fn reset_native_keys(app: State<App>) -> R<native_keys::NativeControlsData> {
    native_keys::reset(&resolved_data_dir(&app))
}

#[tauri::command]
fn write_mouse_live(app: State<App>, sensitivity: f32, invert_y: bool) -> R<()> {
    let data_dir = resolved_data_dir(&app);
    native_keys::write_mouse_to_keys_txt(&data_dir, sensitivity, invert_y)?;
    let mut p = app.profile();
    p.mouse_sensitivity = Some(sensitivity.clamp(0.1, 10.0));
    p.mouse_invert_y = invert_y;
    settings::save(&p)?;
    *app.profile.lock().unwrap() = p;
    Ok(())
}

// --- Legacy keys.txt commands (retained for optional fallback mode) ---

#[derive(Serialize)]
struct KeysRead {
    file: keys::KeyFile,
    problems: Vec<keys::Problem>,
    path: String,
    exists: bool,
}

#[tauri::command]
fn read_keys(app: State<App>) -> KeysRead {
    let path = keys_path(&app);
    let text = std::fs::read_to_string(&path).ok();
    let (file, problems) = match &text {
        Some(t) => keys::parse(t),
        None => (keys::KeyFile::defaults(), Vec::new()),
    };
    KeysRead {
        file,
        problems,
        path: path.display().to_string(),
        exists: text.is_some(),
    }
}

#[tauri::command]
fn default_keys() -> keys::KeyFile {
    keys::KeyFile::defaults()
}

#[tauri::command]
fn write_keys(app: State<App>, file: keys::KeyFile) -> R<String> {
    let path = keys_path(&app);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = keys::write(&file);
    let (_, problems) = keys::parse(&text);
    if !problems.is_empty() {
        return Err(format!("{problems:?}"));
    }
    let temp = path.with_extension("txt.vertex-new");
    std::fs::write(&temp, text).map_err(|e| format!("{}: {e}", temp.display()))?;
    std::fs::rename(&temp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path.display().to_string())
}

#[tauri::command]
async fn auto_tune(app: State<'_, App>) -> R<tune::Tune> {
    Ok(tune::tune(&app.system(), &app.profile()))
}

#[tauri::command]
async fn lossless_status(app: State<'_, App>) -> R<lossless::Status> {
    let victory = app.victory().ok();
    Ok(lossless::status(victory.as_deref()))
}

#[tauri::command]
fn lossless_write(app: State<App>) -> R<lossless::Written> {
    let victory = app.victory()?;
    lossless::write_profile(&victory, &app.profile().lossless)
}

#[tauri::command]
fn lossless_start() -> R<()> {
    lossless::start()
}

/// OdysseyVI: this build's name, for the update check.
/// Release tags such as "OdysseyVI-2" are newer than this.
const RELEASE_VERSION: &str = env!("ODYSSEY_RELEASE_VERSION");
const BUILD_NAME: &str = concat!("OdysseyVI ", env!("ODYSSEY_RELEASE_VERSION"));

#[tauri::command]
fn release_version() -> &'static str {
    RELEASE_VERSION
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn market_list(refresh: bool) -> R<market::Market> {
    blocking(move || market::list(refresh, BUILD_NAME)).await
}

#[tauri::command]
async fn market_get(repo: String) -> R<market::Installed> {
    blocking(move || market::get(&repo)).await?
}

#[tauri::command]
async fn market_build(repo: String) -> R<()> {
    blocking(move || market::build(&repo)).await?
}

#[tauri::command]
async fn market_remove(repo: String) -> R<()> {
    blocking(move || market::remove(&repo)).await?
}

#[tauri::command]
fn market_add(repo: String) -> R<String> {
    market::add(&repo)
}

#[tauri::command]
fn market_forget(repo: String) -> R<()> {
    market::forget(&repo)
}

/// OdysseyVI: the texture cache's folder, size and file count.
#[derive(serde::Serialize)]
struct CacheInfo {
    dir: String,
    bytes: u64,
    files: u64,
    free_bytes: Option<u64>,
}

fn cache_files(dir: &Path) -> impl Iterator<Item = (PathBuf, u64)> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?.to_ascii_lowercase();
            let ours =
                name.ends_with(".lv") || name.ends_with(".part") || name.starts_with("index.txt");
            ours.then(|| (p.clone(), e.metadata().map_or(0, |m| m.len())))
        })
}

#[tauri::command]
async fn texture_cache_info(profile: settings::Profile) -> R<CacheInfo> {
    blocking(move || {
        let dir = profile.texture_cache_folder();
        let (mut bytes, mut files) = (0, 0);
        for (_, len) in cache_files(&dir) {
            bytes += len;
            files += 1;
        }
        CacheInfo {
            free_bytes: free_space(&dir),
            dir: dir.display().to_string(),
            bytes,
            files,
        }
    })
    .await
}

#[tauri::command]
async fn texture_cache_clear(profile: settings::Profile) -> R<u64> {
    blocking(move || {
        let dir = profile.texture_cache_folder();
        let mut freed = 0;
        for (p, len) in cache_files(&dir) {
            if std::fs::remove_file(&p).is_ok() {
                freed += len;
            }
        }
        freed
    })
    .await
}

/// Free bytes on the drive holding `dir` (asked of PowerShell, so no new
/// Windows bindings are needed).
fn free_space(dir: &Path) -> Option<u64> {
    let letter = dir
        .to_str()?
        .chars()
        .next()
        .filter(char::is_ascii_alphabetic)?;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("(Get-PSDrive -Name {letter}).Free"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

#[tauri::command]
async fn setup_status(victory_exe: String) -> R<setup::Status> {
    blocking(move || setup::status(&victory_exe)).await
}

#[tauri::command]
async fn setup_install(id: String, victory_exe: String) -> R<()> {
    blocking(move || setup::install(&id, &victory_exe)).await?
}

#[tauri::command]
async fn ports_list() -> R<Vec<market::Port>> {
    blocking(market::ports).await
}

#[tauri::command]
fn ports_save(name: String, exe: String) -> R<()> {
    market::save_engine(&name, &exe)
}

#[tauri::command]
fn ports_forget(exe: String) -> R<()> {
    market::forget_engine(&exe)
}

/// 1.1.3B59: what's wrong with the game folder (downloads not finished, files missing or the wrong size).
#[tauri::command]
async fn game_files(game_exe: String) -> R<Vec<String>> {
    blocking(move || gamefiles::check(std::path::Path::new(&game_exe))).await
}

#[tauri::command]
async fn preflight(paths: Vec<String>) -> R<health::Preflight> {
    blocking(move || health::preflight(paths)).await
}

#[tauri::command]
async fn diagnose_last_run() -> R<health::Diagnosis> {
    blocking(|| health::diagnose(&runner::log_path())).await
}

/// OdysseyVI 1.1.3B7: the last run in the world, from its log (the after-session summary).
#[tauri::command]
async fn session_summary() -> R<health::Summary> {
    blocking(|| health::summary(&runner::log_path())).await
}

#[tauri::command]
async fn make_report(about: String) -> R<String> {
    let path = blocking(move || health::report(&runner::log_path(), &about)).await??;
    let _ = system::open(
        &Path::new(&path)
            .parent()
            .map_or(path.clone(), |p| p.display().to_string()),
    );
    Ok(path)
}

#[tauri::command]
async fn captures_list() -> R<Vec<captures::Capture>> {
    blocking(captures::list).await
}

#[tauri::command]
async fn capture_take() -> R<String> {
    blocking(captures::take).await?
}

#[tauri::command]
async fn capture_copy(path: String) -> R<()> {
    blocking(move || captures::copy(&path)).await?
}

#[tauri::command]
fn capture_open(path: String) -> R<()> {
    captures::open(&path)
}

#[tauri::command]
fn capture_delete(path: String) -> R<()> {
    captures::delete(&path)
}

#[tauri::command]
fn captures_folder() -> R<()> {
    captures::open_folder()
}

#[tauri::command]
async fn discord_set(client_id: String, details: String, state: String, start: u64) -> R<()> {
    blocking(move || discord::set(&client_id, &details, &state, start)).await?
}

#[tauri::command]
async fn discord_clear() -> R<()> {
    blocking(discord::clear).await
}

#[tauri::command]
async fn update_check() -> R<market::UpdateCheck> {
    blocking(|| market::check_update(BUILD_NAME)).await
}

/// OdysseyVI 1.1.1B13: the change log (ODYSSEYVI.md, built in), for the "What's new" page.
#[tauri::command]
fn changelog() -> String {
    include_str!("../../../../ODYSSEYVI.md").to_string()
}

/// The newest release to update to, from the feed alone (asked once a minute).
#[tauri::command]
async fn update_poll() -> R<Option<String>> {
    blocking(|| market::poll_update(BUILD_NAME)).await
}

#[tauri::command]
fn update_beta(on: bool) -> R<()> {
    market::set_beta(on)
}

/// Installs the update and closes the launcher (the update starts it again).
#[tauri::command]
async fn update_install(app: tauri::AppHandle, url: String, version: String) -> R<()> {
    blocking(move || market::install_update(&url, &version)).await??;
    app.exit(0);
    Ok(())
}

/// Goes back to the version kept before the last update (and restarts).
#[tauri::command]
async fn update_roll_back(app: tauri::AppHandle) -> R<()> {
    blocking(market::roll_back).await??;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn portwatch_board(refresh: bool) -> R<serde_json::Value> {
    blocking(move || market::portwatch_board(refresh)).await?
}

#[tauri::command]
async fn portwatch_news(refresh: bool) -> R<market::NewsFeed> {
    blocking(move || market::news(refresh)).await
}

#[tauri::command]
fn market_token(token: String) -> R<bool> {
    market::set_token(&token)
}

#[tauri::command]
fn market_updates_repo(repo: String) -> R<String> {
    market::set_updates_repo(&repo)
}

#[tauri::command]
async fn market_get_update(url: String, name: String) -> R<String> {
    let path = blocking(move || market::get_update(&url, &name)).await??;
    let _ = system::open(
        &Path::new(&path)
            .parent()
            .map_or(path.clone(), |p| p.display().to_string()),
    );
    Ok(path)
}

#[tauri::command]
fn open_link(url: String) -> R<()> {
    const ALLOWED: [&str; 6] = [
        "https://github.com/",
        "https://portwatch-vi.xyz/",
        "https://x.com/",
        "https://rustup.rs",
        "https://store.steampowered.com/app/993090",
        "https://discord.com/developers/applications",
    ];
    if !ALLOWED.iter().any(|a| url.starts_with(a)) {
        return Err("that link can't be opened from here".into());
    }
    system::open(&url)
}

#[tauri::command]
fn open_folder(path: String) -> R<()> {
    let market = settings::launcher_dir().join("market");
    let p = Path::new(&path);
    if !p.starts_with(&market) || !p.exists() {
        return Err("missing".into());
    }
    system::open(&path)
}

/// OdysseyVI 1.1.3B23: whether the trainer engine is beside the engine, and whether it's this
/// build's (its download is per release).
#[tauri::command]
fn trainer_info(app: State<App>) -> R<serde_json::Value> {
    let path = app.victory()?.with_file_name("victory-trainer.exe");
    let version = RELEASE_VERSION;
    let mine = std::fs::read_to_string(path.with_extension("version")).unwrap_or_default();
    Ok(serde_json::json!({
        "installed": path.is_file(),
        "current": path.is_file() && mine.trim() == version,
        "version": mine.trim(),
    }))
}

/// OdysseyVI 1.1.3B31: downloads this build's trainer engine when the one beside the engine is
/// missing or from another build. A failed download leaves the one there (if any) in use.
fn trainer_fresh(victory: &Path) {
    let path = victory.with_file_name("victory-trainer.exe");
    let version = RELEASE_VERSION;
    let mine = std::fs::read_to_string(path.with_extension("version")).unwrap_or_default();
    if path.is_file() && mine.trim() == version {
        return;
    }
    let _ = market::download_trainer(version, &path);
}

/// OdysseyVI 1.1.3B23: downloads this build's trainer engine from its release, beside the engine.
#[tauri::command]
async fn trainer_download(app: State<'_, App>) -> R<()> {
    let path = app.victory()?.with_file_name("victory-trainer.exe");
    let version = RELEASE_VERSION.to_string();
    tauri::async_runtime::spawn_blocking(move || market::download_trainer(&version, &path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_place(app: State<App>, what: String) -> R<()> {
    let p = paths(&app);
    let target = match what.as_str() {
        "trainer-folder" => {
            let dir = std::env::temp_dir().join("odyssey-trainer");
            let _ = std::fs::create_dir_all(&dir);
            Some(dir)
        }
        "keys-folder" => Path::new(&p.native_keys).parent().map(Path::to_path_buf),
        "log" => Some(PathBuf::from(&p.log)),
        "launcher-folder" => Some(settings::launcher_dir()),
        "game-folder" => Path::new(app.profile().game_exe.trim())
            .parent()
            .map(Path::to_path_buf),
        "victory-folder" => app
            .victory()
            .ok()
            .and_then(|v| v.parent().map(Path::to_path_buf)),
        _ => None,
    }
    .ok_or("missing")?;
    if !target.exists() {
        return Err("missing".into());
    }
    system::open(&target.display().to_string())
}

/// OdysseyVI 1.1.1B8: the diagnostics reporter is gone; the copies of its reports it kept in
/// the launcher's `build-logs` folder go too (only its own files; the folder if then empty).
fn remove_old_reports() {
    let dir = settings::launcher_dir().join("build-logs");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if (name.starts_with("vertex-report-") && name.ends_with(".json"))
            || (name.starts_with("vertex-log-") && name.ends_with(".txt"))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(&dir);
}

fn main() {
    remove_old_reports();
    let profile = settings::load();
    let initial_hotkey = profile.ingame_hotkey.clone();
    let app = App {
        profile: Mutex::new(profile),
        run: Arc::new(Mutex::new(runner::Run::default())),
        system: Mutex::new(None),
        launch: Mutex::new(None),
        cli_applied: AtomicBool::new(false),
        hotkey: Mutex::new(None),
        overlay_open: AtomicBool::new(false),
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        let base = std::env::current_dir().unwrap_or_default();
        let launch = handle_line(&app, args, &base);
        if let Some(e) = &launch.error {
            eprintln!("OdysseyVI: {e}");
        }
        *app.launch.lock().unwrap() = Some(launch);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, argv, cwd| {
            let state = handle.state::<App>();
            if argv.len() > 1 {
                let launch =
                    handle_line(&state, argv.into_iter().skip(1).collect(), Path::new(&cwd));
                *state.launch.lock().unwrap() = Some(launch);
                let _ = handle.emit("launch", ());
            }
            if let Some(w) = handle.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(app)
        .setup(move |tauri_app| {
            let handle = tauri_app.handle().clone();
            let toggle_handle = handle.clone();
            let mgr = hotkey::HotkeyManager::start(&initial_hotkey, move || {
                let state = toggle_handle.state::<App>();
                let launcher_focused = toggle_handle
                    .get_webview_window("main")
                    .and_then(|w| w.hwnd().ok())
                    .is_some_and(|h| system::is_foreground(h.0 as isize));
                let game_running = {
                    let r = state.run.lock().unwrap();
                    r.running && r.kind == Some(runner::Kind::Play)
                } || system::find_running_game_hwnd().is_some();
                if game_running {
                    // Always open when in-game; close back to game only if launcher is focused.
                    set_ingame_overlay(&toggle_handle, !launcher_focused);
                } else {
                    let h = toggle_handle.clone();
                    let _ = toggle_handle.run_on_main_thread(move || {
                        if let Some(w) = h.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                            if let Ok(hwnd) = w.hwnd() {
                                system::focus_window(hwnd.0 as isize);
                            }
                        }
                    });
                }
            });
            *handle.state::<App>().hotkey.lock().unwrap() = Some(mgr);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            release_version,
            mp_servers,
            game_files,
            trainer_info,
            trainer_download,
            pick_zip,
            pc_tips,
            shader_pack_info,
            shader_pack_export,
            shader_pack_import,
            shader_pack_download,
            warm_needed,
            get_start,
            get_system,
            save_profile,
            apply_preset,
            reset_profile,
            set_ingame_hotkey,
            resume_game,
            pick_exe,
            market_list,
            market_get,
            market_build,
            market_remove,
            market_add,
            market_forget,
            market_updates_repo,
            market_token,
            portwatch_news,
            portwatch_board,
            update_check,
            update_poll,
            changelog,
            update_install,
            update_beta,
            update_roll_back,
            captures_list,
            capture_take,
            capture_copy,
            capture_open,
            capture_delete,
            captures_folder,
            discord_set,
            discord_clear,
            preflight,
            diagnose_last_run,
            session_summary,
            make_report,
            ports_list,
            ports_save,
            ports_forget,
            setup_status,
            setup_install,
            texture_cache_info,
            texture_cache_clear,
            market_get_update,
            open_link,
            open_folder,
            pick_dll,
            pick_folder,
            get_background,
            pick_background,
            clear_background,
            check_gdkx,
            cache_check,
            has_shader_cache,
            clear_shader_cache,
            start_play,
            restart_game,
            start_prebuild,
            start_translate_shaders,
            stop_run,
            run_status,
            command_preview,
            doctor,
            read_native_keys,
            write_native_keys,
            preview_prompt_glyphs,
            reset_native_keys,
            write_mouse_live,
            read_keys,
            default_keys,
            write_keys,
            auto_tune,
            lossless_status,
            lossless_write,
            lossless_start,
            open_place,
            take_launch,
            best_offer,
            best_apply,
            best_decline,
        ])
        .run(tauri::generate_context!())
        .expect("the launcher window could not start");
}
