use crate::config::{self, Settings, StudioPaths};
use crate::profiles::{self, Profile};
use crate::types::{GpuInfo, Health, ProfileStatus, StatusPayload};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex as StdMutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::process::{Child, Command};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Default)]
struct BackendRt {
    state: String,
    error: String,
    pid: Option<u32>,
    child: Option<Child>,
    health: Option<Health>,
    loading_since_ms: Option<i64>,
    stop_requested: bool,
}

#[derive(Clone)]
struct BackendSnap {
    state: String,
    error: String,
    pid: Option<u32>,
    health: Option<Health>,
    loading_since_ms: Option<i64>,
}

struct Inner {
    paths: StudioPaths,
    settings: Settings,
    profiles: Vec<Profile>,
    backends: HashMap<String, BackendRt>,
    active: Option<String>,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn now_local_string() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn emit_status(app: &AppHandle) {
    let _ = app.emit("studio://status", ());
}

fn hide_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub struct Manager {
    inner: StdMutex<Inner>,
    op: tokio::sync::Mutex<()>,
    client: reqwest::Client,
    orphans: StdMutex<Vec<String>>,
}

impl Manager {
    pub fn new(settings: Settings, paths: StudioPaths) -> Self {
        let orphans = cleanup_orphans(&paths);
        let profiles = profiles::make_profiles(settings.port_base);
        let mut backends = HashMap::new();
        for p in &profiles {
            backends.insert(
                p.id.clone(),
                BackendRt {
                    state: "stopped".to_string(),
                    ..Default::default()
                },
            );
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(900))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            inner: StdMutex::new(Inner {
                paths,
                settings,
                profiles,
                backends,
                active: None,
            }),
            op: tokio::sync::Mutex::new(()),
            client,
            orphans: StdMutex::new(orphans),
        }
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    pub fn paths(&self) -> StudioPaths {
        self.inner.lock().unwrap().paths.clone()
    }

    pub fn settings(&self) -> Settings {
        self.inner.lock().unwrap().settings.clone()
    }

    pub fn profiles(&self) -> Vec<Profile> {
        self.inner.lock().unwrap().profiles.clone()
    }

    pub fn profile(&self, id: &str) -> Option<Profile> {
        self.inner
            .lock()
            .unwrap()
            .profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
    }

    pub fn orphans(&self) -> Vec<String> {
        self.orphans.lock().unwrap().clone()
    }

    pub fn active_id(&self) -> Option<String> {
        self.inner.lock().unwrap().active.clone()
    }

    pub fn log_path_for(&self, key: &str) -> std::path::PathBuf {
        self.inner.lock().unwrap().paths.log_path(key)
    }

    pub fn is_any_child_running(&self) -> bool {
        self.inner
            .lock()
            .unwrap()
            .backends
            .values()
            .any(|b| b.child.is_some())
    }

    /// 后端处于 error 状态时返回错误文案，供任务轮询/提交即时感知进程退出。
    pub fn backend_error(&self, key: &str) -> Option<String> {
        let inner = self.inner.lock().unwrap();
        let b = inner.backends.get(key)?;
        if b.state == "error" {
            Some(if b.error.is_empty() {
                "本地引擎异常退出".to_string()
            } else {
                b.error.clone()
            })
        } else {
            None
        }
    }

    async fn fetch_health(&self, port: u16, timeout_ms: u64) -> Option<Health> {
        let url = format!("http://127.0.0.1:{port}/health");
        let resp = self
            .client
            .get(&url)
            .timeout(Duration::from_millis(timeout_ms))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<Health>().await.ok()
    }

