use crate::manager::now_local_string;
use crate::profiles;
use crate::state::AppState;
use crate::types::{JobRecord, SubmitVideoRequest, TelaTimings};
use futures_util::StreamExt;
use serde::Deserialize;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use tokio::process::Command as TokioCommand;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hide_window(cmd: &mut TokioCommand) -> &mut TokioCommand {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn guess_mime(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "ogg" => "audio/ogg",
        "aac" => "audio/aac",
        _ => "application/octet-stream",
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "upload.bin".to_string())
}

fn extract_error(data: &serde_json::Value, fallback: &str) -> String {
    if let Some(e) = data.get("error") {
        if let Some(m) = e.get("message").and_then(|v| v.as_str()) {
            return m.to_string();
        }
        if let Some(s) = e.as_str() {
            return s.to_string();
        }
    }
    if let Some(m) = data.get("message").and_then(|v| v.as_str()) {
        return m.to_string();
    }
    fallback.to_string()
}

fn make_title(req: &SubmitVideoRequest) -> String {
    if let Some(t) = &req.title {
        let t = t.trim();
        if !t.is_empty() {
            return t.chars().take(48).collect();
        }
    }
    let first = req
        .prompt
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("未命名片段");
    let mut title: String = first.chars().take(30).collect();
    if first.chars().count() > 30 {
        title.push('…');
    }
    title
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect()
}

