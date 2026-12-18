use crate::config::{self, StudioPaths};
use crate::state::AppState;
use futures_util::StreamExt;
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager as _};
use tokio::io::AsyncWriteExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RELEASE_BASE: &str = "https://github.com/sfumato-ai/tela/releases/latest/download";

fn emit_progress(app: &AppHandle, value: serde_json::Value) {
    let _ = app.emit("tela-install://progress", value);
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => {
            let na = a.to_string_lossy().replace('\\', "/").to_lowercase();
            let nb = b.to_string_lossy().replace('\\', "/").to_lowercase();
            na == nb
        }
    }
}

const TELA_SUPPORTED_ARCH: &str = "sm_86 / sm_89 / sm_120";

/// Result of checking whether this machine can run official prebuilt tela and which CUDA build fits.
#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TelaCompat {
    pub ok: bool,
    /// "cu128" | "cu134"；不兼容时为空字符串。
    pub variant: String,
    pub gpu_name: String,
    pub compute_cap: String,
    pub driver_cuda: String,
    pub driver_version: String,
    /// 不兼容原因（中文，可直接展示给用户）。
    pub reason: String,
    pub supported: String,
    /// 是否由 TELA_CUDA 环境变量强制覆盖（覆盖时 ok=true）。
    pub forced: bool,
}

fn parse_cuda_version(text: &str) -> String {
    // nvidia-smi 头部格式："CUDA Version: 12.9" 或 "CUDA UMD Version: 13.0"
    let mut search = text;
    while let Some(pos) = search.find("CUDA ") {
        let rest = &search[pos + "CUDA ".len()..];
        let rest = rest.strip_prefix("UMD ").unwrap_or(rest);
        if let Some(after) = rest.strip_prefix("Version:") {
            let ver: String = after
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if ver.split('.').next().and_then(|s| s.parse::<u32>().ok()).is_some() {
                return ver;
            }
        }
        search = &search[pos + "CUDA ".len()..];
    }
    String::new()
}

fn cuda_tuple(v: &str) -> Option<(u32, u32)> {
    let mut it = v.trim().split('.');
    let major = it.next()?.parse::<u32>().ok()?;
    let minor = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    Some((major, minor))
}

/// 纯函数：根据显卡型号 / 算力 / 驱动最高 CUDA 版本判断能否使用官方预编译 tela。
/// 官方只提供 CUDA 构建（cu128 / cu134；通用包 `tela-windows-x86_64.zip` 与 cu128 为同一构建），
/// 没有可在无 NVIDIA 显卡机器上运行推理的 CPU / 非 CUDA 版本，因此不匹配时应明确拒绝而不是硬下 cu128。
pub fn evaluate_tela_compat(gpu_name: &str, compute_cap: &str, driver_cuda: &str) -> TelaCompat {
    let mut c = TelaCompat {
        ok: false,
        variant: String::new(),
        gpu_name: gpu_name.trim().to_string(),
        compute_cap: compute_cap.trim().to_string(),
        driver_cuda: driver_cuda.trim().to_string(),
        driver_version: String::new(),
        reason: String::new(),
        supported: TELA_SUPPORTED_ARCH.to_string(),
        forced: false,
    };
    if c.gpu_name.is_empty() && c.compute_cap.is_empty() && c.driver_cuda.is_empty() {
        c.reason = "未检测到 NVIDIA 显卡或驱动（nvidia-smi 不可用）。tela 推理仅支持 NVIDIA RTX 30/40/50 系列，官方没有 CPU / 非 CUDA 版本。".into();
        return c;
    }
    if c.gpu_name.is_empty() {
        c.reason = "未检测到 NVIDIA 显卡（nvidia-smi 未返回 GPU）。tela 官方没有 CPU / 非 CUDA 版本。".into();
        return c;
    }
    let Some((drv_major, drv_minor)) = cuda_tuple(&c.driver_cuda) else {
        c.reason = "无法读取 NVIDIA 驱动的 CUDA 版本，请更新 NVIDIA 驱动后重试。".into();
        return c;
    };
    if (drv_major, drv_minor) < (12, 8) {
        c.reason = format!(
            "NVIDIA 驱动最高只支持 CUDA {}，tela 官方预编译包需要 CUDA 12.8+ 驱动，请先更新 NVIDIA 驱动。",
            c.driver_cuda
        );
        return c;
    }
    match c.compute_cap.as_str() {
        "8.6" | "8.9" | "12.0" => {}
        "" => {
            c.reason = "无法读取显卡算力（nvidia-smi 不支持 compute_cap），请更新 NVIDIA 驱动后重试。".into();
            return c;
        }
        "7.5" => {
            c.reason = format!(
                "显卡 {} 为 Turing（sm_75），官方预编译包只含 {}，RTX 20 系需自行源码编译，无法一键安装。",
                c.gpu_name, TELA_SUPPORTED_ARCH
            );
            return c;
        }
        "8.0" => {
            c.reason = format!("显卡 {}（sm_80 / A100）不在 tela 支持范围（{}）。", c.gpu_name, TELA_SUPPORTED_ARCH);
            return c;
        }
        other => {
            c.reason = format!(
                "显卡 {} 算力 sm_{} 不在官方预编译包支持范围（{}）。",
                c.gpu_name,
                other.replace('.', ""),
                TELA_SUPPORTED_ARCH
            );
            return c;
        }
    }
    c.ok = true;
    c.variant = if drv_major >= 13 { "cu134".to_string() } else { "cu128".to_string() };
    c
}

