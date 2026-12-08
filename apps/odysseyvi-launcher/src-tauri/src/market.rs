//! OdysseyVI: the Market. Lists community VIctory forks from GitHub (a list
//! the user can add to, plus recently pushed forks of the upstream repos),
//! and lets the user download one into its own folder, build it, and point
//! the launcher at its engine. Nothing is merged into this build: a fork is
//! only run when the user picks "Use this engine", and "Back to Odyssey"
//! undoes it.
//!
//! Uses Windows' own `curl.exe` and `tar.exe` (Windows 10 1803 and later),
//! so the launcher needs no new crates.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::launcher_dir;

type R<T> = Result<T, String>;

/// How long a fetched listing is reused before GitHub is asked again. A
/// check is about 25 core requests (repo details come from the search API,
/// which has its own allowance): GitHub allows 60 an hour without a token, so
/// every 31 minutes fits two checks in an hour; a free token allows 5000, so
/// every minute (forks of every listed repo are looked at too then).
const CACHE_SECS: u64 = 31 * 60;
const CACHE_SECS_TOKEN: u64 = 60;
/// Forks of each upstream repo looked at for "Discovered".
const DISCOVER_MOST: usize = 15;
/// The folder names an engine is searched in, below a fork's folder.
const SEARCH_DEPTH: usize = 7;

const DEFAULT_REPOS: [&str; 11] = [
    "Marvisak/VIctory",
    "proneonn/Vertex",
    "crbns/victory-tapin",
    "tiadiff/VIctory-NVIDIA-LowStutter",
    "trustno1-coder/VIctory-NVIDIA",
    "Kemerd/VIctory-NVIDIA-RT",
    "avatarmanz/VIctory-7900XTX",
    "myokex/victory-amd",
    "fxceless/victory-fork",
    "TaynanGT/Vice-Tay",
    "DexNom/VIctory",
];
/// Where OdysseyVI releases are published: every launcher checks it when it
/// opens (a Market setting can point elsewhere).
pub const UPDATES_REPO: &str = "jamieyolosmith-collab/OdysseyVI";

const DEFAULT_DISCOVER: [&str; 2] = ["Marvisak/VIctory", "proneonn/Vertex"];

