use crate::config::StudioPaths;
use crate::manager::now_ms;
use crate::state::AppState;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

const EMBEDDED_MANIFEST: &str = include_str!("../resources/models.json");
const CHUNK: usize = 1 << 20;
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) tela-studio/1.0";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ManifestFile {
    pub id: String,
    pub dest: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub note: String,
    pub urls: Vec<String>,
    #[serde(default)]
    pub conns: Option<u32>,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
pub struct Manifest {
    #[serde(default)]
    pub files: Vec<ManifestFile>,
    #[serde(default)]
    pub optional: Vec<ManifestFile>,
}

pub fn load_manifest(paths: &StudioPaths) -> Manifest {
    let from_disk = std::fs::read_to_string(&paths.manifest)
        .ok()
        .and_then(|t| serde_json::from_str::<Manifest>(&t).ok());
    from_disk
        .or_else(|| serde_json::from_str::<Manifest>(EMBEDDED_MANIFEST).ok())
        .unwrap_or_default()
}

fn mirror_label(url: &str) -> String {
    let low = url.to_lowercase();
    if low.contains("modelscope") {
        "ModelScope".to_string()
    } else if low.contains("hf-mirror") {
        "hf-mirror".to_string()
    } else if low.contains("huggingface.co") {
        "HuggingFace".to_string()
    } else {
        url.split('/').nth(2).unwrap_or(url).to_string()
    }
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DownloadFileState {
    pub id: String,
    pub name: String,
    pub dest: String,
    pub total: u64,
    pub done: u64,
    pub status: String,
    pub error: Option<String>,
    pub mirror: Option<String>,
    pub parts_done: u32,
    pub parts_total: u32,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSnapshot {
    pub active: bool,
    pub files: Vec<DownloadFileState>,
    pub total: u64,
    pub done: u64,
    pub speed_bps: f64,
    pub eta_s: Option<f64>,
    pub started_ms: i64,
    pub finished_ms: Option<i64>,
}

pub struct DownloadHub {
    pub snapshot: StdMutex<DownloadSnapshot>,
    pub cancel: Arc<AtomicBool>,
    pub running: Arc<AtomicBool>,
}

impl Default for DownloadHub {
    fn default() -> Self {
        Self {
            snapshot: StdMutex::new(DownloadSnapshot::default()),
            cancel: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl DownloadHub {
    pub fn add_done(&self, idx: usize, bytes: u64) {
        let mut s = self.snapshot.lock().unwrap();
        if let Some(f) = s.files.get_mut(idx) {
            f.done = f.done.saturating_add(bytes);
        }
        s.done = s.done.saturating_add(bytes);
    }

    pub fn sub_done(&self, idx: usize, bytes: u64) {
        let mut s = self.snapshot.lock().unwrap();
        if let Some(f) = s.files.get_mut(idx) {
            f.done = f.done.saturating_sub(bytes);
        }
        s.done = s.done.saturating_sub(bytes);
    }

    pub fn update_file<F: FnOnce(&mut DownloadFileState)>(&self, idx: usize, f: F) {
        let mut s = self.snapshot.lock().unwrap();
        if let Some(file) = s.files.get_mut(idx) {
            f(file);
        }
    }

    pub fn mark_part_done(&self, idx: usize) {
        self.update_file(idx, |f| f.parts_done = f.parts_done.saturating_add(1));
    }

    pub fn snapshot(&self) -> DownloadSnapshot {
        self.snapshot.lock().unwrap().clone()
    }
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_file() {
                    total += m.len();
                }
            }
        }
    }
    total
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelItem {
    pub id: String,
    pub dest: String,
    pub name: String,
    pub size: u64,
    pub note: String,
    pub actual_size: u64,
    pub status: String,
    pub optional: bool,
    pub urls: Vec<String>,
    pub mirrors: Vec<String>,
    pub error: Option<String>,
    pub bytes_done: u64,
    pub progress: f64,
    pub conns: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsPayload {
    pub items: Vec<ModelItem>,
    pub models_dir: String,
    pub total_bytes: u64,
    pub present_bytes: u64,
    pub missing_count: u32,
    pub active: bool,
    pub active_snapshot: DownloadSnapshot,
}

fn file_is_ready(meta_size: Option<u64>, expected: u64) -> bool {
    match meta_size {
        Some(actual) if actual > 0 => {
            if expected == 0 {
                true
            } else {
                let low = expected.saturating_mul(9) / 10;
                let high = expected.saturating_add((expected / 4).max(64 * 1024 * 1024));
                actual >= low && actual <= high
            }
        }
        _ => false,
    }
}

pub fn list_models(state: &AppState) -> ModelsPayload {
    let paths = state.manager.paths();
    let manifest = load_manifest(&paths);
    let snap = state.download.snapshot();
    let mut items = Vec::new();
    let mut total_bytes = 0u64;
    let mut present_bytes = 0u64;
    let mut missing_count = 0u32;

    let entries: Vec<(ManifestFile, bool)> = manifest
        .files
        .iter()
        .map(|f| (f.clone(), false))
        .chain(manifest.optional.iter().map(|f| (f.clone(), true)))
        .collect();

    for (it, optional) in entries {
        let dest_abs = paths.models.join(&it.dest);
        let meta = std::fs::metadata(&dest_abs).ok();
        let actual_size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let ready = file_is_ready(meta.as_ref().map(|m| m.len()), it.size);
        let parts_dir = PathBuf::from(format!("{}.parts", dest_abs.display()));
        let parts_size = dir_size(&parts_dir);
        let mut status = if ready {
            "ready".to_string()
        } else if actual_size > 0 || parts_size > 0 {
            "partial".to_string()
        } else {
            "missing".to_string()
        };
        let mut bytes_done = parts_size;
        let mut error = None;
        let mut progress = if ready {
            100.0
        } else if it.size > 0 {
            (bytes_done as f64 / it.size as f64 * 100.0).clamp(0.0, 99.0)
        } else {
            0.0
        };
        if let Some(sf) = snap.files.iter().find(|f| f.id == it.id) {
            let live = matches!(
                sf.status.as_str(),
                "downloading" | "queued" | "verifying" | "error" | "cancelled"
            );
            if live && !(ready && sf.status != "verifying") {
                status = sf.status.clone();
                bytes_done = sf.done.max(parts_size);
                error = sf.error.clone();
                let denom = if sf.total > 0 { sf.total } else { it.size };
                progress = if denom > 0 {
                    (bytes_done as f64 / denom as f64 * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
            }
        }
        if !optional {
            total_bytes = total_bytes.saturating_add(it.size);
            if ready {
                present_bytes = present_bytes.saturating_add(it.size);
            } else {
                missing_count += 1;
            }
        }
        items.push(ModelItem {
            id: it.id.clone(),
            dest: it.dest.clone(),
            name: dest_abs
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| it.dest.clone()),
            size: it.size,
            note: it.note.clone(),
            actual_size,
            status,
            optional,
            mirrors: it.urls.iter().map(|u| mirror_label(u)).collect(),
            urls: it.urls.clone(),
            error,
            bytes_done,
            progress,
            conns: it.conns.unwrap_or(0),
        });
    }

    ModelsPayload {
        items,
        models_dir: path_str(&paths.models),
        total_bytes,
        present_bytes,
        missing_count,
        active: snap.active,
        active_snapshot: snap,
    }
}

pub fn start_download(
    app: AppHandle,
    state: Arc<AppState>,
    ids: Vec<String>,
) -> Result<DownloadSnapshot, String> {
    let hub = state.download.clone();
    if hub
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("已有下载任务正在运行".to_string());
    }
    let paths = state.manager.paths();
    let manifest = load_manifest(&paths);
    let selected: Vec<ManifestFile> = if ids.is_empty() {
        manifest.files.clone()
    } else {
        manifest
            .files
            .iter()
            .chain(manifest.optional.iter())
            .filter(|f| ids.iter().any(|id| id == &f.id || id == &f.dest))
            .cloned()
            .collect()
    };
    if selected.is_empty() {
        hub.running.store(false, Ordering::SeqCst);
        return Err("未匹配到任何模型条目".to_string());
    }
    let default_conns = state.settings.lock().unwrap().conns.clamp(1, 64);
    hub.cancel.store(false, Ordering::SeqCst);

    let files: Vec<DownloadFileState> = selected
        .iter()
        .map(|it| DownloadFileState {
            id: it.id.clone(),
            name: Path::new(&it.dest)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| it.dest.clone()),
            dest: it.dest.clone(),
            total: it.size,
            done: 0,
            status: "queued".to_string(),
            error: None,
            mirror: None,
            parts_done: 0,
            parts_total: 0,
        })
        .collect();
    let total: u64 = selected.iter().map(|f| f.size).sum();
    {
        let mut s = hub.snapshot.lock().unwrap();
        *s = DownloadSnapshot {
            active: true,
            files,
            total,
            done: 0,
            speed_bps: 0.0,
            eta_s: None,
            started_ms: now_ms(),
            finished_ms: None,
        };
    }
    let initial = hub.snapshot();
    let _ = app.emit("download://progress", &initial);

    // Progress emitter (speed / ETA smoothing).
    {
        let app2 = app.clone();
        let hub2 = hub.clone();
        tauri::async_runtime::spawn(async move {
            let mut last_done: u64 = 0;
            let mut last_t = Instant::now();
            let mut speed = 0.0f64;
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                if !hub2.running.load(Ordering::SeqCst) {
                    break;
                }
                let snap = {
                    let mut s = hub2.snapshot.lock().unwrap();
                    let now = Instant::now();
                    let dt = now.duration_since(last_t).as_secs_f64().max(0.001);
                    let delta = s.done.saturating_sub(last_done) as f64;
                    let inst = delta / dt;
                    speed = if speed <= 0.0 { inst } else { speed * 0.55 + inst * 0.45 };
                    s.speed_bps = speed;
                    s.eta_s = if speed > 1024.0 && s.total > s.done {
                        Some((s.total - s.done) as f64 / speed)
                    } else {
                        None
                    };
                    last_done = s.done;
                    last_t = now;
                    s.clone()
                };
                let _ = app2.emit("download://progress", &snap);
            }
        });
    }

    let client = reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("创建下载客户端失败: {e}"))?;

    let hub_task = hub.clone();
    tauri::async_runtime::spawn(async move {
        let hub = hub_task;
        for (idx, item) in selected.iter().enumerate() {
            if hub.cancel.load(Ordering::SeqCst) {
                hub.update_file(idx, |f| {
                    f.status = "cancelled".to_string();
                    f.error = Some("已取消".to_string());
                });
                continue;
            }
            let dest = paths.models.join(&item.dest);
            let conns = item.conns.unwrap_or(default_conns).clamp(1, 64);
            match download_one(&client, item, &dest, conns, idx, &hub).await {
                Ok(()) => {}
                Err(e) => {
                    if hub.cancel.load(Ordering::SeqCst) {
                        hub.update_file(idx, |f| {
                            f.status = "cancelled".to_string();
                            f.error = Some("已取消".to_string());
                        });
                    } else {
                        hub.update_file(idx, |f| {
                            f.status = "error".to_string();
                            f.error = Some(e);
                        });
                    }
                }
            }
            let snap = hub.snapshot();
            let _ = app.emit("download://progress", &snap);
        }
        {
            let mut s = hub.snapshot.lock().unwrap();
            for f in s.files.iter_mut() {
                if f.status == "queued" {
                    f.status = if hub.cancel.load(Ordering::SeqCst) {
                        "cancelled".to_string()
                    } else {
                        "error".to_string()
                    };
                }
            }
            s.active = false;
            s.speed_bps = 0.0;
            s.eta_s = None;
            s.finished_ms = Some(now_ms());
            let snap = s.clone();
            drop(s);
            let _ = app.emit("download://progress", &snap);
        }
        hub.running.store(false, Ordering::SeqCst);
    });

    Ok(hub.snapshot())
}

struct Mirror {
    url: String,
    total: u64,
    range: bool,
}

/// Hugging Face / hf-mirror 仓库（含需要授权的受限仓库）的访问令牌（HF_TOKEN 或 HUGGING_FACE_HUB_TOKEN）。
fn hf_auth_header(url: &str) -> Option<String> {
    let low = url.to_lowercase();
    if !(low.contains("huggingface.co") || low.contains("hf-mirror.com")) {
        return None;
    }
    for key in ["HF_TOKEN", "HUGGING_FACE_HUB_TOKEN"] {
        if let Ok(v) = std::env::var(key) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                return Some(format!("Bearer {v}"));
            }
        }
    }
    None
}

