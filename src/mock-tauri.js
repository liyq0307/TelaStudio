// Browser-preview mock of the Tauri IPC bridge. Loaded only when the page is opened with ?mock=1.
// Not used inside the real Tauri app.

const STUDIO = '/mock-root';
const HOME = 'C:/Users/liyq';
const TELA_INSTALL = `${HOME}/AppData/Local/tela`;
const TELA_EXE = `${TELA_INSTALL}/bin/tela.exe`;
const MODELS_DIR = `${HOME}/.tela/models`;
const OUTPUTS_DIR = `${HOME}/tela-output`;
const CACHE_DIR = `${HOME}/.cache/tela`;
const LOGS_DIR = `${HOME}/AppData/Roaming/com.sfumato.telastudio/logs`;
const EXAMPLES_DIR = `${HOME}/AppData/Roaming/com.sfumato.telastudio/examples`;
const GPU_NAME = 'NVIDIA GeForce RTX 4090 D';
let __telaOk = !new URLSearchParams(location.search).has('notela');
let __telaExplicit = '';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const listeners = new Map();
const params = new URLSearchParams(location.search);
const SLOW_JOB_MS = params.has('slow') ? 24000 : 5200;

function emit(evt, payload) {
  (listeners.get(evt) || []).slice().forEach((cb) => {
    try {
      cb({ payload });
    } catch (e) {
      console.error('mock listener error', evt, e);
    }
  });
}

function health(ready, jobs = 0) {
  return {
    ok: true,
    ready,
    version: '0.5.18',
    gpu: GPU_NAME,
    vramFreeMb: ready ? 18432 : 0,
    vramTotalMb: ready ? 24564 : 0,
    jobsQueued: 0,
    jobsInProgress: jobs,
  };
}

const PROFILE_SEEDS = [
  ['i2v_lightx8', 'i2v', '快速均衡', '推荐', '8 步均衡方案，画质与速度最平衡', 'minimax-h3-fl2va-int4.safetensors', 'minimax_h3_fl2v_turbo_8step_v1.0_comfyui_bf16.safetensors', 'euler', [6, 3], 8, false, 1.0, 31.1, 4],
  ['i2v_turbo4', 'i2v', '极速', '最快', '4 步极速，耗时约为 8 步的一半，细节略柔', 'minimax-h3-fl2va-int4.safetensors', 'minimax_h3_fl2v_turbo_4step_v1.0_768p_comfyui_bf16.safetensors', 'euler', [6, 3], 4, false, 1.0, 15.5, 5],
  ['i2v_pika6', 'i2v', '人脸更稳', '口播友好', '6 步，人脸与口型更稳，适合自拍口播', 'minimax-h3-fl2va-int4.safetensors', 'pika_h3_flex_fl2va_v1_bf16.safetensors', 'lcm', [12, 3], 6, true, 1.0, 23.9, 5],
  ['i2v_base', 'i2v', '最高画质', '较慢', '最高画质模式，3 秒片段约 5 分钟，光影与细节最好', 'minimax-h3-fl2va-int4.safetensors', null, 'euler', [6, 3], 32, false, 4.5, 216.0, 1],
  ['ref_pika6', 'ref', '快速均衡', '推荐', '默认方案，动作、口型与人物一致性兼顾', 'minimax-h3-ref2va-int4.safetensors', 'pika_h3_flex_ref2va_v1_bf16.safetensors', 'lcm', [12, 3], 6, true, 1.0, 23.9, 5],
  ['ref_turbo4', 'ref', '极速', '最快', '4 步极速，出片最快，适合先看构图再上长步数', 'minimax-h3-ref2va-int4.safetensors', 'minimax_h3_ref2v_turbo_4step_v0.1_comfyui_bf16.safetensors', 'euler', [12, 3], 4, false, 1.0, 15.7, 5],
  ['ref_base', 'ref', '最高画质', '较慢', '最高画质模式，3 秒片段约 4 分钟，换脸保真最好', 'minimax-h3-ref2va-int4.safetensors', null, 'euler', [12, 3], 25, false, 4.5, 168.0, 1],
  ['anyflow_ref', 'ref', 'AnyFlow 2.0', '新方案', 'AnyFlow 2.0 四步加速，动作与人物更稳（需下载 Singularity 模型）', 'Minimax-h3_Singularity_ref2va_Pruned_v1.3_int8.safetensors', 'anyflow2_h3_ref2va_33b_4step_bf16.safetensors', 'euler', [12, 3], 4, true, 1.0, 18.0, 5],
  ['anyflow_t2v', 't2v', 'AnyFlow 2.0', '文生视频', '无需上传素材，输入文字直接生成带声音的视频（AnyFlow 2.0）', 'minimax_h3_fl2va_pruned_int8_convrot.safetensors', 'anyflow2_h3_t2va_33b_4step_bf16.safetensors', 'euler', [12, 3], 4, true, 1.0, 20.0, 5],
  ['viggle_swap', 'ref', '人物替换', 'Viggle', 'Viggle 重制：上传 1 段参考视频 + 至少 1 张人物图，把视频里的人替换成目标角色', 'viggle_remake_swap_pruned_int8_convrot.safetensors', null, 'euler', [12, 3], 6, true, 1.0, 45.0, 3],
  ['img_ideogram', 'image', 'Ideogram 4.6', '图像', 'Ideogram 4.6 文生图 / 参考改图（需下载图像模型）', 'ideogram_4.6_int8_convrot.safetensors', null, 'euler', [1, 1], 12, true, 1.0,2.2, 5],
  ['viggle_edit', 'ref', '视频编辑', 'Viggle', 'Viggle 重制：上传 1 段视频，用文字改画面（去物体 / 换场景 / 改动作），保留原声', 'viggle_remake_edit_pruned_int8_convrot.safetensors', null, 'euler', [12, 3], 6, true, 1.0, 45.0, 3],
  ['img_h3_hd', 'image', 'H3 超清', '16MP', 'H3 原生超清生图：6 步直出 4–16MP 大图（3000×4000 级），适合壁纸与印刷', 'minimax-h3-image-int4.safetensors', null, 'euler', [1, 1], 6, true, 1.0, 3.0, 5],
];

