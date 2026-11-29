//! Opt-in desktop companion. Run --probe for content-free diagnostics, --watch to
//! publish status to Pebbly. No settings, autostart or app permissions are changed.
use pebbly::activities::chatgpt_desktop::{Detector, Status};
use pebbly::activities::chatgpt_hooks::{opaque, HookState, Phase};
use pebbly::platform::chatgpt_desktop::DesktopReader;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

fn port() -> Option<u16> {
    let file = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Pebbly/api.json");
    if std::fs::metadata(&file).ok()?.len() > 4096 {
        return None;
    }
    let v: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    if v["name"] != "Pebbly" || v["api"] != 1 {
        return None;
    }
    u16::try_from(v["port"].as_u64()?).ok().filter(|p| *p > 0)
}

fn request(port: u16, method: &str, path: &str, body: Option<&Value>) -> Result<Value, &'static str> {
    let mut stream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_secs(2)).map_err(|_| "unreachable")?;
    stream.set_read_timeout(Some(Duration::from_secs(25))).map_err(|_| "timeout")?;
    stream.set_write_timeout(Some(Duration::from_secs(3))).map_err(|_| "timeout")?;
    let body = body.map(Value::to_string).unwrap_or_default();
    let raw = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(raw.as_bytes()).map_err(|_| "send_failed")?;
    let mut reply = Vec::new();
    stream.take(8193).read_to_end(&mut reply).map_err(|_| "read_failed")?;
    if reply.len() > 8192 {
        return Err("oversize_reply");
    }
    let split = reply.windows(4).position(|w| w == b"\r\n\r\n").ok_or("invalid_reply")?;
    let head = std::str::from_utf8(&reply[..split]).map_err(|_| "invalid_reply")?;
    if head.lines().next().and_then(|s| s.split_whitespace().nth(1)) != Some("200") {
        return Err("not_allowed_or_pending");
    }
    serde_json::from_slice(&reply[split + 4..]).map_err(|_| "invalid_reply")
}

fn publish(status: Status) -> Result<(), &'static str> {
    let (state, title) = status.api();
    publish_body(
        "desktop",
        &json!({ "app": "ChatGPT Desktop Bridge", "title": title, "state": state,
        "icon": "glyph:E8F2", "accent": "#10A37F" }),
    )
}

fn publish_body(id: &str, body: &Value) -> Result<(), &'static str> {
    let port = port().ok_or("discovery_unavailable")?;
    let info = request(port, "GET", "/v1", None)?;
    if info["name"] != "Pebbly" || info["api"] != 1 {
        return Err("not_pebbly");
    }
    let reply = request(port, "PUT", &format!("/v1/activities/{id}"), Some(body))?;
    if reply["ok"] == true {
        Ok(())
    } else {
        Err("not_delivered")
    }
}

fn hook_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Pebbly/chatgpt-hooks"))
}