pub async fn submit_video(
    app: AppHandle,
    state: Arc<AppState>,
    req: SubmitVideoRequest,
) -> Result<JobRecord, String> {
    let profile = state
        .manager
        .profile(&req.profile_id)
        .ok_or_else(|| format!("未知加速方案 {}", req.profile_id))?;

    let mode = match req.mode.as_str() {
        "ref" => "ref",
        "t2v" => "t2v",
        _ => "i2v",
    };
    if req.prompt.trim().is_empty() {
        return Err("请填写提示词".to_string());
    }
    if mode == "i2v" {
        let first = req
            .first_frame
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "图生视频需要提供首帧图片".to_string())?;
        if !Path::new(first).is_file() {
            return Err(format!("首帧图片不存在: {first}"));
        }
        if let Some(last) = req.last_frame.as_deref().filter(|s| !s.trim().is_empty()) {
            if !Path::new(last).is_file() {
                return Err(format!("尾帧图片不存在: {last}"));
            }
        }
    } else if mode == "ref" {
        if req.refs.is_empty() {
            return Err("参考生视频至少需要 1 个参考素材".to_string());
        }
        for r in &req.refs {
            if !Path::new(&r.path).is_file() {
                return Err(format!("参考素材不存在: {}", r.path));
            }
        }
    } else if profile.mode != "t2v" {
        return Err("当前方案不支持文生视频，请切换加速方案".to_string());
    }
    if let Some(ext) = req.extend_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if !Path::new(ext).is_file() {
            return Err(format!("续写视频不存在: {ext}"));
        }
    }

    // 预设方案（AnyFlow / Viggle）与视频编辑的采样计划固定，不允许请求覆盖 knots。
    let fixed_plan = profiles::is_fixed_plan(&profile);
    let steps = if fixed_plan {
        profile.steps
    } else {
        req.steps.unwrap_or(profile.steps).max(1)
    };
    let mut options: Vec<String> = Vec::new();
    if !fixed_plan && steps != profile.steps {
        options.push(format!("knots={}", profiles::shifted_knots(steps, profile.shift[0])));
    }
    let ref_mp = req
        .ref_mp
        .clone()
        .filter(|s| !s.trim().is_empty())
        .filter(|_| mode == "ref");
    if let Some(mp) = &ref_mp {
        options.push(format!("guide-megapixels={}", mp.trim()));
    }
    if mode == "ref" {
        for rm in &req.refmods {
            let name = rm.trim();
            if !name.is_empty() {
                options.push(format!("refmod={name}"));
            }
        }
    }
    // 长视频分窗（窗口帧数 / 重叠）：tela HTTP 白名单 options，0 表示自动/单段。
    if let Some(wf) = req.window_frames.filter(|v| *v > 0) {
        options.push(format!("window-frames={wf}"));
    }
    if let Some(wo) = req.window_overlap.filter(|v| *v > 0) {
        options.push(format!("window-overlap={wo}"));
    }

    let _ = app.emit(
        "submit://stage",
        serde_json::json!({
            "phase": "backend",
            "profileId": profile.id,
            "label": profile.label,
            "mode": mode,
        }),
    );
    state.manager.ensure_backend(&app, &profile.id).await?;

    let _ = app.emit(
        "submit://stage",
        serde_json::json!({
            "phase": "uploading",
            "profileId": profile.id,
            "label": profile.label,
            "mode": mode,
        }),
    );

    // 视频编辑必须沿用原视频声音，忽略前端音频选择。
    let audio = if profile.id == "viggle_edit" {
        "forced".to_string()
    } else {
        req.audio.clone()
    };
    let mut form = reqwest::multipart::Form::new()
        .text("prompt", req.prompt.clone())
        .text("size", req.size.clone())
        .text("frames", req.frames.to_string())
        .text("seed", req.seed.to_string())
        .text("audio", audio)
        .text("cfg", profiles::fmt_float(req.cfg));
    for o in &options {
        form = form.text("options[]", o.clone());
    }

    if mode == "i2v" {
        let first = req.first_frame.as_deref().unwrap();
        let bytes = tokio::fs::read(first)
            .await
            .map_err(|e| format!("读取首帧失败: {e}"))?;
        let fname = file_name_of(Path::new(first));
        let mime = guess_mime(Path::new(first));
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(fname)
            .mime_str(mime)
            .map_err(|e| e.to_string())?;
        form = form.part("first-frame", part);
        if let Some(last) = req.last_frame.as_deref().filter(|s| !s.trim().is_empty()) {
            let bytes = tokio::fs::read(last)
                .await
                .map_err(|e| format!("读取尾帧失败: {e}"))?;
            let fname = file_name_of(Path::new(last));
            let mime = guess_mime(Path::new(last));
            let part = reqwest::multipart::Part::bytes(bytes)
                .file_name(fname)
                .mime_str(mime)
                .map_err(|e| e.to_string())?;
            form = form.part("last-frame", part);
        }
    } else if mode == "ref" {
        for r in &req.refs {
            let p = Path::new(&r.path);
            let bytes = tokio::fs::read(p)
                .await
                .map_err(|e| format!("读取参考素材 {} 失败: {e}", r.path))?;
            let part = reqwest::multipart::Part::bytes(bytes)
                .file_name(file_name_of(p))
                .mime_str(guess_mime(p))
                .map_err(|e| e.to_string())?;
            form = form.part("ref", part);
        }
    }

    // 续写（--extend）：multipart 的 upload_only 选项字段 `extend`，以视频文件本体上传。
    if let Some(ext) = req.extend_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let ep = Path::new(ext);
        let bytes = tokio::fs::read(ep)
            .await
            .map_err(|e| format!("读取续写视频失败: {e}"))?;
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(file_name_of(ep))
            .mime_str(guess_mime(ep))
            .map_err(|e| e.to_string())?;
        form = form.part("extend", part);
    }

    let url = format!("http://127.0.0.1:{}/v1/videos", profile.port);
    let resp = state
        .manager
        .client()
        .post(&url)
        .header("X-Tela-Profile", &profile.id)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("提交任务到本地引擎失败: {e}"))?;

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    if !status.is_success() {
        let msg = extract_error(&parsed, status.canonical_reason().unwrap_or("请求失败"));
        return Err(format!("本地引擎拒绝了任务: {msg}"));
    }
    let real_id = parsed
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("本地引擎返回异常: {}", text.chars().take(200).collect::<String>()))?;

    let local_id = format!("{}__{}", profile.id, real_id);
    let now = chrono::Local::now();
    let record = JobRecord {
        id: local_id.clone(),
        real_id: real_id.clone(),
        profile: profile.id.clone(),
        profile_label: profile.label.clone(),
        mode: mode.to_string(),
        title: make_title(&req),
        prompt: req.prompt.clone(),
        size: req.size.clone(),
        frames: req.frames,
        seed: req.seed,
        audio: req.audio.clone(),
        cfg: req.cfg,
        steps,
        ref_mp,
        options,
        status: parsed
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("queued")
            .to_string(),
        progress: parsed.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0),
        elapsed_s: parsed.get("elapsed_s").and_then(|v| v.as_f64()).unwrap_or(0.0),
        error: None,
        created_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        created_ms: now.timestamp_millis(),
        completed_at: None,
        width: None,
        height: None,
        seconds: None,
        tela: None,
        output_path: None,
        thumb_path: None,
        media_first: if mode == "i2v" { req.first_frame.clone() } else { None },
        media_last: if mode == "i2v" { req.last_frame.clone() } else { None },
        media_refs: if mode == "ref" { req.refs.clone() } else { Vec::new() },
        archived: false,
    };

    {
        let mut store = state.store.lock().unwrap();
        store.active.insert(local_id.clone(), record.clone());
    }
    let _ = app.emit("job://update", &record);

    spawn_job_poll(app, state, profile, real_id, local_id);
    Ok(record)
}

