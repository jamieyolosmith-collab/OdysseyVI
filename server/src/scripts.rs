//! 1.1.3B61: server scripts ("resources"), FiveM's idea done as small programs of the owner's own.
//!
//! Each file in the `resources` folder beside the server is started with it: `.ps1` (PowerShell), `.py`
//! (Python), `.js` (Node), `.cmd`/`.bat` and `.exe`. A name that starts with `_` is left off. The server
//! writes events to a script's input, one JSON object a line, and takes commands from its output the same
//! way (any other line it prints goes in the server's window, marked with its name):
//!
//! ```text
//! events:   {"event":"start","server":"My server"}
//!           {"event":"join","id":3,"name":"Bob","license":"license:…"}
//!           {"event":"leave","id":3,"name":"Bob","license":"license:…"}
//!           {"event":"chat","id":3,"name":"Bob","text":"hello"}
//!           {"event":"command","id":3,"name":"Bob","command":"heal","args":"me now"}   (registered ones)
//!           {"event":"died","id":3,"name":"Bob"}
//!           {"event":"players","players":[{"id":3,"name":"Bob","license":"…","x":1,"y":2,"z":3}]}
//! commands: {"do":"command","name":"heal"}        /heal in the chat comes to this script, not the others
//!           {"do":"say","text":"…"}               {"do":"tell","id":3,"text":"…"}
//!           {"do":"kick","id":3,"reason":"…"}     {"do":"ban","id":3,"hours":24,"reason":"…"} (0: for good)
//!           {"do":"teleport","id":3,"x":0,"y":0,"z":70}   {"do":"teleport","id":3,"to":5}
//!           {"do":"freeze","id":3}  {"do":"unfreeze","id":3}  {"do":"heal","id":3}
//!           {"do":"players"}                      {"do":"alert","text":"…"}  (OdzAdmin's alerts)
//! ```
//!
//! A script that stops is started again after 10 seconds (five times at most, then left off).

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How a script is started, by its kind (none: not a script).
pub fn command_for(path: &Path) -> Option<Command> {
    let name = path.file_name()?.to_str()?;
    if name.starts_with('_') || name.starts_with('.') {
        return None;
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let file = path.as_os_str();
    let mut c = match ext.as_str() {
        "ps1" => {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(file);
            c
        }
        "py" => {
            let mut c = Command::new(if cfg!(windows) { "python" } else { "python3" });
            c.arg("-u").arg(file);
            c
        }
        "js" => {
            let mut c = Command::new("node");
            c.arg(file);
            c
        }
        "cmd" | "bat" => {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(file);
            c
        }
        "exe" => Command::new(file),
        _ => return None,
    };
    if let Some(dir) = path.parent() {
        c.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No window of its own (CREATE_NO_WINDOW).
        c.creation_flags(0x0800_0000);
    }
    Some(c)
}

/// The scripts in a folder, by name.
pub fn find(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && command_for(p).is_some()).collect())
        .unwrap_or_default();
    all.sort();
    all
}

struct Script {
    name: String,
    path: PathBuf,
    child: Option<Child>,
    input: Option<ChildStdin>,
    starts: u32,
    next_start: Option<Instant>,
}

/// The running scripts, and the commands they've sent (by script name), not yet done.
pub struct Scripts {
    all: Vec<Script>,
    inbox: Arc<Mutex<VecDeque<(String, String)>>>,
}

const MOST_STARTS: u32 = 5;

