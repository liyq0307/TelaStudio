use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub mode: String,
    pub label: String,
    pub tag: String,
    pub note: String,
    pub ckpt: String,
    pub lora: Option<String>,
    pub sampler: String,
    pub shift: [f64; 2],
    pub steps: u32,
    pub native: bool,
    pub cfg: f64,
    pub port: u16,
    pub log: String,
    pub bench_dit_s: f64,
    pub bench_decode_s: f64,
    pub speed: u8,
    /// tela 内置预设名（anyflow2-ref2va / anyflow2-t2va / viggle-remake），普通方案为 None。
    #[serde(default)]
    pub preset: Option<String>,
}

pub const COMMON_REQUIRED: [&str; 3] = [
    "text_encoders/qwen3vl_32b_minimax_h3_int4.safetensors",
    "vae/minimax_h3_video_vae_int8_convrot.safetensors",
    "vae/minimax_h3_audio_vae_fp32.safetensors",
];

pub const DEFAULT_I2V_PROFILE: &str = "i2v_lightx8";
pub const DEFAULT_REF_PROFILE: &str = "ref_pika6";
pub const DEFAULT_T2V_PROFILE: &str = "anyflow_t2v";
pub const IMAGE_PROFILE_ID: &str = "img_ideogram";
/// H3-Image 原生超清生图方案（4–16MP，6 步 PDD）。
pub const IMAGE_HD_PROFILE_ID: &str = "img_h3_hd";
/// Viggle Remake 视频编辑的固定采样计划（与参考实现 VIGGLE_EDIT_KNOTS 一致）。
pub const VIGGLE_EDIT_KNOTS: &str = "1.0,0.983607,0.96,0.923077,0.857143,0.705882,0.0";

struct ProfileSeed {
    id: &'static str,
    mode: &'static str,
    label: &'static str,
    tag: &'static str,
    note: &'static str,
    ckpt: &'static str,
    lora: Option<&'static str>,
    sampler: &'static str,
    shift: (f64, f64),
    steps: u32,
    native: bool,
    cfg: f64,
    bench_dit_s: f64,
    speed: u8,
    preset: Option<&'static str>,
}