async fn run_nvidia_smi(args: &[&str]) -> Option<String> {
    let mut cmd = tokio::process::Command::new("nvidia-smi");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match tokio::time::timeout(Duration::from_secs(5), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => Some(String::from_utf8_lossy(&out.stdout).to_string()),
        _ => None,
    }
}

/// 实时检测本机显卡 / 驱动与官方 tela 预编译包的兼容性，并给出应下载的 CUDA 变体。
pub async fn detect_tela_compat() -> TelaCompat {
    let plain = run_nvidia_smi(&[]).await.unwrap_or_default();
    let driver_cuda = parse_cuda_version(&plain);
    let query = run_nvidia_smi(&[
        "--query-gpu=name,compute_cap,driver_version",
        "--format=csv,noheader,nounits",
    ])
    .await
    .unwrap_or_default();
    let line = query.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    let (gpu_name, compute_cap, driver_version) = if parts.len() >= 2 {
        (parts[0].to_string(), parts[1].to_string(), parts.get(2).copied().unwrap_or("").to_string())
    } else {
        (String::new(), String::new(), String::new())
    };
    if gpu_name.is_empty() && !plain.trim().is_empty() {
        // nvidia-smi 存在但查询失败（多半驱动过旧不支持 compute_cap）
        return TelaCompat {
            ok: false,
            variant: String::new(),
            gpu_name: String::new(),
            compute_cap: String::new(),
            driver_cuda,
            driver_version: String::new(),
            reason: "无法从 nvidia-smi 读取显卡型号与算力（驱动可能过旧），请更新 NVIDIA 驱动后重试。".into(),
            supported: TELA_SUPPORTED_ARCH.to_string(),
            forced: false,
        };
    }
    let mut c = evaluate_tela_compat(&gpu_name, &compute_cap, &driver_cuda);
    c.driver_version = driver_version;
    c
}

fn normalize_variant(raw: &str) -> Option<String> {
    match raw.trim().to_lowercase().as_str() {
        "cu128" => Some("cu128".to_string()),
        "cu134" => Some("cu134".to_string()),
        _ => None,
    }
}

pub async fn install_tela(
    app: AppHandle,
    state: Arc<AppState>,
    variant: String,
    install_dir: Option<String>,
) -> Result<serde_json::Value, String> {
    if state
        .install_busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("已有 tela 下载任务正在进行".to_string());
    }
    let result = install_inner(&app, &state, &variant, install_dir.as_deref()).await;
    state.install_busy.store(false, Ordering::SeqCst);
    match result {
        Ok(v) => {
            emit_progress(
                &app,
                json!({
                    "phase": "done",
                    "pct": 100,
                    "exePath": v["exePath"],
                    "installDir": v["installDir"],
                    "variant": v["variant"],
                }),
            );
            Ok(v)
        }
        Err(e) => {
            emit_progress(&app, json!({ "phase": "error", "error": e }));
            Err(e)
        }
    }
}