fn load_hook(path: &std::path::Path) -> Option<HookState> {
    if std::fs::metadata(path).ok()?.len() > 65536 {
        return None;
    }
    let state: HookState = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (state.version == 1 && state.id.len() == 16 && state.id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(state)
}

fn save_hook_event() -> Option<()> {
    let mut raw = Vec::new();
    std::io::stdin().take(256 * 1024 + 1).read_to_end(&mut raw).ok()?;
    if raw.len() > 256 * 1024 {
        return None;
    }
    let event: Value = serde_json::from_slice(&raw).ok()?;
    let session = event["session_id"].as_str().filter(|s| !s.is_empty() && s.len() <= 512)?;
    let id = opaque(session);
    let dir = hook_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{id}.json"));
    let mutex = unsafe { CreateMutexW(None, false, &HSTRING::from(format!("Local\\Pebbly.ChatGPTHook.{id}"))).ok()? };
    // Lock only our sanitized mailbox reducer, never an app action or API request.
    let wait = unsafe { WaitForSingleObject(mutex, 300) };
    if wait.0 != 0 && wait.0 != 0x80 {
        unsafe {
            let _ = CloseHandle(mutex);
        }
        return None;
    }
    let mut state = load_hook(&path).unwrap_or_default();
    if state.apply(&event, unsafe { GetTickCount64() }) {
        if let Ok(bytes) = serde_json::to_vec(&state) {
            let temp = dir.join(format!("{id}.{}.tmp", std::process::id()));
            if std::fs::write(&temp, bytes).is_ok() {
                let _ = std::fs::rename(&temp, &path);
            }
        }
    }
    unsafe {
        let _ = ReleaseMutex(mutex);
        let _ = CloseHandle(mutex);
    }
    Some(())
}

fn hook_states() -> Vec<HookState> {
    let Some(dir) = hook_dir() else { return Vec::new() };
    let Ok(files) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut states: Vec<_> = files
        .flatten()
        .take(256)
        .filter_map(|file| {
            let path = file.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                return None;
            }
            let state = load_hook(&path)?;
            (path.file_stem().and_then(|s| s.to_str()) == Some(state.id.as_str())).then_some(state)
        })
        .collect();
    states.sort_by_key(|s| std::cmp::Reverse(s.updated_ms));
    states.truncate(3); // Documented external-API per-app activity limit.
    states
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--hook"] {
        // No decisions, modifications or model context. Valid for every event,
        // including Stop/SubagentStop which require JSON on successful stdout.
        let _ = save_hook_event();
        println!("{{}}");
        return Ok(());
    }
    if args.as_slice() != ["--probe"] && args.as_slice() != ["--watch"] {
        println!("pebbly-chatgpt --probe | --watch | --hook\nLocal lifecycle hooks and accessibility fallback. No conversation content is sent.\n--watch runs until desktop-bridge.stop exists beside this exe.");
        return Ok(());
    }
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    }
    let reader = DesktopReader::new()?;
    if args[0] == "--probe" {
        println!("{}", serde_json::to_string(&reader.snapshot())?);
        return Ok(());
    }
    let mutex = unsafe { CreateMutexW(None, false, w!("Local\\Pebbly.ChatGPTDesktopBridge"))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            let _ = CloseHandle(mutex);
        }
        return Err("Desktop bridge is already running".into());
    }
    let stop = std::env::current_exe()?.with_file_name("desktop-bridge.stop");
    let start = Instant::now();
    let mut detector = Detector::default();
    let mut latest = None;
    let mut pending = false;
    let mut last_sent = Instant::now() - Duration::from_secs(60);
    let mut hook_sent: HashMap<String, (u64, Instant, bool)> = HashMap::new();
    let mut fallback_suppressed = false;
    while !stop.exists() {
        let now = unsafe { GetTickCount64() };
        let states = hook_states();
        let rich_active = states.iter().any(|s| {
            s.updated_ms <= now
                && now - s.updated_ms < 3_600_000
                && (!s.terminal || now - s.updated_ms <= 30000)
                && !matches!(s.phase, Phase::Ready | Phase::Closed)
        });
        for id in hook_sent.keys().filter(|id| !states.iter().any(|s| &s.id == *id)).cloned().collect::<Vec<_>>() {
            if publish_body(&format!("hook-{id}"), &json!({"app":"ChatGPT Desktop Bridge","state":"clear"})).is_ok() {
                hook_sent.remove(&id);
            }
        }
        for state in &states {
            let age = now.saturating_sub(state.updated_ms);
            let expired = state.updated_ms > now || age > 3_600_000 || (state.terminal && age > 30000);
            let (revision, sent, was_expired) = hook_sent
                .get(&state.id)
                .copied()
                .unwrap_or((0, Instant::now() - Duration::from_secs(60), !expired));
            let heartbeat = !expired && !state.terminal && sent.elapsed() > Duration::from_secs(30);
            if revision == state.revision && was_expired == expired && !heartbeat {
                continue;
            }
            let mut body = state.activity();
            if expired {
                body["state"] = json!("clear");
            }
            if publish_body(&format!("hook-{}", state.id), &body).is_ok() {
                hook_sent.insert(state.id.clone(), (state.revision, Instant::now(), expired));
            }
        }
        if rich_active {
            if !fallback_suppressed {
                let _ = publish(Status::Clear);
                fallback_suppressed = true;
                detector = Detector::default();
                latest = None;
                pending = false;
            }
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        fallback_suppressed = false;
        let snapshot = reader.snapshot();
        if let Some(state) = detector.sample(snapshot, start.elapsed().as_millis() as u64) {
            latest = Some(state);
            pending = true;
        }
        let heartbeat =
            matches!(latest, Some(Status::Working | Status::Thinking | Status::Attention | Status::Failed)) && last_sent.elapsed() >= Duration::from_secs(30);
        if pending || heartbeat {
            if let Some(state) = latest {
                match publish(state) {
                    Ok(()) => {
                        pending = false;
                        last_sent = Instant::now();
                    }
                    Err(error) => {
                        // Fixed error code only. No UI labels, text, paths or user data.
                        eprintln!("Desktop bridge: {error}");
                        std::thread::sleep(Duration::from_secs(5));
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    let _ = publish(Status::Clear);
    for id in hook_sent.keys() {
        let _ = publish_body(&format!("hook-{id}"), &json!({"app":"ChatGPT Desktop Bridge","state":"clear"}));
    }
    unsafe {
        let _ = CloseHandle(mutex);
    }
    Ok(())
}