const SEEDS: [ProfileSeed; 13] = [
    ProfileSeed {
        id: "i2v_lightx8",
        mode: "i2v",
        label: "快速均衡",
        tag: "推荐",
        note: "8 步均衡方案，画质与速度最平衡",
        ckpt: "minimax-h3-fl2va-int4.safetensors",
        lora: Some("minimax_h3_fl2v_turbo_8step_v1.0_comfyui_bf16.safetensors"),
        sampler: "euler",
        shift: (6.0, 3.0),
        steps: 8,
        native: false,
        cfg: 1.0,
        bench_dit_s: 31.1,
        speed: 4,
        preset: None,
    },
    ProfileSeed {
        id: "i2v_turbo4",
        mode: "i2v",
        label: "极速",
        tag: "最快",
        note: "4 步极速，耗时约为 8 步的一半，细节略柔",
        ckpt: "minimax-h3-fl2va-int4.safetensors",
        lora: Some("minimax_h3_fl2v_turbo_4step_v1.0_768p_comfyui_bf16.safetensors"),
        sampler: "euler",
        shift: (6.0, 3.0),
        steps: 4,
        native: false,
        cfg: 1.0,
        bench_dit_s: 15.5,
        speed: 5,
        preset: None,
    },
    ProfileSeed {
        id: "i2v_pika6",
        mode: "i2v",
        label: "人脸更稳",
        tag: "口播友好",
        note: "6 步，人脸与口型更稳，适合自拍口播",
        ckpt: "minimax-h3-fl2va-int4.safetensors",
        lora: Some("pika_h3_flex_fl2va_v1_bf16.safetensors"),
        sampler: "lcm",
        shift: (12.0, 3.0),
        steps: 6,
        native: true,
        cfg: 1.0,
        bench_dit_s: 23.9,
        speed: 5,
        preset: None,
    },
    ProfileSeed {
        id: "i2v_base",
        mode: "i2v",
        label: "最高画质",
        tag: "较慢",
        note: "最高画质模式，3 秒片段约 5 分钟，光影与细节最好",
        ckpt: "minimax-h3-fl2va-int4.safetensors",
        lora: None,
        sampler: "euler",
        shift: (6.0, 3.0),
        steps: 32,
        native: false,
        cfg: 4.5,
        bench_dit_s: 216.0,
        speed: 1,
        preset: None,
    },
    ProfileSeed {
        id: "ref_pika6",
        mode: "ref",
        label: "快速均衡",
        tag: "推荐",
        note: "默认方案，动作、口型与人物一致性兼顾",
        ckpt: "minimax-h3-ref2va-int4.safetensors",
        lora: Some("pika_h3_flex_ref2va_v1_bf16.safetensors"),
        sampler: "lcm",
        shift: (12.0, 3.0),
        steps: 6,
        native: true,
        cfg: 1.0,
        bench_dit_s: 23.9,
        speed: 5,
        preset: None,
    },
    ProfileSeed {
        id: "ref_turbo4",
        mode: "ref",
        label: "极速",
        tag: "最快",
        note: "4 步极速，出片最快，适合先看构图再上长步数",
        ckpt: "minimax-h3-ref2va-int4.safetensors",
        lora: Some("minimax_h3_ref2v_turbo_4step_v0.1_comfyui_bf16.safetensors"),
        sampler: "euler",
        shift: (12.0, 3.0),
        steps: 4,
        native: false,
        cfg: 1.0,
        bench_dit_s: 15.7,
        speed: 5,
        preset: None,
    },
    ProfileSeed {
        id: "ref_base",
        mode: "ref",
        label: "最高画质",
        tag: "较慢",
        note: "最高画质模式，3 秒片段约 4 分钟，换脸保真最好",
        ckpt: "minimax-h3-ref2va-int4.safetensors",
        lora: None,
        sampler: "euler",
        shift: (12.0, 3.0),
        steps: 25,
        native: false,
        cfg: 4.5,
        bench_dit_s: 168.0,
        speed: 1,
        preset: None,
    },
    ProfileSeed {
        id: "anyflow_ref",
        mode: "ref",
        label: "AnyFlow 2.0",
        tag: "新方案",
        note: "AnyFlow 2.0 四步加速，动作与人物更稳（需下载 Singularity 模型）",
        ckpt: "Minimax-h3_Singularity_ref2va_Pruned_v1.3_int8.safetensors",
        lora: Some("anyflow2_h3_ref2va_33b_4step_bf16.safetensors"),
        sampler: "euler",
        shift: (12.0, 3.0),
        steps: 4,
        native: true,
        cfg: 1.0,
        bench_dit_s: 18.0,
        speed: 5,
        preset: Some("anyflow2-ref2va"),
    },
    ProfileSeed {
        id: "anyflow_t2v",
        mode: "t2v",
        label: "AnyFlow 2.0",
        tag: "文生视频",
        note: "无需上传素材，输入文字直接生成带声音的视频（AnyFlow 2.0）",
        ckpt: "minimax_h3_fl2va_pruned_int8_convrot.safetensors",
        lora: Some("anyflow2_h3_t2va_33b_4step_bf16.safetensors"),
        sampler: "euler",
        shift: (12.0, 3.0),
        steps: 4,
        native: true,
        cfg: 1.0,
        bench_dit_s: 20.0,
        speed: 5,
        preset: Some("anyflow2-t2va"),
    },
    ProfileSeed {
        id: "viggle_swap",
        mode: "ref",
        label: "人物替换",
        tag: "Viggle",
        note: "Viggle 重制：上传 1 段参考视频 + 至少 1 张人物图，把视频里的人替换成目标角色",
        ckpt: "viggle_remake_swap_pruned_int8_convrot.safetensors",
        lora: None,
        sampler: "euler",
        shift: (12.0, 3.0),
        steps: 6,
        native: true,
        cfg: 1.0,
        bench_dit_s: 45.0,
        speed: 3,
        preset: Some("viggle-remake"),
    },
    ProfileSeed {
        id: "img_ideogram",
        mode: "image",
        label: "Ideogram 4.6",
        tag: "图像",
        note: "Ideogram 4.6 文生图 / 参考改图（需下载图像模型）",
        ckpt: "ideogram_4.6_int8_convrot.safetensors",
        lora: None,
        sampler: "euler",
        shift: (1.0, 1.0),
        steps: 12,
        native: true,
        cfg: 1.0,
        bench_dit_s: 2.2,
        speed: 5,
        preset: None,
    },
    ProfileSeed {
        id: "viggle_edit",
        mode: "ref",
        label: "视频编辑",
        tag: "Viggle",
        note: "Viggle 重制：上传 1 段视频，用文字改画面（去物体 / 换场景 / 改动作），保留原声",
        ckpt: "viggle_remake_edit_pruned_int8_convrot.safetensors",
        lora: None,
        sampler: "euler",
        shift: (12.0, 3.0),
        steps: 6,
        native: true,
        cfg: 1.0,
        bench_dit_s: 45.0,
        speed: 3,
        preset: None,
    },
    ProfileSeed {
        id: IMAGE_HD_PROFILE_ID,
        mode: "image",
        label: "H3 超清",
        tag: "16MP",
        note: "H3 原生超清生图：6 步直出 4–16MP 大图（3000×4000 级），适合壁纸与印刷",
        ckpt: "minimax-h3-image-int4.safetensors",
        lora: None,
        sampler: "euler",
        shift: (1.0, 1.0),
        steps: 6,
        native: true,
        cfg: 1.0,
        bench_dit_s: 3.0,
        speed: 5,
        preset: None,
    },
];