async fn probe_mirror(client: &reqwest::Client, url: &str) -> Result<Mirror, String> {
    let mut req = client
        .get(url)
        .header("User-Agent", UA)
        .header("Range", "bytes=0-0")
        .timeout(Duration::from_secs(30));
    if let Some(auth) = hf_auth_header(url) {
        req = req.header("Authorization", auth);
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(format!(
                "HTTP {status}（该模型为受限仓库，需先在 Hugging Face 接受许可并设置环境变量 HF_TOKEN，或手动下载到模型目录）"
            ));
        }
        return Err(format!("HTTP {status}"));
    }
    let cr = resp
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.rsplit('/').next())
        .and_then(|s| s.trim().parse::<u64>().ok());
    let cl = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok());
    let code = status.as_u16();
    drop(resp);
    if code == 206 {
        if let Some(t) = cr {
            if t > 0 {
                return Ok(Mirror {
                    url: url.to_string(),
                    total: t,
                    range: true,
                });
            }
        }
        if let Some(t) = cl {
            if t > 1 {
                return Ok(Mirror {
                    url: url.to_string(),
                    total: t,
                    range: false,
                });
            }
        }
    }
    if code == 200 {
        if let Some(t) = cl {
            if t > 0 {
                return Ok(Mirror {
                    url: url.to_string(),
                    total: t,
                    range: false,
                });
            }
        }
    }
    Err("无法获取远端文件大小".to_string())
}

