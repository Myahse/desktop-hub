//! Momo's brain: the local Ollama server (http://127.0.0.1:11434). Nothing leaves this PC.
//!
//! A tiny HTTP/1.0 client over a plain TCP socket (no new dependency). HTTP/1.0 makes the
//! server answer in one piece and close the connection, so no chunked decoding is needed
//! (it is handled anyway, just in case).

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const HOST: &str = "127.0.0.1:11434";

/// Models Momo likes, best first (small, quick, good at following instructions).
const PREFERRED: &[&str] = &["qwen3", "gemma3", "llama3.2", "qwen2.5", "llama3.1", "gemma2", "mistral", "phi4", "phi3"];

fn http(method: &str, path: &str, body: &str, timeout: Duration) -> Result<Value, String> {
    let addr: SocketAddr = HOST.parse().unwrap();
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(600)).map_err(|_| "Ollama is not running".to_string())?;
    let _ = s.set_read_timeout(Some(timeout));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    let req = format!(
        "{method} {path} HTTP/1.0\r\nHost: {HOST}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).map_err(|e| if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock { "the model took too long".to_string() } else { e.to_string() })?;
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no reply")?;
    let head = String::from_utf8_lossy(&buf[..split]).to_ascii_lowercase();
    let mut data = buf[split + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        data = dechunk(&data);
    }
    let v: Value = serde_json::from_slice(&data).map_err(|_| format!("odd reply: {}", head.lines().next().unwrap_or("")))?;
    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
        return Err(e.to_string());
    }
    Ok(v)
}

fn dechunk(mut d: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(nl) = d.windows(2).position(|w| w == b"\r\n") {
        let n = usize::from_str_radix(String::from_utf8_lossy(&d[..nl]).trim(), 16).unwrap_or(0);
        if n == 0 {
            break;
        }
        let start = nl + 2;
        out.extend_from_slice(&d[start..(start + n).min(d.len())]);
        d = &d[(start + n + 2).min(d.len())..];
    }
    out
}

/// The models installed in Ollama (names like "qwen3:4b").
pub fn models() -> Result<Vec<String>, String> {
    let v = http("GET", "/api/tags", "", Duration::from_secs(5))?;
    Ok(v["models"]
        .as_array()
        .map(|a| a.iter().filter_map(|m| m["name"].as_str().map(String::from)).filter(|n| !n.contains("embed")).collect())
        .unwrap_or_default())
}

/// The model to use: the one chosen, else the best installed one.
pub fn pick(chosen: Option<&str>) -> Result<String, String> {
    let all = models()?;
    if let Some(c) = chosen {
        if let Some(m) = all.iter().find(|m| m.as_str() == c || m.split(':').next() == Some(c)) {
            return Ok(m.clone());
        }
    }
    for p in PREFERRED {
        if let Some(m) = all.iter().find(|m| m.starts_with(p)) {
            return Ok(m.clone());
        }
    }
    all.into_iter().next().ok_or_else(|| "no model installed in Ollama".to_string())
}

/// One answer from the model. `json`: ask for a JSON object.
pub fn chat(model: &str, messages: &[(String, String)], json_out: bool, timeout: Duration) -> Result<String, String> {
    let msgs: Vec<Value> = messages.iter().map(|(r, c)| json!({"role": r, "content": c})).collect();
    let mut body = json!({
        "model": model,
        "messages": msgs,
        "stream": false,
        // free the graphics memory a few minutes after he is done
        "keep_alive": "5m",
        "options": {"num_ctx": 4096, "temperature": if json_out { 0.1 } else { 0.6 }},
        "think": false,
    });
    if json_out {
        body["format"] = json!("json");
    }
    let r = http("POST", "/api/chat", &body.to_string(), timeout);
    // older Ollama or a model without a "thinking" switch: ask again without it
    let r = match r {
        Err(e) if e.contains("think") => {
            body.as_object_mut().unwrap().remove("think");
            http("POST", "/api/chat", &body.to_string(), timeout)
        }
        r => r,
    }?;
    let text = r["message"]["content"].as_str().unwrap_or("").to_string();
    Ok(strip_think(&text).trim().to_string())
}

fn strip_think(s: &str) -> String {
    match (s.find("<think>"), s.find("</think>")) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &s[..a], &s[b + 8..]),
        _ => s.to_string(),
    }
}

/// Downloads `model` into Ollama, calling `progress(done bytes, total bytes, status)` as it
/// goes. Ollama keeps what it already has, so a stopped download picks up where it was.
pub fn pull(model: &str, mut progress: impl FnMut(u64, u64, &str)) -> Result<(), String> {
    use std::collections::HashMap;
    let addr: SocketAddr = HOST.parse().unwrap();
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(600)).map_err(|_| "Ollama is not running".to_string())?;
    // a quiet network for 2 minutes means it's stuck
    let _ = s.set_read_timeout(Some(Duration::from_secs(120)));
    let body = json!({ "model": model, "stream": true }).to_string();
    let req = format!(
        "POST /api/pull HTTP/1.0\r\nHost: {HOST}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf: Vec<u8> = Vec::new();
    let mut head_done = false;
    let mut parts: HashMap<String, (u64, u64)> = HashMap::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let n = s.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("the connection closed early".into());
        }
        buf.extend_from_slice(&chunk[..n]);
        if !head_done {
            let Some(split) = buf.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
            buf.drain(..split + 4);
            head_done = true;
        }
        // one JSON object per line
        while let Some(nl) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=nl).collect();
            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
            if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
                return Err(e.to_string());
            }
            let status = v["status"].as_str().unwrap_or("");
            if status == "success" {
                return Ok(());
            }
            if let (Some(d), Some(t)) = (v["digest"].as_str(), v["total"].as_u64()) {
                parts.insert(d.to_string(), (v["completed"].as_u64().unwrap_or(0), t));
            }
            let (done, total) = parts.values().fold((0, 0), |(a, b), (c, t)| (a + c, b + t));
            progress(done, total, status);
        }
    }
}