const mock = {
  active: null,
  settings: { telaExe: '', installDir: '', modelsDir: '', outputsDir: '', cacheDir: '', logsDir: '', examplesDir: '', vramBudget: '', ramBudget: '', spillDir: '', gpuDevice: 0, completionSound: true, conns: 16, portBase: 18760, accent: 'cyan', reduceMotion: false, backgroundFx: true },
  profiles: PROFILE_SEEDS.map((s, i) => ({
    id: s[0], mode: s[1], label: s[2], tag: s[3], note: s[4], ckpt: s[5], lora: s[6], sampler: s[7], shift: s[8], steps: s[9],
    native: s[10], cfg: s[11], port: 18760 + i, log: `serve-${s[0]}.log`, benchDitS: s[12], benchDecodeS: 10.0, speed: s[13],
    state: 'stopped', error: '', pid: null, missing: [], health: null, loadingSinceMs: null, logPath: `${LOGS_DIR}/serve-${s[0]}.log`,
  })),
  history: [],
  examples: [],
  models: null,
  jobCounter: 0,
  currentJob: null,
  refmods: [],
  download: null,
  downloadTimer: null,
  logs: {},
};

function seedHistory() {
  const rec = (o) => ({
    refMp: null, options: [], status: 'completed', progress: 100, error: null, width: 736, height: 1024, seconds: '3.04',
    tela: { wallMs: 68000, ditMs: 23800, encodeMs: 820, decodeMs: 9700, ioMs: 310, cacheHit: false },
    mediaRefs: [], mediaFirst: null, mediaLast: null, archived: true, thumbPath: null, ...o,
  });
  mock.history = [
    rec({
      id: 'ref_pika6__vid_demo01', realId: 'vid_demo01', profile: 'ref_pika6', profileLabel: '快速均衡', mode: 'ref',
      title: '角色换人 · 名画少女唱 crush', prompt: 'Replace the person in <Video 1> with the woman from <Picture 1>, keep <Video 1>\'s motion, camera movement and lighting unchanged. Preserve identity: same face shape, eyes and hairstyle; natural skin texture and cloth folds; cinematic color grade, subtle film grain, 35mm lens.',
      size: '736x1312', frames: 73, seed: 1489, audio: 'generate', cfg: 1.0, steps: 6, refMp: '0.92', elapsedS: 96, height: 1312,
      createdAt: '2026-12-16 19:42:10', createdMs: Date.now() - 3600_000, completedAt: '2026-12-16 19:43:46',
      outputPath: `${STUDIO}/examples/ref-01_crush_swap/crush_input_v1.mp4`, thumbPath: `${STUDIO}/examples/ref-01_crush_swap/preview__ref_pika6.jpg`,
      mediaRefs: [{ path: `${STUDIO}/examples/ref-01_crush_swap/dama_sheet_final.png`, kind: 'image' }, { path: `${STUDIO}/examples/ref-01_crush_swap/crush_input_v1.mp4`, kind: 'video' }],
      tela: { wallMs: 92100, ditMs: 82100, encodeMs: 800, decodeMs: 10100, ioMs: 300, cacheHit: false }, elapsedS: 96,
    }),
    rec({
      id: 'i2v_lightx8__vid_demo02', realId: 'vid_demo02', profile: 'i2v_lightx8', profileLabel: '快速均衡', mode: 'i2v',
      title: '东京霓虹无缝循环', prompt: 'A subtle breathing moment under rainy neon lights in Tokyo; she blinks slowly, hair moving in the humid breeze, handheld camera drifting gently, finally returning to the exact starting frame.',
      size: '736x1024', frames: 73, seed: 42, audio: 'generate', cfg: 1.0, steps: 8, elapsedS: 71,
      createdAt: '2026-12-16 18:20:04', createdMs: Date.now() - 8600_000, completedAt: '2026-12-16 18:21:15',
      outputPath: `${STUDIO}/examples/ref-02_night_car/night_car_input_v2.mp4`, thumbPath: `${STUDIO}/examples/i2v-04_tokyo_neon_loop/preview__i2v_pika6.jpg`,
      mediaFirst: `${STUDIO}/examples/i2v-04_tokyo_neon_loop/dama_4mp_tokyo_neon.png`,
    }),
    rec({
      id: 'i2v_pika6__vid_demo03', realId: 'vid_demo03', profile: 'i2v_pika6', profileLabel: '人脸更稳', mode: 'i2v',
      title: '米兰咖啡馆 · 咖啡杯轻抿', prompt: 'She slowly lifts the white porcelain espresso cup and takes a delicate sip, the ermine shifts on the marble table, warm golden afternoon light across the Milanese cafe, gentle handheld 35mm camera.',
      size: '736x1024', frames: 73, seed: 42, audio: 'generate', cfg: 1.0, steps: 6, elapsedS: 68,
      createdAt: '2026-12-16 17:05:33', createdMs: Date.now() - 13000_000, completedAt: '2026-12-16 17:06:41',
      outputPath: `${STUDIO}/examples/ref-03_two_videos_cafe/dama_espresso_input_v2.mp4`, thumbPath: `${STUDIO}/examples/i2v-01_milan_cafe/preview__i2v_pika6.jpg`,
      mediaFirst: `${STUDIO}/examples/i2v-01_milan_cafe/dama_4mp_milan_cafe.png`,
    }),
  ];
}
seedHistory();