impl Scripts {
    /// The scripts in `dir`, started (none when the folder is missing or empty).
    pub fn start(dir: &Path, server_name: &str) -> Scripts {
        let mut s = Scripts { all: Vec::new(), inbox: Arc::new(Mutex::new(VecDeque::new())) };
        for path in find(dir) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("script").to_string();
            s.all.push(Script { name, path, child: None, input: None, starts: 0, next_start: Some(Instant::now()) });
        }
        s.tick(Instant::now(), server_name);
        s
    }

    pub fn any(&self) -> bool {
        !self.all.is_empty()
    }

    pub fn names(&self) -> Vec<(String, bool)> {
        self.all.iter().map(|s| (s.name.clone(), s.child.is_some())).collect()
    }

    /// Stopped scripts noticed, and started again when due.
    pub fn tick(&mut self, now: Instant, server_name: &str) {
        for s in &mut self.all {
            if let Some(c) = &mut s.child
                && let Ok(Some(status)) = c.try_wait()
            {
                s.child = None;
                s.input = None;
                if s.starts >= MOST_STARTS {
                    super::say(&format!("Script {} stopped ({status}); left off after {MOST_STARTS} starts", s.name));
                } else {
                    super::say(&format!("Script {} stopped ({status}); starting it again in 10 seconds", s.name));
                    s.next_start = Some(now + Duration::from_secs(10));
                }
            }
            if s.child.is_some() || s.next_start.is_none_or(|t| now < t) {
                continue;
            }
            s.next_start = None;
            s.starts += 1;
            let Some(mut c) = command_for(&s.path) else { continue };
            c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            match c.spawn() {
                Ok(mut child) => {
                    let name = s.name.clone();
                    if let Some(out) = child.stdout.take() {
                        let (inbox, name) = (Arc::clone(&self.inbox), name.clone());
                        std::thread::spawn(move || {
                            for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                                let line = String::from_utf8_lossy(&line).trim().to_string();
                                if line.is_empty() {
                                    continue;
                                }
                                let mut q = inbox.lock().unwrap_or_else(|e| e.into_inner());
                                if q.len() < 1000 {
                                    q.push_back((name.clone(), line));
                                }
                            }
                        });
                    }
                    if let Some(err) = child.stderr.take() {
                        std::thread::spawn(move || {
                            for line in BufReader::new(err).split(b'\n').map_while(Result::ok) {
                                let line = String::from_utf8_lossy(&line).trim_end().to_string();
                                if !line.is_empty() {
                                    super::say(&format!("[{name}] {line}"));
                                }
                            }
                        });
                    }
                    s.input = child.stdin.take();
                    s.child = Some(child);
                    super::say(&format!("Script {} started", s.name));
                    let hello = format!("{{\"event\":\"start\",\"server\":{}}}", super::admin::esc(server_name));
                    write_line(s, &hello);
                }
                Err(e) => {
                    let how = match s.path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
                        Some("py") => " (is Python installed?)",
                        Some("js") => " (is Node.js installed?)",
                        _ => "",
                    };
                    super::say(&format!("Script {} couldn't start: {e}{how}", s.name));
                    if s.starts < MOST_STARTS {
                        s.next_start = Some(now + Duration::from_secs(10));
                    }
                }
            }
        }
    }

    /// An event to one script (by name) or all of them.
    pub fn send(&mut self, to: Option<&str>, line: &str) {
        for s in self.all.iter_mut().filter(|s| to.is_none_or(|n| n == s.name)) {
            write_line(s, line);
        }
    }

    /// What the scripts said since last asked: (script, line).
    pub fn take(&self) -> Vec<(String, String)> {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect()
    }
}

fn write_line(s: &mut Script, line: &str) {
    let Some(input) = &mut s.input else { return };
    if input.write_all(line.as_bytes()).and_then(|_| input.write_all(b"\n")).and_then(|_| input.flush()).is_err() {
        // It isn't reading any more (it's stopping): noticed by tick.
        s.input = None;
    }
}

