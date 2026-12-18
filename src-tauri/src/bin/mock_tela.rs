//! Lightweight mock of `tela serve` used for integration tests / UI demos without a supported GPU.
//! Build with: cargo build --features mock --bin mock-tela

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct MockJob {
    created: Instant,
    duration_ms: u64,
    fail: bool,
    deleted: bool,
    frames: u32,
    seed: i64,
}

fn now_ms_since(t: Instant) -> u128 {
    t.elapsed().as_millis()
}

fn send(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    ctype: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn send_json(stream: &mut TcpStream, status: u16, reason: &str, body: String) {
    let _ = send(stream, status, reason, "application/json; charset=utf-8", body.as_bytes());
}

fn find_content_length(headers: &str) -> Option<usize> {
    for line in headers.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                return v.trim().parse().ok();
            }
        }
    }
    None
}

fn handle(
    mut stream: TcpStream,
    jobs: Arc<Mutex<HashMap<String, MockJob>>>,
    counter: Arc<Mutex<u64>>,
    started: Instant,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 65536];
    // Read headers.
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => return,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
                if buf.len() > 1024 * 1024 {
                    return;
                }
            }
            Err(_) => return,
        }
    }
    let pos = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|p| p + 4)
        .unwrap_or(buf.len());
    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("").trim().to_string();
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let path_only = path.split('?').next().unwrap_or("/").to_string();
    let content_length = find_content_length(&head);
    let mut body: Vec<u8> = buf[pos..].to_vec();
    if let Some(len) = content_length {
        if body.len() < len {
            while body.len() < len {
                match stream.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => body.extend_from_slice(&tmp[..n]),
                    Err(_) => break,
                }
            }
        }
        body.truncate(len);
    }

    // /health
    if method == "GET" && (path_only == "/health" || path_only == "/readyz") {
        let ready = started.elapsed() >= Duration::from_millis(1200);
        let body = format!(
            "{{\"ok\":true,\"ready\":{},\"status\":\"{}\",\"version\":\"0.5.18-mock\",\"abi_version\":5,\"gpu\":\"Mock GPU (Test Mode)\",\"vram_free_mb\":18432,\"vram_total_mb\":24564,\"jobs_queued\":0,\"jobs_in_progress\":0}}",
            ready,
            if ready { "ok" } else { "loading" }
        );
        send_json(&mut stream, 200, "OK", body);
        return;
    }

    if method == "GET" && path_only == "/v1/models" {
        send_json(&mut stream, 200, "OK", "{\"object\":\"list\",\"data\":[]}".to_string());
        return;
    }

    if method == "POST" && path_only == "/free" {
        send_json(&mut stream, 200, "OK", "{\"ok\":true,\"status\":\"ok\"}".to_string());
        return;
    }

    if method == "POST" && path_only == "/v1/videos" {
        if content_length.is_none() {
            send_json(
                &mut stream,
                411,
                "Length Required",
                "{\"error\":{\"message\":\"Content-Length required\",\"type\":\"invalid_request_error\"}}".to_string(),
            );
            return;
        }
        let body_text = String::from_utf8_lossy(&body);
        let mut frames: u32 = 73;
        let mut seed: i64 = 0;
        // Extremely light-weight multipart field sniffing for tests.
        for line in body_text.lines() {
            if let Some(v) = line.trim().strip_prefix("73") {
                let _ = v;
            }
        }
        if let Some(idx) = body_text.find("name=\"frames\"") {
            if let Some(rest) = body_text.get(idx..idx + 120) {
                if let Some(p) = rest.find("\r\n\r\n") {
                    let val: String = rest[p + 4..].chars().take_while(|c| c.is_ascii_digit()).collect();
                    if let Ok(n) = val.parse() {
                        frames = n;
                    }
                }
            }
        }
        if let Some(idx) = body_text.find("name=\"seed\"") {
            if let Some(rest) = body_text.get(idx..idx + 120) {
                if let Some(p) = rest.find("\r\n\r\n") {
                    let val: String = rest[p + 4..]
                        .chars()
                        .take_while(|c| c.is_ascii_digit() || *c == '-')
                        .collect();
                    if let Ok(n) = val.parse() {
                        seed = n;
                    }
                }
            }
        }
        let mut ctr = counter.lock().unwrap();
        *ctr += 1;
        let id = if body_text.contains("MOCK_FAIL") {
            format!("vid_mockfail_{}", *ctr)
        } else {
            format!("vid_mock_{}", *ctr)
        };
        drop(ctr);
        let duration_ms: u64 = std::env::var("MOCK_TELA_JOB_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(4500);
        let job = MockJob {
            created: Instant::now(),
            duration_ms,
            fail: id.starts_with("vid_mockfail"),
            deleted: false,
            frames,
            seed,
        };
        jobs.lock().unwrap().insert(id.clone(), job);
        let body = format!(
            "{{\"id\":\"{}\",\"object\":\"video\",\"model\":\"mock\",\"status\":\"queued\",\"progress\":0,\"elapsed_s\":0}}",
            id
        );
        send_json(&mut stream, 202, "Accepted", body);
        return;
    }

    if let Some(rest) = path_only.strip_prefix("/v1/videos/") {
        let (id, tail) = match rest.split_once('/') {
            Some((a, b)) => (a.to_string(), Some(b.to_string())),
            None => (rest.to_string(), None),
        };
        match (method.as_str(), tail.as_deref()) {
            ("GET", None) => {
                let jobs_g = jobs.lock().unwrap();
                let Some(job) = jobs_g.get(&id) else {
                    send_json(
                        &mut stream,
                        404,
                        "Not Found",
                        "{\"error\":{\"message\":\"job not found\"}}".to_string(),
                    );
                    return;
                };
                let elapsed_ms = now_ms_since(job.created);
                let elapsed_s = elapsed_ms as f64 / 1000.0;
                let total = job.duration_ms.max(1) as f64;
                if job.fail {
                    let body = format!(
                        "{{\"id\":\"{id}\",\"status\":\"failed\",\"progress\":10,\"elapsed_s\":{elapsed_s:.2},\"error\":{{\"code\":\"server_error\",\"message\":\"MOCK_FAIL: simulated render failure\"}}}}"
                    );
                    send_json(&mut stream, 200, "OK", body);
                    return;
                }
                if elapsed_ms >= job.duration_ms as u128 {
                    let body = format!(
                        "{{\"id\":\"{id}\",\"object\":\"video\",\"status\":\"completed\",\"progress\":100,\"elapsed_s\":{elapsed_s:.2},\"size\":\"736x1024\",\"frames\":{},\"seconds\":\"{:.2}\",\"width\":736,\"height\":1024,\"seed\":{},\"tela\":{{\"wall_ms\":{:.0},\"dit_ms\":{:.0},\"encode_ms\":820,\"decode_ms\":9900,\"io_ms\":310,\"cache_hit\":false}}}}",
                        job.frames,
                        job.frames as f64 / 24.0,
                        job.seed,
                        elapsed_s * 1000.0,
                        elapsed_s * 1000.0 * 0.62
                    );
                    send_json(&mut stream, 200, "OK", body);
                } else {
                    let prog = (3.0 + 95.0 * (elapsed_ms as f64 / total)).min(98.0);
                    let body = format!(
                        "{{\"id\":\"{id}\",\"status\":\"in_progress\",\"progress\":{prog:.1},\"elapsed_s\":{elapsed_s:.2}}}"
                    );
                    send_json(&mut stream, 200, "OK", body);
                }
                return;
            }
            ("GET", Some("content")) => {
                let completed = {
                    let jobs_g = jobs.lock().unwrap();
                    match jobs_g.get(&id) {
                        Some(job) => !job.fail && now_ms_since(job.created) >= job.duration_ms as u128,
                        None => {
                            send_json(
                                &mut stream,
                                404,
                                "Not Found",
                                "{\"error\":{\"message\":\"job not found\"}}".to_string(),
                            );
                            return;
                        }
                    }
                };
                if !completed {
                    send_json(
                        &mut stream,
                        409,
                        "Conflict",
                        "{\"error\":{\"message\":\"video job is not completed yet\"}}".to_string(),
                    );
                    return;
                }
                let video_path = std::env::var("MOCK_TELA_VIDEO").ok();
                let bytes = match video_path.and_then(|p| std::fs::read(p).ok()) {
                    Some(b) => b,
                    None => b"mock video bytes".to_vec(),
                };
                let _ = send(&mut stream, 200, "OK", "video/mp4", &bytes);
                return;
            }
            ("DELETE", None) => {
                let mut jobs_g = jobs.lock().unwrap();
                let Some(job) = jobs_g.get_mut(&id) else {
                    send_json(
                        &mut stream,
                        404,
                        "Not Found",
                        "{\"error\":{\"message\":\"job not found\"}}".to_string(),
                    );
                    return;
                };
                if !job.fail && now_ms_since(job.created) < job.duration_ms as u128 {
                    send_json(
                        &mut stream,
                        409,
                        "Conflict",
                        "{\"error\":{\"message\":\"cannot delete a video job while in_progress\"}}".to_string(),
                    );
                    return;
                }
                job.deleted = true;
                send_json(&mut stream, 200, "OK", "{\"ok\":true}".to_string());
                return;
            }
            _ => {}
        }
    }

    send_json(
        &mut stream,
        404,
        "Not Found",
        format!("{{\"error\":{{\"message\":\"mock tela: unknown route {method} {path_only}\"}}}}"),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "doctor") {
        println!("{{\"abi_version\":5,\"ok\":true,\"version\":\"0.5.18-mock\",\"build\":{{\"cuda_toolkit\":\"13.4\",\"l2_hints\":true}},\"gpu\":{{\"ok\":false,\"name\":\"\",\"cc\":0,\"support\":\"mock\",\"vram_free_mb\":0,\"vram_total_mb\":0,\"driver_version\":0,\"device\":0}},\"media\":{{\"ffmpeg\":true,\"ffprobe\":true}},\"models\":{{\"dir\":\"\",\"missing_components\":[],\"checkpoints\":[],\"loras\":[],\"text_encoders\":[],\"vaes\":[],\"roots\":[]}},\"host\":{{\"ram_total_mb\":32768,\"ram_avail_mb\":16384}},\"cache\":{{\"dir\":\"\",\"writable\":true,\"free_bytes\":0,\"keys\":[]}}}}");
        return;
    }
    let mut listen = "127.0.0.1:8765".to_string();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--listen" && i + 1 < args.len() {
            listen = args[i + 1].clone();
            i += 2;
            continue;
        }
        if args[i] == "--port" && i + 1 < args.len() {
            listen = format!("127.0.0.1:{}", args[i + 1]);
            i += 2;
            continue;
        }
        i += 1;
    }
    let listener = TcpListener::bind(&listen).unwrap_or_else(|e| panic!("mock tela bind {listen}: {e}"));
    eprintln!("tela serve (mock) listening on {listen}");
    let jobs: Arc<Mutex<HashMap<String, MockJob>>> = Arc::new(Mutex::new(HashMap::new()));
    let counter = Arc::new(Mutex::new(0u64));
    let started = Instant::now();
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let jobs = jobs.clone();
                let counter = counter.clone();
                std::thread::spawn(move || handle(s, jobs, counter, started));
            }
            Err(_) => break,
        }
    }
}
