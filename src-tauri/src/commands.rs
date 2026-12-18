use crate::config::{self, Settings, StudioPaths};
use crate::download::{self, DownloadSnapshot, ModelsPayload};
use crate::examples::{self, ExampleItem};
use crate::jobs;
use crate::manager::{now_ms, read_log_tail};
use crate::profiles;
use crate::state::AppState;
use crate::types::*;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager as TauriManager, State};
use tauri_plugin_dialog::DialogExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const INSTALL_HINT: &str =
    "irm https://raw.githubusercontent.com/sfumato-ai/tela/main/install.ps1 | iex";

fn paths_payload(paths: &StudioPaths) -> PathsPayload {
    PathsPayload {
        tela_exe: paths.tela_exe.to_string_lossy().to_string(),
        install_dir: paths.install_dir.to_string_lossy().to_string(),
        runtime_bin: paths.runtime_bin.to_string_lossy().to_string(),
        models: paths.models.to_string_lossy().to_string(),
        model_roots: paths
            .model_roots
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
        outputs: paths.outputs.to_string_lossy().to_string(),
        logs: paths.logs.to_string_lossy().to_string(),
        cache: paths.cache.to_string_lossy().to_string(),
        examples: paths.examples.to_string_lossy().to_string(),
        manifest: paths.manifest.to_string_lossy().to_string(),
        ffmpeg: paths.ffmpeg.to_string_lossy().to_string(),
        tela_exists: paths.tela_exe.is_file(),
        ffmpeg_exists: paths.ffmpeg.is_file(),
        models_exists: paths.models.is_dir(),
        examples_exists: paths.examples.is_dir(),
        manifest_exists: paths.manifest.is_file(),
    }
}

fn settings_payload(
    settings: &Settings,
    paths: &StudioPaths,
    tela_compat: crate::installer::TelaCompat,
) -> SettingsPayload {
    let candidates = config::existing_tela_candidates();
    let auto_exe = config::auto_tela_candidates()
        .into_iter()
        .find(|p| p.is_file());
    let detected_tela = auto_exe
        .clone()
        .unwrap_or_else(config::default_install_exe)
        .to_string_lossy()
        .to_string();
    SettingsPayload {
        settings: settings.clone(),
        paths: paths_payload(paths),
        candidates,
        detected_tela,
        detected_tela_found: auto_exe.is_some() || paths.tela_exe.is_file(),
        default_install_dir: config::default_install_dir().to_string_lossy().to_string(),
        install_hint: INSTALL_HINT.to_string(),
        tela_compat,
    }
}

async fn query_gpu() -> GpuInfo {
    let mut cmd = tokio::process::Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=name,memory.total,memory.free,driver_version",
        "--format=csv,noheader,nounits",
    ])
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match tokio::time::timeout(Duration::from_secs(4), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if parts.len() >= 4 {
                return GpuInfo {
                    name: parts[0].to_string(),
                    total_mb: parts[1].parse().unwrap_or(0),
                    free_mb: parts[2].parse().unwrap_or(0),
                    driver: parts[3].to_string(),
                    nvidia_smi_ok: true,
                };
            }
            GpuInfo::default()
        }
        _ => GpuInfo::default(),
    }
}

/// 枚举所有 NVIDIA 显卡（用于「设置 → 运行显卡」选择）。
#[tauri::command]
pub async fn list_gpus() -> Vec<GpuDevice> {
    let mut cmd = tokio::process::Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=index,name,memory.total,driver_version",
        "--format=csv,noheader,nounits",
    ])
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match tokio::time::timeout(Duration::from_secs(4), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut list = Vec::new();
            for (pos, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
                let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
                if parts.len() >= 4 {
                    list.push(GpuDevice {
                        index: parts[0].parse().unwrap_or(pos as u32),
                        name: parts[1].to_string(),
                        total_mb: parts[2].parse().unwrap_or(0),
                        driver: parts[3].to_string(),
                    });
                }
            }
            list
        }
        _ => Vec::new(),
    }
}

async fn gpu_info(state: &AppState) -> GpuInfo {
    {
        let cache = state.gpu_cache.lock().unwrap();
        if now_ms() - cache.0 < 4000 {
            if let Some(g) = &cache.1 {
                return g.clone();
            }
        }
    }
    let g = query_gpu().await;
    {
        let mut cache = state.gpu_cache.lock().unwrap();
        *cache = (now_ms(), Some(g.clone()));
    }
    g
}