pub fn make_profiles(port_base: u16) -> Vec<Profile> {
    SEEDS
        .iter()
        .enumerate()
        .map(|(i, s)| Profile {
            id: s.id.to_string(),
            mode: s.mode.to_string(),
            label: s.label.to_string(),
            tag: s.tag.to_string(),
            note: s.note.to_string(),
            ckpt: s.ckpt.to_string(),
            lora: s.lora.map(|v| v.to_string()),
            sampler: s.sampler.to_string(),
            shift: [s.shift.0, s.shift.1],
            steps: s.steps,
            native: s.native,
            cfg: s.cfg,
            port: port_base + i as u16,
            log: format!("serve-{}.log", s.id),
            bench_dit_s: s.bench_dit_s,
            bench_decode_s: 10.0,
            speed: s.speed,
            preset: s.preset.map(|v| v.to_string()),
        })
        .collect()
}

pub fn fmt_intish(v: f64) -> String {
    if (v.fract()).abs() < 1e-9 {
        format!("{}", v as i64)
    } else {
        let s = format!("{:.6}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Python `str(float)`-compatible representation for CLI values like cfg=1.0 / 4.5.
pub fn fmt_float(v: f64) -> String {
    if (v.fract()).abs() < 1e-9 {
        format!("{:.1}", v)
    } else {
        let s = format!("{:.6}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn profile_files(p: &Profile) -> Vec<String> {
    if p.mode == "image" {
        if p.id == IMAGE_HD_PROFILE_ID {
            return vec![
                format!("diffusion_models/{}", p.ckpt),
                "text_encoders/qwen3vl_32b_minimax_h3_int4.safetensors".to_string(),
                "vae/ostris_h3_image_vae_fp16.safetensors".to_string(),
            ];
        }
        return vec![
            format!("diffusion_models/{}", p.ckpt),
            "text_encoders/qwen3vl_8b_int8_convrot.safetensors".to_string(),
            "vae/flux2-vae.safetensors".to_string(),
        ];
    }
    let mut out: Vec<String> = COMMON_REQUIRED.iter().map(|s| s.to_string()).collect();
    out.push(format!("diffusion_models/{}", p.ckpt));
    if let Some(lora) = &p.lora {
        out.push(format!("loras/{lora}"));
    }
    out
}

pub fn missing_files(model_roots: &[PathBuf], p: &Profile) -> Vec<String> {
    profile_files(p)
        .into_iter()
        .filter(|f| {
            !model_roots.iter().any(|root| {
                std::fs::metadata(root.join(f))
                    .map(|m| m.is_file() && m.len() > 0)
                    .unwrap_or(false)
            })
        })
        .collect()
}

/// Mirrors server.py profile_args() exactly.
pub fn profile_args(p: &Profile) -> Vec<String> {
    // 预设方案：直接交给 tela 内置 preset（checkpoint / lora / sampler / steps / cfg / shift / spark 全由 preset 决定）。
    if let Some(preset) = &p.preset {
        return vec![
            "--preset".to_string(),
            preset.clone(),
            "--checkpoint".to_string(),
            p.ckpt.clone(),
        ];
    }
    // Viggle Remake 视频编辑：显式 remake 参数（preset 文件的 knots 是「人物替换」专用，编辑需独立采样计划）。
    if p.id == "viggle_edit" {
        return vec![
            "--checkpoint".to_string(), p.ckpt.clone(),
            "--remake".to_string(), "on".to_string(),
            "--lora".to_string(), "none".to_string(),
            "--sampler".to_string(), "euler".to_string(),
            "--cfg".to_string(), "1.0".to_string(),
            "--knots".to_string(), VIGGLE_EDIT_KNOTS.to_string(),
            "--audio".to_string(), "forced".to_string(),
            "--megapixels".to_string(), "0.38".to_string(),
            "--keyframe-until".to_string(), "0.9".to_string(),
            "--spark".to_string(), "on".to_string(),
        ];
    }
    // H3-Image 原生超清生图：6 步 PDD + 专用图像 VAE，不走 INT8 图像栈。
    if p.id == IMAGE_HD_PROFILE_ID {
        return vec![
            "--checkpoint".to_string(), p.ckpt.clone(),
            "--image-vae".to_string(), "auto".to_string(),
            "--audio".to_string(), "none".to_string(),
            "--sampler".to_string(), "euler".to_string(),
            "--steps".to_string(), p.steps.to_string(),
            "--cfg".to_string(), fmt_float(p.cfg),
        ];
    }
    // 图像方案（Ideogram 4.6）：固定 INT8 图像栈与 12 步 Euler。
    if p.mode == "image" {
        return vec![
            "--checkpoint".to_string(),
            p.ckpt.clone(),
            "--quant".to_string(),
            "dit=int8".to_string(),
            "--quant".to_string(),
            "text=int8".to_string(),
            "--sampler".to_string(),
            "euler".to_string(),
            "--steps".to_string(),
            p.steps.to_string(),
            "--cfg".to_string(),
            fmt_float(p.cfg),
        ];
    }
    let mut args = vec![
        "--checkpoint".to_string(),
        p.ckpt.clone(),
        "--quant".to_string(),
        "dit=w4a8".to_string(),
        "--quant".to_string(),
        "vae-video-dec=int8".to_string(),
        "--lora".to_string(),
        p.lora
            .as_ref()
            .map(|l| format!("{l}:1.0:branch"))
            .unwrap_or_else(|| "none".to_string()),
        "--sampler".to_string(),
        p.sampler.clone(),
        "--shift".to_string(),
        format!("{}/{}", fmt_intish(p.shift[0]), fmt_intish(p.shift[1])),
    ];
    if !p.native && p.steps > 0 {
        args.push("--steps".to_string());
        args.push(p.steps.to_string());
    }
    args.push("--cfg".to_string());
    args.push(fmt_float(p.cfg));
    args.push("--spark".to_string());
    args.push("on".to_string());
    args
}

/// 采样计划固定、不允许按请求步数覆盖 knots 的方案（内置预设 / Viggle 编辑）。
pub fn is_fixed_plan(p: &Profile) -> bool {
    p.preset.is_some() || p.id == "viggle_edit"
}

/// 低显存适配启动参数（--vram-budget / --ram-budget / --spill-dir；仅启动时可设，不能走 HTTP options）。
pub fn resource_args(vram_budget: &str, ram_budget: &str, spill_dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    let vb = vram_budget.trim().to_lowercase();
    if ["3gb", "4gb", "6gb", "7gb", "8gb", "9gb", "12gb", "16gb", "24gb"].contains(&vb.as_str()) {
        out.push("--vram-budget".to_string());
        out.push(vb.clone());
        // 显存预算启用时配合分块 QKV 计算；≤12 GB 额外关闭预加载编解码器，为采样留出显存。
        out.push("--qkv-chunk".to_string());
        out.push("auto".to_string());
        if matches!(vb.as_str(), "3gb" | "4gb" | "6gb" | "7gb" | "8gb" | "9gb" | "12gb") {
            out.push("--preload-codecs".to_string());
            out.push("off".to_string());
        }
    }
    let rb = ram_budget.trim().to_lowercase();
    if ["4gb", "6gb", "8gb", "12gb", "16gb", "24gb", "32gb"].contains(&rb.as_str()) {
        out.push("--ram-budget".to_string());
        out.push(rb);
    }
    let sd = spill_dir.trim();
    if !sd.is_empty() {
        out.push("--spill-dir".to_string());
        out.push(sd.to_string());
    }
    out
}

/// 多显卡选择（tela `--device N`）；0 表示不传，沿用默认显卡。
pub fn device_args(device: u32) -> Vec<String> {
    if device > 0 {
        vec!["--device".to_string(), device.to_string()]
    } else {
        Vec::new()
    }
}

/// Mirrors tela pipeline.cpp build_default_knots(): sigma_i = s*t / (1 + (s-1)*t), t = 1 - i/N.
pub fn shifted_knots(steps: u32, shift_video: f64) -> String {
    let steps = steps.max(1);
    let mut vals: Vec<f64> = Vec::with_capacity(steps as usize + 1);
    for i in 0..steps {
        let t = 1.0 - (i as f64) / (steps as f64);
        vals.push((shift_video * t) / (1.0 + (shift_video - 1.0) * t));
    }
    vals.push(0.0);
    vals.iter()
        .map(|v| {
            let s = format!("{:.6}", v);
            let s = s.trim_end_matches('0').trim_end_matches('.');
            if s.is_empty() || s == "-0" {
                "0".to_string()
            } else {
                s.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Estimate total render time (seconds) for UI hints, anchored on measured benchmarks.
pub fn estimate_seconds(p: &Profile, steps: u32, is_ref: bool, has_video_ref: bool) -> f64 {
    let ratio = if p.steps > 0 {
        (steps as f64 / p.steps as f64).clamp(0.25, 4.0)
    } else {
        1.0
    };
    let mut dit = p.bench_dit_s * ratio;
    if is_ref && has_video_ref {
        dit *= 1.15;
    }
    let load_margin = 8.0;
    dit + p.bench_decode_s + load_margin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knots_match_python_reference() {
        let k = shifted_knots(8, 6.0);
        assert_eq!(k, "1,0.976744,0.947368,0.909091,0.857143,0.782609,0.666667,0.461538,0");
        let k = shifted_knots(6, 12.0);
        assert_eq!(k, "1,0.983607,0.96,0.923077,0.857143,0.705882,0");
    }

    #[test]
    fn profile_args_match_server_py() {
        let ps = make_profiles(18760);
        let p = ps.iter().find(|p| p.id == "i2v_lightx8").unwrap();
        let args = profile_args(p);
        assert_eq!(args[0], "--checkpoint");
        assert_eq!(args[1], "minimax-h3-fl2va-int4.safetensors");
        assert!(args.contains(&"minimax_h3_fl2v_turbo_8step_v1.0_comfyui_bf16.safetensors:1.0:branch".to_string()));
        assert!(args.windows(2).any(|w| w == ["--shift", "6/3"]));
        assert!(args.windows(2).any(|w| w == ["--steps", "8"]));
        assert!(args.windows(2).any(|w| w == ["--cfg", "1.0"]));
        assert!(args.windows(2).any(|w| w == ["--spark", "on"]));

        let pika = ps.iter().find(|p| p.id == "ref_pika6").unwrap();
        let args = profile_args(pika);
        assert!(args.windows(2).any(|w| w == ["--shift", "12/3"]));
        assert!(!args.contains(&"--steps".to_string()), "native profile must rely on builtin steps");

        let base = ps.iter().find(|p| p.id == "ref_base").unwrap();
        let args = profile_args(base);
        assert!(args.windows(2).any(|w| w == ["--lora", "none"]));
        assert!(args.windows(2).any(|w| w == ["--cfg", "4.5"]));
        assert!(args.windows(2).any(|w| w == ["--steps", "25"]));
    }

    #[test]
    fn zero_byte_model_files_are_missing() {
        let dir = std::env::temp_dir().join(format!("tela-studio-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ps = make_profiles(18760);
        let p = ps.iter().find(|p| p.id == "i2v_lightx8").unwrap();
        let files = profile_files(p);
        for f in &files {
            let path = dir.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"").unwrap();
        }
        let roots = vec![dir.clone()];
        assert_eq!(missing_files(&roots, p).len(), files.len());
        std::fs::write(dir.join(&files[0]), b"x").unwrap();
        assert_eq!(missing_files(&roots, p).len(), files.len() - 1);
        // A second (read-only fallback) root also satisfies lookups.
        let alt = dir.join("alt-root");
        let f1 = PathBuf::from(&files[1]);
        std::fs::create_dir_all(alt.join(f1.parent().unwrap())).unwrap();
        std::fs::write(alt.join(&f1), b"x").unwrap();
        let roots2 = vec![dir.clone(), alt];
        assert_eq!(missing_files(&roots2, p).len(), files.len() - 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ports_are_sequential() {
        let ps = make_profiles(18760);
        assert_eq!(ps.len(), 13);
        assert_eq!(ps[0].port, 18760);
        assert_eq!(ps[4].port, 18764);
        assert_eq!(ps[6].port, 18766);
        assert_eq!(ps[10].port, 18770);
        assert_eq!(ps[10].id, IMAGE_PROFILE_ID);
        assert_eq!(ps[11].id, "viggle_edit");
        assert_eq!(ps[12].id, IMAGE_HD_PROFILE_ID);
        assert_eq!(ps[12].port, 18772);
    }

    #[test]
    fn preset_profiles_delegate_to_builtin_presets() {
        let ps = make_profiles(18760);
        let af = ps.iter().find(|p| p.id == "anyflow_ref").unwrap();
        assert_eq!(af.preset.as_deref(), Some("anyflow2-ref2va"));
        assert_eq!(profile_args(af), vec!["--preset", "anyflow2-ref2va", "--checkpoint", af.ckpt.as_str()]);
        let files = profile_files(af);
        assert!(files.iter().any(|f| f.ends_with("Minimax-h3_Singularity_ref2va_Pruned_v1.3_int8.safetensors")));
        assert!(files.iter().any(|f| f.ends_with("anyflow2_h3_ref2va_33b_4step_bf16.safetensors")));

        let t2v = ps.iter().find(|p| p.id == "anyflow_t2v").unwrap();
        assert_eq!(t2v.mode, "t2v");
        assert_eq!(profile_args(t2v)[..2], ["--preset", "anyflow2-t2va"]);
        assert!(profile_files(t2v).iter().any(|f| f.ends_with("minimax_h3_fl2va_pruned_int8_convrot.safetensors")));

        let vg = ps.iter().find(|p| p.id == "viggle_swap").unwrap();
        assert_eq!(profile_args(vg)[..2], ["--preset", "viggle-remake"]);
        assert!(profile_files(vg).iter().any(|f| f.ends_with("viggle_remake_swap_pruned_int8_convrot.safetensors")));
    }

    #[test]
    fn image_profile_uses_int8_stack_without_common_video_files() {
        let ps = make_profiles(18760);
        let img = ps.iter().find(|p| p.id == IMAGE_PROFILE_ID).unwrap();
        assert_eq!(img.mode, "image");
        let args = profile_args(img);
        assert!(args.windows(2).any(|w| w == ["--quant", "dit=int8"]));
        assert!(args.windows(2).any(|w| w == ["--quant", "text=int8"]));
        assert!(args.windows(2).any(|w| w == ["--steps", "12"]));
        assert!(!args.contains(&"--quant".to_string()) || !args.contains(&"dit=w4a8".to_string()));
        let files = profile_files(img);
        assert_eq!(files.len(), 3);
        assert!(files.iter().all(|f| !f.contains("minimax_h3") && !f.contains("qwen3vl_32b")));
        assert!(files.iter().any(|f| f == "vae/flux2-vae.safetensors"));
    }

    #[test]
    fn viggle_edit_uses_edit_knots_and_forced_audio() {
        let ps = make_profiles(18760);
        let p = ps.iter().find(|p| p.id == "viggle_edit").unwrap();
        assert_eq!(p.mode, "ref");
        assert!(is_fixed_plan(p));
        let args = profile_args(p);
        assert!(args.windows(2).any(|w| w == ["--remake", "on"]));
        assert!(args.windows(2).any(|w| w == ["--knots", VIGGLE_EDIT_KNOTS]));
        assert!(args.windows(2).any(|w| w == ["--audio", "forced"]));
        assert!(args.windows(2).any(|w| w == ["--keyframe-until", "0.9"]));
        assert!(!args.contains(&"--preset".to_string()));
        assert!(profile_files(p).iter().any(|f| f.ends_with("viggle_remake_edit_pruned_int8_convrot.safetensors")));
    }

    #[test]
    fn h3_hd_image_uses_image_vae_and_ostris() {
        let ps = make_profiles(18760);
        let p = ps.iter().find(|p| p.id == IMAGE_HD_PROFILE_ID).unwrap();
        assert_eq!(p.mode, "image");
        let args = profile_args(p);
        assert!(args.windows(2).any(|w| w == ["--image-vae", "auto"]));
        assert!(args.windows(2).any(|w| w == ["--audio", "none"]));
        assert!(args.windows(2).any(|w| w == ["--steps", "6"]));
        assert!(!args.contains(&"--quant".to_string()));
        let files = profile_files(p);
        assert_eq!(files.len(), 3);
        assert!(files.iter().any(|f| f == "vae/ostris_h3_image_vae_fp16.safetensors"));
        assert!(files.iter().any(|f| f.ends_with("qwen3vl_32b_minimax_h3_int4.safetensors")));
    }

    #[test]
    fn resource_args_follow_low_vram_settings() {
        assert!(resource_args("", "", "").is_empty());
        assert!(resource_args("bogus", "huge", "  ").is_empty());
        assert_eq!(
            resource_args("6GB", "16gb", " D:/spill "),
            vec![
                "--vram-budget", "6gb", "--qkv-chunk", "auto", "--preload-codecs", "off",
                "--ram-budget", "16gb", "--spill-dir", "D:/spill"
            ]
        );
        assert_eq!(
            resource_args("12gb", "", ""),
            vec!["--vram-budget", "12gb", "--qkv-chunk", "auto", "--preload-codecs", "off"]
        );
        assert_eq!(
            resource_args("24gb", "", ""),
            vec!["--vram-budget", "24gb", "--qkv-chunk", "auto"]
        );
        assert_eq!(device_args(0), Vec::<String>::new());
        assert_eq!(device_args(2), vec!["--device", "2"]);
    }
}