/// `market.json` in the launcher's folder: the user's list.
#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub repos: Vec<String>,
    #[serde(default)]
    pub discover_from: Vec<String>,
    /// Where new Odyssey builds are published (`owner/repo`), for the update
    /// check; empty for none.
    #[serde(default)]
    pub updates_repo: String,
    /// An optional free GitHub token (no permissions needed): 5000
    /// requests an hour instead of 60.
    #[serde(default)]
    pub token: String,
    /// OdysseyVI 1.0.5: offered beta versions too.
    #[serde(default)]
    pub beta: bool,
    /// Odyssey22: engines the user saved by hand (other builds, other ports).
    #[serde(default)]
    pub saved_engines: Vec<SavedEngine>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct SavedEngine {
    pub name: String,
    pub exe: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            repos: DEFAULT_REPOS.iter().map(|s| s.to_string()).collect(),
            discover_from: DEFAULT_DISCOVER.iter().map(|s| s.to_string()).collect(),
            updates_repo: String::new(),
            token: String::new(),
            beta: false,
            saved_engines: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Release {
    #[serde(default)]
    pub beta: bool,
    #[serde(default)]
    pub notes: String,
    pub tag: String,
    pub name: String,
    pub published: String,
    pub asset_name: String,
    pub asset_url: String,
    pub page: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Installed {
    pub dir: String,
    /// The engine found in it, once there is one.
    pub exe: Option<String>,
    /// Whether it has source to build.
    pub buildable: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Entry {
    pub repo: String,
    pub description: String,
    pub stars: u64,
    pub pushed: String,
    pub url: String,
    pub branch: String,
    pub commits: Vec<String>,
    pub release: Option<Release>,
    /// "listed" (in the user's list) or "discovered".
    pub source: String,
    /// For discovered forks: the repo it was found under.
    #[serde(default)]
    pub fork_of: String,
    /// For PortWatch submissions: the issue it was submitted in.
    #[serde(default)]
    pub issue: u64,
    #[serde(default)]
    pub issue_title: String,
    pub installed: Option<Installed>,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Market {
    pub fetched: u64,
    pub entries: Vec<Entry>,
    pub update: Option<Release>,
    pub updates_repo: String,
    pub error: Option<String>,
    /// Whether a token is set, and how often the listing is refreshed.
    #[serde(default)]
    pub has_token: bool,
    #[serde(default)]
    pub every_secs: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn market_dir() -> PathBuf {
    launcher_dir().join("market")
}

fn config_path() -> PathBuf {
    launcher_dir().join("market.json")
}

fn cache_path() -> PathBuf {
    launcher_dir().join("market-cache.json")
}

pub fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(c: &Config) -> R<()> {
    let _ = std::fs::create_dir_all(launcher_dir());
    let text = serde_json::to_string_pretty(c).map_err(|e| e.to_string())?;
    std::fs::write(config_path(), text).map_err(|e| e.to_string())
}

/// `owner/repo` from `owner/repo` or a GitHub link.
pub fn parse_repo(text: &str) -> Option<String> {
    let t = text.trim().trim_end_matches('/').trim_end_matches(".git");
    let t = t
        .split("github.com/")
        .nth(1)
        .unwrap_or(t)
        .trim_start_matches('/');
    let mut parts = t.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && s != "."
            && s != ".."
    };
    (ok(owner) && ok(repo)).then(|| format!("{owner}/{repo}"))
}

/// The folder a fork goes in.
fn fork_dir(repo: &str) -> PathBuf {
    market_dir().join(repo.replace('/', "__"))
}

fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// A GitHub API answer as JSON.
fn api(path: &str) -> R<Value> {
    use std::io::Write;
    use std::process::Stdio;
    let token = load_config().token;
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-sSL",
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
    ])
    .args(["-H", "User-Agent: Odyssey-Launcher"]);
    // The token goes in on stdin, so it never shows in the process list.
    if !token.is_empty() {
        cmd.args(["-H", "@-"]).stdin(Stdio::piped());
    }
    cmd.arg(format!("https://api.github.com/{path}"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = quiet(&mut cmd)
        .spawn()
        .map_err(|e| format!("curl.exe could not run: {e}"))?;
    if !token.is_empty() {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "Authorization: Bearer {token}");
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    if let Some(msg) = v.get("message").and_then(Value::as_str) {
        if msg.contains("Bad credentials") {
            return Err("GitHub refused the token: check it in the Market page.".into());
        }
        if msg.contains("rate limit") {
            return Err("GitHub's hourly limit is used up: try again in an hour.".into());
        }
        if !v.is_array() && v.get("id").is_none() && v.get("tag_name").is_none() {
            return Err(msg.to_string());
        }
    }
    Ok(v)
}

/// OdysseyVI 1.1.3B23: this build's trainer engine from its release (`victory-trainer.exe`),
/// to `to`, with `<to>.version` saying which build it is. Fetched beside first, then moved in.
pub fn download_trainer(version: &str, to: &Path) -> R<()> {
    let url = format!("https://github.com/{UPDATES_REPO}/releases/download/{version}/victory-trainer.exe");
    let part = to.with_extension("exe.part");
    let _ = std::fs::remove_file(&part);
    download(&url, &part).map_err(|_| format!("no trainer engine for {version} could be downloaded ({url})"))?;
    let size = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if size < 1_000_000 {
        let _ = std::fs::remove_file(&part);
        return Err(format!("the trainer engine downloaded was too small ({size} bytes)"));
    }
    std::fs::rename(&part, to).map_err(|e| format!("could not put the trainer engine in place: {e}"))?;
    std::fs::write(to.with_extension("version"), version).map_err(|e| e.to_string())?;
    Ok(())
}

fn download(url: &str, to: &Path) -> R<()> {
    let ok = quiet(
        Command::new("curl.exe")
            .args([
                "-sSL",
                "--fail",
                "--max-time",
                "1800",
                "-H",
                "User-Agent: Odyssey-Launcher",
                "-o",
            ])
            .arg(to)
            .arg(url),
    )
    .status()
    .map_err(|e| format!("curl.exe could not run: {e}"))?
    .success();
    if ok {
        Ok(())
    } else {
        Err(format!("download failed: {url}"))
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn release_of(v: &Value) -> Option<Release> {
    let tag = s(v, "tag_name");
    if tag.is_empty() {
        return None;
    }
    let assets = v
        .get("assets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    // OdysseyVI 1.1.3B47: the release's own zip (OdysseyVI-<tag>.zip) first, so another zip beside it
    // can never be taken for the update; then any zip, then an exe, as before.
    let own = format!("odysseyvi-{}.zip", tag.to_ascii_lowercase());
    let pick = assets
        .iter()
        .find(|a| s(a, "name").to_ascii_lowercase() == own)
        .or_else(|| assets.iter().find(|a| s(a, "name").to_ascii_lowercase().ends_with(".zip")))
        .or_else(|| {
            assets
                .iter()
                .find(|a| s(a, "name").to_ascii_lowercase().ends_with(".exe"))
        });
    Some(Release {
        beta: v
            .get("prerelease")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || is_beta(&s(v, "tag_name")),
        notes: s(v, "body").chars().take(1500).collect(),
        name: s(v, "name"),
        published: s(v, "published_at"),
        asset_name: pick.map(|a| s(a, "name")).unwrap_or_default(),
        asset_url: pick
            .map(|a| s(a, "browser_download_url"))
            .unwrap_or_default(),
        page: s(v, "html_url"),
        tag,
    })
}

fn entry_from_repo(v: &Value, source: &str) -> Entry {
    Entry {
        repo: s(v, "full_name"),
        description: s(v, "description"),
        stars: v
            .get("stargazers_count")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        pushed: s(v, "pushed_at"),
        url: s(v, "html_url"),
        branch: s(v, "default_branch"),
        source: source.into(),
        ..Entry::default()
    }
}

fn fetch_listed(repo: &str, known: Option<&Value>) -> Entry {
    let found = match known {
        Some(v) => Ok(v.clone()),
        None => api(&format!("repos/{repo}")),
    };
    let mut e = match found {
        Ok(v) => entry_from_repo(&v, "listed"),
        Err(err) => {
            return Entry {
                repo: repo.into(),
                url: format!("https://github.com/{repo}"),
                source: "listed".into(),
                error: Some(err),
                ..Entry::default()
            };
        }
    };
    if let Ok(Value::Array(cs)) = api(&format!("repos/{repo}/commits?per_page=4")) {
        e.commits = cs
            .iter()
            .filter_map(|c| c.pointer("/commit/message").and_then(Value::as_str))
            .map(|m| {
                m.lines()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .collect()
            })
            .collect();
    }
    e.release = api(&format!("repos/{repo}/releases/latest"))
        .ok()
        .as_ref()
        .and_then(release_of);
    e
}

/// Recently pushed forks of `upstream` (ones never pushed to are left out).
fn discover(upstream: &str) -> Vec<Entry> {
    let Ok(Value::Array(forks)) = api(&format!("repos/{upstream}/forks?sort=newest&per_page=40"))
    else {
        return Vec::new();
    };
    let mut found: Vec<Entry> = forks
        .iter()
        .filter(|f| s(f, "pushed_at") > s(f, "created_at"))
        .map(|f| Entry {
            fork_of: upstream.to_string(),
            ..entry_from_repo(f, "discovered")
        })
        .collect();
    found.sort_by(|a, b| b.pushed.cmp(&a.pushed));
    found.truncate(DISCOVER_MOST);
    found
}

/// The version in a name such as "OdysseyVI 1.0.2", "v1.0.2", "1.1" or a beta
/// "1.0.6B2": (major, minor, patch, beta), where a finished version's beta is
/// `u32::MAX`, so 1.0.6B1 < 1.0.6B2 < 1.0.6.
fn version_of(text: &str) -> Option<(u32, u32, u32, u32)> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let run: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let mut parts = run
        .split('.')
        .filter(|p| !p.is_empty())
        .map(|p| p.parse::<u32>().ok());
    let major = parts.next()??;
    let minor = parts.next().flatten().unwrap_or(0);
    let patch = parts.next().flatten().unwrap_or(0);
    let rest = &text[start + run.len()..];
    let beta = match rest.strip_prefix(['B', 'b']) {
        Some(n) => n
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap_or(1),
        None => u32::MAX,
    };
    Some((major, minor, patch, beta))
}

/// Whether a version name is a beta ("1.0.6B2").
pub fn is_beta(text: &str) -> bool {
    version_of(text).is_some_and(|v| v.3 != u32::MAX)
}

fn fetch(config: &Config, this_build: &str) -> Market {
    // Details of the listed repos come from the search API, a few repos per
    // query (it has its own allowance, so the core 60 an hour go further).
    let mut known: Vec<Value> = Vec::new();
    for chunk in config.repos.chunks(6) {
        let q: Vec<String> = chunk.iter().map(|r| format!("repo:{r}")).collect();
        let q = format!("{}+fork:true", q.join("+"));
        if let Ok(v) = api(&format!("search/repositories?q={q}&per_page=50")) {
            if let Some(items) = v.get("items").and_then(Value::as_array) {
                known.extend(items.iter().cloned());
            }
        }
    }
    let mut entries: Vec<Entry> = config
        .repos
        .iter()
        .map(|r| {
            let k = known
                .iter()
                .find(|v| s(v, "full_name").eq_ignore_ascii_case(r));
            fetch_listed(r, k)
        })
        .collect();
    // With a token there is room to look for forks of every listed repo.
    let mut upstreams = config.discover_from.clone();
    if !config.token.is_empty() {
        for r in &config.repos {
            if !upstreams.iter().any(|u| u.eq_ignore_ascii_case(r)) {
                upstreams.push(r.clone());
            }
        }
    }
    for up in &upstreams {
        for d in discover(up) {
            if !entries.iter().any(|e| e.repo.eq_ignore_ascii_case(&d.repo)) {
                entries.push(d);
            }
        }
    }
    for p in portwatch_entries() {
        if !entries.iter().any(|e| e.repo.eq_ignore_ascii_case(&p.repo)) {
            entries.push(p);
        }
    }
    let error = entries
        .iter()
        .filter_map(|e| e.error.as_deref())
        .find(|e| e.contains("hourly limit"))
        .map(str::to_string);
    let update = parse_repo(&config.updates_repo)
        .and_then(|r| api(&format!("repos/{r}/releases/latest")).ok())
        .as_ref()
        .and_then(release_of)
        .filter(|r| {
            let theirs = version_of(&r.tag).or_else(|| version_of(&r.name));
            matches!((theirs, version_of(this_build)), (Some(t), Some(m)) if t > m)
        });
    Market {
        fetched: now(),
        entries,
        update,
        updates_repo: config.updates_repo.clone(),
        error,
        ..Market::default()
    }
}

/// An engine (`victory.exe`) below `dir`, preferring a fresh build.
fn find_engine(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<(u8, PathBuf)> = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if p.is_dir() {
                if depth < SEARCH_DEPTH
                    && !matches!(
                        name.as_str(),
                        "deps" | "build" | "incremental" | ".git" | "node_modules"
                    )
                {
                    stack.push((p, depth + 1));
                }
            } else if name == "victory.exe" {
                let text = p.display().to_string().to_ascii_lowercase();
                let rank = if text.contains("\\target\\") || text.contains("/target/") {
                    0
                } else {
                    1
                };
                found.push((rank, p));
            }
        }
    }
    found.sort();
    found.into_iter().next().map(|(_, p)| p)
}

/// The folder with the fork's workspace `Cargo.toml`, if it has source.
fn source_root(dir: &Path) -> Option<PathBuf> {
    let is_root = |d: &Path| {
        std::fs::read_to_string(d.join("Cargo.toml")).is_ok_and(|t| t.contains("[workspace]"))
    };
    if is_root(dir) {
        return Some(dir.to_path_buf());
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_dir() && is_root(p))
}

fn installed(repo: &str) -> Option<Installed> {
    let dir = fork_dir(repo);
    if !dir.is_dir() {
        return None;
    }
    Some(Installed {
        exe: find_engine(&dir).map(|p| p.display().to_string()),
        buildable: source_root(&dir).is_some(),
        dir: dir.display().to_string(),
    })
}

/// The listing: from the cache unless `refresh` or it is over an hour old.
pub fn list(refresh: bool, this_build: &str) -> Market {
    let config = load_config();
    let every = if config.token.is_empty() {
        CACHE_SECS
    } else {
        CACHE_SECS_TOKEN
    };
    let cached: Option<Market> = std::fs::read_to_string(cache_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let mut market = match cached {
        Some(m)
            if !refresh
                && now().saturating_sub(m.fetched) < every
                && m.updates_repo == config.updates_repo =>
        {
            m
        }
        old => {
            let mut m = fetch(&config, this_build);
            // GitHub's limit ran out mid-check: keep the last good listing.
            if m.error.is_some() {
                if let Some(mut o) = old {
                    o.error = m.error.take();
                    o.fetched = now();
                    m = o;
                }
            }
            let _ = std::fs::create_dir_all(launcher_dir());
            if let Ok(text) = serde_json::to_string(&m) {
                let _ = std::fs::write(cache_path(), text);
            }
            m
        }
    };
    // Keep the user's list order, and what is on disk is always looked at now.
    market.entries.retain(|e| {
        e.source != "listed" || config.repos.iter().any(|r| r.eq_ignore_ascii_case(&e.repo))
    });
    for e in &mut market.entries {
        e.installed = installed(&e.repo);
    }
    market.has_token = !config.token.is_empty();
    market.every_secs = every;
    market
}

/// Sets (or with empty text, clears) the GitHub token.
pub fn set_token(text: &str) -> R<bool> {
    let t = text.trim();
    if !t.is_empty() && !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("That doesn't look like a GitHub token.".into());
    }
    let mut c = load_config();
    c.token = t.to_string();
    save_config(&c)?;
    let _ = std::fs::remove_file(cache_path());
    Ok(!c.token.is_empty())
}

pub fn add(text: &str) -> R<String> {
    let repo = parse_repo(text).ok_or("Paste a GitHub link or owner/repo.")?;
    let mut c = load_config();
    if !c.repos.iter().any(|r| r.eq_ignore_ascii_case(&repo)) {
        c.repos.push(repo.clone());
        save_config(&c)?;
        let _ = std::fs::remove_file(cache_path());
    }
    Ok(repo)
}

pub fn forget(repo: &str) -> R<()> {
    let mut c = load_config();
    c.repos.retain(|r| !r.eq_ignore_ascii_case(repo));
    save_config(&c)
}

pub fn set_updates_repo(text: &str) -> R<String> {
    let mut c = load_config();
    c.updates_repo = if text.trim().is_empty() {
        String::new()
    } else {
        parse_repo(text).ok_or("Paste a GitHub link or owner/repo.")?
    };
    save_config(&c)?;
    Ok(c.updates_repo)
}

fn unpack(zip: &Path, into: &Path) -> R<()> {
    let ok = quiet(
        Command::new("tar.exe")
            .arg("-xf")
            .arg(zip)
            .arg("-C")
            .arg(into),
    )
    .status()
    .map_err(|e| format!("tar.exe could not run: {e}"))?
    .success();
    if ok {
        Ok(())
    } else {
        Err("the download could not be unpacked".into())
    }
}

/// Downloads `repo` into its own folder: its latest release's zip or exe
/// when it has one, otherwise its source.
pub fn get(repo: &str) -> R<Installed> {
    let repo = parse_repo(repo).ok_or("not a GitHub repo")?;
    let dir = fork_dir(&repo);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("could not clear the old copy: {e}"))?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let release = api(&format!("repos/{repo}/releases/latest"))
        .ok()
        .as_ref()
        .and_then(release_of);
    match release.filter(|r| !r.asset_url.is_empty()) {
        Some(r) if r.asset_name.to_ascii_lowercase().ends_with(".exe") => {
            let name = if r.asset_name.eq_ignore_ascii_case("victory.exe") {
                "victory.exe".to_string()
            } else {
                r.asset_name.clone()
            };
            download(&r.asset_url, &dir.join(name))?;
        }
        Some(r) => {
            let zip = dir.join("release.zip");
            download(&r.asset_url, &zip)?;
            unpack(&zip, &dir)?;
            let _ = std::fs::remove_file(zip);
        }
        None => {
            let zip = dir.join("source.zip");
            download(
                &format!("https://api.github.com/repos/{repo}/zipball"),
                &zip,
            )?;
            unpack(&zip, &dir)?;
            let _ = std::fs::remove_file(zip);
        }
    }
    installed(&repo).ok_or_else(|| "nothing was downloaded".into())
}

/// Builds a downloaded fork's engine in a console window the user can watch.
pub fn build(repo: &str) -> R<()> {
    let repo = parse_repo(repo).ok_or("not a GitHub repo")?;
    let root = source_root(&fork_dir(&repo)).ok_or("This download has no source to build.")?;
    let has_cargo = quiet(Command::new("where.exe").arg("cargo"))
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_cargo {
        return Err("Rust is not installed: install it from https://rustup.rs (and the Visual Studio Build Tools C++ workload), then press Build again.".into());
    }
    let script = root.join("odyssey-market-build.cmd");
    let text = format!(
        "@echo off\r\ntitle Building {repo}\r\ncd /d \"{}\"\r\ncargo build --release -p victory\r\necho.\r\nif errorlevel 1 (echo The build failed: see the messages above.) else (echo Finished: go back to the launcher and press Refresh.)\r\npause\r\n",
        root.display()
    );
    std::fs::write(&script, text).map_err(|e| e.to_string())?;
    let mut cmd = Command::new("cmd.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(format!("/c start \"\" \"{}\"", script.display()));
    }
    #[cfg(not(windows))]
    cmd.arg(&script);
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn remove(repo: &str) -> R<()> {
    let repo = parse_repo(repo).ok_or("not a GitHub repo")?;
    let dir = fork_dir(&repo);
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Downloads an Odyssey update's file into the user's Downloads folder.
pub fn get_update(url: &str, name: &str) -> R<String> {
    if !url.starts_with("https://github.com/") {
        return Err("not a GitHub download".into());
    }
    let safe: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    let home = std::env::var("USERPROFILE").map_err(|_| "no user folder")?;
    let to = PathBuf::from(home)
        .join("Downloads")
        .join(if safe.is_empty() {
            "Odyssey-update.zip".into()
        } else {
            safe
        });
    download(url, &to)?;
    Ok(to.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repos_are_read_from_links_and_names() {
        assert_eq!(
            parse_repo("crbns/victory-tapin").as_deref(),
            Some("crbns/victory-tapin")
        );
        assert_eq!(
            parse_repo("https://github.com/tiadiff/VIctory-NVIDIA-LowStutter.git").as_deref(),
            Some("tiadiff/VIctory-NVIDIA-LowStutter")
        );
        assert_eq!(
            parse_repo("https://github.com/a/b/tree/main").as_deref(),
            Some("a/b")
        );
        assert_eq!(parse_repo("../etc"), None);
        assert_eq!(parse_repo("a/b c"), None);
    }

    #[test]
    fn versions_compare() {
        assert_eq!(version_of("OdysseyVI 1.0.2"), Some((1, 0, 2, u32::MAX)));
        assert_eq!(version_of("v1.1"), Some((1, 1, 0, u32::MAX)));
        assert_eq!(version_of("1.0.6B2"), Some((1, 0, 6, 2)));
        assert_eq!(version_of("none"), None);
        assert!(version_of("OdysseyVI-1.0.10") > version_of("1.0.9"));
        assert!(version_of("1.0.6B1") < version_of("1.0.6B2"));
        assert!(version_of("1.0.6B9") < version_of("1.0.6"));
        assert!(version_of("1.0.6B1") > version_of("1.0.5"));
        assert!(is_beta("OdysseyVI 1.0.7B3") && !is_beta("1.0.7"));
    }
}

/// A PortWatch VI news item, for the home screen.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct News {
    pub title: String,
    pub dek: String,
    pub date: String,
    pub category: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct NewsFeed {
    pub fetched: u64,
    pub items: Vec<News>,
    pub error: Option<String>,
}

/// PortWatch publishes its tracker (news included) in its public GitHub repo;
/// raw files are not counted against GitHub's API limit.
const NEWS_URL: &str =
    "https://raw.githubusercontent.com/4lwayz/portwatch-vi/main/data/tracker.json";
const NEWS_SITE: &str = "https://portwatch-vi.xyz";
/// PortWatch Lab's community-tested scores: since 2026-11-30 the site's main bar and race.
const LAB_URL: &str = "https://raw.githubusercontent.com/4lwayz/portwatch-vi/main/data/community.json";
const NEWS_SECS: u64 = 10 * 60;
const NEWS_MOST: usize = 8;

fn news_path() -> PathBuf {
    launcher_dir().join("portwatch-cache.json")
}

fn fetch_news() -> R<Vec<News>> {
    let out = quiet(
        Command::new("curl.exe")
            .args([
                "-sSL",
                "--fail",
                "--max-time",
                "20",
                "-H",
                "User-Agent: Odyssey-Launcher",
            ])
            .arg(NEWS_URL),
    )
    .output()
    .map_err(|e| format!("curl.exe could not run: {e}"))?;
    if !out.status.success() {
        return Err("PortWatch could not be reached.".into());
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let items = v
        .get("news")
        .and_then(Value::as_array)
        .ok_or("PortWatch's feed has changed.")?;
    let mut news: Vec<News> = items
        .iter()
        .map(|n| News {
            title: s(n, "title"),
            dek: s(n, "dek"),
            date: s(n, "publishedAt")
                .get(..10)
                .map(str::to_string)
                .unwrap_or_else(|| s(n, "date")),
            category: s(n, "category"),
            url: format!("{NEWS_SITE}/news/{}", s(n, "id")),
        })
        .filter(|n| !n.title.is_empty())
        .collect();
    news.sort_by(|a, b| b.date.cmp(&a.date));
    news.truncate(NEWS_MOST);
    Ok(news)
}

/// The latest PortWatch news, refreshed every 10 minutes (or now with `refresh`).
pub fn news(refresh: bool) -> NewsFeed {
    let cached: Option<NewsFeed> = std::fs::read_to_string(news_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    if let Some(c) = &cached {
        if !refresh && now().saturating_sub(c.fetched) < NEWS_SECS && !c.items.is_empty() {
            return c.clone();
        }
    }
    match fetch_news() {
        Ok(items) => {
            let feed = NewsFeed {
                fetched: now(),
                items,
                error: None,
            };
            let _ = std::fs::create_dir_all(launcher_dir());
            if let Ok(text) = serde_json::to_string(&feed) {
                let _ = std::fs::write(news_path(), text);
            }
            feed
        }
        Err(e) => {
            let mut feed = cached.unwrap_or_default();
            feed.error = Some(e);
            feed
        }
    }
}

// ---- OdysseyVI: ports submitted on PortWatch VI's GitHub issues ----

const PW_REPO: &str = "4lwayz/portwatch-vi";
/// Pages of 100 issues read the first time (later, only issues changed since).
const PW_PAGES: u32 = 6;
/// Owners in github.com links that are not people's repos.
const NOT_OWNERS: [&str; 14] = [
    "user-attachments",
    "orgs",
    "settings",
    "features",
    "marketplace",
    "sponsors",
    "apps",
    "topics",
    "login",
    "notifications",
    "about",
    "pricing",
    "collections",
    "github",
];
const NOT_REPOS: [&str; 4] = [
    "4lwayz/portwatch-vi",
    "nodejs/node",
    "git/git",
    "sindresorhus/awesome",
];

#[derive(Serialize, Deserialize, Clone, Default)]
struct Submitted {
    repo: String,
    issue: u64,
    title: String,
    date: String,
    open: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct PwCache {
    /// The newest `updated_at` read: later reads ask only for what changed since.
    since: String,
    repos: Vec<Submitted>,
}

fn pw_path() -> PathBuf {
    launcher_dir().join("market-portwatch.json")
}

/// The `owner/repo`s linked in `text` (github.com links only).
pub fn repos_in(text: &str) -> Vec<String> {
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let mut found: Vec<String> = Vec::new();
    for (at, _) in text.match_indices("github.com/") {
        let rest = &text[at + "github.com/".len()..];
        let owner: String = rest.chars().take_while(|&c| ok(c)).collect();
        let after = &rest[owner.len()..];
        let Some(after) = after.strip_prefix('/') else {
            continue;
        };
        let repo: String = after.chars().take_while(|&c| ok(c)).collect();
        let repo = repo
            .trim_end_matches('.')
            .trim_end_matches(".git")
            .to_string();
        if owner.is_empty()
            || repo.is_empty()
            || NOT_OWNERS.iter().any(|o| o.eq_ignore_ascii_case(&owner))
        {
            continue;
        }
        let full = format!("{owner}/{repo}");
        if NOT_REPOS.iter().any(|r| r.eq_ignore_ascii_case(&full)) || parse_repo(&full).is_none() {
            continue;
        }
        if !found.iter().any(|f| f.eq_ignore_ascii_case(&full)) {
            found.push(full);
        }
    }
    found
}

/// Reads PortWatch's issues (all of them the first time, then only those
/// changed since) and keeps the repos linked in them.
fn scan_portwatch() -> PwCache {
    let mut cache: PwCache = std::fs::read_to_string(pw_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let first = cache.since.is_empty();
    let pages = if first { PW_PAGES } else { 1 };
    let mut newest = cache.since.clone();
    for page in 1..=pages {
        let mut path = format!(
            "repos/{PW_REPO}/issues?state=all&sort=updated&direction=desc&per_page=100&page={page}"
        );
        if !first {
            path.push_str(&format!("&since={}", cache.since));
        }
        let Ok(Value::Array(issues)) = api(&path) else {
            break;
        };
        for i in &issues {
            if i.get("pull_request").is_some() {
                continue;
            }
            let updated = s(i, "updated_at");
            if updated > newest {
                newest = updated;
            }
            let number = i.get("number").and_then(Value::as_u64).unwrap_or(0);
            let title = s(i, "title");
            let text = format!("{title}\n{}", s(i, "body"));
            for repo in repos_in(&text) {
                let item = Submitted {
                    repo: repo.clone(),
                    issue: number,
                    title: title.chars().take(200).collect(),
                    date: s(i, "created_at"),
                    open: s(i, "state") == "open",
                };
                // Newest submission of a repo wins.
                match cache
                    .repos
                    .iter_mut()
                    .find(|r| r.repo.eq_ignore_ascii_case(&repo))
                {
                    Some(old) if old.issue <= number => *old = item,
                    Some(_) => {}
                    None => cache.repos.push(item),
                }
            }
        }
        if issues.len() < 100 {
            break;
        }
    }
    cache.since = newest;
    let _ = std::fs::create_dir_all(launcher_dir());
    if let Ok(text) = serde_json::to_string(&cache) {
        let _ = std::fs::write(pw_path(), text);
    }
    cache
}

/// The Market entries for ports submitted on PortWatch.
fn portwatch_entries() -> Vec<Entry> {
    let mut list = scan_portwatch().repos;
    list.sort_by(|a, b| b.date.cmp(&a.date));
    list.into_iter()
        .map(|r| Entry {
            url: format!("https://github.com/{}", r.repo),
            description: String::new(),
            pushed: r.date,
            source: "portwatch".into(),
            issue: r.issue,
            issue_title: r.title,
            repo: r.repo,
            ..Entry::default()
        })
        .collect()
}

#[cfg(test)]
mod portwatch_tests {
    use super::*;

    #[test]
    fn repo_links_are_found_in_issue_text() {
        let text = "See https://github.com/DESANTAcmon/Desanta-VI-2. and github.com/user-attachments/assets/x \
                    plus https://github.com/4lwayz/portwatch-vi/issues/3 and (https://github.com/a_b/c.d.git)";
        assert_eq!(
            repos_in(text),
            vec![
                "DESANTAcmon/Desanta-VI-2".to_string(),
                "a_b/c.d".to_string()
            ]
        );
    }
}

// ---- OdysseyVI: the home screen's port switcher ----

/// A port the launcher can start: a Market download with an engine in it,
/// or one saved by hand.
#[derive(Serialize, Clone)]
pub struct Port {
    pub name: String,
    pub exe: String,
    /// "market" or "saved".
    pub kind: String,
    /// The repo, for Market ones.
    pub repo: String,
    /// When its engine was built (seconds since 1970).
    pub built: u64,
}

fn built_at(exe: &Path) -> u64 {
    std::fs::metadata(exe)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// Every port with an engine: Market downloads that are built, then saved ones.
pub fn ports() -> Vec<Port> {
    let mut list: Vec<Port> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(market_dir()) {
        for e in rd.flatten() {
            let dir = e.path();
            if !dir.is_dir() {
                continue;
            }
            let Some(exe) = find_engine(&dir) else {
                continue;
            };
            let repo = e.file_name().to_string_lossy().replacen("__", "/", 1);
            list.push(Port {
                name: repo.split('/').nth(1).unwrap_or(&repo).to_string(),
                built: built_at(&exe),
                exe: exe.display().to_string(),
                kind: "market".into(),
                repo,
            });
        }
    }
    list.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    for s in load_config().saved_engines {
        let exe = PathBuf::from(&s.exe);
        if list.iter().any(|p| p.exe.eq_ignore_ascii_case(&s.exe)) {
            continue;
        }
        list.push(Port {
            built: built_at(&exe),
            name: s.name,
            exe: s.exe,
            kind: "saved".into(),
            repo: String::new(),
        });
    }
    list
}

/// Saves an engine by hand under `name` (its folder's name when empty).
pub fn save_engine(name: &str, exe: &str) -> R<()> {
    let path = PathBuf::from(exe);
    if !path.is_file() {
        return Err("That engine file doesn't exist.".into());
    }
    let name = if name.trim().is_empty() {
        // ...\Odyssey18\bin\victory.exe -> Odyssey18
        path.ancestors()
            .skip(1)
            .filter_map(|a| a.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .find(|n| {
                !n.eq_ignore_ascii_case("bin")
                    && !n.eq_ignore_ascii_case("release")
                    && !n.eq_ignore_ascii_case("odyssey")
                    && !n.eq_ignore_ascii_case("target")
            })
            .unwrap_or_else(|| "My engine".into())
    } else {
        name.trim().chars().take(40).collect()
    };
    let mut c = load_config();
    c.saved_engines.retain(|s| !s.exe.eq_ignore_ascii_case(exe));
    c.saved_engines.push(SavedEngine {
        name,
        exe: exe.to_string(),
    });
    save_config(&c)
}

pub fn forget_engine(exe: &str) -> R<()> {
    let mut c = load_config();
    c.saved_engines.retain(|s| !s.exe.eq_ignore_ascii_case(exe));
    save_config(&c)
}

// ---- OdysseyVI 1.0.4: updates itself from the GitHub releases, and can go back ----

#[derive(Serialize, Clone, Default)]
pub struct UpdateCheck {
    pub current: String,
    pub update: Option<Release>,
    /// The version kept from before the last update (for going back), if any.
    pub previous: Option<String>,
    /// How the last update went ("ok 1.0.5", "failed …"), once, after it ran.
    pub last_result: Option<String>,
    pub repo: String,
    /// Whether this launcher is on the beta channel.
    pub beta: bool,
    /// Every release with a zip, newest version first (finished and beta).
    pub releases: Vec<Release>,
}

fn updates_repo() -> String {
    let c = load_config();
    parse_repo(&c.updates_repo).unwrap_or_else(|| UPDATES_REPO.to_string())
}

fn update_dir() -> PathBuf {
    launcher_dir().join("update")
}

fn previous_dir() -> PathBuf {
    launcher_dir().join("previous")
}

/// The version beside an install (bin\\version.txt, written by the build).
fn version_in(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join("bin").join("version.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Asks GitHub for the newest release (one request each time the launcher opens).
pub fn check_update(this_build: &str) -> UpdateCheck {
    let repo = updates_repo();
    let result_file = update_dir().join("result.txt");
    let last_result = std::fs::read_to_string(&result_file)
        .ok()
        .map(|s| s.trim().to_string());
    let _ = std::fs::remove_file(&result_file);
    let previous = previous_dir()
        .join("OdysseyVI.exe")
        .is_file()
        .then(|| version_in(&previous_dir()).unwrap_or_else(|| "the previous version".into()));
    let beta = load_config().beta;
    let current = version_of(this_build);
    let releases = list_releases(&repo);
    // On the beta channel the newest of all; otherwise the newest finished one.
    let update = releases
        .iter()
        .filter(|r| beta || !r.beta)
        .filter(|r| matches!((version_of(&r.tag), current), (Some(t), Some(m)) if t > m))
        .max_by_key(|r| version_of(&r.tag))
        .cloned();
    UpdateCheck {
        current: this_build.into(),
        update,
        previous,
        last_result,
        repo,
        beta,
        releases,
    }
}

/// The folder below `dir` with `OdysseyVI.exe` in it.
fn release_root(dir: &Path) -> Option<PathBuf> {
    let mut stack = vec![(dir.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        if d.join("OdysseyVI.exe").is_file() {
            return Some(d);
        }
        if depth < 3 {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    stack.push((e.path(), depth + 1));
                }
            }
        }
    }
    None
}

fn install_dir() -> R<PathBuf> {
    std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "no install folder".into())
}

/// Starts the script that waits for the launcher to close, keeps a copy of
/// this install (when `keep`), copies `from` over it and starts it again; the
/// caller closes the launcher straight after. Settings, saves, ports and
/// caches live elsewhere and are not touched.
fn swap_in(from: &Path, label: &str, keep: bool) -> R<()> {
    let install = install_dir()?;
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    let keep_step = if keep {
        format!(
            "if (Test-Path -LiteralPath '{prev}') {{ Remove-Item -LiteralPath '{prev}' -Recurse -Force -ErrorAction SilentlyContinue }}\n\
             robocopy '{to}' '{prev}' /E /R:3 /W:1 /NFL /NDL /NJH /NJS | Out-Null\n",
            prev = q(&previous_dir()),
            to = q(&install),
        )
    } else {
        String::new()
    };
    let script = format!(
        "$ErrorActionPreference = 'Continue'\n\
         Wait-Process -Id {pid} -Timeout 30 -ErrorAction SilentlyContinue\n\
         Get-Process -Name 'victory' -ErrorAction SilentlyContinue | Wait-Process -Timeout 20 -ErrorAction SilentlyContinue\n\
         Start-Sleep -Milliseconds 500\n\
         {keep_step}\
         robocopy '{from}' '{to}' /E /R:10 /W:1 /NFL /NDL /NJH /NJS | Out-Null\n\
         $code = $LASTEXITCODE\n\
         if ($code -ge 8) {{ Set-Content -LiteralPath '{result}' -Value \"failed {label} (robocopy $($code), is the folder protected?)\" }} else {{ Set-Content -LiteralPath '{result}' -Value 'ok {label}' }}\n\
         Start-Process -FilePath '{exe}' -WorkingDirectory '{to}'\n",
        pid = std::process::id(),
        from = q(from),
        to = q(&install),
        exe = q(&install.join("OdysseyVI.exe")),
        result = q(&update_dir().join("result.txt")),
    );
    let file = update_dir().join("apply.ps1");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    quiet(
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(&file),
    )
    .spawn()
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Downloads the release zip from GitHub, unpacks it, and swaps it in
/// (keeping this version for going back).
pub fn install_update(url: &str, version: &str) -> R<()> {
    if !url.starts_with("https://github.com/") {
        return Err("not a GitHub download".into());
    }
    if !install_dir()?.join("OdysseyVI.exe").is_file() {
        return Err("This copy isn't an OdysseyVI release (no OdysseyVI.exe beside it): update it with the newer zip by hand.".into());
    }
    let stage = update_dir();
    let _ = std::fs::remove_dir_all(stage.join("new"));
    std::fs::create_dir_all(stage.join("new")).map_err(|e| e.to_string())?;
    let zip = stage.join("release.zip");
    download(url, &zip)?;
    unpack(&zip, &stage.join("new"))?;
    let _ = std::fs::remove_file(&zip);
    let root = release_root(&stage.join("new")).ok_or_else(|| {
        // 1.1.3B68: say what was actually unpacked. A zip whose entries are separated with backslashes
        // unpacks as one oddly named file instead of folders, and that is the usual reason.
        let unpacked: Vec<String> = std::fs::read_dir(stage.join("new"))
            .into_iter()
            .flatten()
            .flatten()
            .take(4)
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        let saw = if unpacked.is_empty() { "nothing".to_string() } else { unpacked.join(", ") };
        format!("The download doesn't contain OdysseyVI.exe (it unpacked as: {saw}).")
    })?;
    if let Some(packaged) = version_in(&root) {
        if version_of(&packaged) != version_of(version) {
            return Err(format!("Selected {version}, but the downloaded package contains {packaged}."));
        }
    }
    swap_in(&root, version, true)
}

/// Puts back the version kept before the last update.
pub fn roll_back() -> R<()> {
    let prev = previous_dir();
    if !prev.join("OdysseyVI.exe").is_file() {
        return Err("There's no previous version kept.".into());
    }
    // The kept copy is moved aside first, so going back doesn't overwrite it with itself.
    let from = update_dir().join("back");
    let _ = std::fs::remove_dir_all(&from);
    std::fs::create_dir_all(update_dir()).map_err(|e| e.to_string())?;
    std::fs::rename(&prev, &from).map_err(|e| e.to_string())?;
    let label = version_in(&from).unwrap_or_else(|| "the previous version".into());
    swap_in(&from, &label, false)
}

/// OdysseyVI 1.1: the releases from `repo`'s Atom feed (github.com, not the API: no hourly
/// limit), for when the API's limit is used up. The feed lists published releases (no drafts)
/// by tag; the zip is the build's own name for it, and a B in the tag is a beta.
fn releases_from_feed(repo: &str) -> Vec<Release> {
    let Ok(out) = quiet(Command::new("curl.exe").args([
        "-sSL",
        "--fail",
        "--max-time",
        "20",
        "-H",
        "User-Agent: Odyssey-Launcher",
    ]).arg(format!("https://github.com/{repo}/releases.atom")))
    .output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut list = Vec::new();
    for entry in text.split("<entry>").skip(1) {
        let marker = "/releases/tag/";
        let Some(at) = entry.find(marker) else { continue };
        let rest = &entry[at + marker.len()..];
        let tag: String = rest.chars().take_while(|c| *c != '"' && *c != '<').collect();
        if tag.is_empty() || version_of(&tag).is_none() {
            continue;
        }
        let published = entry
            .split("<updated>")
            .nth(1)
            .and_then(|x| x.split("</updated>").next())
            .unwrap_or_default()
            .to_string();
        list.push(Release {
            beta: is_beta(&tag),
            notes: String::new(),
            name: format!("OdysseyVI {tag}"),
            published,
            asset_name: format!("OdysseyVI-{tag}.zip"),
            asset_url: format!("https://github.com/{repo}/releases/download/{tag}/OdysseyVI-{tag}.zip"),
            page: format!("https://github.com/{repo}/releases/tag/{tag}"),
            tag,
        });
    }
    list.sort_by(|a, b| version_of(&b.tag).cmp(&version_of(&a.tag)));
    list
}

/// Every published release of `repo` with a zip, newest version first (one request).
fn list_releases(repo: &str) -> Vec<Release> {
    let Ok(Value::Array(all)) = api(&format!("repos/{repo}/releases?per_page=50")) else {
        // The API refused (its hourly limit, used by the Market's scans too): the feed.
        return releases_from_feed(repo);
    };
    let mut list: Vec<Release> = all
        .iter()
        .filter(|r| !r.get("draft").and_then(Value::as_bool).unwrap_or(false))
        .filter_map(release_of)
        .filter(|r| {
            r.asset_name.to_ascii_lowercase().ends_with(".zip") && version_of(&r.tag).is_some()
        })
        .collect();
    list.sort_by(|a, b| version_of(&b.tag).cmp(&version_of(&a.tag)));
    list
}

/// OdysseyVI 1.1.1B12: the newest release this launcher would update to, from the releases
/// feed alone (no API request, so no hourly limit: the launcher asks once a minute). `None`:
/// nothing newer, or the feed could not be read.
pub fn poll_update(this_build: &str) -> Option<String> {
    let beta = load_config().beta;
    let current = version_of(this_build)?;
    releases_from_feed(&updates_repo())
        .into_iter()
        .filter(|r| beta || !r.beta)
        .filter(|r| version_of(&r.tag).is_some_and(|t| t > current))
        .max_by_key(|r| version_of(&r.tag))
        .map(|r| r.tag)
}

pub fn set_beta(on: bool) -> R<()> {
    let mut c = load_config();
    c.beta = on;
    save_config(&c)
}

// ---- OdysseyVI 1.0.5: the PortWatch race (their tracker's own data) ----

/// PortWatch's tracker, trimmed to what the launcher's PortWatch page shows:
/// every effort with its ladder and tracks (scored in the page the way the
/// site scores them), the headline's history, the executable's status, the
/// team bars and the latest headlines. Refreshed every 10 minutes.
pub fn portwatch_board(refresh: bool) -> R<Value> {
    let path = launcher_dir().join("portwatch-board.json");
    if !refresh
        && let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(v) = serde_json::from_str::<Value>(&text)
        && now().saturating_sub(v.get("fetched").and_then(Value::as_u64).unwrap_or(0)) < NEWS_SECS
    {
        return Ok(v);
    }
    let out = quiet(
        Command::new("curl.exe")
            .args([
                "-sSL",
                "--fail",
                "--max-time",
                "25",
                "-H",
                "User-Agent: OdysseyVI-Launcher",
            ])
            .arg(NEWS_URL),
    )
    .output()
    .map_err(|e| format!("curl.exe could not run: {e}"))?;
    if !out.status.success() {
        // Offline: the last one, if there is one.
        return std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .ok_or_else(|| "PortWatch could not be reached.".into());
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let pick = |e: &Value, keys: &[&str]| {
        let mut o = serde_json::Map::new();
        for k in keys {
            if let Some(x) = e.get(*k) {
                o.insert((*k).to_string(), x.clone());
            }
        }
        Value::Object(o)
    };
    let efforts: Vec<Value> = v
        .get("efforts")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|e| {
                    let mut o = pick(
                        e,
                        &[
                            "id",
                            "name",
                            "repo",
                            "tier",
                            "gpu",
                            "proof",
                            "gta",
                            "groundwork",
                            "manualScore",
                            "nuked",
                            "approach",
                            "target",
                            "basedOn",
                            "provenOn",
                        ],
                    );
                    if let Some(st) = e.get("stats") {
                        o["stats"] = pick(
                            st,
                            &["stars", "pushedAt", "commits7d", "archived", "missing"],
                        );
                    }
                    if let Some(sm) = e.get("summary").and_then(Value::as_str) {
                        o["summary"] = Value::String(sm.chars().take(280).collect());
                    }
                    o
                })
                .collect()
        })
        .unwrap_or_default();
    let tail = |k: &str, n: usize| {
        v.get(k)
            .and_then(Value::as_array)
            .map(|a| Value::Array(a.iter().rev().take(n).rev().cloned().collect()))
            .unwrap_or(Value::Array(Vec::new()))
    };
    // PortWatch Lab (OdysseyVI 1.1.1B14): each open build with its score, testers and tracks, in its
    // better mode and in each ray-tracing mode. Missing (offline, or not there): no Lab part.
    let lab = quiet(
        Command::new("curl.exe")
            .args(["-sSL", "--fail", "--max-time", "25", "-H", "User-Agent: OdysseyVI-Launcher"])
            .arg(LAB_URL),
    )
    .output()
    .ok()
    .filter(|o| o.status.success())
    .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok())
    .map(|c| {
        const BUILD: &[&str] = &[
            "name", "repo", "effortId", "status", "rt", "gta", "lab", "testers", "reports", "fpsRange",
            "worksShare", "crashesPerHour", "byVendor", "burst",
        ];
        const MODE: &[&str] = &[
            "score", "fps", "render", "gta", "lab", "testers", "reports", "worksShare", "crashesPerHour", "byVendor",
        ];
        let builds: serde_json::Map<String, Value> = c
            .get("builds")
            .and_then(Value::as_object)
            .map(|all| {
                all.iter()
                    .map(|(id, b)| {
                        let mut o = pick(b, BUILD);
                        if let Some(modes) = b.get("modes").and_then(Value::as_object) {
                            let m: serde_json::Map<String, Value> =
                                modes.iter().map(|(k, x)| (k.clone(), pick(x, MODE))).collect();
                            o["modes"] = Value::Object(m);
                        }
                        (id.clone(), o)
                    })
                    .collect()
            })
            .unwrap_or_default();
        serde_json::json!({
            "updated": c.get("updated").cloned().unwrap_or(Value::Null),
            "reference": c.get("reference").cloned().unwrap_or(Value::Null),
            "totals": c.get("totals").cloned().unwrap_or(Value::Null),
            "builds": builds,
        })
    })
    .unwrap_or(Value::Null);
    let board = serde_json::json!({
        "fetched": now(),
        "lab": lab,
        "updated": v.get("updated").cloned().unwrap_or(Value::Null),
        "efforts": efforts,
        "history": tail("history", 60),
        "exe": v.get("exe").cloned().unwrap_or(Value::Null),
        "teamBars": v.get("teamBars").cloned().unwrap_or(Value::Array(Vec::new())),
        "headlines": v.get("headlines").and_then(Value::as_array).map(|a| Value::Array(a.iter().take(6).cloned().collect())).unwrap_or(Value::Array(Vec::new())),
    });
    let _ = std::fs::create_dir_all(launcher_dir());
    if let Ok(text) = serde_json::to_string(&board) {
        let _ = std::fs::write(&path, text);
    }
    Ok(board)
}

// ---- OdysseyVI 1.1: shader packs ----
// The engine's translated shaders (`<cache>\shaders`) are keyed by their content and the
// translator's version and checked when read, so they carry from one PC to another; the
// card's own pipeline library (`<cache>\pipelines`) is the driver's and is never packed.
// A pack is a zip with a `shaders` folder, published as a release asset named
// `OdysseyVI-shaders*.zip` (any tag), or made on this PC to share.

#[derive(Serialize, Clone, Default)]
pub struct ShaderPackInfo {
    /// Translated shaders on this PC.
    pub files: u64,
    pub mb: u64,
    /// The newest pack published, if any.
    pub published: Option<PublishedPack>,
}

#[derive(Serialize, Clone)]
pub struct PublishedPack {
    pub tag: String,
    pub name: String,
    pub url: String,
    pub mb: u64,
    pub published: String,
}

fn count_files(dir: &Path) -> (u64, u64) {
    let (mut n, mut bytes) = (0, 0);
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                stack.push(e.path());
            } else {
                n += 1;
                bytes += m.len();
            }
        }
    }
    (n, bytes)
}

fn newest_pack() -> Option<PublishedPack> {
    let Ok(Value::Array(all)) = api(&format!("repos/{UPDATES_REPO}/releases?per_page=50")) else {
        return None;
    };
    for r in &all {
        if r.get("draft").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let assets = r.get("assets").and_then(Value::as_array).cloned().unwrap_or_default();
        if let Some(a) = assets.iter().find(|a| {
            let n = s(a, "name").to_ascii_lowercase();
            n.starts_with("odysseyvi-shaders") && n.ends_with(".zip")
        }) {
            return Some(PublishedPack {
                tag: s(r, "tag_name"),
                name: s(a, "name"),
                url: s(a, "browser_download_url"),
                mb: a.get("size").and_then(Value::as_u64).unwrap_or(0) >> 20,
                published: s(r, "published_at"),
            });
        }
    }
    None
}

pub fn shader_pack_info(cache: &Path, online: bool) -> ShaderPackInfo {
    let (files, bytes) = count_files(&cache.join("shaders"));
    ShaderPackInfo { files, mb: bytes >> 20, published: if online { newest_pack() } else { None } }
}

/// Zips this PC's translated shaders into Downloads; returns the zip's path.
pub fn shader_pack_export(cache: &Path) -> R<String> {
    if !cache.join("shaders").is_dir() {
        return Err("There are no prepared shaders yet: play or prepare graphics first.".into());
    }
    let home = std::env::var("USERPROFILE").map_err(|_| "no user folder")?;
    let downloads = PathBuf::from(home).join("Downloads");
    let _ = std::fs::create_dir_all(&downloads);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let zip = downloads.join(format!("OdysseyVI-shaders-{stamp}.zip"));
    let ok = quiet(Command::new("tar.exe").arg("-a").arg("-cf").arg(&zip).arg("-C").arg(cache).arg("shaders"))
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        let _ = std::fs::remove_file(&zip);
        return Err("The shader pack could not be made.".into());
    }
    Ok(zip.display().to_string())
}

/// Adds the shaders of a pack zip to this PC's (ones already here are kept); returns how many were added.
pub fn shader_pack_import(cache: &Path, zip: &Path) -> R<u64> {
    let tmp = cache.join("pack-import");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = (|| {
        unpack(zip, &tmp)?;
        let from = tmp.join("shaders");
        if !from.is_dir() {
            return Err("That zip isn't a shader pack (it has no shaders folder).".to_string());
        }
        let to = cache.join("shaders");
        let mut added = 0;
        let mut stack = vec![from.clone()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let Ok(rel) = p.strip_prefix(&from) else { continue };
                let dest = to.join(rel);
                if p.is_dir() {
                    let _ = std::fs::create_dir_all(&dest);
                    stack.push(p);
                } else if !dest.exists() {
                    if let Some(parent) = dest.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::rename(&p, &dest).is_ok() || std::fs::copy(&p, &dest).is_ok() {
                        added += 1;
                    }
                }
            }
        }
        Ok(added)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// Downloads the newest published pack and adds it.
pub fn shader_pack_download(cache: &Path) -> R<u64> {
    let pack = newest_pack().ok_or("No shader pack has been published yet.")?;
    if !pack.url.starts_with("https://github.com/") {
        return Err("not a GitHub download".into());
    }
    std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let zip = cache.join("pack-download.zip");
    download(&pack.url, &zip)?;
    let r = shader_pack_import(cache, &zip);
    let _ = std::fs::remove_file(&zip);
    r
}
