use crate::types::MediaRef;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExampleItem {
    pub id: String,
    pub dir: String,
    pub mode: String,
    pub title: String,
    pub size: String,
    pub frames: u32,
    pub seed: i64,
    pub audio: String,
    pub guide_megapixels: String,
    pub note: String,
    pub prompt: String,
    pub first_frame: Option<String>,
    pub last_frame: Option<String>,
    pub refs: Vec<MediaRef>,
    pub preview: Option<String>,
    pub output: Option<String>,
    pub available: bool,
    pub duration_label: String,
}

#[derive(Deserialize)]
struct RawFiles {
    #[serde(default)]
    first_frame: Option<String>,
    #[serde(default)]
    last_frame: Option<String>,
    #[serde(default)]
    refs: Vec<RawRef>,
}

#[derive(Deserialize)]
struct RawRef {
    file: String,
    #[serde(default = "default_kind")]
    kind: String,
}

fn default_kind() -> String {
    "image".to_string()
}

#[derive(Deserialize)]
struct RawExample {
    id: String,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    size: String,
    #[serde(default = "default_frames")]
    frames: u32,
    #[serde(default)]
    seed: i64,
    #[serde(default = "default_audio")]
    audio: String,
    #[serde(default)]
    guide_megapixels: Option<serde_json::Value>,
    #[serde(default)]
    files: Option<RawFiles>,
    #[serde(default)]
    prompt_file: Option<String>,
    #[serde(default)]
    note: String,
}

fn default_frames() -> u32 {
    73
}
fn default_audio() -> String {
    "generate".to_string()
}

pub fn kind_from_path(path: &str) -> String {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "mp4" | "mov" | "webm" | "mkv" | "avi" | "m4v" => "video",
        "wav" | "mp3" | "m4a" | "flac" | "ogg" | "aac" => "audio",
        _ => "image",
    }
    .to_string()
}

fn abs_string(p: &Path) -> String {
    std::fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .trim_start_matches("\\\\?\\")
        .to_string()
}

fn scan_examples_root(root: &Path) -> Vec<ExampleItem> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("example.json").is_file() {
                dirs.push(p);
            }
        }
    }
    dirs.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    let mut items = Vec::new();
    for dir in dirs {
        let raw = match std::fs::read_to_string(dir.join("example.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<RawExample>(&t).ok())
        {
            Some(v) => v,
            None => continue,
        };
        let prompt_file = raw.prompt_file.clone().unwrap_or_else(|| "prompt.txt".to_string());
        let prompt = std::fs::read_to_string(dir.join(&prompt_file))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        let mut first_frame = None;
        let mut last_frame = None;
        let mut refs: Vec<MediaRef> = Vec::new();
        let mut available = true;
        if let Some(files) = &raw.files {
            if let Some(f) = &files.first_frame {
                let p = dir.join(f);
                if p.is_file() {
                    first_frame = Some(abs_string(&p));
                } else {
                    available = false;
                }
            }
            if let Some(f) = &files.last_frame {
                let p = dir.join(f);
                if p.is_file() {
                    last_frame = Some(abs_string(&p));
                } else {
                    available = false;
                }
            }
            for r in &files.refs {
                let p = dir.join(&r.file);
                if p.is_file() {
                    refs.push(MediaRef {
                        path: abs_string(&p),
                        kind: if r.kind.is_empty() {
                            kind_from_path(&r.file)
                        } else {
                            r.kind.clone()
                        },
                    });
                } else {
                    available = false;
                }
            }
        }
        if raw.mode == "i2v" && first_frame.is_none() {
            available = false;
        }
        if raw.mode == "ref" && refs.is_empty() {
            available = false;
        }

        let mut preview: Option<String> = None;
        let mut output: Option<String> = None;
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut previews: Vec<PathBuf> = Vec::new();
            let mut outputs: Vec<PathBuf> = Vec::new();
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("preview__") && (name.ends_with(".jpg") || name.ends_with(".png") || name.ends_with(".webp")) {
                    previews.push(p);
                } else if name.starts_with("output__") && name.ends_with(".mp4") {
                    outputs.push(p);
                }
            }
            previews.sort();
            outputs.sort();
            preview = previews.first().map(|p| abs_string(p));
            output = outputs.first().map(|p| abs_string(p));
        }
        if output.is_none() {
            let mut alt = dir.join("_output");
            if !alt.exists() {
                alt = root.join("_output").join(format!("{}.mp4", raw.id));
            }
            if alt.is_file() {
                output = Some(abs_string(&alt));
            }
        }

        let guide_megapixels = match raw.guide_megapixels {
            Some(serde_json::Value::String(s)) => s,
            Some(serde_json::Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        let frames = if raw.frames > 0 { raw.frames } else { 73 };
        let duration_label = format!("{:.2}s", frames as f64 / 24.0);

        let dir_name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| raw.id.clone());

        items.push(ExampleItem {
            id: raw.id,
            dir: dir_name,
            mode: raw.mode,
            title: raw.title,
            size: if raw.size.is_empty() { "736x1024".to_string() } else { raw.size },
            frames,
            seed: raw.seed,
            audio: if raw.audio.is_empty() { "generate".to_string() } else { raw.audio },
            guide_megapixels,
            note: raw.note,
            prompt,
            first_frame,
            last_frame,
            refs,
            preview,
            output,
            available,
            duration_label,
        });
    }
    items
}

pub fn scan_examples(examples_dir: &Path) -> Vec<ExampleItem> {
    scan_examples_root(examples_dir)
}