function buildModels() {
  const req = [
    ['vae_video_int8', 'vae/minimax_h3_video_vae_int8_convrot.safetensors', 3009000000, ['ModelScope', 'hf-mirror', 'HuggingFace'], '视频解码器：把生成结果还原成视频画面，所有视频方案都要用'],
    ['vae_audio', 'vae/minimax_h3_audio_vae_fp32.safetensors', 610000000, ['ModelScope', 'hf-mirror', 'HuggingFace'], '音频解码器：负责生成视频里的声音与口型，所有视频方案都要用'],
    ['lora_pika_ref2va', 'loras/pika_h3_flex_ref2va_v1_bf16.safetensors', 1960000000, ['ModelScope', 'hf-mirror', 'HuggingFace'], '加速组件：用于「人物参考 · 快速均衡」方案，6 步出片，动作与口型兼顾'],
    ['lora_fl2v_turbo8', 'loras/minimax_h3_fl2v_turbo_8step_v1.0_comfyui_bf16.safetensors', 1960000000, ['ModelScope', 'hf-mirror', 'HuggingFace'], '加速组件：用于「图生视频 · 快速均衡」方案，8 步出片，画质与速度最平衡'],
    ['dit_ref2va_int4', 'diffusion_models/minimax-h3-ref2va-int4.safetensors', 11770000000, ['hf-mirror', 'HuggingFace'], '人物参考主模型：上传参考图 / 参考视频，锁定人物长相与动作来生成视频'],
    ['dit_fl2va_int4', 'diffusion_models/minimax-h3-fl2va-int4.safetensors', 11780000000, ['hf-mirror', 'HuggingFace'], '图生视频主模型：上传一张首帧图，生成带声音的动态视频'],
    ['text_qwen3vl_int4', 'text_encoders/qwen3vl_32b_minimax_h3_int4.safetensors', 14730000000, ['hf-mirror', 'HuggingFace'], '文字理解模型：读懂你写的画面描述与参考素材，所有视频方案都要用'],
    ['lora_ref2v_turbo4', 'loras/minimax_h3_ref2v_turbo_4step_v0.1_comfyui_bf16.safetensors', 1960000000, ['ModelScope', 'hf-mirror'], '加速组件：用于「人物参考 · 极速」方案，4 步出片，先看构图再上长步数'],
    ['lora_fl2v_turbo4', 'loras/minimax_h3_fl2v_turbo_4step_v1.0_768p_comfyui_bf16.safetensors', 1960000000, ['ModelScope', 'hf-mirror'], '加速组件：用于「图生视频 · 极速」方案，4 步出片，耗时约为 8 步的一半'],
    ['lora_pika_fl2va', 'loras/pika_h3_flex_fl2va_v1_bf16.safetensors', 1960000000, ['ModelScope', 'hf-mirror'], '加速组件：用于「图生视频 · 人脸更稳」方案，6 步出片，适合自拍口播'],
  ];
  const opt = [
    ['dit_singularity_int8', 'diffusion_models/Minimax-h3_Singularity_ref2va_Pruned_v1.3_int8.safetensors', 20967647456, ['hf-mirror', 'HuggingFace'], 'AnyFlow 2.0「人物参考」主模型：配合 AnyFlow 加速组件，4 步生成，动作与人物更稳'],
    ['dit_fl2va_int8', 'diffusion_models/minimax_h3_fl2va_pruned_int8_convrot.safetensors', 20970379616, ['hf-mirror', 'HuggingFace'], 'AnyFlow 2.0「文生视频」主模型：无需上传素材，输入文字直接生成带声音的视频'],
    ['lora_anyflow_ref2va', 'loras/anyflow2_h3_ref2va_33b_4step_bf16.safetensors', 2781163424, ['hf-mirror', 'HuggingFace'], 'AnyFlow 2.0 加速组件：配合 Singularity 主模型，用于「AnyFlow 2.0」人物参考方案'],
    ['lora_anyflow_t2va', 'loras/anyflow2_h3_t2va_33b_4step_bf16.safetensors', 2781163424, ['hf-mirror', 'HuggingFace'], 'AnyFlow 2.0 加速组件：配合文生视频主模型，用于「AnyFlow 2.0」文生视频方案'],
    ['dit_viggle_swap_int8', 'diffusion_models/viggle_remake_swap_pruned_int8_convrot.safetensors', 20970379616, ['hf-mirror', 'HuggingFace'], '「人物替换」主模型：上传 1 段参考视频 + 至少 1 张人物图，把视频里的人换成目标角色'],
    ['dit_ideogram_int8', 'diffusion_models/ideogram_4.6_int8_convrot.safetensors', 9000000000, ['HuggingFace'], '「图像」模式主模型（Ideogram 4.6）：文生图 / 参考改图，需与下面两个文件一起下载（受限仓库，需 HF_TOKEN）'],
    ['text_qwen3vl_8b_int8', 'text_encoders/qwen3vl_8b_int8_convrot.safetensors', 8800000000, ['HuggingFace'], '图像模式的文字理解模型：读懂画面描述，配合 Ideogram 4.6 使用（下载需 HF_TOKEN）'],
    ['vae_flux2', 'vae/flux2-vae.safetensors', 321000000, ['HuggingFace'], '图像解码器：把图像模式的结果还原成图片，配合 Ideogram 4.6 使用（下载需 HF_TOKEN）'],
    ['dit_viggle_edit_int8', 'diffusion_models/viggle_remake_edit_pruned_int8_convrot.safetensors', 20970379616, ['hf-mirror', 'HuggingFace'], '「视频编辑」主模型：上传 1 段视频，用文字改画面（去物体 / 换场景 / 改动作）'],
    ['dit_h3_image_int4', 'diffusion_models/minimax-h3-image-int4.safetensors', 12652300000, ['hf-mirror', 'HuggingFace'], '「H3 超清」主模型：6 步直出 4–16MP 超清大图，配合下面的图像 VAE 使用'],
    ['vae_image_ostris', 'vae/ostris_h3_image_vae_fp16.safetensors', 1110000000, ['hf-mirror', 'HuggingFace'], 'H3 超清图的专用图像解码器：4MP 以上自动启用，消除网格纹，配合 H3 超清主模型使用'],
  ];
  const mk = (a, optional) => {
    const dest = a[1];
    return {
      id: a[0], dest, name: dest.split('/').pop(), size: a[2], note: a[4] || '', actualSize: optional ? 0 : a[2],
      status: optional ? 'missing' : 'ready', optional, urls: [], mirrors: a[3], error: null, bytesDone: 0, progress: optional ? 0 : 100, conns: 0,
    };
  };
  const items = [...req.map((a) => mk(a, false)), ...opt.map((a) => mk(a, true))];
  const totalBytes = req.reduce((s, a) => s + a[2], 0);
  return { items, modelsDir: MODELS_DIR, totalBytes, presentBytes: totalBytes, missingCount: 0, active: false, activeSnapshot: { active: false, files: [], total: 0, done: 0, speedBps: 0, etaS: null, startedMs: 0, finishedMs: null } };
}
const imgProfile = mock.profiles.find((p) => p.id === 'img_ideogram');
if (imgProfile) imgProfile.missing = ['diffusion_models/ideogram_4.6_int8_convrot.safetensors', 'text_encoders/qwen3vl_8b_int8_convrot.safetensors', 'vae/flux2-vae.safetensors'];
const imgHdProfile = mock.profiles.find((p) => p.id === 'img_h3_hd');
if (imgHdProfile) imgHdProfile.missing = ['diffusion_models/minimax-h3-image-int4.safetensors', 'vae/ostris_h3_image_vae_fp16.safetensors'];
mock.models = buildModels();