async fn install_inner(
    app: &AppHandle,
    state: &Arc<AppState>,
    requested_variant: &str,
    requested_install_dir: Option<&str>,
) -> Result<serde_json::Value, String> {
    let variant = if let Some(v) = config::env_nonempty("TELA_CUDA") {
        normalize_variant(&v).ok_or_else(|| format!("无效的 TELA_CUDA: {v}（应为 cu128 / cu134）"))?
    } else if let Some(v) = normalize_variant(requested_variant) {
        v
    } else {
        let compat = detect_tela_compat().await;
        if !compat.ok {
            return Err(format!("当前机器不满足 tela 运行要求：{}", compat.reason));
        }
        compat.variant
    };

    let url = if let Some(full) = config::env_nonempty("TELA_INSTALL_URL") {
        full
    } else {
        let base = config::env_nonempty("TELA_DOWNLOAD_BASE_URL").unwrap_or_else(|| RELEASE_BASE.to_string());
        format!(
            "{}/tela-windows-x86_64-{variant}.zip",
            base.trim_end_matches('/')
        )
    };
    let install_dir = match requested_install_dir.map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => config::expand_home(d),
        None => config::default_install_dir(),
    };
    std::fs::create_dir_all(&install_dir)
        .map_err(|e| format!("无法创建安装目录 {}: {e}", install_dir.display()))?;

    let dl_dir = state.app_data_dir.join("downloads");
    std::fs::create_dir_all(&dl_dir).map_err(|e| format!("无法创建下载目录: {e}"))?;
    let zip_path = dl_dir.join(format!("tela-windows-x86_64-{variant}.zip"));
    let _ = std::fs::remove_file(&zip_path);

    emit_progress(
        app,
        json!({ "phase": "downloading", "pct": 0, "done": 0, "total": 0, "variant": variant, "text": "正在连接下载服务器…" }),
    );

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(|e| format!("创建下载客户端失败: {e}"))?;
    let resp = client
        .get(&url)
        .header("User-Agent", "tela-studio/1.0")
        .send()
        .await
        .map_err(|e| format!("下载 tela 失败（{url}）: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("下载 tela 失败：HTTP {}（{url}）", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&zip_path)
        .await
        .map_err(|e| format!("无法创建安装包文件: {e}"))?;
    let mut stream = resp.bytes_stream();
    let mut done: u64 = 0;
    let t0 = Instant::now();
    let mut last_emit = Instant::now();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("下载中断: {e}"))?;
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("写入安装包失败: {e}"))?;
        done += bytes.len() as u64;
        if last_emit.elapsed() >= Duration::from_millis(350) {
            last_emit = Instant::now();
            let pct = if total > 0 {
                (done as f64 / total as f64 * 100.0).min(100.0)
            } else {
                0.0
            };
            let speed = done as f64 / t0.elapsed().as_secs_f64().max(0.001);
            let text = if total > 0 {
                format!(
                    "{:.1} MB / {:.1} MB · {:.1} MB/s",
                    done as f64 / 1_048_576.0,
                    total as f64 / 1_048_576.0,
                    speed / 1_048_576.0
                )
            } else {
                format!("{:.1} MB · {:.1} MB/s", done as f64 / 1_048_576.0, speed / 1_048_576.0)
            };
            emit_progress(
                app,
                json!({ "phase": "downloading", "pct": pct, "done": done, "total": total, "variant": variant, "text": text }),
            );
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    if done == 0 {
        return Err("下载到的 tela 安装包为空".to_string());
    }
    emit_progress(
        app,
        json!({ "phase": "downloading", "pct": 100, "done": done, "total": total, "variant": variant, "text": format!("下载完成 · {:.1} MB", done as f64 / 1_048_576.0) }),
    );
    emit_progress(
        app,
        json!({ "phase": "extracting", "pct": 100, "variant": variant, "text": format!("正在解压安装包到 {} …", install_dir.display()) }),
    );

    let zip_path_c = zip_path.clone();
    let install_c = install_dir.clone();
    let extract = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let file = std::fs::File::open(&zip_path_c).map_err(|e| format!("打开安装包失败: {e}"))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| format!("解析安装包失败: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let Some(rel) = entry.enclosed_name() else {
                continue;
            };
            let out_path = install_c.join(&rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                continue;
            }
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&out_path)
                .map_err(|e| format!("写入 {} 失败: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("解压线程异常: {e}"))?;
    let _ = std::fs::remove_file(&zip_path);
    extract?;

    let mut exe_path: Option<PathBuf> = None;
    for cand in [install_dir.join("bin").join("tela.exe"), install_dir.join("tela.exe")] {
        if cand.is_file() {
            exe_path = Some(cand);
            break;
        }
    }
    let exe_path = exe_path.ok_or_else(|| {
        format!(
            "安装包内未找到 bin/tela.exe（解压目录：{}）",
            install_dir.display()
        )
    })?;

    // Remember the chosen install dir; keep tela.exe auto-detected when discoverable, else pin the path.
    let updated_settings = {
        let mut s = state.settings.lock().unwrap().clone();
        if let Some(dir) = requested_install_dir {
            s.install_dir = dir.trim().to_string();
        }
        s.tela_exe.clear();
        let discoverable = config::auto_tela_candidates()
            .iter()
            .any(|p| p.is_file() && same_path(p, &exe_path));
        if !discoverable {
            s.tela_exe = exe_path.to_string_lossy().to_string();
        }
        s
    };
    config::save_settings(&state.config_dir, &updated_settings)?;
    let new_paths = StudioPaths::resolve(&updated_settings, &state.app_data_dir);
    let _ = new_paths.ensure_dirs();
    state
        .manager
        .apply_settings(app, &updated_settings, new_paths.clone())
        .await?;
    {
        *state.settings.lock().unwrap() = updated_settings;
        *state.paths.lock().unwrap() = new_paths.clone();
    }
    let scope = app.asset_protocol_scope();
    let _ = scope.allow_directory(&new_paths.outputs, true);
    let _ = scope.allow_directory(&new_paths.models, true);
    if new_paths.examples.is_dir() {
        let _ = scope.allow_directory(&new_paths.examples, true);
    }
    let _ = app.emit("studio://status", ());

    Ok(json!({
        "ok": true,
        "variant": variant,
        "exePath": exe_path.to_string_lossy(),
        "installDir": install_dir.to_string_lossy(),
        "bytes": done,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuda_version_parsing() {
        let plain = "| NVIDIA-SMI 566.36    Driver Version: 566.36    CUDA Version: 12.9     |";
        assert_eq!(parse_cuda_version(plain), "12.9");
        let umd = "| NVIDIA-SMI 590.00    Driver Version: 590.00    CUDA UMD Version: 13.0   |";
        assert_eq!(parse_cuda_version(umd), "13.0");
        assert_eq!(parse_cuda_version("no gpu here"), "");
    }

    #[test]
    fn compat_picks_variant_for_supported_gpus() {
        let c = evaluate_tela_compat("NVIDIA GeForce RTX 4090 D", "8.9", "12.9");
        assert!(c.ok);
        assert_eq!(c.variant, "cu128");

        let c = evaluate_tela_compat("NVIDIA GeForce RTX 5090", "12.0", "13.1");
        assert!(c.ok);
        assert_eq!(c.variant, "cu134");

        let c = evaluate_tela_compat("NVIDIA GeForce RTX 3090", "8.6", "12.8");
        assert!(c.ok);
        assert_eq!(c.variant, "cu128");
    }

    #[test]
    fn compat_rejects_mismatched_machines() {
        // No NVIDIA GPU / nvidia-smi missing
        let c = evaluate_tela_compat("", "", "");
        assert!(!c.ok);
        assert!(c.reason.contains("未检测到 NVIDIA"));
        assert!(c.variant.is_empty());

        // Driver too old for CUDA 12.8 builds
        let c = evaluate_tela_compat("NVIDIA GeForce RTX 4090", "8.9", "12.4");
        assert!(!c.ok);
        assert!(c.reason.contains("12.8"));
        assert!(c.variant.is_empty());

        // Turing (RTX 20) not in prebuilt fatbins
        let c = evaluate_tela_compat("NVIDIA GeForce RTX 2080 Ti", "7.5", "12.9");
        assert!(!c.ok);
        assert!(c.reason.contains("sm_75"));

        // A100 sm_80 unsupported
        let c = evaluate_tela_compat("NVIDIA A100", "8.0", "12.9");
        assert!(!c.ok);

        // Old Pascal GTX 1060
        let c = evaluate_tela_compat("NVIDIA GeForce GTX 1060", "6.1", "12.9");
        assert!(!c.ok);

        // Unknown compute capability string
        let c = evaluate_tela_compat("NVIDIA GeForce RTX 4090", "", "12.9");
        assert!(!c.ok);
    }
}