#[tauri::command]
pub async fn get_settings(state: State<'_, Arc<AppState>>) -> Result<SettingsPayload, String> {
    let s = state.settings.lock().unwrap().clone();
    let p = state.paths.lock().unwrap().clone();
    let compat = crate::installer::detect_tela_compat().await;
    Ok(settings_payload(&s, &p, compat))
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: Settings,
) -> Result<SettingsPayload, String> {
    let s = settings.sanitized();
    let new_paths = StudioPaths::resolve(&s, &state.app_data_dir);
    if let Err(e) = new_paths.ensure_dirs() {
        return Err(format!("无法准备模型 / 输出 / 缓存目录: {e}"));
    }
    config::save_settings(&state.config_dir, &s)?;
    state.manager.apply_settings(&app, &s, new_paths.clone()).await?;
    {
        *state.settings.lock().unwrap() = s.clone();
        *state.paths.lock().unwrap() = new_paths.clone();
    }
    let scope = app.asset_protocol_scope();
    let _ = scope.allow_directory(&new_paths.outputs, true);
    let _ = scope.allow_directory(&new_paths.models, true);
    if new_paths.examples.is_dir() {
        let _ = scope.allow_directory(&new_paths.examples, true);
    }
    let _ = app.emit("studio://status", ());
    let compat = crate::installer::detect_tela_compat().await;
    Ok(settings_payload(&s, &new_paths, compat))
}

#[tauri::command]
pub async fn pick_tela_exe(app: AppHandle) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let default_dir = config::default_install_exe()
            .parent()
            .map(|p| p.to_path_buf());
        let mut b = app
            .dialog()
            .file()
            .set_title("选择 tela.exe（本地引擎程序）")
            .add_filter("tela 可执行文件", &["exe"]);
        if let Some(dir) = default_dir {
            if dir.is_dir() {
                b = b.set_directory(dir);
            }
        }
        b.blocking_pick_file()
            .and_then(|fp| fp.into_path().ok())
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub async fn pick_directory(app: AppHandle, title: Option<String>) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut b = app.dialog().file();
        if let Some(t) = title {
            b = b.set_title(t);
        }
        b.blocking_pick_folder()
            .and_then(|fp| fp.into_path().ok())
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

fn make_pick(app: &AppHandle, p: &Path) -> Option<MediaPick> {
    if !p.is_file() {
        return None;
    }
    let _ = app.asset_protocol_scope().allow_file(p);
    let path = p.to_string_lossy().to_string();
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.clone());
    let kind = examples::kind_from_path(&path);
    Some(MediaPick { path, name, kind })
}

#[tauri::command]
pub async fn pick_media(app: AppHandle, kind: String) -> Vec<MediaPick> {
    let app2 = app.clone();
    let kind2 = kind.clone();
    let paths: Vec<PathBuf> = tauri::async_runtime::spawn_blocking(move || {
        let b = app2.dialog().file();
        let mut b = b.set_title(match kind2.as_str() {
            "image" => "选择图片",
            "video" => "选择视频文件",
            "refs" => "选择参考素材（图片 / 视频 / 音频，可多选）",
            _ => "选择素材",
        });
        b = if kind2 == "image" {
            b.add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
        } else if kind2 == "video" {
            b.add_filter("视频", &["mp4", "mov", "webm", "mkv", "m4v", "avi"])
        } else {
            b.add_filter(
                "图片",
                &["png", "jpg", "jpeg", "webp", "bmp", "gif"],
            )
            .add_filter("视频", &["mp4", "mov", "webm", "mkv", "m4v", "avi"])
            .add_filter("音频", &["wav", "mp3", "m4a", "flac", "ogg", "aac"])
        };
        let files = if kind2 == "image" {
            b.blocking_pick_file().into_iter().collect::<Vec<_>>()
        } else {
            b.blocking_pick_files().unwrap_or_default()
        };
        files.into_iter().filter_map(|f| f.into_path().ok()).collect()
    })
    .await
    .unwrap_or_default();

    paths.iter().filter_map(|p| make_pick(&app, p)).collect()
}