function statusPayload() {
  const profiles = {};
  for (const p of mock.profiles) {
    const isActive = mock.active === p.id;
    profiles[p.id] = { ...p, state: isActive ? p.state : 'stopped', health: isActive ? p.health : null };
  }
  const activeP = mock.profiles.find((p) => p.id === mock.active);
  const activeReady = activeP && activeP.state === 'ready';
  return {
    telaInstallDir: TELA_INSTALL, telaPath: TELA_EXE, telaOk: __telaOk, ffmpegOk: __telaOk,
    modelsDir: MODELS_DIR, modelRoots: [MODELS_DIR], outputsDir: OUTPUTS_DIR, logsDir: LOGS_DIR, cacheDir: CACHE_DIR, examplesDir: EXAMPLES_DIR,
    active: mock.active, profiles, modes: { i2v: 'i2v_lightx8', ref: 'ref_pika6', t2v: 'anyflow_t2v' },
    gpu: { name: GPU_NAME, totalMb: 24564, freeMb: activeReady ? 18432 : 21120, driver: '566.36', nvidiaSmiOk: true },
    appVersion: '1.0.0', orphanCleanup: [],
  };
}

function settingsPayload() {
  const s = { ...mock.settings, telaExe: __telaOk && !__telaExplicit ? '' : (__telaExplicit || mock.settings.telaExe || '') };
  const logs = s.logsDir ? s.logsDir : LOGS_DIR;
  return {
    settings: { ...s },
    paths: {
      telaExe: TELA_EXE, installDir: TELA_INSTALL, runtimeBin: `${TELA_INSTALL}/bin`, models: MODELS_DIR, modelRoots: [MODELS_DIR],
      outputs: s.outputsDir || OUTPUTS_DIR, logs, cache: s.cacheDir || CACHE_DIR, examples: EXAMPLES_DIR,
      manifest: `${HOME}/AppData/Roaming/com.sfumato.telastudio/models.json`, ffmpeg: `${TELA_INSTALL}/bin/ffmpeg.exe`,
      telaExists: __telaOk, ffmpegExists: __telaOk, modelsExists: true, examplesExists: true, manifestExists: false,
    },
    candidates: __telaOk ? [TELA_EXE] : [],
    detectedTela: TELA_EXE,
    detectedTelaFound: __telaOk,
    defaultInstallDir: TELA_INSTALL,
    installHint: 'irm https://raw.githubusercontent.com/sfumato-ai/tela/main/install.ps1 | iex',
    telaCompat: params.has('nocuda')
      ? {
          ok: false, variant: '', gpuName: '', computeCap: '', driverCuda: '', driverVersion: '', forced: false,
          reason: '未检测到 NVIDIA 显卡或驱动（nvidia-smi 不可用）。tela 推理仅支持 NVIDIA RTX 30/40/50 系列，官方没有 CPU / 非 CUDA 版本。',
          supported: 'sm_86 / sm_89 / sm_120',
        }
      : {
          ok: true, variant: 'cu128', gpuName: GPU_NAME, computeCap: '8.9', driverCuda: '12.9', driverVersion: '566.36',
          forced: false, reason: '', supported: 'sm_86 / sm_89 / sm_120',
        },
  };
}

