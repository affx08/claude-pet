//! Tiny localhost HTTP server the Claude Code hooks POST to. One thread per request, because
//! a prompt request is held open until you answer it in the pet.
use serde_json::Value;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub type Waiter = (u64, Receiver<Option<Value>>);

/// `on_hook(event, json)` returns a waiter when the pet must ask you first; `cancel(id)` drops a prompt.
pub fn start<H, C>(port: u16, on_hook: H, cancel: C)
where
    H: Fn(&str, Value) -> Option<Waiter> + Send + Sync + Clone + 'static,
    C: Fn(u64) + Send + Sync + Clone + 'static,
{
    std::thread::spawn(move || {
        let l = match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => l,
            Err(e) => return eprintln!("Claude Pet: can't listen on port {port}: {e}"),
        };
        for s in l.incoming().flatten() {
            let (h, c) = (on_hook.clone(), cancel.clone());
            std::thread::spawn(move || handle(s, h, c));
        }
    });
}

fn respond(s: &mut TcpStream, code: &str, body: &str) {
    let _ = s.set_nonblocking(false);
    let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn handle<H, C>(mut s: TcpStream, on_hook: H, cancel: C)
where
    H: Fn(&str, Value) -> Option<Waiter>,
    C: Fn(u64),
{
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let head_end = loop {
        match s.read(&mut tmp) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
        }
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
        if buf.len() > 64 * 1024 {
            return respond(&mut s, "431 Too Large", "");
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let (mut len, mut ctype) = (0usize, String::new());
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => len = v.trim().parse().unwrap_or(0),
                "content-type" => ctype = v.trim().to_ascii_lowercase(),
                _ => {}
            }
        }
    }
    let event = path.strip_prefix(crate::hooks::TAG).unwrap_or("");
    // a JSON content-type forces browsers to preflight, so web pages can't poke the pet
    if method != "POST" || event.is_empty() || !event.chars().all(|c| c.is_ascii_alphanumeric()) || !ctype.starts_with("application/json") {
        return respond(&mut s, "404 Not Found", "");
    }
    if len > 8 * 1024 * 1024 {
        return respond(&mut s, "413 Too Large", "");
    }
    let mut body = buf[head_end..].to_vec();
    while body.len() < len {
        match s.read(&mut tmp) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&tmp[..n]),
        }
    }
    let Ok(ev) = serde_json::from_slice::<Value>(&body[..len.min(body.len())]) else {
        return respond(&mut s, "400 Bad Request", "");
    };
    let Some((id, rx)) = on_hook(event, ev) else {
        return respond(&mut s, "200 OK", "");
    };
    // hold the request until you answer; if Claude gives up (Esc, timeout), the socket closes and the card goes away
    let _ = s.set_nonblocking(true);
    let start = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(400)) {
            Ok(out) => return respond(&mut s, "200 OK", &out.map(|v| v.to_string()).unwrap_or_default()),
            Err(RecvTimeoutError::Disconnected) => return respond(&mut s, "200 OK", ""),
            Err(RecvTimeoutError::Timeout) => {
                let mut b = [0u8; 1];
                let gone = match s.peek(&mut b) {
                    Ok(0) => true,
                    Err(e) => e.kind() != ErrorKind::WouldBlock,
                    Ok(_) => false,
                };
                if gone || start.elapsed() > Duration::from_secs(610) {
                    return cancel(id);
                }
            }
        }
    }
}