#[tauri::command]
pub fn allow_paths(app: AppHandle, paths: Vec<String>) -> Vec<MediaPick> {
    let mut out = Vec::new();
    let scope = app.asset_protocol_scope();
    for raw in paths {
        let p = PathBuf::from(&raw);
        if p.is_dir() {
            let _ = scope.allow_directory(&p, true);
            continue;
        }
        if p.is_file() {
            if scope.allow_file(&p).is_err() {
                if let Some(parent) = p.parent() {
                    let _ = scope.allow_directory(parent, true);
                }
            }
            if let Some(pick) = make_pick(&app, &p) {
                out.push(pick);
            }
        }
    }
    out
}

#[tauri::command]
pub async fn get_status(state: State<'_, Arc<AppState>>) -> Result<StatusPayload, String> {
    let gpu = gpu_info(&state).await;
    Ok(state.manager.status(gpu).await)
}

#[tauri::command]
pub fn switch_profile(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<(), String> {
    if state.manager.profile(&profile_id).is_none() {
        return Err(format!("未知加速方案 {profile_id}"));
    }
    let mgr = state.manager.clone();
    let app2 = app.clone();
    let pid = profile_id.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = mgr.ensure_backend(&app2, &pid).await {
            let _ = app2.emit(
                "backend://error",
                serde_json::json!({ "profileId": pid, "message": e }),
            );
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn stop_backends(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.manager.stop_all(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn submit_video(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    request: SubmitVideoRequest,
) -> Result<JobRecord, String> {
    let st = state.inner().clone();
    jobs::submit_video(app, st, request).await
}

#[tauri::command]
pub fn get_job(state: State<'_, Arc<AppState>>, id: String) -> Option<JobRecord> {
    let store = state.store.lock().unwrap();
    store
        .active
        .get(&id)
        .cloned()
        .or_else(|| store.history.iter().find(|h| h.id == id).cloned())
}

#[tauri::command]
pub fn list_active_jobs(state: State<'_, Arc<AppState>>) -> Vec<JobRecord> {
    state.store.lock().unwrap().active.values().cloned().collect()
}

#[tauri::command]
pub async fn cancel_job(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    let st = state.inner().clone();
    jobs::cancel_job(&app, &st, &id).await
}

#[tauri::command]
pub fn list_history(state: State<'_, Arc<AppState>>) -> Vec<JobRecord> {
    state.store.lock().unwrap().history.clone()
}

fn persist_history(state: &AppState) {
    let history = state.store.lock().unwrap().history.clone();
    if let Ok(text) = serde_json::to_string_pretty(&history) {
        let tmp = state.history_path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &state.history_path);
        }
    }
}

#[tauri::command]
pub fn remove_history(
    state: State<'_, Arc<AppState>>,
    id: String,
    delete_file: Option<bool>,
) -> Result<(), String> {
    let delete_file = delete_file.unwrap_or(false);
    let removed = {
        let mut store = state.store.lock().unwrap();
        let pos = store.history.iter().position(|h| h.id == id);
        pos.map(|i| store.history.remove(i))
    };
    if let Some(rec) = removed {
        if delete_file {
            if let Some(p) = &rec.output_path {
                let _ = std::fs::remove_file(p);
            }
            if let Some(p) = &rec.thumb_path {
                let _ = std::fs::remove_file(p);
            }
        }
        persist_history(&state);
    }
    Ok(())
}

#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("路径不存在: {path}"));
    }
    let mut cmd = std::process::Command::new("explorer");
    if p.is_file() {
        cmd.arg(format!("/select,\"{}\"", p.display()));
    } else {
        cmd.arg(&p);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| format!("无法打开资源管理器: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn export_video(app: AppHandle, src: String, default_name: Option<String>) -> Result<Option<String>, String> {
    let src_path = PathBuf::from(&src);
    if !src_path.is_file() {
        return Err(format!("源视频不存在: {src}"));
    }
    let file_name = default_name.unwrap_or_else(|| {
        src_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "tela_studio.mp4".to_string())
    });
    let dest = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("MP4 视频", &["mp4"])
            .set_file_name(&file_name)
            .blocking_save_file()
            .and_then(|fp| fp.into_path().ok())
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Some(dst) = dest {
        if dst != src_path {
            tokio::fs::copy(&src_path, &dst)
                .await
                .map_err(|e| format!("导出失败: {e}"))?;
        }
        Ok(Some(dst.to_string_lossy().to_string()))
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub fn get_examples(state: State<'_, Arc<AppState>>) -> Vec<ExampleItem> {
    let p = state.paths.lock().unwrap().clone();
    examples::scan_examples(&p.examples)
}

#[tauri::command]
pub fn list_models(state: State<'_, Arc<AppState>>) -> ModelsPayload {
    download::list_models(&state)
}

#[tauri::command]
pub fn start_download(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    ids: Vec<String>,
) -> Result<DownloadSnapshot, String> {
    let st = state.inner().clone();
    download::start_download(app, st, ids)
}

#[tauri::command]
pub fn cancel_download(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    download::cancel_download(&state)
}

#[tauri::command]
pub fn get_download_state(state: State<'_, Arc<AppState>>) -> DownloadSnapshot {
    state.download.snapshot()
}

#[tauri::command]
pub fn get_log_tail(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    max_chars: Option<usize>,
) -> String {
    let p = state.manager.paths();
    read_log_tail(&p.log_path(&profile_id), max_chars.unwrap_or(16000).clamp(1000, 200000))
}

#[tauri::command]
pub async fn run_doctor(state: State<'_, Arc<AppState>>) -> Result<serde_json::Value, String> {
    state.manager.doctor().await
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefmodItem {
    pub name: String,
    pub path: String,
    pub size: u64,
}

#[tauri::command]
pub async fn install_tela(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    variant: Option<String>,
    install_dir: Option<String>,
) -> Result<serde_json::Value, String> {
    let st = state.inner().clone();
    crate::installer::install_tela(
        app,
        st,
        variant.unwrap_or_else(|| "auto".to_string()),
        install_dir,
    )
    .await
}

#[tauri::command]
pub fn list_refmods(state: State<'_, Arc<AppState>>) -> Vec<RefmodItem> {
    let p = state.paths.lock().unwrap().clone();
    let dir = p.models.join("refmods");
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("safetensors")) == Some(true) {
                out.push(RefmodItem {
                    name: path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    path: path.to_string_lossy().to_string(),
                    size: e.metadata().map(|m| m.len()).unwrap_or(0),
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn tail_text(s: &str, max_chars: usize) -> String {
    let t = s.trim();
    let count = t.chars().count();
    if count <= max_chars {
        t.to_string()
    } else {
        format!("…{}", t.chars().skip(count - max_chars).collect::<String>())
    }
}

/// 运行独立的 tela CLI 子命令（refmod / render 超分），注入与 serve 相同的模型/缓存/输出环境。
async fn run_tela_cli(
    paths: &StudioPaths,
    args: &[String],
    timeout_s: u64,
    device: u32,
) -> Result<(String, String), String> {
    if !paths.tela_exe.is_file() {
        return Err(format!(
            "找不到 tela.exe：{}（请先在「运行中心」安装或指定）",
            paths.tela_exe.display()
        ));
    }
    let mut full_args: Vec<String> = args.to_vec();
    full_args.extend(profiles::device_args(device));
    let mut cmd = tokio::process::Command::new(&paths.tela_exe);
    cmd.args(&full_args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .env("CUDA_DEVICE_ORDER", "PCI_BUS_ID")
        .env("TELA_MODELS", &paths.models)
        .env("TELA_CACHE", &paths.cache)
        .env("TELA_OUTPUT_DIR", &paths.outputs);
    if paths.install_dir.is_dir() {
        cmd.current_dir(&paths.install_dir);
    } else {
        cmd.current_dir(&paths.home);
    }
    let old_path = std::env::var("PATH").unwrap_or_default();
    cmd.env("PATH", format!("{};{}", paths.runtime_bin.display(), old_path));
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = tokio::time::timeout(Duration::from_secs(timeout_s), cmd.output())
        .await
        .map_err(|_| format!("引擎处理超时（{timeout_s} 秒）"))?
        .map_err(|e| format!("启动引擎失败: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        let src = if stderr.trim().is_empty() { &stdout } else { &stderr };
        return Err(format!(
            "引擎处理失败（code={}）：{}",
            out.status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "?".to_string()),
            tail_text(src, 1400)
        ));
    }
    Ok((stdout, stderr))
}

/// 烘焙可复用的 RefMod（`tela refmod --ref img --concept ... --retention ... -o name`），写入 models/refmods/。
#[tauri::command]
pub async fn bake_refmod(
    state: State<'_, Arc<AppState>>,
    name: String,
    image_path: String,
    concept: String,
    retention: String,
    description: String,
) -> Result<serde_json::Value, String> {
    let paths = state.paths.lock().unwrap().clone();
    let nm = name.trim().to_string();
    if nm.is_empty()
        || nm.chars().count() > 48
        || !nm
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err("参考预设名称只能包含字母、数字、下划线、连字符（1–48 字符）".to_string());
    }
    let img = image_path.trim();
    if img.is_empty() || !Path::new(img).is_file() {
        return Err("请先选择一张参考图片".to_string());
    }
    let concept = match concept.trim().to_lowercase().as_str() {
        "character" | "object" | "style" | "scene" => concept.trim().to_lowercase(),
        _ => "character".to_string(),
    };
    let retention = match retention.trim().to_lowercase().as_str() {
        "fully_preserved" | "partially_preserved" | "attribute_transfer" | "weak_reference" => {
            retention.trim().to_lowercase()
        }
        _ => "fully_preserved".to_string(),
    };
    let mut args: Vec<String> = vec![
        "refmod".to_string(),
        "--ref".to_string(),
        format!("{img}:1mp"),
        "--concept".to_string(),
        concept,
        "--retention".to_string(),
        retention,
        "-o".to_string(),
        nm.clone(),
        "--models".to_string(),
        paths.models.to_string_lossy().to_string(),
    ];
    let desc = description.trim();
    if !desc.is_empty() {
        args.push("--description".to_string());
        args.push(desc.to_string());
    }
    let _ = std::fs::create_dir_all(paths.models.join("refmods"));
    let device = state.settings.lock().unwrap().gpu_device;
    run_tela_cli(&paths, &args, 2400, device).await?;
    let target = paths.models.join("refmods").join(format!("{nm}.safetensors"));
    if !target.is_file() {
        return Err(format!("创建命令已结束但未找到产物：{}", target.display()));
    }
    let size = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
    Ok(serde_json::json!({
        "name": nm,
        "path": target.to_string_lossy(),
        "size": size,
    }))
}

/// 视频超分 2×（`tela render -i <clip> --upscaler relayvsr|seedvr2 -o <outputs>/xxx_upscaled_2x.mp4`）。
#[tauri::command]
pub async fn upscale_video(
    state: State<'_, Arc<AppState>>,
    input_path: String,
    engine: Option<String>,
) -> Result<serde_json::Value, String> {
    let paths = state.paths.lock().unwrap().clone();
    let input = PathBuf::from(input_path.trim());
    if !input.is_file() {
        return Err(format!("找不到待超分视频：{}", input.display()));
    }
    let eng = match engine.as_deref().unwrap_or("relayvsr").trim().to_lowercase().as_str() {
        "relayvsr" | "relay" => "relayvsr",
        "seedvr2" | "seedvr2-7b" | "seedvr" => "seedvr2",
        other => return Err(format!("不支持的放大模式：{other}（可选 relayvsr / seedvr2）")),
    };
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("clip");
    let out_path = paths.outputs.join(format!("{stem}_upscaled_{eng}_2x.mp4"));
    let _ = std::fs::create_dir_all(&paths.outputs);
    let _ = std::fs::remove_file(&out_path);
    let args: Vec<String> = vec![
        "render".to_string(),
        "-i".to_string(),
        input.to_string_lossy().to_string(),
        "--upscaler".to_string(),
        eng.to_string(),
        "-o".to_string(),
        out_path.to_string_lossy().to_string(),
    ];
    let device = state.settings.lock().unwrap().gpu_device;
    run_tela_cli(&paths, &args, 5400, device).await?;
    if !out_path.is_file() {
        return Err(format!("放大命令已结束但未找到输出：{}", out_path.display()));
    }
    let size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    Ok(serde_json::json!({
        "outputPath": out_path.to_string_lossy(),
        "name": out_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        "size": size,
        "engine": eng,
    }))
}


/* ==========================================================================
   Image workbench (Ideogram 4.6) & model quantization
   ========================================================================== */
const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { B64_TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64_TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return Err("图像数据不是有效的 base64".to_string());
        }
        let a = val(chunk[0]).ok_or_else(|| "图像数据不是有效的 base64".to_string())?;
        let b = val(chunk[1]).ok_or_else(|| "图像数据不是有效的 base64".to_string())?;
        let pad_c = chunk.get(2).map(|&x| x == b'=').unwrap_or(true);
        let pad_d = chunk.get(3).map(|&x| x == b'=').unwrap_or(true);
        let c = chunk.get(2).and_then(|&x| val(x)).unwrap_or(0);
        let d = chunk.get(3).and_then(|&x| val(x)).unwrap_or(0);
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 255) as u8);
        if !pad_c {
            out.push(((n >> 8) & 255) as u8);
        }
        if !pad_c && !pad_d {
            out.push((n & 255) as u8);
        }
    }
    Ok(out)
}

fn api_error_text(parsed: &serde_json::Value, fallback: &str) -> String {
    if let Some(e) = parsed.get("error") {
        if let Some(m) = e.get("message").and_then(|v| v.as_str()) {
            return m.to_string();
        }
        if let Some(m) = e.as_str() {
            return m.to_string();
        }
    }
    if let Some(m) = parsed.get("message").and_then(|v| v.as_str()) {
        return m.to_string();
    }
    fallback.to_string()
}

/// Ideogram 4.6 文生图 / 参考改图（同步调用 `/v1/images/generations` 或 `/v1/images/edits`，图片写入输出目录）。
#[tauri::command]
pub async fn generate_image(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    request: ImageRequest,
) -> Result<ImageResult, String> {
    let st = state.inner().clone();
    let profile_id = request
        .profile_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(profiles::IMAGE_PROFILE_ID);
    let profile = st
        .manager
        .profile(profile_id)
        .ok_or_else(|| format!("未找到图像方案 {profile_id}"))?;
    if profile.mode != "image" {
        return Err(format!("方案 {profile_id} 不是图像方案"));
    }
    let is_hd = profile.id == profiles::IMAGE_HD_PROFILE_ID;
    let prompt = request.prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("请先填写图像描述".to_string());
    }
    let refs: Vec<String> = request
        .refs
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if refs.len() > 4 {
        return Err("参考图片最多 4 张".to_string());
    }
    for r in &refs {
        if !Path::new(r).is_file() {
            return Err(format!("参考图片不存在: {r}"));
        }
    }
    let n = request.n.unwrap_or(1).clamp(1, 4);
    let steps = request.steps.unwrap_or(profile.steps).clamp(1, 60);
    let seed = request.seed.unwrap_or(-1);
    let is_edit = !refs.is_empty();
    let snapback = request.snapback.unwrap_or(true);
    let mut body = serde_json::json!({
        "prompt": prompt,
        "n": n,
        "seed": seed,
        "steps": steps,
        "response_format": "b64_json",
        "output_format": "png",
    });
    if is_edit {
        let mut imgs: Vec<String> = Vec::new();
        for r in &refs {
            let bytes = tokio::fs::read(r)
                .await
                .map_err(|e| format!("读取参考图片失败: {e}"))?;
            let mime = jobs::guess_mime(Path::new(r));
            imgs.push(format!("data:{mime};base64,{}", b64_encode(&bytes)));
        }
        body["image"] = serde_json::json!(imgs);
        if refs.len() == 1 && snapback {
            // 单图锁定背景：不传 size，由引擎按原图尺寸输出（snapback 才能逐像素对齐）
            body["options"] = serde_json::json!(["snapback=on"]);
        } else {
            let size = request
                .size
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(if is_hd { "4mp" } else { "1024x1024" });
            body["size"] = serde_json::json!(size);
            body["options"] = serde_json::json!(["snapback=off"]);
        }
    } else {
        let size = request
            .size
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(if is_hd { "4mp" } else { "1024x1024" });
        body["size"] = serde_json::json!(size);
    }
    if is_hd {
        // 超清图固定不生成音频；显式关闭避免继承 serve 默认。
        let opts = body
            .as_object_mut()
            .unwrap()
            .entry("options")
            .or_insert_with(|| serde_json::json!([]));
        if let Some(arr) = opts.as_array_mut() {
            arr.push(serde_json::json!("audio=none"));
        }
    }

    let started = std::time::Instant::now();
    st.manager.ensure_backend(&app, &profile.id).await?;
    let url = format!(
        "http://127.0.0.1:{}/v1/images/{}",
        profile.port,
        if is_edit { "edits" } else { "generations" }
    );
    let resp = st
        .manager
        .client()
        .post(&url)
        .header("X-Tela-Profile", &profile.id)
        .timeout(Duration::from_secs(900))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("连接本地引擎失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    if !status.is_success() {
        let msg = api_error_text(&parsed, status.canonical_reason().unwrap_or("请求失败"));
        return Err(format!("图像生成失败: {msg}"));
    }
    let data = parsed
        .get("data")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if data.is_empty() {
        return Err("引擎没有返回图像".to_string());
    }
    let outputs_dir = st.paths.lock().unwrap().outputs.clone();
    let _ = std::fs::create_dir_all(&outputs_dir);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let base_name = format!("img_{stamp}");
    let mut items: Vec<ImageItem> = Vec::new();
    for (i, item) in data.iter().enumerate() {
        let b64 = item
            .get("b64_json")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "引擎返回的图像缺少数据".to_string())?;
        let bytes = b64_decode(b64)?;
        let mut name = if data.len() > 1 {
            format!("{base_name}_{}.png", i + 1)
        } else {
            format!("{base_name}.png")
        };
        let mut k = 1;
        while outputs_dir.join(&name).exists() {
            k += 1;
            name = if data.len() > 1 {
                format!("{base_name}_{}_{}.png", i + 1, k)
            } else {
                format!("{base_name}_{k}.png")
            };
        }
        let path = outputs_dir.join(&name);
        tokio::fs::write(&path, &bytes)
            .await
            .map_err(|e| format!("保存图像失败: {e}"))?;
        items.push(ImageItem {
            path: path.to_string_lossy().to_string(),
            name,
            size: bytes.len() as u64,
        });
    }
    let output_size = parsed
        .get("size")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let model = parsed
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or(&profile.label)
        .to_string();
    Ok(ImageResult {
        items,
        model,
        output_size,
        elapsed_ms: started.elapsed().as_millis() as i64,
        mode: if is_edit { "edit".to_string() } else { "generate".to_string() },
    })
}

fn scan_safetensors_dirs(roots: &[PathBuf], sub: &str) -> Vec<ModelFileItem> {
    let mut out: Vec<ModelFileItem> = Vec::new();
    for root in roots {
        let dir = root.join(sub);
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let path = e.path();
            let is_st = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("safetensors"))
                == Some(true);
            if !is_st {
                continue;
            }
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            if size == 0 {
                continue;
            }
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if out.iter().any(|x| x.name == name) {
                continue;
            }
            out.push(ModelFileItem {
                name,
                path: path.to_string_lossy().to_string(),
                size,
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// 列出可量化的源模型（diffusion_models 下的 safetensors）与可合并的 LoRA（loras 下）。
#[tauri::command]
pub fn list_quant_sources(state: State<'_, Arc<AppState>>) -> QuantizeSources {
    let p = state.paths.lock().unwrap().clone();
    QuantizeSources {
        checkpoints: scan_safetensors_dirs(&p.model_roots, "diffusion_models"),
        loras: scan_safetensors_dirs(&p.model_roots, "loras"),
    }
}

/// 模型量化：`tela quantize --in <checkpoint> --format int4|nvfp4 [-lora name:1.0] -o <models>/diffusion_models/<name>`。
#[tauri::command]
pub async fn quantize_model(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    input: String,
    format: String,
    lora: Option<String>,
    out_name: Option<String>,
) -> Result<QuantizeResult, String> {
    let st = state.inner().clone();
    if st.quantize_running.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Err("已有量化任务正在进行，请等待完成".to_string());
    }
    let res = quantize_inner(app, st.clone(), input, format, lora, out_name).await;
    st.quantize_running.store(false, std::sync::atomic::Ordering::SeqCst);
    res
}

async fn quantize_inner(
    app: AppHandle,
    st: Arc<AppState>,
    input: String,
    format: String,
    lora: Option<String>,
    out_name: Option<String>,
) -> Result<QuantizeResult, String> {
    let paths = st.paths.lock().unwrap().clone();
    let device = st.settings.lock().unwrap().gpu_device;
    if !paths.tela_exe.is_file() {
        return Err(format!(
            "找不到本地引擎程序 tela.exe：{}（请先在「运行中心」安装或指定）",
            paths.tela_exe.display()
        ));
    }
    let fmt_kind = match format.trim().to_lowercase().as_str() {
        "int4" => "int4",
        "nvfp4" => "nvfp4",
        other => return Err(format!("不支持的量化格式：{other}（可选 int4 / nvfp4）")),
    };
    let input_arg = input.trim().to_string();
    if input_arg.is_empty() {
        return Err("请选择要量化的源模型".to_string());
    }
    let input_path = {
        let direct = PathBuf::from(&input_arg);
        if direct.is_file() {
            direct
        } else {
            paths
                .model_roots
                .iter()
                .map(|r| r.join("diffusion_models").join(&input_arg))
                .find(|p| p.is_file())
                .ok_or_else(|| format!("找不到源模型：{input_arg}"))?
        }
    };
    let stem = input_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "model".to_string());
    let default_out = format!("{stem}-{fmt_kind}.safetensors");
    let raw_name = out_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or(default_out);
    let mut name: String = raw_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || *c == '.')
        .collect();
    if name.is_empty() {
        return Err("输出文件名无效（仅支持字母、数字、下划线、连字符、点）".to_string());
    }
    if !name.to_lowercase().ends_with(".safetensors") {
        name.push_str(".safetensors");
    }
    if name.chars().count() > 96 {
        return Err("输出文件名过长（最多 96 字符）".to_string());
    }
    let out_dir = paths.models.join("diffusion_models");
    let _ = std::fs::create_dir_all(&out_dir);
    let out_path = out_dir.join(&name);
    if out_path.exists() {
        return Err(format!("目标文件已存在：{}", out_path.display()));
    }
    let mut args: Vec<String> = vec![
        "quantize".to_string(),
        "--in".to_string(),
        input_path.to_string_lossy().to_string(),
        "--format".to_string(),
        fmt_kind.to_string(),
        "-o".to_string(),
        out_path.to_string_lossy().to_string(),
    ];
    args.extend(profiles::device_args(device));
    if let Some(l) = lora.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let lname = Path::new(l)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| l.to_string());
        let found = paths
            .model_roots
            .iter()
            .map(|r| r.join("loras").join(&lname))
            .find(|p| p.is_file());
        if found.is_none() && !Path::new(l).is_file() {
            return Err(format!("找不到要合并的 LoRA：{l}"));
        }
        args.push("--lora".to_string());
        args.push(format!("{lname}:1.0"));
    }
    let _ = app.emit(
        "quantize://stage",
        serde_json::json!({ "phase": "running", "input": input_path.to_string_lossy(), "format": fmt_kind }),
    );
    let mut cmd = tokio::process::Command::new(&paths.tela_exe);
    cmd.args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .env("CUDA_DEVICE_ORDER", "PCI_BUS_ID")
        .env("TELA_MODELS", &paths.models)
        .env("TELA_CACHE", &paths.cache)
        .env("TELA_OUTPUT_DIR", &paths.outputs);
    if paths.install_dir.is_dir() {
        cmd.current_dir(&paths.install_dir);
    } else {
        cmd.current_dir(&paths.home);
    }
    let old_path = std::env::var("PATH").unwrap_or_default();
    cmd.env("PATH", format!("{};{}", paths.runtime_bin.display(), old_path));
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = tokio::time::timeout(Duration::from_secs(7200), cmd.output())
        .await
        .map_err(|_| "量化超时（超过 2 小时）".to_string())?
        .map_err(|e| format!("启动量化命令失败: {e}"))?;
    if !out.status.success() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let src = if stderr.trim().is_empty() { stdout } else { stderr };
        return Err(format!(
            "量化失败（code={}）：{}",
            out.status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "?".to_string()),
            tail_text(&src, 1400)
        ));
    }
    if !out_path.is_file() {
        return Err(format!("量化命令已结束但未找到输出：{}", out_path.display()));
    }
    let size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    let _ = app.emit(
        "quantize://stage",
        serde_json::json!({ "phase": "done", "outputPath": out_path.to_string_lossy(), "size": size }),
    );
    Ok(QuantizeResult {
        output_path: out_path.to_string_lossy().to_string(),
        name,
        size,
        format: fmt_kind.to_string(),
    })
}

#[cfg(test)]
mod image_quant_tests {
    use super::*;

    #[test]
    fn base64_roundtrip() {
        for sample in [&b""[..], &b"a"[..], &b"ab"[..], &b"abc"[..], &b"hello world!"[..], &[0u8, 255, 128, 7, 9]] {
            let enc = b64_encode(sample);
            let dec = b64_decode(&enc).unwrap();
            assert_eq!(dec, sample, "roundtrip failed for {enc}");
        }
        assert_eq!(b64_encode(b"hi"), "aGk=");
        assert_eq!(b64_decode("aGVsbG8gd29ybGQ=").unwrap(), b"hello world");
    }
}