function localNow(d = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}
function firstWords(prompt) {
  const line = String(prompt || '').split('\n').map((s) => s.trim()).find(Boolean) || '未命名片段';
  return line.length > 28 ? line.slice(0, 28) + '…' : line;
}
function kindOf(p) {
  const ext = String(p).split('.').pop().toLowerCase();
  if (['mp4', 'mov', 'webm', 'mkv'].includes(ext)) return 'video';
  if (['wav', 'mp3', 'm4a', 'flac'].includes(ext)) return 'audio';
  return 'image';
}

function simulateJob(rec, prof) {
  const duration = SLOW_JOB_MS;
  const t0 = performance.now();
  let done = false;
  const tick = () => {
    if (rec.cancelled || done) return;
    const t = Math.min(1, (performance.now() - t0) / duration);
    if (t < 1) {
      rec.status = 'in_progress';
      rec.progress = Math.min(98, 2 + t * 96);
      rec.elapsedS = (t * duration) / 1000 * 1.55;
      emit('job://update', { ...rec });
      setTimeout(tick, 200);
    } else {
      done = true;
      const elapsedS = (duration / 1000) * 1.55 + 3.8;
      rec.status = 'completed';
      rec.progress = 100;
      rec.elapsedS = Math.round(elapsedS * 10) / 10;
      const [w, h] = String(rec.size || '736x1024').split('x').map(Number);
      rec.width = w || 736;
      rec.height = h || 1024;
      rec.seconds = (rec.frames / 24).toFixed(2);
      rec.tela = { wallMs: Math.round(rec.elapsedS * 1000), ditMs: Math.round(rec.elapsedS * 1000 * 0.62), encodeMs: 820, decodeMs: Math.round(rec.elapsedS * 1000 * 0.14), ioMs: 310, cacheHit: false };
      emit('job://update', { ...rec });
      setTimeout(() => {
        if (rec.cancelled) return;
        const mp4 = rec.mode === 'ref'
          ? `${STUDIO}/examples/ref-01_crush_swap/crush_input_v1.mp4`
          : `${STUDIO}/examples/ref-03_two_videos_cafe/dama_espresso_input_v2.mp4`;
        const thumb = rec.mode === 'ref'
          ? `${STUDIO}/examples/ref-01_crush_swap/preview__ref_pika6.jpg`
          : `${STUDIO}/examples/i2v-01_milan_cafe/preview__i2v_pika6.jpg`;
        rec.outputPath = mp4;
        rec.thumbPath = thumb;
        rec.archived = true;
        rec.completedAt = localNow();
        rec.error = null;
        mock.history = [rec, ...mock.history.filter((h) => h.id !== rec.id)].slice(0, 100);
        emit('job://update', { ...rec });
        emit('studio://status', {});
      }, 650);
    }
  };
  setTimeout(tick, 100);
}

async function submitVideo(req) {
  const prof = mock.profiles.find((p) => p.id === req.profileId);
  if (!prof) throw new Error('未知加速方案 ' + req.profileId);
  if (!req.prompt || !req.prompt.trim()) throw new Error('请填写提示词');
  if (req.mode === 'i2v' && !req.firstFrame) throw new Error('图生视频需要提供首帧图片');
  if (req.mode === 'ref' && (!req.refs || !req.refs.length)) throw new Error('参考生视频至少需要 1 个参考素材');
  // Only one backend lives at a time.
  for (const p of mock.profiles) {
    if (p.id !== prof.id) { p.state = 'stopped'; p.health = null; p.pid = null; }
  }
  mock.active = prof.id;
  prof.state = 'loading';
  prof.loadingSinceMs = Date.now();
  prof.pid = 23456;
  emit('submit://stage', { phase: 'backend', profileId: prof.id, label: prof.label, mode: req.mode });
  emit('studio://status', {});
  await sleep(900);
  prof.state = 'ready';
  prof.loadingSinceMs = null;
  prof.health = health(true, 1);
  emit('submit://stage', { phase: 'uploading', profileId: prof.id, label: prof.label, mode: req.mode });
  emit('studio://status', {});
  await sleep(550);
  mock.jobCounter += 1;
  const realId = `vid_mock_${mock.jobCounter}`;
  const now = new Date();
  const rec = {
    id: `${prof.id}__${realId}`, realId, profile: prof.id, profileLabel: prof.label, mode: req.mode,
    title: req.title || firstWords(req.prompt), prompt: req.prompt, size: req.size, frames: req.frames, seed: req.seed, audio: req.audio,
    cfg: req.cfg, steps: req.steps || prof.steps, refMp: req.refMp || null, options: [],
    status: 'queued', progress: 0, elapsedS: 0, error: null, createdAt: localNow(now), createdMs: now.getTime(), completedAt: null,
    width: null, height: null, seconds: null, tela: null, outputPath: null, thumbPath: null,
    mediaFirst: req.firstFrame || null, mediaLast: req.lastFrame || null, mediaRefs: req.refs || [], archived: false, cancelled: false,
  };
  mock.currentJob = rec;
  simulateJob(rec, prof);
  const { cancelled, ...clean } = rec;
  return clean;
}

