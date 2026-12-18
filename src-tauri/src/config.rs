use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn default_conns() -> u32 {
    16
}
fn default_port_base() -> u16 {
    18760
}
fn default_accent() -> String {
    "cyan".to_string()
}
fn default_true() -> bool {
    true
}

/// Settings follow pure tela conventions. Empty dir fields mean "use tela defaults / env vars".
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Explicit tela.exe path; empty = auto-detect (TELA_EXE / TELA_INSTALL_DIR / %LOCALAPPDATA%\tela / PATH).
    #[serde(default)]
    pub tela_exe: String,
    /// TELA_MODELS override; empty = env TELA_MODELS or ~/.tela/models.
    #[serde(default)]
    pub models_dir: String,
    /// TELA_OUTPUT_DIR override; empty = env TELA_OUTPUT_DIR or ~/tela-output.
    #[serde(default)]
    pub outputs_dir: String,
    /// TELA_CACHE override; empty = env TELA_CACHE or ~/.cache/tela.
    #[serde(default)]
    pub cache_dir: String,
    /// Optional logs directory override; empty = app data logs dir.
    #[serde(default)]
    pub logs_dir: String,
    /// Optional install destination for the in-app tela downloader; empty = default install dir.
    #[serde(default)]
    pub install_dir: String,
    /// Optional examples directory (each example in its own folder with example.json). Empty = disabled.
    #[serde(default)]
    pub examples_dir: String,
    /// 低显存/内存适配（仅后端启动时生效）：auto|3gb|4gb|6gb|8gb|12gb|16gb|24gb。
    #[serde(default)]
    pub vram_budget: String,
    /// RAM 预算：auto|4gb|6gb|8gb|12gb|16gb|24gb|32gb。
    #[serde(default)]
    pub ram_budget: String,
    /// 显存/内存溢写目录（--spill-dir）；空 = tela 默认（缓存目录下 spill）。
    #[serde(default)]
    pub spill_dir: String,
    /// 多显卡设备序号（tela `--device N`）；0 = 默认显卡。
    #[serde(default)]
    pub gpu_device: u32,
    /// 生成完成 / 失败时播放提示音（界面偏好）。
    #[serde(default = "default_true")]
    pub completion_sound: bool,
    #[serde(default = "default_conns")]
    pub conns: u32,
    #[serde(default = "default_port_base")]
    pub port_base: u16,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default = "default_true")]
    pub background_fx: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tela_exe: String::new(),
            models_dir: String::new(),
            outputs_dir: String::new(),
            cache_dir: String::new(),
            logs_dir: String::new(),
            install_dir: String::new(),
            examples_dir: String::new(),
            vram_budget: String::new(),
            ram_budget: String::new(),
            spill_dir: String::new(),
            gpu_device: 0,
            completion_sound: true,
            conns: default_conns(),
            port_base: default_port_base(),
            accent: default_accent(),
            reduce_motion: false,
            background_fx: true,
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.conns = self.conns.clamp(1, 64);
        self.port_base = self.port_base.clamp(1024, 60000);
        if !["cyan", "violet", "amber", "rose"].contains(&self.accent.as_str()) {
            self.accent = default_accent();
        }
        self.tela_exe = self.tela_exe.trim().to_string();
        self.models_dir = self.models_dir.trim().to_string();
        self.outputs_dir = self.outputs_dir.trim().to_string();
        self.cache_dir = self.cache_dir.trim().to_string();
        self.logs_dir = self.logs_dir.trim().to_string();
        self.install_dir = self.install_dir.trim().to_string();
        self.examples_dir = self.examples_dir.trim().to_string();
        self.gpu_device = self.gpu_device.min(15);
        let vb = self.vram_budget.trim().to_lowercase();
        self.vram_budget =
            if ["3gb", "4gb", "6gb", "7gb", "8gb", "9gb", "12gb", "16gb", "24gb"].contains(&vb.as_str()) {
                vb
            } else {
                String::new()
            };
        let rb = self.ram_budget.trim().to_lowercase();
        self.ram_budget = if ["4gb", "6gb", "8gb", "12gb", "16gb", "24gb", "32gb"].contains(&rb.as_str()) {
            rb
        } else {
            String::new()
        };
        self.spill_dir = self.spill_dir.trim().to_string();
        self
    }
}