    fn check_child_exited(inner: &mut Inner, key: &str) -> Option<String> {
        let paths = inner.paths.clone();
        let log_name = inner
            .profiles
            .iter()
            .find(|p| p.id == key)
            .map(|p| p.log.clone())
            .unwrap_or_else(|| format!("serve-{key}.log"));
        let b = inner.backends.get_mut(key)?;
        if b.stop_requested {
            return None;
        }
        let exited = match b.child.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(Some(status)) => Some(format!(
                    "本地引擎已退出 (code={})，详见日志 {log_name}",
                    status
                        .code()
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "?".to_string())
                )),
                Ok(None) => None,
                Err(e) => Some(format!("本地引擎进程状态异常: {e}")),
            },
            None => None,
        };
        if let Some(msg) = exited {
            b.child = None;
            b.pid = None;
            b.state = "error".to_string();
            b.error = msg.clone();
            b.loading_since_ms = None;
            let _ = std::fs::remove_file(paths.pid_path(key));
            return Some(msg);
        }
        None
    }

    async fn kill_child(child: &mut Option<Child>, pid: Option<u32>) {
        if let Some(pid) = pid {
            let mut cmd = Command::new("taskkill");
            cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            hide_window(&mut cmd);
            let _ = tokio::time::timeout(Duration::from_secs(8), cmd.status()).await;
        }
        if let Some(mut c) = child.take() {
            let _ = c.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(6), c.wait()).await;
        }
    }

    /// Ensure a specific profile backend is running and ready. Serialized: only one process lives at a time.
    pub async fn ensure_backend(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        let _guard = self.op.lock().await;

        let (profile, paths, others, run_settings): (Profile, StudioPaths, Vec<String>, Settings) = {
            let inner = self.inner.lock().unwrap();
            let profile = inner
                .profiles
                .iter()
                .find(|p| p.id == key)
                .cloned()
                .ok_or_else(|| format!("未知加速方案 {key}"))?;
            let others: Vec<String> = inner
                .backends
                .iter()
                .filter(|(k, b)| {
                    k.as_str() != key && (b.child.is_some() || b.pid.is_some() || b.state != "stopped")
                })
                .map(|(k, _)| k.clone())
                .collect();
            (profile, inner.paths.clone(), others, inner.settings.clone())
        };

        for other in others {
            self.stop_backend(app, &other).await;
        }

        {
            let mut inner = self.inner.lock().unwrap();
            inner.active = Some(key.to_string());
        }

        let missing = profiles::missing_files(&paths.model_roots, &profile);
        if !missing.is_empty() {
            let msg = format!("缺少模型文件: {}", missing.join(", "));
            {
                let mut inner = self.inner.lock().unwrap();
                let b = inner.backends.entry(key.to_string()).or_default();
                b.state = "error".to_string();
                b.error = msg.clone();
                b.loading_since_ms = None;
            }
            emit_status(app);
            return Err(msg);
        }

        if !paths.tela_exe.is_file() {
            let msg = format!("找不到 tela.exe: {}", paths.tela_exe.display());
            {
                let mut inner = self.inner.lock().unwrap();
                let b = inner.backends.entry(key.to_string()).or_default();
                b.state = "error".to_string();
                b.error = msg.clone();
                b.loading_since_ms = None;
            }
            emit_status(app);
            return Err(msg);
        }

        // If a process is already alive for this key, probe health first.
        let mut already_ready = false;
        {
            let mut inner = self.inner.lock().unwrap();
            let stop_req = inner
                .backends
                .get_mut(key)
                .map(|b| {
                    if b.stop_requested {
                        b.stop_requested = false;
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
            if stop_req {
                return Err("已停止".to_string());
            }
            let exited_err = Self::check_child_exited(&mut inner, key);
            if let Some(err) = exited_err {
                drop(inner);
                emit_status(app);
                return Err(err);
            }
            let has_child = inner
                .backends
                .get(key)
                .map(|b| b.child.is_some())
                .unwrap_or(false);
            if has_child {
                already_ready = inner
                    .backends
                    .get(key)
                    .and_then(|b| b.health.as_ref())
                    .map(|h| h.ready)
                    .unwrap_or(false);
            }
        }
        if already_ready {
            let live = self.fetch_health(profile.port, 1500).await;
            if let Some(h) = live {
                if h.ready {
                    {
                        let mut inner = self.inner.lock().unwrap();
                        let b = inner.backends.entry(key.to_string()).or_default();
                        b.state = "ready".to_string();
                        b.error = String::new();
                        b.health = Some(h);
                        b.loading_since_ms = None;
                    }
                    emit_status(app);
                    return Ok(());
                }
            }
        }

        // Spawn the process if it isn't already alive.
        let need_spawn = {
            let inner = self.inner.lock().unwrap();
            inner
                .backends
                .get(key)
                .map(|b| b.child.is_none())
                .unwrap_or(true)
        };
        if need_spawn {
            if let Err(e) = std::fs::create_dir_all(&paths.logs) {
                return Err(format!("无法创建日志目录: {e}"));
            }
            let _ = std::fs::create_dir_all(&paths.cache);
            let log_path = paths.log_path(key);
            let mut log_file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .map_err(|e| format!("无法打开日志文件 {}: {e}", log_path.display()))?;
            let mut args = profiles::profile_args(&profile);
            // 预设方案：优先把 --preset 名解析为 tela 安装目录下 presets/<name>.txt 的绝对路径，
            // 避免 tela serve 的工作目录与 presets 目录不一致时找不到预设。
            if let Some(preset) = &profile.preset {
                if let Some(pos) = args.iter().position(|a| a == "--preset") {
                    let cand = paths
                        .install_dir
                        .join("presets")
                        .join(format!("{preset}.txt"));
                    if cand.is_file() && pos + 1 < args.len() {
                        args[pos + 1] = cand.to_string_lossy().to_string();
                    }
                }
            }
            let spill = if run_settings.spill_dir.trim().is_empty() {
                String::new()
            } else {
                config::expand_home(run_settings.spill_dir.trim())
                    .to_string_lossy()
                    .to_string()
            };
            args.extend(profiles::resource_args(
                &run_settings.vram_budget,
                &run_settings.ram_budget,
                &spill,
            ));
            args.extend(profiles::device_args(run_settings.gpu_device));
            let listen = format!("127.0.0.1:{}", profile.port);
            let header = format!(
                "\n===== {} start: {} serve --listen {} --work-dir {} --max-body-mb 512 {}\n",
                now_local_string(),
                paths.tela_exe.display(),
                listen,
                paths.cache.display(),
                args.join(" ")
            );
            let _ = log_file.write_all(header.as_bytes());
            let _ = log_file.flush();
            let stderr_file = log_file
                .try_clone()
                .map_err(|e| format!("无法复制日志句柄: {e}"))?;

            let cwd = if paths.install_dir.is_dir() {
                paths.install_dir.clone()
            } else {
                paths.home.clone()
            };
            let mut cmd = Command::new(&paths.tela_exe);
            cmd.arg("serve")
                .arg("--listen")
                .arg(&listen)
                .arg("--work-dir")
                .arg(&paths.cache)
                .arg("--max-body-mb")
                .arg("512")
                .args(&args)
                .current_dir(&cwd)
                .env("CUDA_DEVICE_ORDER", "PCI_BUS_ID")
                .env("TELA_MODELS", &paths.models)
                .env("TELA_CACHE", &paths.cache)
                .env("TELA_OUTPUT_DIR", &paths.outputs)
                .env_remove("TELA_CORS_ORIGIN");
            let old_path = std::env::var("PATH").unwrap_or_default();
            let new_path = format!("{};{}", paths.runtime_bin.display(), old_path);
            cmd.env("PATH", new_path);
            cmd.stdin(Stdio::null())
                .stdout(Stdio::from(log_file))
                .stderr(Stdio::from(stderr_file));
            hide_window(&mut cmd);

            let child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let msg = format!("启动本地引擎失败: {e}");
                    let mut inner = self.inner.lock().unwrap();
                    let b = inner.backends.entry(key.to_string()).or_default();
                    b.state = "error".to_string();
                    b.error = msg.clone();
                    drop(inner);
                    emit_status(app);
                    return Err(msg);
                }
            };
            let pid = child.id();
            if let Some(pid) = pid {
                let _ = std::fs::write(paths.pid_path(key), pid.to_string());
            }
            {
                let mut inner = self.inner.lock().unwrap();
                let b = inner.backends.entry(key.to_string()).or_default();
                b.child = Some(child);
                b.pid = pid;
                b.state = "loading".to_string();
                b.error = String::new();
                b.health = None;
                b.loading_since_ms = Some(now_ms());
                b.stop_requested = false;
            }
            emit_status(app);
        }

        let ready_timeout_ms: u64 = std::env::var("TELA_READY_TIMEOUT_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(900_000);
        let poll_ms: u64 = std::env::var("TELA_POLL_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(800);
        let started = Instant::now();
        let mut last_emit = Instant::now();

        loop {
            {
                let mut inner = self.inner.lock().unwrap();
                let stop_req = inner
                    .backends
                    .get_mut(key)
                    .map(|b| {
                        if b.stop_requested {
                            b.stop_requested = false;
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if stop_req {
                    return Err("已停止".to_string());
                }
                if let Some(err) = Self::check_child_exited(&mut inner, key) {
                    drop(inner);
                    emit_status(app);
                    return Err(err);
                }
                // 状态轮询（status）也可能先行发现子进程退出并把状态置为 error 且清空 child；
                // 这里必须立刻把失败返回给提交任务，否则会一直等到就绪超时（15 分钟）。
                if let Some(b) = inner.backends.get(key) {
                    if b.child.is_none() && b.state == "error" {
                        let msg = if b.error.is_empty() {
                            format!("本地引擎启动失败，详见日志 {}", profile.log)
                        } else {
                            b.error.clone()
                        };
                        drop(inner);
                        return Err(msg);
                    }
                }
            }

            let health = self.fetch_health(profile.port, 1200).await;
            if let Some(h) = health {
                let is_ready = h.ready;
                {
                    let mut inner = self.inner.lock().unwrap();
                    let b = inner.backends.entry(key.to_string()).or_default();
                    b.health = Some(h);
                    if is_ready {
                        b.state = "ready".to_string();
                        b.error = String::new();
                        b.loading_since_ms = None;
                    } else if b.state != "loading" {
                        b.state = "loading".to_string();
                        if b.loading_since_ms.is_none() {
                            b.loading_since_ms = Some(now_ms());
                        }
                    }
                }
                if is_ready {
                    emit_status(app);
                    return Ok(());
                }
            }

            if started.elapsed().as_millis() as u64 >= ready_timeout_ms {
                let msg = format!(
                    "等待本地引擎就绪超时，请查看日志 {}",
                    profile.log
                );
                let (mut child, pid) = {
                    let mut inner = self.inner.lock().unwrap();
                    match inner.backends.get_mut(key) {
                        Some(b) => {
                            let c = b.child.take();
                            let p = b.pid.take();
                            b.state = "error".to_string();
                            b.error = msg.clone();
                            b.health = None;
                            b.loading_since_ms = None;
                            (c, p)
                        }
                        None => (None, None),
                    }
                };
                Self::kill_child(&mut child, pid).await;
                let _ = std::fs::remove_file(paths.pid_path(key));
                emit_status(app);
                return Err(msg);
            }

            if last_emit.elapsed() >= Duration::from_millis(1500) {
                last_emit = Instant::now();
                emit_status(app);
            }
            tokio::time::sleep(Duration::from_millis(poll_ms)).await;
        }
    }

    pub async fn stop_backend(&self, app: &AppHandle, key: &str) {
        let (mut child, pid, paths) = {
            let mut inner = self.inner.lock().unwrap();
            let paths = inner.paths.clone();
            let entry = inner.backends.entry(key.to_string()).or_default();
            entry.stop_requested = true;
            entry.state = "stopped".to_string();
            entry.error = String::new();
            entry.health = None;
            entry.loading_since_ms = None;
            let child = entry.child.take();
            let pid = entry.pid.take();
            if inner.active.as_deref() == Some(key) {
                inner.active = None;
            }
            (child, pid, paths)
        };
        Self::kill_child(&mut child, pid).await;
        let _ = std::fs::remove_file(paths.pid_path(key));
        emit_status(app);
    }

    pub async fn stop_all(&self, app: &AppHandle) {
        let keys: Vec<String> = {
            let inner = self.inner.lock().unwrap();
            inner.profiles.iter().map(|p| p.id.clone()).collect()
        };
        for key in keys {
            self.stop_backend(app, &key).await;
        }
        emit_status(app);
    }

    /// Synchronous hard stop used on application exit.
    pub fn shutdown_now(&self) {
        let mut inner = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let paths = inner.paths.clone();
        for (key, b) in inner.backends.iter_mut() {
            if let Some(pid) = b.pid.take() {
                let mut cmd = std::process::Command::new("taskkill");
                cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let _ = cmd.status();
            }
            if let Some(mut child) = b.child.take() {
                let _ = child.start_kill();
            }
            let _ = std::fs::remove_file(paths.pid_path(key));
            b.state = "stopped".to_string();
            b.health = None;
            b.loading_since_ms = None;
        }
        inner.active = None;
    }

    pub async fn apply_settings(
        &self,
        app: &AppHandle,
        settings: &Settings,
        paths: StudioPaths,
    ) -> Result<(), String> {
        self.stop_all(app).await;
        let mut inner = self.inner.lock().unwrap();
        inner.paths = paths;
        inner.settings = settings.clone();
        inner.profiles = profiles::make_profiles(settings.port_base);
        let mut backends = HashMap::new();
        for p in &inner.profiles {
            backends.insert(
                p.id.clone(),
                BackendRt {
                    state: "stopped".to_string(),
                    ..Default::default()
                },
            );
        }
        inner.backends = backends;
        inner.active = None;
        Ok(())
    }

    pub async fn status(&self, gpu_fallback: GpuInfo) -> StatusPayload {
        let (paths, profiles, active, snaps) = {
            let mut inner = self.inner.lock().unwrap();
            let keys: Vec<String> = inner.backends.keys().cloned().collect();
            for k in &keys {
                Self::check_child_exited(&mut inner, k);
            }
            let paths = inner.paths.clone();
            let profiles = inner.profiles.clone();
            let active = inner.active.clone();
            let snaps: HashMap<String, BackendSnap> = inner
                .backends
                .iter()
                .map(|(k, b)| {
                    (
                        k.clone(),
                        BackendSnap {
                            state: if b.state.is_empty() {
                                "stopped".to_string()
                            } else {
                                b.state.clone()
                            },
                            error: b.error.clone(),
                            pid: b.pid,
                            health: b.health.clone(),
                            loading_since_ms: b.loading_since_ms,
                        },
                    )
                })
                .collect();
            (paths, profiles, active, snaps)
        };

        let has_t2v = profiles.iter().any(|p| p.id == profiles::DEFAULT_T2V_PROFILE);
        let mut out_profiles: HashMap<String, ProfileStatus> = HashMap::new();
        let mut live_health: Option<Health> = None;

        for p in profiles {
            let mut snap = snaps.get(&p.id).cloned().unwrap_or(BackendSnap {
                state: "stopped".to_string(),
                error: String::new(),
                pid: None,
                health: None,
                loading_since_ms: None,
            });
            if snap.state == "ready" || snap.state == "loading" {
                if let Some(h) = self.fetch_health(p.port, 900).await {
                    if h.ready && snap.state == "loading" {
                        snap.state = "ready".to_string();
                        snap.loading_since_ms = None;
                        snap.error.clear();
                    }
                    snap.health = Some(h.clone());
                    if active.as_deref() == Some(p.id.as_str()) {
                        live_health = Some(h);
                    }
                } else if snap.state == "ready" {
                    // Health probe failed once; keep state but drop stale health.
                    snap.health = None;
                }
            }
            let missing = profiles::missing_files(&paths.model_roots, &p);
            out_profiles.insert(
                p.id.clone(),
                ProfileStatus {
                    profile: p.clone(),
                    state: snap.state,
                    error: snap.error,
                    pid: snap.pid,
                    missing,
                    health: snap.health,
                    loading_since_ms: snap.loading_since_ms,
                    log_path: paths.log_path(&p.id).to_string_lossy().to_string(),
                },
            );
        }

        let gpu = if let Some(h) = live_health {
            if h.vram_total_mb > 0 {
                GpuInfo {
                    name: if h.gpu.is_empty() { gpu_fallback.name.clone() } else { h.gpu.clone() },
                    total_mb: h.vram_total_mb,
                    free_mb: h.vram_free_mb,
                    driver: gpu_fallback.driver.clone(),
                    nvidia_smi_ok: true,
                }
            } else {
                gpu_fallback
            }
        } else {
            gpu_fallback
        };

        let mut modes = HashMap::new();
        modes.insert("i2v".to_string(), profiles::DEFAULT_I2V_PROFILE.to_string());
        modes.insert("ref".to_string(), profiles::DEFAULT_REF_PROFILE.to_string());
        if has_t2v {
            modes.insert("t2v".to_string(), profiles::DEFAULT_T2V_PROFILE.to_string());
        }

        StatusPayload {
            tela_install_dir: paths.install_dir.to_string_lossy().to_string(),
            tela_path: paths.tela_exe.to_string_lossy().to_string(),
            tela_ok: paths.tela_exe.is_file(),
            ffmpeg_ok: paths.ffmpeg.is_file(),
            models_dir: paths.models.to_string_lossy().to_string(),
            model_roots: paths
                .model_roots
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            outputs_dir: paths.outputs.to_string_lossy().to_string(),
            logs_dir: paths.logs.to_string_lossy().to_string(),
            cache_dir: paths.cache.to_string_lossy().to_string(),
            examples_dir: paths.examples.to_string_lossy().to_string(),
            active,
            profiles: out_profiles,
            modes,
            gpu,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            orphan_cleanup: self.orphans(),
        }
    }

    pub async fn doctor(&self) -> Result<serde_json::Value, String> {
        let paths = self.paths();
        if !paths.tela_exe.is_file() {
            return Err(format!("找不到 tela.exe: {}", paths.tela_exe.display()));
        }
        let cwd = if paths.install_dir.is_dir() {
            paths.install_dir.clone()
        } else {
            paths.home.clone()
        };
        let device = self.inner.lock().unwrap().settings.gpu_device;
        let mut cmd = Command::new(&paths.tela_exe);
        cmd.arg("doctor").arg("--json");
        for a in profiles::device_args(device) {
            cmd.arg(a);
        }
        cmd.current_dir(&cwd)
            .env("CUDA_DEVICE_ORDER", "PCI_BUS_ID")
            .env("TELA_MODELS", &paths.models)
            .env("TELA_CACHE", &paths.cache)
            .env("TELA_OUTPUT_DIR", &paths.outputs)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let old_path = std::env::var("PATH").unwrap_or_default();
        cmd.env("PATH", format!("{};{}", paths.runtime_bin.display(), old_path));
        hide_window(&mut cmd);
        let fut = cmd.output();
        let output = tokio::time::timeout(Duration::from_secs(30), fut)
            .await
            .map_err(|_| "tela doctor 超时".to_string())?
            .map_err(|e| format!("执行环境诊断失败: {e}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let trimmed = stdout.trim();
        serde_json::from_str::<serde_json::Value>(trimmed)
            .map_err(|e| format!("解析 doctor 输出失败: {e}；原始输出: {}", trimmed.chars().take(300).collect::<String>()))
    }
}

pub fn cleanup_orphans(paths: &StudioPaths) -> Vec<String> {
    let mut notes = Vec::new();
    let rd = match std::fs::read_dir(&paths.logs) {
        Ok(r) => r,
        Err(_) => return notes,
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name.starts_with("serve-") && name.ends_with(".pid")) {
            continue;
        }
        let pid = match std::fs::read_to_string(&p)
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok())
        {
            Some(v) => v,
            None => {
                let _ = std::fs::remove_file(&p);
                continue;
            }
        };
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output();
        let listing = out
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase())
            .unwrap_or_default();
        if listing.contains("tela.exe") {
            let mut cmd = std::process::Command::new("taskkill");
            cmd.args(["/PID", &pid.to_string(), "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let _ = cmd.status();
            notes.push(format!("已清理遗留的引擎进程 pid={pid} ({name})"));
        }
        let _ = std::fs::remove_file(&p);
    }
    notes
}

pub fn read_log_tail(path: &Path, max_chars: usize) -> String {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(_) => return String::new(),
    };
    let size = meta.len();
    let read_len = (max_chars as u64 * 4 + 4096).min(256 * 1024).min(size.max(1));
    use std::io::{Read, Seek, SeekFrom};
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return String::new(),
    };
    let _ = f.seek(SeekFrom::Start(size.saturating_sub(read_len)));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    if buf.is_empty() {
        return String::new();
    }
    let text = if buf.starts_with(&[0xFF, 0xFE]) || buf.iter().take(64).any(|&b| b == 0) {
        let units: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(&buf).to_string()
    };
    let count = text.chars().count();
    if count > max_chars {
        text.chars().skip(count - max_chars).collect()
    } else {
        text
    }
}
