use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub gpu: String,
    #[serde(default)]
    pub vram_free_mb: u64,
    #[serde(default)]
    pub vram_total_mb: u64,
    #[serde(default)]
    pub jobs_queued: u32,
    #[serde(default)]
    pub jobs_in_progress: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaRef {
    pub path: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TelaTimings {
    #[serde(default, alias = "wall_ms")]
    pub wall_ms: u64,
    #[serde(default, alias = "dit_ms")]
    pub dit_ms: u64,
    #[serde(default, alias = "encode_ms")]
    pub encode_ms: u64,
    #[serde(default, alias = "decode_ms")]
    pub decode_ms: u64,
    #[serde(default, alias = "io_ms")]
    pub io_ms: u64,
    #[serde(default, alias = "cache_hit")]
    pub cache_hit: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRecord {
    pub id: String,
    pub real_id: String,
    pub profile: String,
    pub profile_label: String,
    pub mode: String,
    pub title: String,
    pub prompt: String,
    pub size: String,
    pub frames: u32,
    pub seed: i64,
    pub audio: String,
    pub cfg: f64,
    pub steps: u32,
    #[serde(default)]
    pub ref_mp: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    pub status: String,
    pub progress: f64,
    #[serde(default)]
    pub elapsed_s: f64,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub created_ms: i64,
    #[serde(default)]
    pub completed_at: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub seconds: Option<String>,
    #[serde(default)]
    pub tela: Option<TelaTimings>,
    #[serde(default)]
    pub output_path: Option<String>,
    #[serde(default)]
    pub thumb_path: Option<String>,
    #[serde(default)]
    pub media_first: Option<String>,
    #[serde(default)]
    pub media_last: Option<String>,
    #[serde(default)]
    pub media_refs: Vec<MediaRef>,
    #[serde(default)]
    pub archived: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub total_mb: u64,
    pub free_mb: u64,
    pub driver: String,
    pub nvidia_smi_ok: bool,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GpuDevice {
    pub index: u32,
    pub name: String,
    pub total_mb: u64,
    pub driver: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaPick {
    pub path: String,
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitVideoRequest {
    pub profile_id: String,
    pub mode: String,
    pub prompt: String,
    pub size: String,
    pub frames: u32,
    pub seed: i64,
    pub audio: String,
    pub cfg: f64,
    #[serde(default)]
    pub steps: Option<u32>,
    #[serde(default)]
    pub ref_mp: Option<String>,
    #[serde(default)]
    pub first_frame: Option<String>,
    #[serde(default)]
    pub last_frame: Option<String>,
    #[serde(default)]
    pub refs: Vec<MediaRef>,
    #[serde(default)]
    pub refmods: Vec<String>,
    #[serde(default)]
    pub title: Option<String>,
    /// 长视频分窗（HTTP options：window-frames / window-overlap；0 = 自动/单段）。
    #[serde(default)]
    pub window_frames: Option<u32>,
    #[serde(default)]
    pub window_overlap: Option<u32>,
    /// 续写锚点视频（multipart extend 字段，对应 --extend <video>）。
    #[serde(default)]
    pub extend_path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStatus {
    #[serde(flatten)]
    pub profile: crate::profiles::Profile,
    pub state: String,
    pub error: String,
    pub pid: Option<u32>,
    pub missing: Vec<String>,
    pub health: Option<Health>,
    pub loading_since_ms: Option<i64>,
    pub log_path: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPayload {
    pub tela_install_dir: String,
    pub tela_path: String,
    pub tela_ok: bool,
    pub ffmpeg_ok: bool,
    pub models_dir: String,
    pub model_roots: Vec<String>,
    pub outputs_dir: String,
    pub logs_dir: String,
    pub cache_dir: String,
    pub examples_dir: String,
    pub active: Option<String>,
    pub profiles: std::collections::HashMap<String, ProfileStatus>,
    pub modes: std::collections::HashMap<String, String>,
    pub gpu: GpuInfo,
    pub app_version: String,
    pub orphan_cleanup: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsPayload {
    pub tela_exe: String,
    pub install_dir: String,
    pub runtime_bin: String,
    pub models: String,
    pub model_roots: Vec<String>,
    pub outputs: String,
    pub logs: String,
    pub cache: String,
    pub examples: String,
    pub manifest: String,
    pub ffmpeg: String,
    pub tela_exists: bool,
    pub ffmpeg_exists: bool,
    pub models_exists: bool,
    pub examples_exists: bool,
    pub manifest_exists: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub settings: crate::config::Settings,
    pub paths: PathsPayload,
    pub candidates: Vec<String>,
    pub detected_tela: String,
    pub detected_tela_found: bool,
    pub default_install_dir: String,
    pub install_hint: String,
    pub tela_compat: crate::installer::TelaCompat,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageRequest {
    pub prompt: String,
    /// 图像方案 id；空 = 默认 Ideogram 4.6。
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub seed: Option<i64>,
    #[serde(default)]
    pub steps: Option<u32>,
    #[serde(default)]
    pub n: Option<u32>,
    #[serde(default)]
    pub refs: Vec<String>,
    /// 单图改图时是否锁定未编辑区域背景（snapback，默认开）。
    #[serde(default)]
    pub snapback: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageItem {
    pub path: String,
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageResult {
    pub items: Vec<ImageItem>,
    pub model: String,
    pub output_size: String,
    pub elapsed_ms: i64,
    pub mode: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFileItem {
    pub name: String,
    pub path: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuantizeSources {
    pub checkpoints: Vec<ModelFileItem>,
    pub loras: Vec<ModelFileItem>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuantizeResult {
    pub output_path: String,
    pub name: String,
    pub size: u64,
    pub format: String,
}