#[derive(Clone, Debug)]
pub struct StudioPaths {
    pub home: PathBuf,
    pub tela_exe: PathBuf,
    pub install_dir: PathBuf,
    pub runtime_bin: PathBuf,
    pub models: PathBuf,
    /// Primary writable model root + read-only ComfyUI fallbacks (same search order as tela).
    pub model_roots: Vec<PathBuf>,
    pub outputs: PathBuf,
    pub cache: PathBuf,
    pub logs: PathBuf,
    pub examples: PathBuf,
    pub manifest: PathBuf,
    pub ffmpeg: PathBuf,
}

pub fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

pub fn home_dir() -> PathBuf {
    if let Some(home) = env_nonempty("USERPROFILE") {
        return PathBuf::from(home);
    }
    if let (Some(drive), Some(path)) = (env_nonempty("HOMEDRIVE"), env_nonempty("HOMEPATH")) {
        return PathBuf::from(format!("{drive}{path}"));
    }
    if let Some(home) = env_nonempty("HOME") {
        return PathBuf::from(home);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Directory containing the running executable; bundled data folders (`tela/`, `models/`, ...) live here.
fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// Bundled install folder for the in-app tela downloader (`<program dir>/tela/`).
fn bundled_tela_dir(exe_dir: Option<&Path>) -> Option<PathBuf> {
    exe_dir
        .map(|d| d.join("tela"))
        .filter(|p| p.is_dir())
}

pub fn expand_home(raw: &str) -> PathBuf {
    let t = raw.trim();
    if t == "~" {
        return home_dir();
    }
    if let Some(rest) = t.strip_prefix("~/").or_else(|| t.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(t)
}

pub fn which(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string())
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        if cfg!(windows) {
            for ext in &exts {
                let p = dir.join(format!("{name}{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "tela.exe"
    } else {
        "tela"
    }
}

/// Auto-detected pure tela locations (excluding an explicit TELA_EXE / settings override).
pub fn auto_tela_candidates() -> Vec<PathBuf> {
    auto_tela_candidates_in(exe_dir().as_deref())
}

pub fn auto_tela_candidates_in(exe_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !p.as_os_str().is_empty() && !out.contains(&p) {
            out.push(p);
        }
    };
    let exe = exe_name();
    if let Some(dir) = env_nonempty("TELA_INSTALL_DIR") {
        let d = PathBuf::from(dir);
        push(d.join("bin").join(exe));
        push(d.join(exe));
    }
    // Bundled portable install dir next to the executable (`dist/tela/bin/tela.exe`).
    if let Some(d) = bundled_tela_dir(exe_dir) {
        push(d.join("bin").join(exe));
        push(d.join(exe));
    }
    if let Some(local) = env_nonempty("LOCALAPPDATA") {
        let base = PathBuf::from(local);
        push(base.join("tela").join("bin").join(exe));
        push(base.join("tela").join(exe));
        push(base.join("Programs").join("tela").join("bin").join(exe));
        push(base.join("Programs").join("tela").join(exe));
    }
    let home = home_dir();
    for rel in [".tela/bin", ".local/bin", "tela/bin", "bin"] {
        push(home.join(rel).join(exe));
    }
    if let Some(p) = which("tela") {
        push(p);
    }
    out
}

pub fn default_install_dir() -> PathBuf {
    default_install_dir_in(exe_dir().as_deref())
}

pub fn default_install_dir_in(exe_dir: Option<&Path>) -> PathBuf {
    if let Some(d) = env_nonempty("TELA_INSTALL_DIR") {
        return expand_home(&d);
    }
    if let Some(p) = bundled_tela_dir(exe_dir) {
        return p;
    }
    if let Some(local) = env_nonempty("LOCALAPPDATA") {
        return PathBuf::from(local).join("tela");
    }
    home_dir().join(".tela")
}

pub fn default_install_exe() -> PathBuf {
    default_install_exe_in(exe_dir().as_deref())
}

pub fn default_install_exe_in(exe_dir: Option<&Path>) -> PathBuf {
    default_install_dir_in(exe_dir).join("bin").join(exe_name())
}

pub fn existing_tela_candidates() -> Vec<String> {
    auto_tela_candidates()
        .into_iter()
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
        .collect()
}

pub fn detect_tela_exe(settings: &Settings) -> PathBuf {
    detect_tela_exe_in(settings, exe_dir().as_deref())
}

pub fn detect_tela_exe_in(settings: &Settings, exe_dir: Option<&Path>) -> PathBuf {
    if let Some(v) = env_nonempty("TELA_EXE") {
        return expand_home(&v);
    }
    if !settings.tela_exe.trim().is_empty() {
        return expand_home(&settings.tela_exe);
    }
    auto_tela_candidates_in(exe_dir)
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or_else(|| default_install_exe_in(exe_dir))
}

fn normalize_comfy_models(p: &Path) -> PathBuf {
    for sub in ["diffusion_models", "text_encoders", "vae", "loras"] {
        if p.join(sub).is_dir() {
            return p.to_path_buf();
        }
    }
    if p.join("models").is_dir() {
        return p.join("models");
    }
    if p.join("ComfyUI").join("models").is_dir() {
        return p.join("ComfyUI").join("models");
    }
    p.to_path_buf()
}

fn comfy_model_roots() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some(raw) = env_nonempty("COMFYUI_MODELS") {
        let low = raw.trim().to_lowercase();
        if low == "off" || low == "none" {
            return out;
        }
        let p = normalize_comfy_models(&expand_home(&raw));
        if p.is_dir() {
            out.push(p);
        }
        return out;
    }
    let home = home_dir();
    let a = home.join("ComfyUI").join("models");
    if a.is_dir() {
        out.push(a);
    }
    let b = home.join("Documents").join("ComfyUI").join("models");
    if b.is_dir() && !out.contains(&b) {
        out.push(b);
    }
    out
}

impl StudioPaths {
    /// Resolve pure-tela paths. `app_data_dir` holds app-owned data (logs, history, optional manifest override).
    pub fn resolve(settings: &Settings, app_data_dir: &Path) -> Self {
        Self::resolve_in(settings, app_data_dir, exe_dir().as_deref())
    }

    /// Same as [`resolve`], with an explicit program directory for the bundled (`examples/`, `models/`,
    /// `outputs/`, `cache/`, `logs/` shipped next to the executable) lookup. Split out for tests.
    pub fn resolve_in(settings: &Settings, app_data_dir: &Path, exe_dir: Option<&Path>) -> Self {
        let home = home_dir();
        let tela_exe = detect_tela_exe_in(settings, exe_dir);
        let runtime_bin = tela_exe
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| home.join(".tela").join("bin"));
        let install_dir = if runtime_bin
            .file_name()
            .map(|s| s.eq_ignore_ascii_case("bin"))
            .unwrap_or(false)
        {
            runtime_bin
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| runtime_bin.clone())
        } else {
            runtime_bin.clone()
        };
        // Bundled folders shipped next to the executable (portable `dist/` or installer resource dir).
        // Explicit env vars and settings always win; empty/default settings fall back to these when present.
        let bundled = |name: &str| -> Option<PathBuf> {
            exe_dir.map(|d| d.join(name)).filter(|p| p.is_dir())
        };

        let models = if let Some(v) = env_nonempty("TELA_MODELS") {
            expand_home(&v)
        } else if !settings.models_dir.is_empty() {
            expand_home(&settings.models_dir)
        } else if let Some(p) = bundled("models") {
            p
        } else {
            home.join(".tela").join("models")
        };
        let mut model_roots = vec![models.clone()];
        let home_models = home.join(".tela").join("models");
        if home_models != models && home_models.is_dir() && !model_roots.contains(&home_models) {
            model_roots.push(home_models);
        }
        for r in comfy_model_roots() {
            if !model_roots.contains(&r) {
                model_roots.push(r);
            }
        }

        let outputs = if let Some(v) = env_nonempty("TELA_OUTPUT_DIR") {
            expand_home(&v)
        } else if !settings.outputs_dir.is_empty() {
            expand_home(&settings.outputs_dir)
        } else if let Some(p) = bundled("outputs") {
            p
        } else {
            home.join("tela-output")
        };
        let cache = if let Some(v) = env_nonempty("TELA_CACHE") {
            expand_home(&v)
        } else if !settings.cache_dir.is_empty() {
            expand_home(&settings.cache_dir)
        } else if let Some(p) = bundled("cache") {
            p
        } else {
            home.join(".cache").join("tela")
        };
        let logs = if !settings.logs_dir.is_empty() {
            expand_home(&settings.logs_dir)
        } else if let Some(p) = bundled("logs") {
            p
        } else {
            app_data_dir.join("logs")
        };
        let examples = if let Some(v) = env_nonempty("TELA_STUDIO_EXAMPLES") {
            expand_home(&v)
        } else if !settings.examples_dir.is_empty() {
            expand_home(&settings.examples_dir)
        } else if let Some(p) = bundled("examples") {
            p
        } else {
            app_data_dir.join("examples")
        };
        let manifest = app_data_dir.join("models.json");
        let ffmpeg = [
            runtime_bin.join("ffmpeg.exe"),
            install_dir.join("bin").join("ffmpeg.exe"),
            install_dir.join("ffmpeg.exe"),
        ]
        .into_iter()
        .find(|p| p.is_file())
        .or_else(|| which("ffmpeg"))
        .unwrap_or_else(|| runtime_bin.join("ffmpeg.exe"));

        Self {
            home,
            tela_exe,
            install_dir,
            runtime_bin,
            models,
            model_roots,
            outputs,
            cache,
            logs,
            examples,
            manifest,
            ffmpeg,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for d in [&self.outputs, &self.logs, &self.cache, &self.models] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.outputs.join("thumbs")
    }

    pub fn log_path(&self, profile_id: &str) -> PathBuf {
        self.logs.join(format!("serve-{profile_id}.log"))
    }

    pub fn pid_path(&self, profile_id: &str) -> PathBuf {
        self.logs.join(format!("serve-{profile_id}.pid"))
    }
}

pub fn load_settings(config_dir: &Path) -> Settings {
    let file = config_dir.join("settings.json");
    std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save_settings(config_dir: &Path, s: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
    let file = config_dir.join("settings.json");
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    let tmp = config_dir.join("settings.json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("无法写入配置: {e}"))?;
    std::fs::rename(&tmp, &file).map_err(|e| format!("无法保存配置: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_sanitized() {
        let s = Settings {
            conns: 100,
            accent: "nope".into(),
            tela_exe: "  C:/tela/bin/tela.exe  ".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.conns, 64);
        assert_eq!(s.accent, "cyan");
        assert_eq!(s.tela_exe, "C:/tela/bin/tela.exe");
    }

    #[test]
    fn defaults_follow_pure_tela_layout() {
        let s = Settings::default();
        let app_data = std::env::temp_dir().join("tela-studio-test-appdata");
        let p = StudioPaths::resolve(&s, &app_data);
        assert!(p.models.ends_with(Path::new(".tela").join("models")));
        assert!(p.outputs.ends_with("tela-output"));
        assert!(p.cache.ends_with(Path::new(".cache").join("tela")));
        assert_eq!(p.logs, app_data.join("logs"));
        let exe = p.tela_exe.to_string_lossy().to_lowercase();
        assert!(exe.ends_with("tela.exe") || exe.ends_with("tela"), "unexpected exe: {exe}");
        assert_eq!(p.model_roots[0], p.models);
    }

    #[test]
    fn bundled_dirs_win_over_legacy_defaults() {
        let s = Settings::default();
        let app_data = std::env::temp_dir().join("tela-studio-test-bundled-appdata");
        let bundle = std::env::temp_dir().join("tela-studio-test-bundled-root");
        let _ = std::fs::remove_dir_all(&bundle);
        for d in ["models", "outputs", "cache", "logs", "examples"] {
            std::fs::create_dir_all(bundle.join(d)).unwrap();
        }
        let p = StudioPaths::resolve_in(&s, &app_data, Some(&bundle));
        assert_eq!(p.models, bundle.join("models"));
        assert_eq!(p.outputs, bundle.join("outputs"));
        assert_eq!(p.cache, bundle.join("cache"));
        assert_eq!(p.logs, bundle.join("logs"));
        assert_eq!(p.examples, bundle.join("examples"));
        assert_eq!(p.model_roots[0], bundle.join("models"));
        // Without a bundled `tela/` folder the installer target stays on the legacy default.
        let legacy = default_install_dir_in(Some(&bundle));
        assert!(!legacy.starts_with(&bundle));

        // With a bundled `tela/` folder it becomes the default install dir and first candidate.
        let tela_bundle = std::env::temp_dir().join("tela-studio-test-bundled-tela");
        let _ = std::fs::remove_dir_all(&tela_bundle);
        std::fs::create_dir_all(tela_bundle.join("tela")).unwrap();
        assert_eq!(default_install_dir_in(Some(&tela_bundle)), tela_bundle.join("tela"));
        assert_eq!(
            default_install_exe_in(Some(&tela_bundle)),
            tela_bundle.join("tela").join("bin").join(exe_name())
        );
        let cands = auto_tela_candidates_in(Some(&tela_bundle));
        assert!(!cands.is_empty());
        // Bundled candidate comes before the LOCALAPPDATA / home fallbacks (or first if env is unset).
        let bundled_cand = tela_bundle.join("tela").join("bin").join(exe_name());
        let idx_b = cands.iter().position(|p| p == &bundled_cand).expect("bundled tela candidate missing");
        if let Some(local) = env_nonempty("LOCALAPPDATA") {
            let legacy_cand = PathBuf::from(local).join("tela").join("bin").join(exe_name());
            if let Some(idx_l) = cands.iter().position(|p| p == &legacy_cand) {
                assert!(idx_b < idx_l, "bundled tela candidate should be checked before LOCALAPPDATA");
            }
        }
        let _ = std::fs::remove_dir_all(&tela_bundle);

        // Explicit settings still win over bundled folders.
        let mut custom = Settings::default();
        custom.models_dir = "D:/my-models".into();
        let p2 = StudioPaths::resolve_in(&custom, &app_data, Some(&bundle));
        assert_eq!(p2.models, PathBuf::from("D:/my-models"));
        assert_eq!(p2.outputs, bundle.join("outputs"));

        // No bundled folders → legacy defaults.
        let empty = std::env::temp_dir().join("tela-studio-test-no-bundle");
        let _ = std::fs::create_dir_all(&empty);
        let p3 = StudioPaths::resolve_in(&s, &app_data, Some(&empty));
        assert!(p3.models.ends_with(Path::new(".tela").join("models")));
        assert_eq!(p3.examples, app_data.join("examples"));
        assert_eq!(p3.logs, app_data.join("logs"));
        let _ = std::fs::remove_dir_all(&bundle);
    }

    #[test]
    fn tilde_is_expanded() {
        let home = home_dir();
        assert_eq!(expand_home("~/tela-output"), home.join("tela-output"));
        assert_eq!(expand_home("~"), home);
    }
}