async function startDownload(ids) {
  if (mock.download?.active) throw new Error('已有下载任务正在运行');
  const selected = mock.models.items.filter((i) => ids.includes(i.id));
  if (!selected.length) throw new Error('未匹配到任何模型条目');
  const files = selected.map((i) => ({ id: i.id, name: i.name, dest: i.dest, total: i.size, done: 0, status: 'queued', error: null, mirror: i.mirrors[0] || 'ModelScope', partsDone: 0, partsTotal: 12 }));
  const total = files.reduce((s, f) => s + f.total, 0);
  const snap = { active: true, files, total, done: 0, speedBps: 0, etaS: null, startedMs: Date.now(), finishedMs: null };
  mock.download = snap;
  emit('download://progress', JSON.parse(JSON.stringify(snap)));
  let cancelled = false;
  mock.cancelDownload = () => { cancelled = true; };
  const run = async () => {
    for (let i = 0; i < files.length; i++) {
      if (cancelled) break;
      const f = files[i];
      f.status = 'downloading';
      const dur = 1800 + (i % 2) * 700;
      const t0 = performance.now();
      await new Promise((resolve) => {
        const tick = () => {
          if (cancelled) return resolve();
          const t = Math.min(1, (performance.now() - t0) / dur);
          f.done = Math.floor(f.total * t);
          f.partsDone = Math.floor(t * f.partsTotal);
          snap.done = files.reduce((s, x) => s + x.done, 0);
          snap.speedBps = 24_000_000 + Math.random() * 5_000_000;
          snap.etaS = Math.max(1, ((snap.total - snap.done) / snap.speedBps));
          emit('download://progress', JSON.parse(JSON.stringify(snap)));
          if (t < 1) setTimeout(tick, 220);
          else resolve();
        };
        tick();
      });
      if (cancelled) break;
      f.status = 'verifying';
      emit('download://progress', JSON.parse(JSON.stringify(snap)));
      await sleep(320);
      f.status = 'done';
      f.done = f.total;
      f.partsDone = f.partsTotal;
      const item = mock.models.items.find((x) => x.id === f.id);
      if (item) {
        item.status = 'ready';
        item.actualSize = item.size;
        item.bytesDone = 0;
        item.progress = 100;
      }
      emit('download://progress', JSON.parse(JSON.stringify(snap)));
    }
    if (cancelled) {
      files.forEach((f) => {
        if (f.status !== 'done') { f.status = 'cancelled'; f.error = '已取消'; }
      });
    }
    snap.active = false;
    snap.speedBps = 0;
    snap.etaS = null;
    snap.finishedMs = Date.now();
    emit('download://progress', JSON.parse(JSON.stringify(snap)));
  };
  run();
  return JSON.parse(JSON.stringify(snap));
}

function mockLog(profileId) {
  const p = mock.profiles.find((x) => x.id === profileId);
  const label = p ? p.label : profileId;
  return `===== 2026-12-16 19:41:02 start: ${TELA_EXE} serve --listen 127.0.0.1:${p?.port || 18760} --work-dir ${CACHE_DIR} --max-body-mb 512\n` +
`sfumato tela 0.5.18 (abi v5)\n` +
`CUDA device 0: NVIDIA GeForce RTX 4090 D (sm_89, 24564 MiB)\n` +
`serve profile: ${label} (${profileId})\n` +
`[load] checkpoint=minimax-h3-fl2va-int4.safetensors quant dit=w4a8 vae-video-dec=int8 spark=on lora=minimax_h3_fl2v_turbo_8step_v1.0_comfyui_bf16.safetensors:1.0:branch\n` +
`[load] text encoder qwen3vl_32b_minimax_h3_int4.safetensors (w4a8) ... 14.73 GB\n` +
`[load] video vae minimax_h3_video_vae_int8_convrot.safetensors ... 2.81 GB\n` +
`[load] audio vae minimax_h3_audio_vae_fp32.safetensors ... 0.61 GB\n` +
`[ready] weights loaded in 53.4s, VRAM 13.8 / 25.8 GB\n` +
`tela serve listening on http://127.0.0.1:${p?.port || 18760}\n` +
`[job vid_mock_1] queued: size=736x1024 frames=73 seed=-1 audio=generate sampler=euler steps=8 cfg=1.0\n` +
`[job vid_mock_1] in_progress: encode prompt ... done (1.8s)\n` +
`[job vid_mock_1] in_progress: sampling 4/8 steps\n` +
`[job vid_mock_1] in_progress: sampling 8/8 steps · dit 31.1s\n` +
`[job vid_mock_1] decode video 73f + audio 32kHz ... done (9.7s)\n` +
`[job vid_mock_1] completed: output=outputs/vid_mock_1.mp4 wall=43.8s\n`;
}

