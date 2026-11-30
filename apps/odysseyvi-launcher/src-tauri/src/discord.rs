//! OdysseyVI 1.0.2: Discord status ("Playing OdysseyVI"), through the Discord
//! app's own local connection (a named pipe): nothing goes over the
//! internet from here, and it does nothing when Discord isn't running.
//! Needs the ID of a Discord application (made once, free, on Discord's
//! developer site), which names what's shown.

use std::fs::File;
use std::io::{Read, Write};
use std::sync::Mutex;

use serde_json::{Value, json};

type R<T> = Result<T, String>;

static PIPE: Mutex<Option<(File, String)>> = Mutex::new(None);

fn frame(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = Vec::with_capacity(8 + text.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

/// Reads one reply (Discord answers every message; unread, its pipe fills).
fn read_reply(f: &mut File) -> R<Value> {
    let mut head = [0u8; 8];
    f.read_exact(&mut head).map_err(|e| e.to_string())?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > 1 << 20 {
        return Err("bad reply".into());
    }
    let mut body = vec![0u8; len];
    f.read_exact(&mut body).map_err(|e| e.to_string())?;
    serde_json::from_slice(&body).map_err(|e| e.to_string())
}

fn connect(client_id: &str) -> R<File> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        let Ok(mut f) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
        else {
            continue;
        };
        f.write_all(&frame(0, &json!({ "v": 1, "client_id": client_id })))
            .map_err(|e| e.to_string())?;
        let reply = read_reply(&mut f)?;
        if reply.get("evt").and_then(Value::as_str) == Some("READY") {
            return Ok(f);
        }
        return Err(reply
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Discord refused the application ID.")
            .to_string());
    }
    Err("Discord isn't running.".into())
}

/// Shows `details` / `state` on the user's Discord profile, with a timer
/// from `start` (seconds since 1970; 0 for none).
pub fn set(client_id: &str, details: &str, state: &str, start: u64) -> R<()> {
    let id = client_id.trim();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err("Put in your Discord application ID (numbers only).".into());
    }
    let mut guard = PIPE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.as_ref().is_none_or(|(_, cid)| cid != id) {
        *guard = Some((connect(id)?, id.to_string()));
    }
    let mut activity = json!({
        "details": details.chars().take(120).collect::<String>(),
        "state": state.chars().take(120).collect::<String>(),
        "assets": { "large_image": "logo", "large_text": "OdysseyVI" },
    });
    if start > 0 {
        activity["timestamps"] = json!({ "start": start });
    }
    let msg = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())),
    });
    let sent = {
        let (f, _) = guard.as_mut().expect("connected above");
        f.write_all(&frame(1, &msg))
            .map_err(|e| e.to_string())
            .and_then(|()| read_reply(f).map(|_| ()))
    };
    if sent.is_err() {
        // Discord was closed or restarted: next time connects again.
        *guard = None;
    }
    sent
}

/// Clears the status (and lets go of Discord).
pub fn clear() {
    let mut guard = PIPE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((f, _)) = guard.as_mut() {
        let msg = json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id() }, "nonce": "clear" });
        let _ = f.write_all(&frame(1, &msg)).map(|()| read_reply(f));
    }
    *guard = None;
}