#[allow(clippy::too_many_arguments)]
async fn fetch_segment(
    client: &reqwest::Client,
    urls: &[String],
    start_url_idx: usize,
    start_pos: u64,
    end: u64,
    part_path: &Path,
    hub: &Arc<DownloadHub>,
    idx: usize,
    range_ok: bool,
) -> Result<(), String> {
    let mut pos = start_pos;
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(part_path)
        .await
        .map_err(|e| format!("无法打开分片文件: {e}"))?;
    let mut attempt: u32 = 0;
    let mut url_idx = start_url_idx;

    loop {
        if hub.cancel.load(Ordering::SeqCst) {
            return Err("已取消".to_string());
        }
        let url = urls[url_idx % urls.len()].clone();
        let mut written_this_attempt: u64 = 0;
        let res: Result<(), String> = async {
            let mut req = client.get(&url).header("User-Agent", UA);
            if let Some(auth) = hf_auth_header(&url) {
                req = req.header("Authorization", auth);
            }
            if range_ok {
                req = req.header("Range", format!("bytes={pos}-{end}"));
            }
            let resp = req
                .timeout(Duration::from_secs(60))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let st = resp.status();
            if range_ok {
                if st.as_u16() != 206 && st.as_u16() != 200 {
                    return Err(format!("HTTP {st}"));
                }
                if st.as_u16() == 200 && pos != 0 {
                    return Err("镜像忽略了 Range".to_string());
                }
            } else if !st.is_success() {
                return Err(format!("HTTP {st}"));
            }
            let mut stream = resp.bytes_stream();
            while let Some(chunk) = stream.next().await {
                if hub.cancel.load(Ordering::SeqCst) {
                    return Err("已取消".to_string());
                }
                let bytes = chunk.map_err(|e| format!("{e}"))?;
                let remaining = end.saturating_sub(pos) + 1;
                let mut slice: &[u8] = &bytes;
                if slice.len() as u64 > remaining {
                    slice = &slice[..remaining as usize];
                }
                if slice.is_empty() {
                    break;
                }
                file.write_all(slice)
                    .await
                    .map_err(|e| format!("写入分片失败: {e}"))?;
                pos += slice.len() as u64;
                written_this_attempt += slice.len() as u64;
                hub.add_done(idx, slice.len() as u64);
                if pos > end {
                    break;
                }
            }
            if pos <= end {
                return Err("连接提前结束 (short read)".to_string());
            }
            Ok(())
        }
        .await;

        match res {
            Ok(()) => {
                let _ = file.flush().await;
                return Ok(());
            }
            Err(e) => {
                if e == "已取消" || hub.cancel.load(Ordering::SeqCst) {
                    return Err("已取消".to_string());
                }
                if !range_ok && written_this_attempt > 0 {
                    hub.sub_done(idx, written_this_attempt);
                    pos = start_pos;
                    drop(file);
                    let _ = tokio::fs::remove_file(part_path).await;
                    file = tokio::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(part_path)
                        .await
                        .map_err(|e| format!("无法重新打开分片文件: {e}"))?;
                }
                attempt += 1;
                if attempt >= 8 {
                    return Err(format!("重试 {} 次后仍失败: {e}", attempt));
                }
                url_idx += 1;
                let backoff = (attempt as u64 * 2).min(10);
                tokio::time::sleep(Duration::from_secs(backoff)).await;
            }
        }
    }
}