impl Drop for Scripts {
    fn drop(&mut self) {
        for s in &mut self.all {
            s.input = None;
            if let Some(c) = &mut s.child {
                let _ = c.kill();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_told_by_their_kind_and_underscores_leave_them_off() {
        for n in ["a.ps1", "b.PY", "c.js", "d.cmd", "e.bat", "f.exe"] {
            assert!(command_for(Path::new(n)).is_some(), "{n}");
        }
        for n in ["_off.ps1", "readme.txt", "notes", ".hidden.js"] {
            assert!(command_for(Path::new(n)).is_none(), "{n}");
        }
    }

    /// The example shipped in the resources folder, run by Windows PowerShell (on the Windows build only).
    #[cfg(windows)]
    #[test]
    fn the_example_script_welcomes_lists_and_reports() {
        use super::super::admin::{J, parse};
        let dir = std::env::temp_dir().join(format!("odz-example-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("windows/resources/welcome-and-report.ps1");
        std::fs::copy(&example, dir.join("welcome-and-report.ps1")).unwrap();
        let mut s = Scripts::start(&dir, "Test");
        let wait_for = |s: &Scripts, n: usize| -> Vec<J> {
            let until = Instant::now() + Duration::from_secs(30);
            let mut got = Vec::new();
            while got.len() < n && Instant::now() < until {
                got.extend(s.take().into_iter().map(|(_, l)| parse(&l).unwrap_or_else(|| panic!("not JSON: {l}"))));
                std::thread::sleep(Duration::from_millis(50));
            }
            assert_eq!(got.len(), n, "{got:?}");
            got
        };
        let got = wait_for(&s, 2);
        assert_eq!((got[0].get("do").str(), got[0].get("name").str()), ("command".into(), "online".into()));
        assert_eq!((got[1].get("do").str(), got[1].get("name").str()), ("command".into(), "report".into()));
        s.send(None, "{\"event\":\"join\",\"id\":3,\"name\":\"Bob\",\"license\":\"\"}");
        let got = wait_for(&s, 1);
        assert_eq!((got[0].get("do").str(), got[0].get("id").num()), ("tell".into(), Some(3.0)));
        assert!(got[0].get("text").str().starts_with("Welcome, Bob!"));
        s.send(None, "{\"event\":\"command\",\"id\":3,\"name\":\"Bob\",\"license\":\"\",\"command\":\"report\",\"args\":\"a cheater\"}");
        let got = wait_for(&s, 2);
        assert_eq!((got[0].get("do").str(), got[0].get("text").str()), ("alert".into(), "Report from Bob: a cheater".into()));
        assert_eq!(got[1].get("do").str(), "tell");
        s.send(None, "{\"event\":\"command\",\"id\":3,\"name\":\"Bob\",\"license\":\"\",\"command\":\"online\",\"args\":\"\"}");
        let got = wait_for(&s, 1);
        assert_eq!(got[0].get("do").str(), "players");
        s.send(None, "{\"event\":\"players\",\"players\":[{\"id\":3,\"name\":\"Bob\",\"license\":\"\",\"x\":0,\"y\":0,\"z\":0},{\"id\":4,\"name\":\"Ann\",\"license\":\"\",\"x\":0,\"y\":0,\"z\":0}]}");
        let got = wait_for(&s, 1);
        assert_eq!((got[0].get("do").str(), got[0].get("id").num(), got[0].get("text").str()), ("tell".into(), Some(3.0), "Online (2): Bob, Ann".into()));
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_script_hears_events_and_its_commands_come_back() {
        let dir = std::env::temp_dir().join(format!("odz-scripts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A Python script that answers each event with the event's name in a "say", and prints a plain line.
        let has_python = Command::new("python3").arg("--version").output().is_ok();
        if !has_python {
            return;
        }
        std::fs::write(
            dir.join("echo.py"),
            "import sys, json\nprint('hello from the script')\nfor line in sys.stdin:\n    e = json.loads(line)\n    print(json.dumps({'do': 'say', 'text': e['event']}))\n",
        )
        .unwrap();
        std::fs::write(dir.join("_off.py"), "print('never')\n").unwrap();
        let mut s = Scripts::start(&dir, "Test");
        assert_eq!(s.names(), vec![("echo.py".to_string(), true)]);
        s.send(None, "{\"event\":\"join\",\"id\":1,\"name\":\"Bob\"}");
        let until = Instant::now() + Duration::from_secs(10);
        let mut got = Vec::new();
        while got.len() < 3 && Instant::now() < until {
            got.extend(s.take());
            std::thread::sleep(Duration::from_millis(20));
        }
        let lines: Vec<&str> = got.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(lines, ["hello from the script", "{\"do\": \"say\", \"text\": \"start\"}", "{\"do\": \"say\", \"text\": \"join\"}"]);
        assert!(got.iter().all(|(n, _)| n == "echo.py"));
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
