use crate::config::{Settings, StudioPaths};
use crate::download::DownloadHub;
use crate::manager::Manager;
use crate::types::{GpuInfo, JobRecord};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex as StdMutex};

pub struct JobStore {
    pub active: HashMap<String, JobRecord>,
    pub history: Vec<JobRecord>,
}

pub struct AppState {
    pub manager: Arc<Manager>,
    pub settings: StdMutex<Settings>,
    pub paths: StdMutex<StudioPaths>,
    pub config_dir: PathBuf,
    pub app_data_dir: PathBuf,
    pub store: StdMutex<JobStore>,
    pub history_path: PathBuf,
    pub download: Arc<DownloadHub>,
    pub install_busy: Arc<AtomicBool>,
    pub quantize_running: Arc<AtomicBool>,
    pub gpu_cache: StdMutex<(i64, Option<GpuInfo>)>,
}