#[derive(Deserialize, Default)]
struct UpstreamJob {
    #[serde(default)]
    status: String,
    #[serde(default)]
    progress: f64,
    #[serde(default)]
    elapsed_s: f64,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    frames: Option<u32>,
    #[serde(default)]
    seconds: Option<serde_json::Value>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default)]
    error: Option<serde_json::Value>,
    #[serde(default)]
    tela: Option<TelaTimings>,
}

fn value_to_string(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

pub fn push_history_and_save(state: &AppState, rec: JobRecord) {
    let mut store = state.store.lock().unwrap();
    store.history.retain(|h| h.id != rec.id);
    store.history.insert(0, rec);
    store.history.truncate(100);
    let text = serde_json::to_string_pretty(&store.history).unwrap_or_else(|_| "[]".to_string());
    let tmp = state.history_path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &state.history_path);
    }
}

fn spawn_job_poll(app: AppHandle, state: Arc<AppState>, profile: profiles::Profile, real_id: String, local_id: String) {
    tauri::async_runtime::spawn(async move {
        let client = state.manager.client().clone();
        let base = format!("http://127.0.0.1:{}", profile.port);
        let mut fails: u32 = 0;
        let mut tick: u64 = 0;

        loop {
            tokio::time::sleep(Duration::from_millis(if tick == 0 { 450 } else { 750 })).await;
            tick += 1;

            {
                let store = state.store.lock().unwrap();
                if !store.active.contains_key(&local_id) {
                    break;
                }
            }

            // 后端进程退出/崩溃：状态轮询或 ensure_backend 已把它标成 error 时立即失败，
            // 不用等 HTTP 轮询连续超时。
            if let Some(err) = state.manager.backend_error(&profile.id) {
                finalize_failed(&app, &state, &local_id, &format!("本地引擎已退出：{err}"));
                break;
            }

            let resp = client
                .get(format!("{base}/v1/videos/{real_id}"))
                .timeout(Duration::from_secs(6))
                .send()
                .await;

            let resp = match resp {
                Ok(r) => r,
                Err(e) => {
                    fails += 1;
                    if fails >= 6 {
                        finalize_failed(&app, &state, &local_id, &format!("无法连接本地引擎，任务可能已中断: {e}"));
                        break;
                    }
                    continue;
                }
            };
            if !resp.status().is_success() {
                fails += 1;
                if fails >= 6 {
                    finalize_failed(&app, &state, &local_id, "查询任务状态失败（后端可能已停止）");
                    break;
                }
                continue;
            }
            fails = 0;
            let parsed: UpstreamJob = match resp.json().await {
                Ok(j) => j,
                Err(_) => continue,
            };

            if parsed.status == "completed" {
                // Mark as completed in-memory before archiving so UI can react immediately.
                let snapshot = {
                    let mut store = state.store.lock().unwrap();
                    let Some(rec) = store.active.get_mut(&local_id) else {
                        break;
                    };
                    rec.status = "completed".to_string();
                    rec.progress = 100.0;
                    rec.elapsed_s = parsed.elapsed_s;
                    if let Some(s) = &parsed.size {
                        rec.size = s.clone();
                    }
                    if let Some(f) = parsed.frames {
                        rec.frames = f;
                    }
                    rec.seconds = parsed.seconds.as_ref().and_then(value_to_string);
                    rec.width = parsed.width;
                    rec.height = parsed.height;
                    rec.tela = parsed.tela.clone();
                    rec.archived = false;
                    Some(rec.clone())
                };
                if let Some(rec) = snapshot {
                    let _ = app.emit("job://update", &rec);
                }

                // Archive the MP4 into outputs/ and generate a thumbnail.
                let paths = state.manager.paths();
                let _ = std::fs::create_dir_all(&paths.outputs);
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let dest = paths
                    .outputs
                    .join(format!("{stamp}_{}_{}.mp4", sanitize_id(&profile.id), sanitize_id(&real_id)));
                let mut output_path: Option<String> = None;
                let mut archive_err: Option<String> = None;
                match archive_output(&client, &base, &real_id, &dest).await {
                    Ok(()) => {
                        output_path = Some(dest.to_string_lossy().to_string());
                    }
                    Err(e) => {
                        archive_err = Some(format!("归档失败: {e}"));
                    }
                }
                let mut thumb_path: Option<String> = None;
                if let Some(out) = &output_path {
                    if paths.ffmpeg.is_file() {
                        let _ = std::fs::create_dir_all(paths.thumbs_dir());
                        let stem = dest
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "thumb".to_string());
                        let thumb = paths.thumbs_dir().join(format!("{stem}.jpg"));
                        let mut cmd = TokioCommand::new(&paths.ffmpeg);
                        cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-ss", "0.4", "-i"])
                            .arg(out)
                            .args(["-frames:v", "1", "-vf", "scale=640:-2", "-q:v", "4"])
                            .arg(&thumb)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null());
                        hide_window(&mut cmd);
                        if let Ok(Ok(st)) = tokio::time::timeout(Duration::from_secs(25), cmd.status()).await {
                            if st.success() && thumb.is_file() {
                                thumb_path = Some(thumb.to_string_lossy().to_string());
                            }
                        }
                    }
                }

                let final_rec = {
                    let mut store = state.store.lock().unwrap();
                    let Some(mut rec) = store.active.remove(&local_id) else {
                        break;
                    };
                    rec.status = if archive_err.is_some() && output_path.is_none() { "failed".to_string() } else { "completed".to_string() };
                    rec.progress = 100.0;
                    rec.archived = output_path.is_some();
                    rec.output_path = output_path;
                    rec.thumb_path = thumb_path;
                    rec.error = archive_err;
                    rec.completed_at = Some(now_local_string());
                    Some(rec)
                };
                if let Some(rec) = final_rec {
                    let _ = app.emit("job://update", &rec);
                    push_history_and_save(&state, rec);
                }
                break;
            } else if parsed.status == "failed" {
                let msg = parsed
                    .error
                    .as_ref()
                    .map(|e| extract_error(&serde_json::json!({"error": e}), "渲染失败"))
                    .unwrap_or_else(|| "渲染失败".to_string());
                let rec = {
                    let mut store = state.store.lock().unwrap();
                    let Some(rec) = store.active.get_mut(&local_id) else {
                        break;
                    };
                    rec.status = "failed".to_string();
                    rec.error = Some(msg.clone());
                    rec.elapsed_s = parsed.elapsed_s;
                    rec.completed_at = Some(now_local_string());
                    Some(rec.clone())
                };
                if let Some(rec) = rec {
                    let _ = app.emit("job://update", &rec);
                    let removed = {
                        let mut store = state.store.lock().unwrap();
                        store.active.remove(&local_id)
                    };
                    if let Some(r) = removed {
                        push_history_and_save(&state, r);
                    }
                }
                break;
            } else {
                let snapshot = {
                    let mut store = state.store.lock().unwrap();
                    let Some(rec) = store.active.get_mut(&local_id) else {
                        break;
                    };
                    rec.status = if parsed.status.is_empty() { "in_progress".to_string() } else { parsed.status.clone() };
                    rec.progress = parsed.progress.clamp(0.0, 100.0);
                    rec.elapsed_s = parsed.elapsed_s;
                    Some(rec.clone())
                };
                if let Some(rec) = snapshot {
                    let _ = app.emit("job://update", &rec);
                }
            }
        }
    });
}