fn div_ceil(a: u64, b: u64) -> u64 {
    if b == 0 {
        0
    } else {
        (a + b - 1) / b
    }
}

fn sha256_of(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 8 * 1024 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

async fn download_one(
    client: &reqwest::Client,
    item: &ManifestFile,
    dest: &Path,
    conns: u32,
    idx: usize,
    hub: &Arc<DownloadHub>,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    hub.update_file(idx, |f| {
        f.status = "downloading".to_string();
        f.error = None;
    });

    // Already complete on disk?
    let existing = std::fs::metadata(dest).ok().map(|m| m.len());
    if file_is_ready(existing, item.size) {
        let total = existing.unwrap_or(item.size);
        let mut s = hub.snapshot.lock().unwrap();
        let old = s.files[idx].total;
        s.files[idx].total = total;
        s.files[idx].done = total;
        s.files[idx].status = "done".to_string();
        s.files[idx].parts_done = 1;
        s.files[idx].parts_total = 1;
        s.total = s.total.saturating_sub(old).saturating_add(total);
        s.done = s.files.iter().map(|f| f.done).sum();
        return Ok(());
    }

    // Probe mirrors in order.
    let mut chosen: Option<Mirror> = None;
    let mut last_err = String::new();
    for u in &item.urls {
        if hub.cancel.load(Ordering::SeqCst) {
            return Err("已取消".to_string());
        }
        match probe_mirror(client, u).await {
            Ok(m) => {
                chosen = Some(m);
                break;
            }
            Err(e) => last_err = format!("{} -> {}", mirror_label(u), e),
        }
    }
    let mirror = chosen.ok_or_else(|| format!("所有镜像都不可用: {last_err}"))?;
    let total = mirror.total;
    let url_idx = item.urls.iter().position(|u| u == &mirror.url).unwrap_or(0);
    let mirror_name = mirror_label(&mirror.url);
    let range_ok = mirror.range;
    {
        let mut s = hub.snapshot.lock().unwrap();
        let old = s.files[idx].total;
        s.files[idx].total = total;
        s.files[idx].mirror = Some(mirror_name);
        s.total = s.total.saturating_sub(old).saturating_add(total);
    }

    let parts_dir = PathBuf::from(format!("{}.parts", dest.display()));
    std::fs::create_dir_all(&parts_dir).map_err(|e| format!("无法创建分片目录: {e}"))?;

    let n = if range_ok {
        let by_size = (total / (4 * CHUNK as u64)).max(1);
        conns.max(1).min(48).min(by_size as u32).max(1)
    } else {
        1
    };
    let seg = div_ceil(total, n as u64).max(1);
    let parts_count = div_ceil(total, seg).max(1) as usize;
    let mut pre_done: u64 = 0;
    let mut completed_parts: u32 = 0;
    let mut tasks: Vec<(usize, u64, u64, PathBuf)> = Vec::new();

    for i in 0..parts_count {
        let start = i as u64 * seg;
        if start >= total {
            break;
        }
        let end = (start + seg - 1).min(total - 1);
        let part_len = end - start + 1;
        let part = parts_dir.join(format!("{i:03}.bin"));
        let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if have > part_len {
            let _ = std::fs::File::create(&part);
            have = 0;
        }
        pre_done += have;
        if have == part_len {
            completed_parts += 1;
            continue;
        }
        tasks.push((i, start + have, end, part));
    }

    {
        let mut s = hub.snapshot.lock().unwrap();
        s.files[idx].done = pre_done;
        s.files[idx].parts_done = completed_parts;
        s.files[idx].parts_total = parts_count as u32;
        s.done = s.files.iter().map(|f| f.done).sum();
    }

    let mut set: tokio::task::JoinSet<Result<(), String>> = tokio::task::JoinSet::new();
    for (_i, p_start, p_end, part_path) in tasks {
        let client = client.clone();
        let urls = item.urls.clone();
        let hub_task = hub.clone();
        set.spawn(async move {
            let res = fetch_segment(
                &client,
                &urls,
                url_idx,
                p_start,
                p_end,
                &part_path,
                &hub_task,
                idx,
                range_ok,
            )
            .await;
            if res.is_ok() {
                hub_task.mark_part_done(idx);
            }
            res
        });
    }

    let mut first_err: Option<String> = None;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
                set.abort_all();
                break;
            }
            Err(join_err) => {
                if first_err.is_none() {
                    first_err = Some(format!("下载线程异常: {join_err}"));
                }
                set.abort_all();
                break;
            }
        }
    }
    if !set.is_empty() {
        set.abort_all();
        while set.join_next().await.is_some() {}
    }
    if let Some(e) = first_err {
        if e == "已取消" {
            return Err("已取消".to_string());
        }
        return Err(e);
    }

    // Verify every part has the expected length.
    for i in 0..parts_count {
        let start = i as u64 * seg;
        let end = (start + seg - 1).min(total - 1);
        let want = end - start + 1;
        let part = parts_dir.join(format!("{i:03}.bin"));
        let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if got != want {
            return Err(format!("分片 {i} 大小不一致: {got} != {want}（保留 .parts 可续传）"));
        }
    }

    // Concatenate parts -> dest (blocking disk IO).
    let dest_owned = dest.to_path_buf();
    let parts_owned = parts_dir.clone();
    let assemble = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let file_name = dest_owned
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "model.bin".to_string());
        let tmp = dest_owned.with_file_name(format!("{file_name}.tmp"));
        {
            let mut out = std::fs::File::create(&tmp).map_err(|e| format!("无法创建目标文件: {e}"))?;
            for i in 0..parts_count {
                let part = parts_owned.join(format!("{i:03}.bin"));
                let mut f = std::fs::File::open(&part).map_err(|e| format!("无法读取分片 {i}: {e}"))?;
                std::io::copy(&mut f, &mut out).map_err(|e| format!("合并分片 {i} 失败: {e}"))?;
            }
            out.flush().map_err(|e| e.to_string())?;
            let _ = out.sync_all();
        }
        std::fs::rename(&tmp, &dest_owned).map_err(|e| format!("重命名目标文件失败: {e}"))?;
        let _ = std::fs::remove_dir_all(&parts_owned);
        Ok(())
    })
    .await
    .map_err(|e| format!("合并线程异常: {e}"))?;
    assemble?;

    // Optional sha256 verification.
    if let Some(want) = item.sha256.clone() {
        hub.update_file(idx, |f| f.status = "verifying".to_string());
        let p = dest.to_path_buf();
        let got = tokio::task::spawn_blocking(move || sha256_of(&p))
            .await
            .map_err(|e| format!("校验线程异常: {e}"))??;
        if !got.eq_ignore_ascii_case(&want) {
            return Err(format!("sha256 不一致: {got}"));
        }
    }

    {
        let mut s = hub.snapshot.lock().unwrap();
        s.files[idx].done = total;
        s.files[idx].status = "done".to_string();
        s.files[idx].error = None;
        s.files[idx].parts_done = parts_count as u32;
        s.files[idx].parts_total = parts_count as u32;
        s.done = s.files.iter().map(|f| f.done).sum();
    }
    Ok(())
}

pub fn cancel_download(state: &AppState) -> Result<(), String> {
    state.download.cancel.store(true, Ordering::SeqCst);
    Ok(())
}
