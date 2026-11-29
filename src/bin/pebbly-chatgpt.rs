//! Opt-in desktop companion. Run --probe for content-free diagnostics, --watch to
//! publish status to Pebbly. No settings, autostart or app permissions are changed.
use pebbly::activities::chatgpt_desktop::{Detector, Status};
use pebbly::platform::chatgpt_desktop::DesktopReader;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::CreateMutexW;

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
    let port = port().ok_or("discovery_unavailable")?;
    let info = request(port, "GET", "/v1", None)?;
    if info["name"] != "Pebbly" || info["api"] != 1 {
        return Err("not_pebbly");
    }
    let (state, title) = status.api();
    let body = json!({ "app": "ChatGPT Desktop Bridge", "title": title, "state": state,
        "icon": "glyph:E8F2", "accent": "#10A37F" });
    let reply = request(port, "PUT", "/v1/activities/desktop", Some(&body))?;
    if reply["ok"] == true {
        Ok(())
    } else {
        Err("not_delivered")
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.as_slice() != ["--probe"] && args.as_slice() != ["--watch"] {
        println!("pebbly-chatgpt --probe | --watch\nRead-only Windows accessibility bridge. No titles or conversation text are sent.\n--watch runs until desktop-bridge.stop exists beside this exe.");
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
    while !stop.exists() {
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
    unsafe {
        let _ = CloseHandle(mutex);
    }
    Ok(())
}