fn finalize_failed(app: &AppHandle, state: &AppState, local_id: &str, msg: &str) {
    let rec = {
        let mut store = state.store.lock().unwrap();
        let Some(rec) = store.active.get_mut(local_id) else {
            return;
        };
        rec.status = "failed".to_string();
        rec.error = Some(msg.to_string());
        rec.completed_at = Some(now_local_string());
        rec.clone()
    };
    let _ = app.emit("job://update", &rec);
    let removed = {
        let mut store = state.store.lock().unwrap();
        store.active.remove(local_id)
    };
    if let Some(r) = removed {
        push_history_and_save(state, r);
    }
}

async fn archive_output(
    client: &reqwest::Client,
    base: &str,
    real_id: &str,
    dest: &Path,
) -> Result<(), String> {
    let resp = client
        .get(format!("{base}/v1/videos/{real_id}/content"))
        .timeout(Duration::from_secs(600))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let part = dest.with_file_name(format!(
        "{}.part",
        dest.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "out.mp4".into())
    ));
    let mut file = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| e.to_string())?;
        file.write_all(&bytes).await.map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    tokio::fs::rename(&part, dest).await.map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn cancel_job(app: &AppHandle, state: &Arc<AppState>, id: &str) -> Result<(), String> {
    let rec = {
        let store = state.store.lock().unwrap();
        store
            .active
            .get(id)
            .cloned()
            .ok_or_else(|| "任务不存在或已结束".to_string())?
    };
    let base = format!("http://127.0.0.1:{}", state.manager.profile(&rec.profile).map(|p| p.port).unwrap_or(0));
    let mut stopped_backend = false;
    let deleted = match state
        .manager
        .client()
        .delete(format!("{base}/v1/videos/{}", rec.real_id))
        .timeout(Duration::from_secs(5))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => true,
        _ => false,
    };
    if !deleted {
        // tela serve refuses DELETE while in progress; stopping the backend is the only way to abort sampling.
        state.manager.stop_backend(app, &rec.profile).await;
        stopped_backend = true;
    }

    let removed = {
        let mut store = state.store.lock().unwrap();
        store.active.remove(id)
    };
    if let Some(mut r) = removed {
        r.status = "failed".to_string();
        r.error = Some(if stopped_backend {
            "已取消（同时停止了后端进程，下次生成会自动重新加载）".to_string()
        } else {
            "已取消".to_string()
        });
        r.completed_at = Some(now_local_string());
        let _ = app.emit("job://update", &r);
        push_history_and_save(state, r);
    }
    Ok(())
}

pub fn load_history(path: &Path) -> Vec<JobRecord> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<JobRecord>>(&t).ok())
        .unwrap_or_default()
}