async function invoke(cmd, args = {}) {
  switch (cmd) {
    case 'get_settings':
      return settingsPayload();
    case 'update_settings': {
      mock.settings = { ...mock.settings, ...(args.settings || {}) };
      return settingsPayload();
    }
    case 'pick_directory': {
      const t = String(args.title || '');
      if (t.includes('模型')) return 'D:/tela-models';
      if (t.includes('输出')) return 'D:/tela-output';
      if (t.includes('缓存')) return 'D:/tela-cache';
      if (t.includes('日志')) return 'D:/tela-logs';
      if (t.includes('示例')) return 'D:/tela-examples';
      if (t.includes('安装')) return 'D:/tela-install';
      return 'D:/tela-data';
    }
    case 'pick_tela_exe':
      return 'D:/tela/bin/tela.exe';
    case 'pick_media':
      if (args.kind === 'refs') return [
        { path: `${STUDIO}/examples/ref-01_crush_swap/crush_input_v1.mp4`, name: 'crush_input_v1.mp4', kind: 'video' },
        { path: `${STUDIO}/examples/i2v-02_cara_whisper/cara-face.png`, name: 'cara-face.png', kind: 'image' },
      ];
      if (args.kind === 'video') return [{ path: `${STUDIO}/examples/ref-01_crush_swap/crush_input_v1.mp4`, name: 'crush_input_v1.mp4', kind: 'video' }];
      if (args.kind === 'image') return [{ path: `${STUDIO}/examples/i2v-02_cara_whisper/cara-face.png`, name: 'cara-face.png', kind: 'image' }];
      return [];
    case 'allow_paths':
      return (args.paths || []).filter(Boolean).map((p) => ({ path: p, name: String(p).split(/[\\/]/).pop(), kind: kindOf(p) }));
    case 'list_gpus':
      return [
        { index: 0, name: 'NVIDIA GeForce RTX 4090 D', totalMb: 24564, driver: '566.36' },
        { index: 1, name: 'NVIDIA GeForce RTX 4070 Ti', totalMb: 12282, driver: '566.36' },
      ];
    case 'get_status':
      return statusPayload();
    case 'switch_profile': {
      const prof = mock.profiles.find((p) => p.id === args.profileId);
      if (!prof) throw new Error('未知加速方案');
      for (const p of mock.profiles) { if (p !== prof) { p.state = 'stopped'; p.health = null; p.pid = null; } }
      mock.active = prof.id;
      prof.state = 'loading';
      prof.loadingSinceMs = Date.now();
      prof.pid = 23456;
      emit('studio://status', {});
      setTimeout(() => {
        prof.state = 'ready';
        prof.loadingSinceMs = null;
        prof.health = health(true, 0);
        emit('studio://status', {});
      }, 1400);
      return null;
    }
    case 'stop_backends':
      for (const p of mock.profiles) { p.state = 'stopped'; p.health = null; p.pid = null; p.loadingSinceMs = null; }
      mock.active = null;
      emit('studio://status', {});
      return null;
    case 'submit_video':
      return submitVideo(args.request || {});
    case 'get_job': {
      const rec = mock.history.find((h) => h.id === args.id);
      return rec || null;
    }
    case 'list_active_jobs':
      return mock.currentJob && ['queued', 'in_progress'].includes(mock.currentJob.status) ? [{ ...mock.currentJob }] : [];
    case 'cancel_job': {
      const rec = mock.currentJob;
      if (!rec) throw new Error('任务不存在或已结束');
      rec.cancelled = true;
      rec.status = 'failed';
      rec.error = '已取消';
      rec.completedAt = localNow();
      mock.history = [rec, ...mock.history.filter((h) => h.id !== rec.id)];
      const prof = mock.profiles.find((p) => p.id === rec.profile);
      if (prof) { prof.state = 'stopped'; prof.health = null; }
      mock.active = null;
      emit('job://update', { ...rec });
      emit('studio://status', {});
      return null;
    }
    case 'list_history':
      return mock.history.map((h) => ({ ...h }));
    case 'remove_history': {
      mock.history = mock.history.filter((h) => h.id !== args.id);
      return null;
    }
    case 'reveal_path':
      return null;
    case 'export_video':
      return null;
    case 'get_examples':
      if (!mock.examples.length) {
        const d = await (await fetch('/__api/examples')).json();
        mock.examples = d.examples || [];
      }
      return mock.examples;
    case 'list_models':
      if (mock.download?.active) mock.models.activeSnapshot = JSON.parse(JSON.stringify(mock.download));
      return JSON.parse(JSON.stringify(mock.models));
    case 'start_download':
      return startDownload(args.ids || []);
    case 'cancel_download':
      if (mock.cancelDownload) mock.cancelDownload();
      return null;
    case 'get_download_state':
      return mock.download ? JSON.parse(JSON.stringify(mock.download)) : { active: false, files: [], total: 0, done: 0, speedBps: 0, etaS: null, startedMs: 0, finishedMs: null };
    case 'get_log_tail':
      return mockLog(args.profileId || 'i2v_lightx8');
    case 'run_doctor':
      return {
        abi_version: 5, ok: true, version: '0.5.18',
        build: { cuda_toolkit: '13.4', l2_hints: true },
        cache: { dir: CACHE_DIR, writable: true, free_bytes: 980000000000, keys: [] },
        gpu: { ok: true, name: GPU_NAME, cc: 89, support: 'supported', vram_free_mb: 21120, vram_total_mb: 24564, driver_version: 566, runtime_version: 12080, device: 0 },
        host: { ram_total_mb: 65536, ram_avail_mb: 42100 },
        media: { ffmpeg: true, ffprobe: true, version: 'ffmpeg version 7.1-full_build-www.gyan.dev' },
        models: { dir: MODELS_DIR, checkpoints: ['minimax-h3-fl2va-int4.safetensors', 'minimax-h3-ref2va-int4.safetensors'], loras: ['pika_h3_flex_ref2va_v1_bf16.safetensors'], text_encoders: ['qwen3vl_32b_minimax_h3_int4.safetensors'], vaes: ['minimax_h3_video_vae_int8_convrot.safetensors'], missing_components: [], roots: [{ exists: true, path: MODELS_DIR, source: 'tela' }], free_bytes: 3147791884288, write_dir: MODELS_DIR },
      };
    case 'install_tela': {
      if (mock.installBusy) throw new Error('已有 tela 下载任务正在进行');
      mock.installBusy = true;
      try {
        const variant = 'cu128';
        const total = 180_000_000;
        const sleep2 = (ms) => new Promise((r) => setTimeout(r, ms));
        emit('tela-install://progress', { phase: 'downloading', pct: 0, done: 0, total, variant, text: '正在连接下载服务器…' });
        for (let i = 1; i <= 12; i++) {
          await sleep2(160);
          const done = Math.round((total * i) / 12);
          emit('tela-install://progress', {
            phase: 'downloading', pct: (i / 12) * 100, done, total, variant,
            text: `${(done / 1048576).toFixed(1)} MB / ${(total / 1048576).toFixed(1)} MB · 24.5 MB/s`,
          });
        }
        emit('tela-install://progress', { phase: 'extracting', pct: 100, variant, text: `正在解压安装包到 ${TELA_INSTALL} …` });
        await sleep2(600);
        const chosenDir = (args.installDir || '').trim();
        const targetDir = chosenDir || TELA_INSTALL;
        const exePath = `${targetDir}/bin/tela.exe`;
        __telaOk = true;
        __telaExplicit = chosenDir ? exePath : '';
        mock.settings.installDir = chosenDir;
        mock.settings.telaExe = __telaExplicit;
        emit('studio://status', {});
        return { ok: true, variant, exePath, installDir: targetDir, bytes: total };
      } finally {
        mock.installBusy = false;
      }
    }
    case 'list_refmods':
      return (mock.refmods || []).slice();
    case 'bake_refmod': {
      let name = String(args.name || 'refmod');
      let i = 1;
      while ((mock.refmods || []).some((r) => r.name === name)) { i += 1; name = `${args.name}_${i}`; }
      await sleep(700);
      const item = { name, path: `${MODELS_DIR}/refmods/${name}.safetensors`, size: 12_345_678 };
      mock.refmods = [...(mock.refmods || []), item];
      return { name, path: item.path, size: item.size };
    }
    case 'upscale_video': {
      await sleep(900);
      const base = String(args.inputPath || 'clip.mp4').split(/[\\/]/).pop().replace(/\.mp4$/i, '');
      const nm = `${base}_upscaled_${args.engine || 'relayvsr'}_2x.mp4`;
      return { outputPath: `${OUTPUTS_DIR}/${nm}`, name: nm, size: 4_242_424, engine: args.engine || 'relayvsr' };
    }
    case 'generate_image': {
      const r = args.request || {};
      if (!r.prompt || !String(r.prompt).trim()) throw new Error('请先填写画面描述');
      await sleep(1200);
      const n = Math.max(1, Math.min(4, Number(r.n) || 1));
      const previews = [
        `${STUDIO}/examples/i2v-01_milan_cafe/preview__i2v_pika6.jpg`,
        `${STUDIO}/examples/i2v-02_cara_whisper/preview__i2v_pika6.jpg`,
        `${STUDIO}/examples/i2v-04_tokyo_neon_loop/preview__i2v_pika6.jpg`,
        `${STUDIO}/examples/ref-01_crush_swap/preview__ref_pika6.jpg`,
      ];
      const stamp = new Date().toISOString().replace(/[-:T]/g, '').slice(0, 13);
      const isEdit = Array.isArray(r.refs) && r.refs.length > 0;
      const items = Array.from({ length: n }, (_, i) => ({
        path: previews[i % previews.length],
        name: n > 1 ? `img_${stamp}_${i + 1}.png` : `img_${stamp}.png`,
        size: 1_800_000 + i * 120_000,
      }));
      return {
        items,
        model: 'ideogram_4.6_int8_convrot.safetensors',
        outputSize: isEdit && r.snapback ? '1024x1024' : r.size || '1024x1024',
        elapsedMs: 2300 + n * 900,
        mode: isEdit ? 'edit' : 'generate',
      };
    }
    case 'list_quant_sources': {
      const cps = mock.models.items
        .filter((i) => i.dest.startsWith('diffusion_models/') && i.status === 'ready')
        .map((i) => ({ name: i.name, path: `${MODELS_DIR}/${i.dest}`, size: i.size }));
      const loras = mock.models.items
        .filter((i) => i.dest.startsWith('loras/') && i.status === 'ready')
        .map((i) => ({ name: i.name, path: `${MODELS_DIR}/${i.dest}`, size: i.size }));
      return { checkpoints: cps, loras };
    }
    case 'quantize_model': {
      if (mock.quantBusy) throw new Error('已有量化任务正在进行，请等待完成');
      if (!args.input) throw new Error('请选择要量化的源模型');
      mock.quantBusy = true;
      await sleep(1800);
      mock.quantBusy = false;
      const fmt = args.format === 'nvfp4' ? 'nvfp4' : 'int4';
      const base = String(args.input).replace(/\.safetensors$/i, '');
      const name = String(args.outName || `${base}-${fmt}.safetensors`).trim() || `${base}-${fmt}.safetensors`;
      const finalName = name.toLowerCase().endsWith('.safetensors') ? name : `${name}.safetensors`;
      return {
        outputPath: `${MODELS_DIR}/diffusion_models/${finalName}`,
        name: finalName,
        size: 11_800_000_000,
        format: fmt,
      };
    }
    default:
      throw new Error('mock invoke: unknown command ' + cmd);
  }
}

function convertFileSrc(path) {
  if (!path) return '';
  const norm = String(path).replace(/\\/g, '/');
  // Anything under an `examples/` folder is served by the preview server from its studio root.
  const ex = norm.toLowerCase().indexOf('/examples/');
  if (ex >= 0) {
    return '/__studio/examples/' + norm.slice(ex + '/examples/'.length).split('/').map(encodeURIComponent).join('/');
  }
  const root = STUDIO.replace(/\\/g, '/');
  if (norm.toLowerCase().startsWith(root.toLowerCase() + '/')) {
    return '/__studio/' + norm.slice(root.length + 1).split('/').map(encodeURIComponent).join('/');
  }
  return norm;
}

window.__TAURI__ = {
  core: { invoke, convertFileSrc },
  event: {
    listen: (evt, cb) => {
      if (!listeners.has(evt)) listeners.set(evt, []);
      listeners.get(evt).push(cb);
      return Promise.resolve(() => {
        const arr = listeners.get(evt) || [];
        const i = arr.indexOf(cb);
        if (i >= 0) arr.splice(i, 1);
      });
    },
  },
  __mock: { mock, emit },
};
