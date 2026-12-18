import { hydrateIcons } from './icons.js';

/* ==========================================================================
   Bridge
   ========================================================================== */
async function ensureRuntime() {
  if (!window.__TAURI__ || !window.__TAURI__.core) {
    const qs = new URLSearchParams(location.search);
    if (qs.has('mock')) {
      await import('./mock-tauri.js');
    }
  }
}
await ensureRuntime();

const HAS_TAURI = !!(window.__TAURI__ && window.__TAURI__.core);
const bridge = HAS_TAURI
  ? {
      invoke: (cmd, args) => window.__TAURI__.core.invoke(cmd, args || {}),
      listen: (evt, cb) => {
        try {
          const p = window.__TAURI__.event.listen(evt, (e) => cb(e.payload));
          if (p && p.catch) p.catch(() => {});
          return p;
        } catch (_) {
          return Promise.resolve(() => {});
        }
      },
      asset: (p) => (p ? window.__TAURI__.core.convertFileSrc(p) : ''),
    }
  : {
      invoke: async () => {
        throw new Error('Tauri 运行时不可用（浏览器预览请在地址后加 ?mock=1）');
      },
      listen: async () => () => {},
      asset: (p) => p || '',
    };

/* ==========================================================================
   Helpers
   ========================================================================== */
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => Array.from(r.querySelectorAll(s));
const esc = (s) =>
  String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const basename = (p) => String(p || '').split(/[\\/]/).pop() || '';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function cleanErr(e) {
  if (e == null) return '未知错误';
  if (typeof e === 'string') return e;
  if (e.message) return e.message;
  try {
    return JSON.stringify(e);
  } catch (_) {
    return String(e);
  }
}
function fmtBytes(n) {
  n = Number(n) || 0;
  if (n <= 0) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  let v = n;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 100 || i === 0 ? v.toFixed(0) : v.toFixed(1)} ${u[i]}`;
}
const fmtSpeed = (bps) => `${fmtBytes(bps || 0)}/s`;

/* 完成提示音：WebAudio 合成，无需音频文件；首次点击生成时预热 AudioContext，避免自动播放限制 */
let chimeCtx = null;
function primeAudio() {
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    if (!chimeCtx) chimeCtx = new Ctx();
    if (chimeCtx.state === 'suspended') chimeCtx.resume();
  } catch (_) {}
}
function playChime(ok = true) {
  const s = ui.settingsPayload?.settings;
  if (s && s.completionSound === false) return;
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    if (!chimeCtx) chimeCtx = new Ctx();
    if (chimeCtx.state === 'suspended') chimeCtx.resume();
    const t0 = chimeCtx.currentTime + 0.02;
    const notes = ok
      ? [[659.25, 0, 0.42], [880, 0.13, 0.42], [1046.5, 0.26, 0.5]]
      : [[392, 0, 0.24], [261.63, 0.16, 0.32]];
    notes.forEach(([freq, dt, len]) => {
      const osc = chimeCtx.createOscillator();
      const gain = chimeCtx.createGain();
      osc.type = ok ? 'sine' : 'triangle';
      osc.frequency.value = freq;
      gain.gain.setValueAtTime(0.0001, t0 + dt);
      gain.gain.exponentialRampToValueAtTime(ok ? 0.15 : 0.11, t0 + dt + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, t0 + dt + len);
      osc.connect(gain).connect(chimeCtx.destination);
      osc.start(t0 + dt);
      osc.stop(t0 + dt + len + 0.04);
    });
  } catch (_) {}
}
const fmtGB = (mb) => `${((Number(mb) || 0) / 1024).toFixed(1)}G`;
function fmtDur(s) {
  s = Number(s);
  if (!isFinite(s) || s < 0) return '--';
  if (s < 60) return `${Math.round(s)}s`;
  const m = Math.floor(s / 60);
  const sec = Math.round(s % 60);
  return `${m}m ${sec}s`;
}
function fmtElapsed(s) {
  s = Math.max(0, Number(s) || 0);
  if (s < 60) return `${s.toFixed(1)}s`;
  const m = Math.floor(s / 60);
  return `${m}m ${Math.floor(s % 60).toString().padStart(2, '0')}s`;
}
function shortTime(iso) {
  if (!iso) return '';
  const m = String(iso).match(/(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2})/);
  if (!m) return String(iso);
  return `${m[2]}-${m[3]} ${m[4]}:${m[5]}`;
}
function kindFromExt(p) {
  const ext = String(p || '').split('.').pop().toLowerCase();
  if (['mp4', 'mov', 'webm', 'mkv', 'm4v', 'avi'].includes(ext)) return 'video';
  if (['wav', 'mp3', 'm4a', 'flac', 'ogg', 'aac'].includes(ext)) return 'audio';
  return 'image';
}
function mediaItem(pick) {
  const kind = pick.kind || kindFromExt(pick.path);
  return { path: pick.path, name: pick.name || basename(pick.path), kind, url: bridge.asset(pick.path) };
}

/* ==========================================================================
   Constants
   ========================================================================== */
const MODE_META = {
  i2v: {
    label: '图生视频',
    short: '图生视频',
    hint: '描述动作、镜头与氛围',
    model: 'minimax-h3-fl2va-int4',
  },
  ref: {
    label: '参考生视频',
    short: '参考生视频',
    hint: '用 <Picture 1> / <Video 1> 指代素材',
    model: 'minimax-h3-ref2va-int4',
  },
  t2v: {
    label: '文生视频',
    short: '文生视频',
    hint: '无需素材 · 直接描述画面与声音',
    model: 'minimax_h3_fl2va_pruned_int8_convrot.safetensors',
  },
  image: {
    label: '图像',
    short: '图像生成',
    hint: '描述画面内容、风格与文字',
    model: 'ideogram_4.6_int8_convrot.safetensors',
  },
};
const SIZES = [
  { key: '736x1312', ratio: '9:16', label: '竖屏', w: 18, h: 32 },
  { key: '736x1024', ratio: '3:4', label: '竖屏', w: 22, h: 29 },
  { key: '1024x736', ratio: '4:3', label: '横屏', w: 29, h: 22 },
  { key: '1312x736', ratio: '16:9', label: '横屏', w: 32, h: 18 },
  { key: '960x960', ratio: '1:1', label: '方形', w: 24, h: 24 },
  { key: '576x1024', ratio: '9:16', label: '小竖屏', w: 16, h: 28 },
];
const FRAMES = [
  { frames: 73, label: '3.04s' },
  { frames: 107, label: '4.46s' },
  { frames: 124, label: '5.17s' },
  { frames: 141, label: '5.9s' },
  { frames: 192, label: '8.0s' },
];
const STEP_CHOICES = [4, 6, 8, 12, 16, 25, 32];
const SAMPLE_PROMPTS = {
  i2v: `She slowly turns her head toward the camera with a calm, confident expression. Hair drifts in a light breeze, warm golden-hour rim light along her cheek, shallow depth of field, gentle handheld camera breathing, cinematic 35mm look, natural skin texture.`,
  ref: `Replace the person in <Video 1> with the woman from <Picture 1>, keep <Video 1>'s motion, camera movement and lighting unchanged. Preserve identity: same face shape, eyes and hairstyle; natural skin texture and cloth folds; cinematic color grade, subtle film grain, 35mm lens.`,
};
const SIX_TEMPLATES = {
  subject_definitions: 'subject_definitions:\n<Subject 1> is ... from <Picture 1>.\n\n',
  summary: 'summary:\n[reference generation] ...\n\n',
  retention_analysis: 'retention_analysis:\n<Subject 1> (throughout [Shot 1]): fully_preserved - ...\n\n',
  detailed_description: 'detailed_description:\n[Shot 1] ...\n\n',
  overall_soundscape: 'overall_soundscape:\n...\n\n',
  non_diegetic_music: 'non_diegetic_music:\nN/A\n\n',
};
const PAGE_META = {
  studio: { title: '创作台', sub: 'MiniMax-H3 · 本地图生视频 / 参考生视频工作台' },
  examples: { title: '示例库', sub: '内置 14 个示例（9 原版 + 5 扩展）· 也可在「运行中心 → 示例目录」替换为自定义目录' },
  models: { title: '模型库', sub: '模型下载与管理 · 多源自动切换 · 断点续传' },
  runtime: { title: '运行中心', sub: '本地引擎与路径、加速方案服务、环境诊断' },
  logs: { title: '日志', sub: '各加速方案的运行日志 · 实时跟随' },
  settings: { title: '设置', sub: '界面与运行偏好（引擎环境请前往「运行中心」）' },
};
const RING_CIRC = 2 * Math.PI * 86;

/* ==========================================================================
   State
   ========================================================================== */
const ui = {
  page: 'studio',
  mode: 'i2v',
  status: null,
  settingsPayload: null,
  examples: [],
  exampleFilter: 'all',
  profileByMode: { i2v: null, ref: null, t2v: null, image: null },
  modeParams: { i2v: { steps: null, cfg: null }, ref: { steps: null, cfg: null }, t2v: { steps: null, cfg: null }, image: { steps: null, cfg: null } },
  images: { profile: 'img_ideogram', refs: [], size: '1024x1024', count: 1, steps: 12, seed: -1, snapback: 'on', busy: false, results: [], meta: null },
  quant: { sources: null, busy: false },
  params: { size: '736x1024', frames: 73, seed: -1, audio: 'generate', refMp: '', windowFrames: 0, windowOverlap: 0, extendPath: '', extendName: '' },
  refmods: [],
  selectedRefmods: [],
  gpus: [],
  modelFocus: null,
  refPop: { open: false, items: [], index: 0, start: 0, end: 0 },
  media: { first: null, last: null, refs: [] },
  loadedExample: null,
  history: [],
  job: {
    phase: 'idle',
    rec: null,
    stage: null,
    submitProfileId: null,
    submitLabel: null,
    error: null,
    startedAt: 0,
    jobStartAt: 0,
    recUpdatedAt: 0,
    estimate: 0,
    currentId: null,
    archiving: false,
    cancelled: false,
    finishedNotified: false,
  },
  models: null,
  download: null,
  downloadActiveSeen: false,
  lastModelsRefresh: 0,
  doctor: null,
  doctorError: null,
  logProfile: null,
  logText: '',
  logOptionsSig: '',
  renderVideoId: null,
  install: null,
  installDirChoice: null,
  dirChoices: {},
  statusBusy: false,
  statusQueued: false,
  historyTimer: null,
};

/* ==========================================================================
   Status & engine
   ========================================================================== */
const isBusy = () => ui.job.phase === 'preparing' || ui.job.phase === 'running' || ui.job.phase === 'archiving';
const profilesForMode = (mode) =>
  Object.values(ui.status?.profiles || {})
    .filter((p) => p.mode === mode)
    .sort((a, b) => a.port - b.port);
const currentProfile = () => {
  const id = ui.profileByMode[ui.mode];
  return (id && ui.status?.profiles?.[id]) || profilesForMode(ui.mode)[0] || null;
};
const currentSteps = () => {
  const p = currentProfile();
  const v = Number(ui.modeParams[ui.mode].steps);
  return v > 0 ? Math.round(v) : p ? p.steps : 8;
};
const currentCfg = () => {
  const p = currentProfile();
  if (!p) return 1;
  if (p.lora) return p.cfg;
  const v = Number(ui.modeParams[ui.mode].cfg);
  return isFinite(v) ? Math.round(clamp(v, 0, 20) * 100) / 100 : p.cfg;
};
function estimateSecondsFor(p, steps, mode) {
  if (!p) return 0;
  const ratio = clamp((steps || p.steps) / (p.steps || 1), 0.25, 4);
  let dit = (p.benchDitS || 25) * ratio;
  const hasVideo = mode === 'ref' && ui.media.refs.some((r) => r.kind === 'video');
  if (hasVideo) dit *= 1.15;
  return dit + (p.benchDecodeS || 10) + 8;
}

async function refreshStatus(opts = {}) {
  if (ui.statusBusy) {
    ui.statusQueued = true;
    return;
  }
  ui.statusBusy = true;
  if (opts.spin) $('#btn-refresh').classList.add('spinning');
  try {
    const st = await bridge.invoke('get_status');
    ui.status = st;
    renderStatus(st);
  } catch (_) {
    /* keep previous status */
  } finally {
    ui.statusBusy = false;
    $('#btn-refresh').classList.remove('spinning');
    if (ui.statusQueued) {
      ui.statusQueued = false;
      refreshStatus();
    }
  }
}

function ensureSelections() {
  const st = ui.status;
  if (!st) return;
  for (const mode of ['i2v', 'ref', 't2v', 'image']) {
    const list = profilesForMode(mode);
    if (!list.length) continue;
    const cur = ui.profileByMode[mode];
    if (!cur || !st.profiles[cur] || st.profiles[cur].mode !== mode) {
      const def = st.modes?.[mode];
      ui.profileByMode[mode] = def && st.profiles[def] ? def : list[0].id;
    }
  }
}

function renderStatus(st) {
  ensureSelections();
  const activeId = st.active;
  const active = activeId ? st.profiles?.[activeId] : null;
  const activeState = active?.state || 'stopped';
  const ready = activeState === 'ready';
  const loading = activeState === 'loading';
  const errored = activeState === 'error';

  const gpu = st.gpu || {};
  const total = gpu.totalMb || 0;
  const free = gpu.freeMb || 0;

  // Sidebar engine card
  const chip = $('#chip-backend');
  let chipState = 'stopped';
  let chipText = '引擎待命';
  if (!st.telaOk) {
    chipState = 'bad';
    chipText = '缺少 tela.exe';
  } else if (ready) {
    chipState = 'ok';
    chipText = '引擎就绪';
  } else if (loading) {
    chipState = 'loading';
    chipText = '加载模型中';
  } else if (errored) {
    chipState = 'bad';
    chipText = '引擎异常';
  }
  chip.dataset.state = chipState;
  chip.querySelector('.pulse-dot').className = 'pulse-dot ' + (chipState === 'ok' ? 'ok' : chipState === 'loading' ? 'loading' : chipState === 'bad' ? 'bad' : '');
  $('#chip-backend-text').textContent = chipText;
  const profEl = $('#chip-backend-profile');
  if (profEl) {
    const label = active && (ready || loading) ? `${active.label}${active.port ? ' · :' + active.port : ''}` : '';
    profEl.textContent = label;
    profEl.title = label;
    profEl.hidden = !label;
  }
  const gpuEl = $('#chip-gpu-text');
  if (gpuEl) {
    gpuEl.textContent = gpu.name || 'GPU 检测中…';
    gpuEl.title = gpu.name || '';
  }
  const vramEl = $('#chip-vram-text');
  if (vramEl) vramEl.textContent = total > 0 ? `已用 ${fmtGB(Math.max(0, total - free))} / ${fmtGB(total)}` : '--';
  const vfill = $('#chip-vram-fill');
  if (vfill) vfill.style.width = total > 0 ? `${Math.max(0, Math.min(100, ((total - free) / total) * 100))}%` : '0%';
  $('#btn-stop-backend').hidden = !(active && (ready || loading));

  // Console profile states
  renderProfiles();
  syncModeInputsFromState();
  renderStepsUI();
  renderEstimate();
  updateGenerateButton();
  if (ui.job.phase === 'preparing') updateRunningUI();

  if (ui.page === 'runtime' || ui.page === 'logs') renderRuntime(st);
  renderImageAvailability();
  if (ui.settingsPayload?.paths) {
    // keep settings root preview in sync only when not editing
  }
}

function syncModeInputsFromState() {
  const p = currentProfile();
  if (!p) return;
  const mp = ui.modeParams[ui.mode];
  if (mp.steps == null) mp.steps = p.steps;
  if (mp.cfg == null || p.lora) mp.cfg = p.cfg;
  if (p.lora) mp.cfg = p.cfg;
  if (document.activeElement !== $('#steps-input')) $('#steps-input').value = mp.steps;
  if (document.activeElement !== $('#cfg-input')) $('#cfg-input').value = p.lora ? p.cfg : mp.cfg;
  $('#cfg-input').disabled = !!p.lora;
  $('#cfg-minus').disabled = !!p.lora;
  $('#cfg-plus').disabled = !!p.lora;
  renderLongVideoUI();
}

function renderLongVideoUI() {
  const wf = $('#wf-input');
  const wo = $('#wo-input');
  const ext = $('#extend-input');
  if (wf) wf.value = String(ui.params.windowFrames || 0);
  if (wo) wo.value = String(ui.params.windowOverlap || 0);
  if (ext) {
    ext.value = ui.params.extendPath || '';
    ext.title = ui.params.extendPath || '';
    ext.placeholder = ui.params.extendPath ? '' : '未选择视频（不续写）';
  }
}

/* ==========================================================================
   Mode / Profiles / Console
   ========================================================================== */
function setMode(mode, opts = {}) {
  closeRefPop();
  if (!opts.force && ui.mode === mode) return;
  if (!opts.force && isBusy()) {
    toast('渲染进行中，完成后再切换任务模式', 'warn');
    return;
  }
  ui.mode = mode;
  $$('#mode-tabs .mode-tab').forEach((b) => b.classList.toggle('active', b.dataset.mode === mode));
  $('#mode-tabs').dataset.mode = mode;
  $$('.mode-pane').forEach((p) => p.classList.toggle('active', p.id === 'pane-' + mode));
  $('#prompt-mode-hint').textContent = MODE_META[mode].hint;
  $('#console-mode').textContent = MODE_META[mode].short;
  const isImage = mode === 'image';
  document.body.classList.toggle('image-mode', isImage);
  const promptCard = $('.prompt-card:not(.image-prompt-card)');
  if (promptCard) promptCard.hidden = isImage;
  const imgPromptCard = $('#image-prompt-card');
  if (imgPromptCard) imgPromptCard.hidden = !isImage;
  const videoConsole = $('.console-card:not(.image-console-card)');
  if (videoConsole) videoConsole.hidden = isImage;
  const imgConsole = $('#image-console');
  if (imgConsole) imgConsole.hidden = !isImage;
  const recentCard = $('.recent-card');
  if (recentCard) recentCard.hidden = isImage;
  const imgResult = $('#image-result-card');
  if (imgResult) imgResult.hidden = !isImage;
  $('#ref-mp-block').hidden = mode !== 'ref';
  const forcedBtn = $('#audio-seg [data-audio="forced"]');
  if (forcedBtn) {
    forcedBtn.hidden = mode !== 'ref';
    if (mode !== 'ref' && ui.params.audio === 'forced') ui.params.audio = 'generate';
  }
  if (ui.status) {
    ensureSelections();
    applyProfileDefaults(mode, false);
  }
  renderProfiles();
  renderStepsUI();
  renderRatio();
  renderDuration();
  renderAudio();
  renderRefMp();
  renderRefmodUI();
  renderMedia();
  updatePromptMeta();
  renderEstimate();
  updateGenerateButton();
  if (isImage) {
    renderImageProfileUI();
    renderImageRefs();
    renderImageResults();
    renderImageAvailability();
  }
}

function applyProfileDefaults(mode, reset) {
  const p = ui.status?.profiles?.[ui.profileByMode[mode]];
  if (!p) return;
  const mp = ui.modeParams[mode];
  if (reset || mp.steps == null) mp.steps = p.steps;
  if (reset || mp.cfg == null || p.lora) mp.cfg = p.cfg;
  if (p.lora) mp.cfg = p.cfg;
}

function selectProfile(id) {
  if (!ui.status?.profiles?.[id]) return;
  ui.profileByMode[ui.mode] = id;
  applyProfileDefaults(ui.mode, true);
  renderProfiles();
  syncModeInputsFromState();
  renderStepsUI();
  renderEstimate();
  updateGenerateButton();
}

function renderProfiles() {
  const wrap = $('#profile-grid');
  if (!wrap) return;
  const list = profilesForMode(ui.mode);
  const sel = ui.profileByMode[ui.mode];
  if (!list.length) {
    wrap.innerHTML = `<div class="hint" style="grid-column:1/-1">正在读取加速方案…</div>`;
    return;
  }
  wrap.innerHTML = list
    .map((p) => {
      const missing = (p.missing || []).length;
      const est = Math.round(estimateSecondsFor(p, p.steps, ui.mode));
      return `<button class="profile-card ${p.id === sel ? 'selected' : ''} ${missing ? 'missing' : ''}" data-profile="${esc(p.id)}" type="button" title="${esc(p.note)}">
        <div class="pc-top"><span class="pc-name">${esc(p.label)}</span><span class="pc-tag">${esc(p.tag)}</span></div>
        <div class="pc-meta"><span>${p.steps} 步</span><span class="pc-eta">~${fmtDur(est)}</span></div>
        <div class="pc-speed">${[1, 2, 3, 4, 5].map((i) => `<span class="${i <= p.speed ? 'on' : ''}"></span>`).join('')}</div>
        ${missing ? `<span class="pc-warn">缺 ${missing} 个文件</span>` : ''}
        <span class="pc-check"><span class="ico" data-icon="check"></span></span>
      </button>`;
    })
    .join('');
  hydrateIcons(wrap);
  const p = currentProfile();
  $('#profile-note').textContent = p ? p.note : '';
}

function renderStepsUI() {
  const p = currentProfile();
  const wrap = $('#steps-chips');
  if (!p) {
    wrap.innerHTML = '';
    return;
  }
  const steps = currentSteps();
  const native = p.steps;
  const choices = Array.from(new Set([native, ...STEP_CHOICES])).sort((a, b) => a - b);
  wrap.innerHTML = choices
    .map(
      (n) =>
        `<button class="step-chip ${n === steps ? 'active' : ''} ${n === native ? 'native' : ''}" data-steps="${n}" type="button">${n}</button>`
    )
    .join('');
  if (document.activeElement !== $('#steps-input')) $('#steps-input').value = steps;
  $('#steps-note').textContent = steps === native ? `推荐 ${native} 步` : `自定义 ${steps} 步`;
  $('#sampler-tag').textContent = `${p.sampler} 采样 · 偏移 ${p.shift[0]}/${p.shift[1]}`;
  $('#cfg-note').textContent = p.lora ? '当前方案固定 1.0' : `默认 ${p.cfg} · 可按需调整`;
}

function renderRatio() {
  const wrap = $('#ratio-grid');
  wrap.innerHTML = SIZES.map((s) => {
    const active = ui.params.size === s.key;
    return `<button class="ratio-tile ${active ? 'active' : ''}" data-size="${s.key}" type="button" title="${esc(s.label)} ${s.key}">
      <span class="ratio-box"><span class="ratio-shape" style="--w:${s.w}px;--h:${s.h}px"></span></span>
      <span class="ratio-name">${s.ratio}</span><span class="ratio-dims">${s.key.replace('x', '×')}</span>
    </button>`;
  }).join('');
  const cur = SIZES.find((s) => s.key === ui.params.size) || SIZES[1];
  $('#size-note').textContent = `${cur.key.replace('x', '×')} · ${cur.ratio} ${cur.label}`;
}

function renderDuration() {
  const wrap = $('#duration-row');
  wrap.innerHTML = FRAMES.map(
    (f) =>
      `<button class="dur-chip ${Number(ui.params.frames) === f.frames ? 'active' : ''}" data-frames="${f.frames}" type="button"><b>${f.label}</b><small>${f.frames} 帧</small></button>`
  ).join('');
}

function renderAudio() {
  $$('#audio-seg button').forEach((b) => {
    if (b.dataset.audio === 'forced' && ui.mode !== 'ref') b.hidden = true;
    b.classList.toggle('active', b.dataset.audio === ui.params.audio);
  });
}

function renderRefMp() {
  $$('#ref-mp-seg button').forEach((b) => b.classList.toggle('active', (b.dataset.mp || '') === (ui.params.refMp || '')));
}

function renderRefmodUI() {
  const block = $('#refmod-block');
  const wrap = $('#refmod-chips');
  const show = ui.mode === 'ref';
  block.hidden = !show;
  if (!show) {
    wrap.innerHTML = '';
    return;
  }
  ui.selectedRefmods = ui.selectedRefmods.filter((n) => ui.refmods.some((r) => r.name === n));
  wrap.innerHTML = ui.refmods.length
    ? ui.refmods
        .map(
          (r) =>
            `<button class="refmod-chip ${ui.selectedRefmods.includes(r.name) ? 'active' : ''}" data-refmod="${esc(r.name)}" type="button" title="${esc(fmtBytes(r.size))}">${esc(r.name)}</button>`
        )
        .join('')
    : `<span class="hint" style="line-height:24px">还没有参考预设 · 点击「新建参考预设」从参考图创建</span>`;
}

function renderEstimate() {
  const p = currentProfile();
  if (!p) {
    $('#estimate-val').textContent = '--';
    $('#estimate-sub').textContent = '正在读取加速方案…';
    return;
  }
  const steps = currentSteps();
  const secs = estimateSecondsFor(p, steps, ui.mode);
  $('#estimate-val').textContent = `~${fmtDur(secs)}`;
  let refsInfo = '';
  if (ui.mode === 'ref') {
    let pi = 0, vi = 0, ai = 0;
    ui.media.refs.forEach((r) => (r.kind === 'video' ? vi++ : r.kind === 'audio' ? ai++ : pi++));
    refsInfo = ` · ${pi}图/${vi}视频/${ai}音频`;
  }
  $('#estimate-sub').textContent = `本地引擎 · ${steps} 步 · ${ui.params.size.replace('x', '×')} · ${ui.params.frames} 帧${refsInfo}`;
}

function updateGenerateButton() {
  const btn = $('#btn-generate');
  const p = currentProfile();
  const busy = isBusy();
  const missing = p ? (p.missing || []).length : 0;
  const needsModels = !!(!busy && p && missing > 0);
  btn.disabled = busy || !p;
  btn.classList.toggle('busy', busy);
  btn.classList.toggle('needs-models', needsModels);
  if (!p) {
    $('#gen-title').textContent = '正在读取方案…';
    $('#gen-sub').textContent = '请稍候';
  } else if (busy) {
    $('#gen-title').textContent = ui.job.phase === 'preparing' ? '正在准备引擎…' : ui.job.phase === 'archiving' ? '正在归档成片…' : '正在生成…';
    $('#gen-sub').textContent = `${p.label} · ${currentSteps()} 步`;
  } else if (needsModels) {
    $('#gen-title').textContent = `缺少 ${missing} 个模型文件`;
    $('#gen-sub').textContent = `${p.label} · 点击前往模型库下载`;
  } else {
    $('#gen-title').textContent = '开始生成';
    $('#gen-sub').textContent = `${p.label} · ${currentSteps()} 步`;
  }
}

/* ==========================================================================
   Media
   ========================================================================== */
function renderMedia() {
  const { first, last, refs } = ui.media;
  const pf = $('#prev-first');
  if (first) {
    pf.src = first.url;
    pf.hidden = false;
    $('#drop-first').classList.add('has-media');
  } else {
    pf.hidden = true;
    pf.removeAttribute('src');
    $('#drop-first').classList.remove('has-media');
  }
  const pl = $('#prev-last');
  if (last) {
    pl.src = last.url;
    pl.hidden = false;
    $('#drop-last').classList.add('has-media');
  } else {
    pl.hidden = true;
    pl.removeAttribute('src');
    $('#drop-last').classList.remove('has-media');
  }

  let pi = 0, vi = 0, ai = 0;
  const list = $('#ref-list');
  list.innerHTML = refs
    .map((r, i) => {
      const tag = r.kind === 'video' ? `V${++vi}` : r.kind === 'audio' ? `A${++ai}` : `P${++pi}`;
      const media =
        r.kind === 'video'
          ? `<video src="${esc(r.url)}" muted preload="metadata" playsinline></video>`
          : r.kind === 'audio'
          ? `<div class="ref-audio"><span class="ico" data-icon="music"></span></div>`
          : `<img src="${esc(r.url)}" alt="" draggable="false">`;
      return `<div class="ref-card" data-idx="${i}">
        <div class="ref-media">${media}<span class="ref-idx ${r.kind}">${tag}</span>
          <div class="ref-actions">
            <button data-ref-action="left" title="前移" type="button"><span class="ico" data-icon="arrow-left"></span></button>
            <button data-ref-action="right" title="后移" type="button"><span class="ico" data-icon="arrow-right"></span></button>
            <button data-ref-action="remove" class="rm" title="移除" type="button"><span class="ico" data-icon="x"></span></button>
          </div>
        </div>
        <div class="ref-name" title="${esc(r.name)}">${esc(r.name)}</div>
      </div>`;
    })
    .join('');
  hydrateIcons(list);
  $('#ref-empty').hidden = refs.length > 0;
}

async function pickForSlot(slot) {
  try {
    const picks = await bridge.invoke('pick_media', { kind: 'image' });
    if (picks && picks.length) {
      ui.media[slot] = mediaItem(picks[0]);
      ui.loadedExample = null;
      renderMedia();
      updatePromptMeta();
      renderEstimate();
    }
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

async function pickRefs() {
  try {
    const picks = await bridge.invoke('pick_media', { kind: 'refs' });
    if (picks && picks.length) {
      picks.forEach((p) => ui.media.refs.push(mediaItem(p)));
      ui.loadedExample = null;
      renderMedia();
      updatePromptMeta();
      renderEstimate();
      toast(`已添加 ${picks.length} 个参考素材`, 'ok', 2000);
    }
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

async function handleDropPaths(paths) {
  if (!paths || !paths.length) return;
  let picks = [];
  try {
    picks = await bridge.invoke('allow_paths', { paths });
  } catch (e) {
    toast(cleanErr(e), 'error');
    return;
  }
  if (!picks.length) {
    toast('未识别到可用的图片 / 视频 / 音频文件', 'warn');
    return;
  }
  if (ui.mode === 'image' && ui.page === 'studio') {
    const imgs = picks.filter((p) => (p.kind || kindFromExt(p.path)) === 'image');
    if (!imgs.length) {
      toast('改图只接受图片素材', 'warn');
      return;
    }
    let addedN = 0;
    for (const p of imgs) {
      if (ui.images.refs.length >= 4) {
        toast('参考图片最多 4 张', 'warn');
        break;
      }
      ui.images.refs.push(mediaItem(p));
      addedN++;
    }
    if (addedN) {
      renderImageRefs();
      toast(`已添加 ${addedN} 张参考图`, 'ok', 2000);
    }
    return;
  }
  if (ui.page !== 'studio') setPage('studio');
  if (ui.mode === 't2v') {
    toast('文生视频无需素材，直接写好提示词点击「开始生成」即可', 'warn');
    return;
  }
  let added = 0;
  if (ui.mode === 'i2v') {
    const images = picks.filter((p) => (p.kind || kindFromExt(p.path)) === 'image');
    for (const p of images) {
      if (!ui.media.first) {
        ui.media.first = mediaItem(p);
        added++;
      } else if (!ui.media.last) {
        ui.media.last = mediaItem(p);
        added++;
      } else {
        toast('图生视频最多支持首帧 + 尾帧两张图片', 'warn');
        break;
      }
    }
    if (images.length < picks.length) toast('图生视频仅接受图片素材；视频 / 音频请切换到「参考生视频」', 'warn');
  } else {
    picks.forEach((p) => {
      ui.media.refs.push(mediaItem(p));
      added++;
    });
  }
  if (added) {
    ui.loadedExample = null;
    renderMedia();
    updatePromptMeta();
    renderEstimate();
    toast(`已添加 ${added} 个素材`, 'ok', 2000);
  }
}

/* ==========================================================================
   Prompt helpers
   ========================================================================== */
/* 提示词素材引用补全：输入 @ / ＠ 列出已添加的参考素材，插入 <Picture N> / <Video N> / <Audio N> */
function refAutocompleteAll() {
  if (ui.mode !== 'ref') return [];
  const out = [];
  let pi = 0;
  let vi = 0;
  let ai = 0;
  (ui.media.refs || []).forEach((r) => {
    const name = r.name || basename(r.path || '');
    if (r.kind === 'video') {
      vi++;
      out.push({ tag: `<Video ${vi}>`, kind: 'video', kindLabel: '视频', name });
    } else if (r.kind === 'audio') {
      ai++;
      out.push({ tag: `<Audio ${ai}>`, kind: 'audio', kindLabel: '音频', name });
    } else {
      pi++;
      out.push({ tag: `<Picture ${pi}>`, kind: 'picture', kindLabel: '图片', name });
    }
  });
  return out;
}
const REF_KIND_ALIAS = {
  p: 'picture', pic: 'picture', picture: 'picture', img: 'picture', image: 'picture', 图: 'picture', 图片: 'picture',
  v: 'video', vid: 'video', video: 'video', 视频: 'video',
  a: 'audio', aud: 'audio', audio: 'audio', 音频: 'audio', 音: 'audio',
};
function renderRefPop() {
  const pop = $('#ref-pop');
  if (!pop) return;
  if (!ui.refPop.open) {
    pop.hidden = true;
    pop.innerHTML = '';
    return;
  }
  const items = ui.refPop.items || [];
  pop.hidden = false;
  pop.innerHTML = items.length
    ? items
        .map(
          (it, i) => `<button class="ref-pop-item ${i === ui.refPop.index ? 'active' : ''}" data-ref-idx="${i}" type="button">
        <span class="ref-pop-tag">${esc(it.tag)}</span><span class="ref-pop-name">${esc(it.name)}</span><span class="ref-pop-kind">${esc(it.kindLabel)}</span>
      </button>`
        )
        .join('')
    : `<div class="ref-pop-empty">没有匹配的参考素材</div>`;
}
function closeRefPop() {
  if (!ui.refPop.open) return;
  ui.refPop.open = false;
  ui.refPop.items = [];
  ui.refPop.index = 0;
  const pop = $('#ref-pop');
  if (pop) {
    pop.hidden = true;
    pop.innerHTML = '';
  }
}
function updateRefPop() {
  const ta = $('#prompt');
  if (!ta) return;
  if (ui.mode !== 'ref' || ta.selectionStart !== ta.selectionEnd) {
    closeRefPop();
    return;
  }
  const pos = ta.selectionStart ?? 0;
  const before = ta.value.slice(0, pos);
  const m = /[@＠]([^\s@＠<>]*)$/.exec(before);
  if (!m) {
    closeRefPop();
    return;
  }
  const query = m[1].toLowerCase();
  const all = refAutocompleteAll();
  if (!all.length) {
    closeRefPop();
    return;
  }
  const alias = REF_KIND_ALIAS[query];
  const items = all.filter(
    (it) => !query || (alias && it.kind === alias) || it.name.toLowerCase().includes(query) || it.tag.toLowerCase().includes(query)
  );
  ui.refPop.open = true;
  ui.refPop.items = items;
  ui.refPop.index = items.length ? Math.min(ui.refPop.index, items.length - 1) : 0;
  ui.refPop.start = pos - m[0].length;
  ui.refPop.end = pos;
  renderRefPop();
}
function chooseRefPop(idx) {
  const it = ui.refPop.items?.[idx];
  if (!it) return;
  const ta = $('#prompt');
  const start = ui.refPop.start ?? ta.selectionStart;
  const end = ui.refPop.end ?? ta.selectionEnd;
  const after = ta.value.slice(end);
  const tail = /^[\s,.;，。；]/.test(after) ? '' : ' ';
  ta.setRangeText(it.tag + tail, start, end, 'end');
  closeRefPop();
  ta.focus();
  updatePromptMeta();
  renderEstimate();
}

function updatePromptMeta() {
  const val = $('#prompt').value;
  $('#prompt-chars').textContent = String(val.length);
  const re = /<\s*(Picture|Video|Audio)\s+(\d+)\s*>/gi;
  const seen = new Set();
  const tokens = [];
  let m;
  while ((m = re.exec(val))) {
    const type = m[1][0].toUpperCase() + m[1].slice(1).toLowerCase();
    const key = `${type} ${m[2]}`;
    if (!seen.has(key)) {
      seen.add(key);
      tokens.push({ type: type.toLowerCase(), n: Number(m[2]), text: `${type} ${m[2]}` });
    }
  }
  const avail = { picture: 0, video: 0, audio: 0 };
  if (ui.mode === 'ref') {
    ui.media.refs.forEach((r) => {
      if (r.kind === 'video') avail.video++;
      else if (r.kind === 'audio') avail.audio++;
      else avail.picture++;
    });
  }
  const wrap = $('#token-chips');
  if (ui.mode !== 'ref') {
    wrap.innerHTML = tokens.length
      ? `<span class="hint">首帧 / 尾帧为无条件关键帧，提示词中无需 &lt;Picture N&gt; 标签</span>`
      : '';
    return;
  }
  if (!tokens.length) {
    wrap.innerHTML = `<span class="hint">提示：输入 <b>@</b> 可快速插入 &lt;Picture 1&gt; / &lt;Video 1&gt; / &lt;Audio 1&gt; 素材标签</span>`;
    return;
  }
  wrap.innerHTML = tokens
    .map((t) => {
      const ok = t.n >= 1 && t.n <= (avail[t.type] || 0);
      return `<span class="token-chip ${ok ? '' : 'warn'}" title="${ok ? '已匹配参考素材' : '未找到对应的参考素材'}">&lt;${esc(t.text)}&gt;</span>`;
    })
    .join('');
}

function insertSection(key) {
  const ta = $('#prompt');
  const tpl = SIX_TEMPLATES[key] || '';
  const start = ta.selectionStart ?? ta.value.length;
  const end = ta.selectionEnd ?? ta.value.length;
  const before = ta.value.slice(0, start);
  const prefix = before && !before.endsWith('\n\n') ? (before.endsWith('\n') ? '\n' : '\n\n') : '';
  ta.setRangeText(prefix + tpl, start, end, 'end');
  ta.focus();
  updatePromptMeta();
}

/* ==========================================================================
   Examples
   ========================================================================== */
async function loadExamples() {
  try {
    ui.examples = await bridge.invoke('get_examples');
  } catch (e) {
    ui.examples = [];
    toast('加载示例失败: ' + cleanErr(e), 'error');
  }
  renderExamples();
  renderEmptyChips();
  $('#nav-examples-count').textContent = String(ui.examples.length || 0);
  $('#nav-examples-count').hidden = !ui.examples.length;
}

function renderExamples() {
  const grid = $('#examples-grid');
  if (!grid) return;
  const list = ui.examples.filter((e) => ui.exampleFilter === 'all' || e.mode === ui.exampleFilter);
  $('#ex-count-all').textContent = String(ui.examples.length);
  if (!list.length) {
    grid.innerHTML = `<div class="ex-empty">未找到示例素材。请在程序目录下放置 <code>examples/</code>（每个示例一个子目录，内含 <code>example.json</code>），或在「运行中心 → 示例目录」指定目录。</div>`;
    return;
  }
  grid.innerHTML = list
    .map((ex, i) => {
      const idx = ui.examples.indexOf(ex);
      const isRef = ex.mode === 'ref';
      const preview = ex.preview
        ? `<img src="${esc(bridge.asset(ex.preview))}" alt="" loading="lazy" draggable="false">`
        : '';
      const tags = [
        ex.size ? ex.size.replace('x', '×') : '',
        ex.frames ? `${ex.frames} 帧` : '',
        ex.guideMegapixels ? `参考 ${ex.guideMegapixels}MP` : '',
        isRef && ex.refs?.length ? `${ex.refs.length} 个参考` : '',
      ]
        .filter(Boolean)
        .map((t) => `<span class="meta-tag">${esc(t)}</span>`)
        .join('');
      return `<article class="ex-card" data-example="${esc(ex.id)}">
        <div class="ex-media">${preview}
          <div class="ex-badges">
            <span class="ex-badge ${isRef ? 'ref' : 'i2v'}">${isRef ? '参考生视频' : '图生视频'}</span>
            ${ex.audio === 'generate' ? '<span class="ex-badge">带音频</span>' : ''}
          </div>
          <span class="ex-index">#${String(idx + 1).padStart(2, '0')}</span>
          <span class="ex-dur">${esc(ex.durationLabel || '')}</span>
        </div>
        <div class="ex-body">
          <div class="ex-title">${esc(ex.title || ex.id)}</div>
          <div class="ex-note">${esc(ex.note || '')}</div>
          <div class="ex-meta">${tags}</div>
          <div class="ex-foot">
            <span class="ex-id">${esc(ex.id)}</span>
            <span class="ex-load"><span class="ico" data-icon="wand"></span>${ex.available ? '载入创作台' : '素材缺失'}</span>
          </div>
        </div>
      </article>`;
    })
    .join('');
  hydrateIcons(grid);
}

function renderEmptyChips() {
  const wrap = $('#empty-example-chips');
  if (!wrap) return;
  const picks = ui.examples.slice(0, 3);
  wrap.innerHTML = picks
    .map(
      (ex) =>
        `<button class="mini-btn" data-example="${esc(ex.id)}" type="button"><b>${ex.mode === 'i2v' ? '图生' : '参考'}</b>${esc((ex.title || ex.id).split('·')[0].trim().slice(0, 14))}</button>`
    )
    .join('');
}

async function applyExample(id) {
  const ex = ui.examples.find((e) => e.id === id);
  if (!ex) return;
  if (isBusy()) {
    toast('渲染进行中，完成后再载入示例', 'warn');
    return;
  }
  if (ui.page !== 'studio') setPage('studio');
  setMode(ex.mode, { force: true });
  const def = ui.status?.modes?.[ex.mode] || (ex.mode === 'i2v' ? 'i2v_lightx8' : 'ref_pika6');
  if (ui.status?.profiles?.[def]) ui.profileByMode[ex.mode] = def;
  applyProfileDefaults(ex.mode, true);
  ui.params.size = ex.size || '736x1024';
  ui.params.frames = Number(ex.frames) || 73;
  ui.params.seed = ex.seed ?? -1;
  ui.params.audio = ex.audio || 'generate';
  ui.params.refMp = ex.guideMegapixels || '';
  ui.params.windowFrames = 0;
  ui.params.windowOverlap = 0;
  ui.params.extendPath = '';
  ui.params.extendName = '';
  ui.media = { first: null, last: null, refs: [] };
  if (!ex.available) {
    toast('该示例的素材文件缺失，仅载入了提示词与参数', 'warn');
  }
  const mediaPaths = [];
  if (ex.mode === 'i2v') {
    if (ex.firstFrame) mediaPaths.push(ex.firstFrame);
    if (ex.lastFrame) mediaPaths.push(ex.lastFrame);
  } else {
    (ex.refs || []).forEach((r) => mediaPaths.push(r.path));
  }
  if (mediaPaths.length) {
    try {
      await bridge.invoke('allow_paths', { paths: mediaPaths });
    } catch (_) {
      /* ignore */
    }
  }
  if (ex.mode === 'i2v') {
    if (ex.firstFrame) ui.media.first = { path: ex.firstFrame, name: basename(ex.firstFrame), kind: 'image', url: bridge.asset(ex.firstFrame) };
    if (ex.lastFrame) ui.media.last = { path: ex.lastFrame, name: basename(ex.lastFrame), kind: 'image', url: bridge.asset(ex.lastFrame) };
  } else {
    ui.media.refs = (ex.refs || []).map((r) => ({ path: r.path, name: basename(r.path), kind: r.kind || kindFromExt(r.path), url: bridge.asset(r.path) }));
  }
  $('#prompt').value = ex.prompt || '';
  $('#seed-input').value = String(ui.params.seed);
  ui.loadedExample = { id: ex.id, title: ex.title || ex.id };
  renderProfiles();
  syncModeInputsFromState();
  renderStepsUI();
  renderRatio();
  renderDuration();
  renderAudio();
  renderRefMp();
  renderMedia();
  updatePromptMeta();
  renderEstimate();
  updateGenerateButton();
  $('#page-scroll').scrollTo({ top: 0, behavior: 'smooth' });
  toast(`已载入示例：${ex.title || ex.id}`, 'ok');
}

/* ==========================================================================
   Theater / Jobs
   ========================================================================== */
function openCinema() {
  const overlay = $('#cinema-overlay');
  if (!overlay) return;
  overlay.hidden = false;
  document.body.classList.add('cinema-open');
  const card = $('#theater');
  if (card) card.scrollTop = 0;
}

function closeCinema() {
  const overlay = $('#cinema-overlay');
  if (overlay) overlay.hidden = true;
  document.body.classList.remove('cinema-open');
}

function renderTheater() {
  const job = ui.job;
  const phase = job.phase;
  const states = ['idle', 'running', 'error', 'done'];
  states.forEach((s) => {
    const el = $('#theater-' + s);
    if (el) el.hidden = s !== (phase === 'preparing' || phase === 'running' || phase === 'archiving' ? 'running' : phase);
  });
  const cinemaBtn = $('#btn-cinema');
  if (cinemaBtn) {
    const active = ['preparing', 'running', 'archiving', 'done', 'error'].includes(phase);
    cinemaBtn.classList.toggle('has-job', active);
    cinemaBtn.classList.toggle('ok', phase === 'done');
    cinemaBtn.title = phase === 'done' ? '查看生成结果' : active ? '查看渲染进度' : '打开放映厅';
  }
  const pill = $('#job-status-pill');
  const sub = $('#theater-sub');
  if (phase === 'idle') {
    pill.dataset.state = 'idle';
    pill.textContent = '空闲';
    sub.textContent = '生成结果将在此处首映';
  } else if (phase === 'preparing') {
    pill.dataset.state = 'running';
    pill.textContent = '准备中';
    sub.textContent = '正在准备引擎与素材…';
    updateRunningUI();
  } else if (phase === 'running' || phase === 'archiving') {
    pill.dataset.state = 'running';
    pill.textContent = phase === 'archiving' ? '归档中' : '生成中';
    sub.textContent = job.rec ? `${job.rec.profileLabel || job.rec.profile} · ${job.rec.frames} 帧` : '正在渲染 · 请稍候';
    updateRunningUI();
  } else if (phase === 'error') {
    pill.dataset.state = 'error';
    pill.textContent = '失败';
    sub.textContent = '渲染未完成';
    $('#error-msg').textContent = job.error || '未知错误';
  } else if (phase === 'done') {
    pill.dataset.state = 'done';
    pill.textContent = '已完成';
    sub.textContent = job.rec?.completedAt ? `完成于 ${job.rec.completedAt}` : '生成结果已归档';
    renderDone(job.rec);
  }
}

function setPipeline(progress, status, preparingStage) {
  // steps: load, encode, sample, decode, mux
  let states = {};
  if (preparingStage === 'load') {
    states = { load: 'active', encode: '', sample: '', decode: '', mux: '' };
  } else if (preparingStage === 'encode') {
    states = { load: 'done', encode: 'active', sample: '', decode: '', mux: '' };
  } else if (status === 'queued') {
    states = { load: 'done', encode: 'active', sample: '', decode: '', mux: '' };
  } else if (status === 'completed') {
    states = { load: 'done', encode: 'done', sample: 'done', decode: 'done', mux: 'done' };
  } else if (progress < 8) {
    states = { load: 'done', encode: 'active', sample: '', decode: '', mux: '' };
  } else if (progress < 82) {
    states = { load: 'done', encode: 'done', sample: 'active', decode: '', mux: '' };
  } else if (progress < 97) {
    states = { load: 'done', encode: 'done', sample: 'done', decode: 'active', mux: '' };
  } else {
    states = { load: 'done', encode: 'done', sample: 'done', decode: 'done', mux: 'active' };
  }
  $$('#pipeline .pipe-step').forEach((el) => {
    const st = states[el.dataset.step] || '';
    el.classList.toggle('done', st === 'done');
    el.classList.toggle('active', st === 'active');
  });
}

function setRing(pct) {
  const clamped = clamp(pct, 0, 100);
  $('#ring-fg').style.strokeDashoffset = String(RING_CIRC * (1 - clamped / 100));
  $('#run-pct').textContent = String(Math.round(clamped));
}

function updateRunningUI() {
  if (!['preparing', 'running', 'archiving'].includes(ui.job.phase)) return;
  const job = ui.job;
  let pct = 0;
  let phaseText = '准备中';
  let title = '正在准备引擎…';
  let sub = '';
  let elapsed = (Date.now() - (job.startedAt || Date.now())) / 1000;
  let eta = null;
  let profileLabel = job.rec?.profileLabel || job.stage?.label || job.submitLabel || '--';
  let steps = job.rec?.steps ?? '--';

  if (job.phase === 'preparing') {
    const st = ui.status;
    const pid = job.submitProfileId;
    const ps = pid && st?.profiles ? st.profiles[pid] : null;
    const stagePhase = job.stage?.phase;
    if (stagePhase === 'uploading' || (ps && ps.state === 'ready')) {
      ui.job.sawLoading = true;
      pct = 6;
      phaseText = '提交任务';
      title = '正在提交素材与参数…';
      sub = `本地引擎已就绪 · ${profileLabel}`;
      setPipeline(6, 'queued', 'encode');
      eta = null;
    } else if (ps && ps.state === 'error' && ui.job.sawLoading) {
      // 本次尝试已进入加载态后又变为 error（引擎启动失败/退出）：立即结束准备态，不再停在加载环上计时
      const msg = ps.error || '引擎启动失败，请查看运行中心日志';
      ui.job.phase = 'error';
      ui.job.error = msg;
      renderTheater();
      updateGenerateButton();
      if (!ui.job.finishedNotified) {
        ui.job.finishedNotified = true;
        toast(msg, 'error', 4600);
      }
      return;
    } else if (ps && !ui.job.sawLoading && ps.state !== 'error') {
      ui.job.sawLoading = true;
      pct = 3;
      phaseText = '加载模型';
      title = `正在加载 ${profileLabel} 模型…`;
      sub = ps?.loadingSinceMs ? `首次加载模型约 20–60 秒，请稍候` : '正在准备本地引擎…';
      if (ps?.loadingSinceMs) elapsed = (Date.now() - ps.loadingSinceMs) / 1000;
      setPipeline(3, 'queued', 'load');
    } else if (ps && ps.state === 'error') {
      // 保留旧 error 状态（上一次尝试残留、尚未刷新到 loading），不能据此判本次失败，等引擎返回或状态更新
      pct = 3;
      phaseText = '加载模型';
      title = `正在准备 ${profileLabel} 引擎…`;
      sub = '正在启动本地引擎…';
      setPipeline(3, 'queued', 'load');
    } else {
      pct = 3;
      phaseText = '加载模型';
      title = `正在加载 ${profileLabel} 模型…`;
      sub = ps?.loadingSinceMs ? `首次加载模型约 20–60 秒，请稍候` : '正在准备本地引擎…';
      if (ps?.loadingSinceMs) elapsed = (Date.now() - ps.loadingSinceMs) / 1000;
      setPipeline(3, 'queued', 'load');
    }
    eta = null;
  } else {
    const rec = job.rec;
    if (!rec) {
      pct = 4;
    } else if (job.phase === 'archiving' || (rec.status === 'completed' && !rec.outputPath && !rec.error)) {
      pct = 100;
      phaseText = '封装归档';
      title = '正在归档成片并生成缩略图…';
      sub = '写入 outputs/ 目录';
      setPipeline(100, 'completed', null);
      eta = 0;
    } else if (rec.status === 'failed') {
      // handled by event; keep last
      pct = rec.progress || 0;
    } else {
      pct = clamp(rec.progress || 0, 1, 99);
      const liveElapsed = rec.elapsedS + (Date.now() - (job.recUpdatedAt || Date.now())) / 1000;
      elapsed = Math.max(rec.elapsedS || 0, liveElapsed);
      if (rec.status === 'queued') {
        pct = 3;
        phaseText = '排队中';
        title = '任务已进入队列';
        sub = '等待显卡空闲后开始生成…';
        setPipeline(3, 'queued', null);
      } else if (pct < 8) {
        phaseText = '理解提示词';
        title = '正在理解提示词与参考素材…';
        sub = `解析提示词与参考素材 · ${profileLabel}`;
        setPipeline(pct, 'in_progress', null);
      } else if (pct < 82) {
        phaseText = '生成画面';
        title = '正在生成画面…';
        sub = `${profileLabel} · ${steps} 步 · 实时进度由本地引擎上报`;
        setPipeline(pct, 'in_progress', null);
      } else if (pct < 97) {
        phaseText = '解码画面';
        title = '正在解码画面与声音…';
        sub = '同时解码画面与声音';
        setPipeline(pct, 'in_progress', null);
      } else {
        phaseText = '封装成片';
        title = '正在封装视频与音轨…';
        sub = 'H.264 编码 · 32 kHz 立体声';
        setPipeline(pct, 'in_progress', null);
      }
      const est = job.estimate || 0;
      if (est > 0) eta = Math.max(0, est - elapsed);
    }
  }

  setRing(pct);
  $('#run-phase').textContent = phaseText;
  $('#run-title').textContent = title;
  $('#run-sub').textContent = sub;
  $('#run-elapsed').textContent = fmtElapsed(elapsed);
  $('#run-eta').textContent = eta == null ? '--' : eta < 2 ? '<2s' : fmtDur(eta);
  $('#run-profile').textContent = profileLabel;
  $('#run-steps').textContent = steps === '--' ? '--' : `${steps} 步`;
}

function renderDone(rec) {
  if (!rec) return;
  $('#result-title').textContent = rec.title || '未命名片段';
  $('#result-mode').textContent = MODE_META[rec.mode]?.label || rec.mode;
  $('#result-prompt').textContent = rec.prompt || '';
  const t = rec.tela;
  const metrics = [
    ['总耗时', rec.elapsedS ? fmtDur(rec.elapsedS) : '--', true],
    ['画面生成', t ? `${(t.ditMs / 1000).toFixed(1)}s` : '--', false],
    ['画面解码', t ? `${(t.decodeMs / 1000).toFixed(1)}s` : '--', false],
    ['分辨率', rec.width && rec.height ? `${rec.width}×${rec.height}` : String(rec.size || '--').replace('x', '×'), false],
    ['帧数 / 时长', `${rec.frames || '--'} 帧 · ${rec.seconds ? Number(rec.seconds).toFixed(2) + 's' : ((rec.frames || 0) / 24).toFixed(2) + 's'}`, false],
    ['种子', String(rec.seed ?? '--'), false],
  ];
  $('#result-metrics').innerHTML = metrics
    .map(([label, val, accent]) => `<div class="metric-card"><span>${esc(label)}</span><b class="${accent ? 'accent' : ''}">${esc(val)}</b></div>`)
    .join('');
  const video = $('#result-video');
  if (rec.outputPath) {
    if (ui.renderVideoId !== rec.id) {
      ui.renderVideoId = rec.id;
      video.src = bridge.asset(rec.outputPath);
      if (rec.thumbPath) video.poster = bridge.asset(rec.thumbPath);
      else video.removeAttribute('poster');
      try {
        video.load();
      } catch (_) {}
    }
  } else {
    ui.renderVideoId = null;
    video.removeAttribute('src');
  }
}

async function startGenerate() {
  if (isBusy()) return;
  primeAudio();
  const prof = currentProfile();
  if (!prof) {
    toast('尚未读取到加速方案，请稍候', 'warn');
    return;
  }
  if ((prof.missing || []).length) {
    toast(`缺少 ${prof.missing.length} 个模型文件，已在模型库中定位`, 'warn');
    gotoMissingModels(prof);
    return;
  }
  const prompt = $('#prompt').value.trim();
  if (!prompt) {
    toast('请先填写导演提示词', 'warn');
    $('#prompt').focus();
    return;
  }
  if (ui.mode === 'i2v' && !ui.media.first) {
    toast('图生视频需要上传首帧图片', 'warn');
    return;
  }
  if (ui.mode === 'ref' && ui.media.refs.length === 0) {
    toast('参考生视频至少需要 1 个参考素材', 'warn');
    return;
  }
  const mode = ui.mode;
  const steps = currentSteps();
  const cfg = currentCfg();
  const seedVal = Number($('#seed-input').value);
  const req = {
    profileId: prof.id,
    mode,
    prompt,
    size: ui.params.size,
    frames: Number(ui.params.frames) || 73,
    seed: Number.isFinite(seedVal) ? Math.trunc(seedVal) : -1,
    audio: ui.params.audio,
    cfg,
    steps,
    refMp: mode === 'ref' && ui.params.refMp ? String(ui.params.refMp) : null,
    firstFrame: mode === 'i2v' ? ui.media.first?.path || null : null,
    lastFrame: mode === 'i2v' ? ui.media.last?.path || null : null,
    refs: mode === 'ref' ? ui.media.refs.map((r) => ({ path: r.path, kind: r.kind })) : [],
    refmods: mode === 'ref' ? [...ui.selectedRefmods] : [],
    title: ui.loadedExample?.title || null,
    windowFrames: Math.max(0, Math.round(Number(ui.params.windowFrames) || 0)),
    windowOverlap: Math.max(0, Math.round(Number(ui.params.windowOverlap) || 0)),
    extendPath: ui.params.extendPath || null,
  };
  ui.job = {
    phase: 'preparing',
    rec: null,
    stage: { phase: 'backend', label: prof.label, profileId: prof.id },
    submitProfileId: prof.id,
    submitLabel: prof.label,
    error: null,
    startedAt: Date.now(),
    jobStartAt: 0,
    recUpdatedAt: Date.now(),
    estimate: estimateSecondsFor(prof, steps, mode),
    currentId: null,
    archiving: false,
    cancelled: false,
    finishedNotified: false,
    sawLoading: false,
  };
  renderTheater();
  updateGenerateButton();
  openCinema();
  try {
    const rec = await bridge.invoke('submit_video', { request: req });
    if (!ui.job.currentId) {
      ui.job.currentId = rec.id;
      ui.job.rec = rec;
      ui.job.jobStartAt = Date.now();
      ui.job.recUpdatedAt = Date.now();
      if (rec.status === 'completed' || rec.status === 'failed') {
        handleJobUpdate(rec);
      } else {
        ui.job.phase = 'running';
        renderTheater();
        updateGenerateButton();
      }
    }
  } catch (e) {
    const msg = ui.job.cancelled ? '已取消' : cleanErr(e);
    if (ui.job.phase === 'preparing' || ui.job.phase === 'running') {
      ui.job.phase = 'error';
      ui.job.error = msg;
      renderTheater();
      updateGenerateButton();
      toast(msg, 'error');
    }
  }
}

function scheduleHistoryRefresh() {
  clearTimeout(ui.historyTimer);
  ui.historyTimer = setTimeout(() => refreshHistory(), 350);
}

function handleJobUpdate(rec) {
  if (!rec || !rec.id) return;
  const cur = ui.job.rec;
  const isCurrent = cur && cur.id === rec.id;
  const adopting = !ui.job.currentId && ui.job.phase === 'preparing' && rec.profile === ui.job.submitProfileId;
  const current = isCurrent || adopting;
  if (current && adopting) {
    ui.job.currentId = rec.id;
    ui.job.jobStartAt = Date.now();
  }
  if (current) {
    ui.job.recUpdatedAt = Date.now();
    if (rec.status === 'completed') {
      if (!rec.outputPath && !rec.error) {
        // First completed snapshot: archive is still running in the backend.
        ui.job.phase = 'archiving';
        ui.job.rec = rec;
        ui.job.archiving = true;
        renderTheater();
        updateGenerateButton();
        scheduleHistoryRefresh();
        return;
      }
      ui.job.phase = 'done';
      ui.job.rec = rec;
      ui.job.error = rec.error || null;
      ui.job.archiving = false;
      renderTheater();
      updateGenerateButton();
      if ($('#cinema-overlay').hidden) openCinema();
      if (!ui.job.finishedNotified && rec.outputPath) {
        ui.job.finishedNotified = true;
        playChime(true);
        toast(`渲染完成 · ${fmtDur(rec.elapsedS || 0)}`, 'ok');
      }
      scheduleHistoryRefresh();
      refreshStatus();
      return;
    }
    if (rec.status === 'failed') {
      ui.job.phase = 'error';
      ui.job.rec = rec;
      ui.job.error = rec.error || '渲染失败';
      ui.job.archiving = false;
      renderTheater();
      updateGenerateButton();
      if (!ui.job.finishedNotified) {
        ui.job.finishedNotified = true;
        playChime(false);
        toast(ui.job.error, 'error', 4600);
      }
      scheduleHistoryRefresh();
      refreshStatus();
      return;
    }
    ui.job.phase = 'running';
    ui.job.rec = rec;
    renderTheater();
  }
  if (rec.status === 'completed' || rec.status === 'failed') scheduleHistoryRefresh();
}

function handleSubmitStage(payload) {
  if (ui.job.phase !== 'preparing') return;
  if (payload?.profileId) ui.job.submitProfileId = payload.profileId;
  if (payload?.label) ui.job.submitLabel = payload.label;
  ui.job.stage = payload;
  updateRunningUI();
}

async function cancelCurrentJob() {
  if (!isBusy()) return;
  ui.job.cancelled = true;
  if (!ui.job.currentId) {
    try {
      await bridge.invoke('stop_backends');
    } catch (_) {}
    ui.job.phase = 'error';
    ui.job.error = '已取消（已停止本地引擎）';
    renderTheater();
    updateGenerateButton();
    return;
  }
  try {
    await bridge.invoke('cancel_job', { id: ui.job.currentId });
    toast('正在中止任务…', 'info', 2200);
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

/* ==========================================================================
   History
   ========================================================================== */
async function refreshHistory() {
  try {
    ui.history = await bridge.invoke('list_history');
  } catch (_) {}
  renderHistory();
  $('#history-count').textContent = String(ui.history.length);
}

function renderHistory() {
  const rail = $('#history-rail');
  $('#history-count').textContent = String(ui.history.length || 0);
  if (!ui.history.length) {
    rail.innerHTML = `<div class="history-empty">还没有作品 · 完成一次生成后会自动归档到这里</div>`;
    return;
  }
  rail.innerHTML = ui.history
    .map((h) => {
      const failed = h.status === 'failed';
      const thumbUrl = h.thumbPath || (h.mediaFirst && h.mode === 'i2v' ? h.mediaFirst : '');
      const thumb = thumbUrl
        ? `<img src="${esc(bridge.asset(thumbUrl))}" alt="" loading="lazy">`
        : `<div class="hist-placeholder"><span class="ico" data-icon="film"></span></div>`;
      const dur = failed ? '' : h.seconds ? `${Number(h.seconds).toFixed(1)}s` : h.frames ? `${(h.frames / 24).toFixed(1)}s` : '';
      const meta = `${h.profileLabel || h.profile || ''} · ${failed ? '失败' : fmtDur(h.elapsedS || 0)} · ${shortTime(h.createdAt)}`;
      const active = ui.job.rec?.id === h.id && ui.job.phase === 'done';
      return `<div class="hist-card ${active ? 'active' : ''}" data-hist="${esc(h.id)}">
        <button class="hist-del" data-hist-del="${esc(h.id)}" type="button" title="删除记录"><span class="ico" data-icon="trash"></span></button>
        <div class="hist-thumb">${thumb}${failed ? '<span class="hist-fail-badge">失败</span>' : ''}${dur ? `<span class="hist-dur">${dur}</span>` : ''}</div>
        <div class="hist-body"><div class="hist-title">${esc(h.title || '未命名片段')}</div><div class="hist-meta">${esc(meta)}</div></div>
      </div>`;
    })
    .join('');
  hydrateIcons(rail);
}

function showRecord(rec) {
  if (!rec) return;
  ui.job.rec = rec;
  ui.job.currentId = rec.id;
  ui.job.error = rec.status === 'failed' ? rec.error || '渲染失败' : null;
  ui.job.phase = rec.status === 'failed' ? 'error' : 'done';
  ui.job.archiving = false;
  ui.job.finishedNotified = true;
  renderTheater();
  updateGenerateButton();
  renderHistory();
  openCinema();
}

async function applyRecordToForm(rec) {
  if (!rec) return false;
  if (isBusy()) {
    toast('渲染进行中，完成后再复用参数', 'warn');
    return false;
  }
  if (ui.page !== 'studio') setPage('studio');
  setMode(rec.mode, { force: true });
  if (ui.status?.profiles?.[rec.profile]) ui.profileByMode[rec.mode] = rec.profile;
  applyProfileDefaults(rec.mode, true);
  ui.modeParams[rec.mode].steps = rec.steps;
  ui.modeParams[rec.mode].cfg = rec.cfg;
  if (ui.status?.profiles?.[rec.profile]?.lora) ui.modeParams[rec.mode].cfg = ui.status.profiles[rec.profile].cfg;
  ui.params.size = rec.size || '736x1024';
  ui.params.frames = rec.frames || 73;
  ui.params.seed = rec.seed ?? -1;
  ui.params.audio = rec.audio || 'generate';
  ui.params.refMp = rec.refMp || '';
  ui.media = { first: null, last: null, refs: [] };
  const paths = [rec.mediaFirst, rec.mediaLast, ...((rec.mediaRefs || []).map((r) => r.path))].filter(Boolean);
  if (paths.length) {
    try {
      await bridge.invoke('allow_paths', { paths });
    } catch (_) {}
  }
  if (rec.mode === 'i2v') {
    if (rec.mediaFirst) ui.media.first = { path: rec.mediaFirst, name: basename(rec.mediaFirst), kind: 'image', url: bridge.asset(rec.mediaFirst) };
    if (rec.mediaLast) ui.media.last = { path: rec.mediaLast, name: basename(rec.mediaLast), kind: 'image', url: bridge.asset(rec.mediaLast) };
  } else {
    ui.media.refs = (rec.mediaRefs || []).map((r) => ({
      path: r.path,
      name: basename(r.path),
      kind: r.kind || kindFromExt(r.path),
      url: bridge.asset(r.path),
    }));
  }
  $('#prompt').value = rec.prompt || '';
  $('#seed-input').value = String(ui.params.seed);
  ui.loadedExample = { id: 'history:' + rec.id, title: rec.title || '' };
  renderProfiles();
  syncModeInputsFromState();
  renderStepsUI();
  renderRatio();
  renderDuration();
  renderAudio();
  renderRefMp();
  renderRefmodUI();
  renderMedia();
  updatePromptMeta();
  renderEstimate();
  updateGenerateButton();
  return true;
}

async function regenCurrent() {
  const rec = ui.job.rec;
  if (!rec) return;
  const ok = await applyRecordToForm(rec);
  if (ok) {
    $('#page-scroll').scrollTo({ top: 0, behavior: 'smooth' });
    await startGenerate();
  }
}

async function exportCurrent() {
  const rec = ui.job.rec;
  if (!rec || !rec.outputPath) {
    toast('当前没有可导出的成片', 'warn');
    return;
  }
  const safeTitle = String(rec.title || 'tela').replace(/[\\/:*?"<>|]/g, '_').slice(0, 24);
  try {
    const dst = await bridge.invoke('export_video', {
      src: rec.outputPath,
      defaultName: `${safeTitle}_${rec.profile}.mp4`,
    });
    if (dst) toast(`已导出到 ${dst}`, 'ok', 4200);
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

async function revealPath(p) {
  if (!p) {
    toast('路径不存在', 'warn');
    return;
  }
  try {
    await bridge.invoke('reveal_path', { path: p });
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

/* ==========================================================================
   Models / Downloader
   ========================================================================== */
async function refreshModels(silent = false) {
  try {
    const res = await bridge.invoke('list_models');
    ui.models = res;
    if (res.activeSnapshot && res.activeSnapshot.files?.length) ui.download = res.activeSnapshot;
    renderModels();
  } catch (e) {
    if (!silent) toast('读取模型列表失败: ' + cleanErr(e), 'error');
  }
}

function modelRow(item) {
  const stMap = {
    ready: '已就绪',
    missing: '未下载',
    partial: '已暂停',
    downloading: '下载中',
    queued: '排队中',
    verifying: '校验中',
    error: '下载失败',
    cancelled: '已取消',
  };
  const isDl = ['downloading', 'queued', 'verifying'].includes(item.status);
  const pct = clamp(Number(item.progress) || 0, 0, 100);
  const busy = !!ui.download?.active;
  const action =
    item.status === 'ready'
      ? ''
      : `<button class="model-action dl" data-dl="${esc(item.id)}" type="button" ${isDl || busy ? 'disabled' : ''}><span class="ico" data-icon="download"></span>${
          item.status === 'missing' ? '下载' : item.status === 'error' ? '重试' : '续传'
        }</button>`;
  const showBar = isDl || (!item.optional && item.status !== 'ready' && pct > 0);
  const statusText = `${stMap[item.status] || item.status}${isDl ? ' ' + pct.toFixed(0) + '%' : ''}`;
  return `<div class="model-row ${showBar ? 'with-progress' : ''}" data-model-id="${esc(item.id)}">
    <div class="model-icon ${item.optional ? 'optional' : ''}"><span class="ico" data-icon="database"></span></div>
    <div class="model-main">
      <div class="model-name">${esc(item.name)}${item.optional ? ' <span class="meta-tag">可选</span>' : ''}</div>
      ${item.note ? `<div class="model-note">${esc(item.note)}</div>` : ''}
      <div class="model-dest" title="${esc(item.dest)}">${esc(item.dest)}</div>
      <div class="model-tags">${(item.mirrors || []).map((m) => `<span class="mirror-tag">${esc(m)}</span>`).join('')}</div>
      ${item.error ? `<div class="model-tags"><span class="meta-tag" style="color:var(--bad);border-color:rgba(255,107,129,.3)">${esc(item.error)}</span></div>` : ''}
    </div>
    <div class="model-size"><b>${item.size > 0 ? fmtBytes(item.size) : '大小未知'}</b><span>${item.actualSize ? '本地 ' + fmtBytes(item.actualSize) : item.bytesDone ? '已下 ' + fmtBytes(item.bytesDone) : '未下载'}</span></div>
    <div class="model-state">
      <span class="status-tag ${esc(item.status)}">${esc(statusText)}</span>
      ${action}
    </div>
    ${showBar ? `<div class="model-progress"><div class="progress slim"><div class="progress-fill" style="width:${Math.max(2, pct)}%"></div></div></div>` : ''}
  </div>`;
}

/* 缺少模型时一键定位：跳到模型库、必要时展开可选区，并高亮 / 滚动到缺失条目 */
function gotoMissingModels(prof) {
  const dests = new Set((prof?.missing || []).map((x) => String(x).replace(/\\/g, '/')));
  if (!dests.size) {
    setPage('models');
    return;
  }
  ui.modelFocus = dests;
  setPage('models');
  setTimeout(focusMissingModelRows, 180);
}
function focusMissingModelRows() {
  const dests = ui.modelFocus;
  if (!dests || !dests.size) return;
  const items = ui.models?.items || [];
  const missingOpt = items.some((i) => i.optional && dests.has(String(i.dest).replace(/\\/g, '/')));
  const opt = $('#optional-models-list');
  if (missingOpt && opt && opt.hidden) {
    opt.hidden = false;
    const tgl = $('#btn-toggle-optional');
    if (tgl) tgl.textContent = '收起';
  }
  let first = null;
  $$('.model-row').forEach((row) => {
    const item = items.find((i) => i.id === row.dataset.modelId);
    const hit = !!item && dests.has(String(item.dest).replace(/\\/g, '/'));
    row.classList.toggle('focus-missing', hit);
    if (hit && !first) first = row;
  });
  if (first) first.scrollIntoView({ block: 'center', behavior: 'smooth' });
  setTimeout(() => $$('.model-row.focus-missing').forEach((r) => r.classList.remove('focus-missing')), 6000);
  ui.modelFocus = null;
}

function renderModels() {
  const m = ui.models;
  if (!m) return;
  const core = m.items.filter((i) => !i.optional);
  const opt = m.items.filter((i) => i.optional);
  const ready = core.filter((i) => i.status === 'ready').length;
  const total = core.length;
  $('#models-ready').textContent = String(ready);
  $('#models-total').textContent = String(total);
  $('#models-ready-bar').style.width = total ? `${(ready / total) * 100}%` : '0%';
  $('#models-size-summary').textContent = `${fmtBytes(m.presentBytes)} / ${fmtBytes(m.totalBytes)} 核心模型`;
  $('#models-present').textContent = fmtBytes(m.presentBytes);
  $('#models-missing-count').textContent = String(m.missingCount);
  const conns = ui.settingsPayload?.settings?.conns ?? ui.settings?.conns ?? '--';
  $('#conns-display').textContent = String(conns);
  const badge = $('#nav-models-badge');
  if (m.missingCount > 0) {
    badge.hidden = false;
    badge.textContent = String(m.missingCount);
  } else {
    badge.hidden = true;
  }
  const list = $('#models-list');
  list.innerHTML = core.map(modelRow).join('') || `<div class="ex-empty">未读取到模型清单。</div>`;
  hydrateIcons(list);
  const optList = $('#optional-models-list');
  optList.innerHTML = opt.map(modelRow).join('') || `<div class="ex-empty">没有可选模型条目。</div>`;
  hydrateIcons(optList);
  renderDownloadPanel(ui.download || m.activeSnapshot);
}

function renderDownloadPanel(snap) {
  const panel = $('#download-panel');
  if (!snap || !snap.files || !snap.files.length) {
    panel.hidden = true;
    return;
  }
  panel.hidden = false;
  const active = !!snap.active;
  $('#dl-spinner').classList.toggle('done', !active);
  const cur = snap.files.find((f) => f.status === 'downloading');
  const doneCount = snap.files.filter((f) => f.status === 'done').length;
  const errCount = snap.files.filter((f) => f.status === 'error').length;
  const cancelCount = snap.files.filter((f) => f.status === 'cancelled').length;
  $('#dl-title-text').textContent = active
    ? cur
      ? `正在下载 ${cur.name}`
      : doneCount
      ? '准备下一个文件…'
      : '正在准备下载…'
    : cancelCount
    ? '下载已取消（分片保留，可继续续传）'
    : errCount
    ? `下载结束 · ${errCount} 个文件失败`
    : `下载完成 · ${doneCount} 个文件`;
  const total = Number(snap.total) || 0;
  const done = Number(snap.done) || 0;
  const pct = total > 0 ? clamp((done / total) * 100, 0, 100) : 0;
  $('#dl-stats').textContent = `${fmtBytes(done)} / ${fmtBytes(total)} · ${pct.toFixed(1)}%${
    active ? ` · ${fmtSpeed(snap.speedBps || 0)}${snap.etaS ? ` · 剩余 ${fmtDur(snap.etaS)}` : ''}` : ''
  }`;
  $('#dl-overall-bar').style.width = `${pct}%`;
  $('#btn-cancel-download').disabled = !active;
  const labels = {
    queued: '排队中',
    downloading: '下载中',
    verifying: 'sha256 校验中',
    done: '已完成',
    error: '失败',
    cancelled: '已取消',
  };
  const files = $('#dl-files');
  files.innerHTML = snap.files
    .map((f) => {
      const p = f.total > 0 ? clamp((f.done / f.total) * 100, 0, 100) : 0;
      const parts = f.partsTotal > 0 ? ` · 分片 ${f.partsDone}/${f.partsTotal}` : '';
      return `<div class="dl-file-row">
        <div class="dl-file-head"><span class="dl-file-name" title="${esc(f.name)}">${esc(f.name)}</span><span class="dl-file-pct">${labels[f.status] || f.status}${f.status === 'downloading' ? ' ' + p.toFixed(1) + '%' : ''}</span></div>
        <div class="progress slim" style="margin-top:0"><div class="progress-fill" style="width:${f.status === 'done' ? 100 : Math.max(p > 0 ? 2 : 0, p)}%"></div></div>
        <div class="dl-file-meta"><span>${fmtBytes(f.done)} / ${fmtBytes(f.total)}${f.mirror ? ' · ' + esc(f.mirror) : ''}${parts}</span><span class="err">${esc(f.error || '')}</span></div>
      </div>`;
    })
    .join('');
}

function handleDownloadSnapshot(snap) {
  if (!snap) return;
  const wasActive = !!ui.download?.active;
  ui.download = snap;
  renderDownloadPanel(snap);
  const now = Date.now();
  if (snap.active) {
    ui.downloadActiveSeen = true;
    if (ui.page === 'models' && now - ui.lastModelsRefresh > 800) {
      ui.lastModelsRefresh = now;
      refreshModels(true);
    }
  } else if (wasActive || ui.downloadActiveSeen) {
    ui.downloadActiveSeen = false;
    refreshModels(true);
    if (ui.page === 'models') renderDownloadPanel(snap);
    const doneCount = (snap.files || []).filter((f) => f.status === 'done').length;
    const errCount = (snap.files || []).filter((f) => f.status === 'error').length;
    const cancelled = (snap.files || []).filter((f) => f.status === 'cancelled').length;
    if (cancelled) toast('下载已取消，已下载分片保留在 .parts 目录', 'warn');
    else if (errCount) toast(`下载结束：${doneCount} 个完成，${errCount} 个失败`, 'error', 4600);
    else if (doneCount) toast(`模型下载完成（${doneCount} 个文件）`, 'ok');
  }
}

async function startDownload(ids) {
  if (ui.download?.active) {
    toast('已有下载任务正在运行', 'warn');
    return;
  }
  try {
    const snap = await bridge.invoke('start_download', { ids });
    ui.download = snap;
    ui.downloadActiveSeen = true;
    renderDownloadPanel(snap);
    if (ui.page === 'models') renderModels();
    toast('已开始下载 · 多镜像自动切换 + 断点续传', 'info');
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

async function downloadMissing() {
  if (!ui.models) return;
  const missing = ui.models.items.filter((i) => !i.optional && i.status !== 'ready');
  if (!missing.length) {
    toast('核心模型已全部就绪', 'ok');
    return;
  }
  await startDownload(missing.map((i) => i.id));
}

async function cancelDownload() {
  try {
    await bridge.invoke('cancel_download');
    toast('正在取消下载…', 'info');
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

/* ==========================================================================
   Runtime / Doctor / Logs
   ========================================================================== */
function renderRuntime(st) {
  if (!st) return;
  const list = $('#runtime-list');
  if (!list) return;
  const profiles = Object.values(st.profiles || {}).sort((a, b) => a.port - b.port);
  list.innerHTML = profiles
    .map((p) => {
      const missing = (p.missing || []).length;
      const isActive = st.active === p.id;
      const health = p.health;
      let healthText = '—';
      if (missing) healthText = `缺 ${missing} 个模型`;
      else if (health) {
        if (health.vramTotalMb) healthText = `显存 ${fmtGB(health.vramFreeMb)} / ${fmtGB(health.vramTotalMb)}`;
        else if (health.ready) healthText = '就绪';
      } else if (p.state === 'error') healthText = p.error || '异常';
      const running = p.state === 'ready' || p.state === 'loading';
      const stateLabel = { stopped: '未启动', loading: '加载中', ready: '就绪', error: '异常' }[p.state] || p.state;
      return `<div class="rt-row ${isActive ? 'active' : ''}">
        <span class="rt-dot ${esc(p.state)}"></span>
        <div class="rt-main">
          <div class="rt-name">${esc(p.label)}<span class="pc-tag">${esc(stateLabel)}</span><em>${(p.mode === 'i2v' ? '图生视频' : p.mode === 't2v' ? '文生视频' : p.mode === 'image' ? '图像生成' : '参考生视频')} · 端口 ${p.port}${p.pid ? ' · 进程 ' + p.pid : ''}</em></div>
          <div class="rt-meta" title="${esc(p.note || '')}">${p.mode === 'image' ? '图像模型' : `${p.steps} 步 · 引导强度 ${p.cfg}`}</div>
        </div>
        <div class="rt-health ${missing || p.state === 'error' ? 'warn' : ''}" title="${esc(p.error || p.note || '')}">${esc(healthText)}</div>
        <div class="rt-actions">
          ${
            running
              ? `<button class="mini-btn" data-rt-action="stop" data-id="${esc(p.id)}" type="button">停止</button>`
              : `<button class="mini-btn" data-rt-action="start" data-id="${esc(p.id)}" type="button" ${missing ? 'disabled' : ''}>${missing ? '缺文件' : '启动'}</button>`
          }
          <button class="mini-btn" data-rt-action="log" data-id="${esc(p.id)}" type="button">日志</button>
        </div>
      </div>`;
    })
    .join('');

  const sig = profiles.map((p) => `${p.id}:${p.label}`).join('|');
  if (sig !== ui.logOptionsSig) {
    ui.logOptionsSig = sig;
    const sel = $('#log-profile');
    sel.innerHTML = profiles.map((p) => `<option value="${esc(p.id)}">${esc(p.label)} · ${p.mode === 'i2v' ? '图生视频' : p.mode === 't2v' ? '文生视频' : p.mode === 'image' ? '图像生成' : '参考生视频'}</option>`).join('');
    if (!ui.logProfile || !st.profiles?.[ui.logProfile]) {
      ui.logProfile = st.active || profiles[0]?.id || null;
    }
    if (ui.logProfile) sel.value = ui.logProfile;
  }
  renderDoctor();
}

function renderDoctor() {
  const grid = $('#doctor-grid');
  if (!grid) return;
  const doctorBtn = $('#btn-doctor-refresh');
  const telaOk = !!ui.status?.telaOk;
  if (doctorBtn) doctorBtn.disabled = !telaOk;
  if (!telaOk) {
    grid.innerHTML = `<div class="hint">tela.exe 未安装。安装或指定 tela.exe 后，点击「重新检测」检测显卡、CUDA、视频组件与模型目录。</div>`;
    return;
  }
  if (ui.doctorError) {
    grid.innerHTML = `<div class="doc-error">${esc(ui.doctorError)}</div>`;
    return;
  }
  if (!ui.doctor) {
    grid.innerHTML = `<div class="hint">点击「重新检测」检测显卡、CUDA、视频组件与模型目录</div>`;
    return;
  }
  const d = ui.doctor;
  const missingComps = d.models?.missing_components || [];
  const okBool = (b) => (b ? 'ok' : 'bad');
  const cards = [
    ['引擎版本', d.version || '--', 'ok'],
    ['CUDA 版本', d.build?.cuda_toolkit || '--', 'ok'],
    ['显卡', d.gpu?.name || (d.gpu?.ok ? '可用' : '不可用'), okBool(!!d.gpu?.ok)],
    ['显卡架构', d.gpu?.ok ? `sm_${d.gpu.cc}` : d.gpu?.support || '--', okBool(!!d.gpu?.ok)],
    ['显存', d.gpu?.vram_total_mb ? `${fmtGB(d.gpu.vram_total_mb)} · 可用 ${fmtGB(d.gpu.vram_free_mb)}` : '--', okBool(!!d.gpu?.ok)],
    ['视频组件', `${d.media?.ffmpeg ? '可用' : '缺失'} / ${d.media?.ffprobe ? '可用' : '缺失'}`, okBool(!!d.media?.ffmpeg)],
    ['模型目录', d.models?.dir || '--', okBool(!missingComps.length)],
    ['缺少的模型', missingComps.join(', ') || '无', okBool(!missingComps.length)],
    ['缓存目录', d.cache?.dir || '--', okBool(!!d.cache?.writable)],
    ['系统内存', d.host?.ram_total_mb ? `${fmtGB(d.host.ram_total_mb)} · 可用 ${fmtGB(d.host.ram_avail_mb)}` : '--', 'ok'],
  ];
  grid.innerHTML = cards
    .map(
      ([label, val, cls]) =>
        `<div class="doc-card" title="${esc(val)}"><span>${esc(label)}</span><b class="${cls}">${esc(val)}</b></div>`
    )
    .join('');
}

async function loadDoctor(showToast = false) {
  const btn = $('#btn-doctor-refresh');
  btn.disabled = true;
  btn.textContent = '检测中…';
  try {
    ui.doctor = await bridge.invoke('run_doctor');
    ui.doctorError = null;
  } catch (e) {
    ui.doctor = null;
    ui.doctorError = cleanErr(e);
    if (showToast) toast('环境诊断失败: ' + ui.doctorError, 'error', 4600);
  } finally {
    btn.disabled = false;
    btn.textContent = '重新检测';
    renderDoctor();
  }
}

async function fetchLog(force = false) {
  if (ui.page !== 'logs') return;
  const id = ui.logProfile;
  if (!id) return;
  try {
    const text = await bridge.invoke('get_log_tail', { profileId: id, maxChars: 40000 });
    if (force || text !== ui.logText) {
      ui.logText = text;
      const pre = $('#log-view');
      pre.textContent = text || `暂无日志（该加速方案尚未启动过）`;
      if ($('#log-autoscroll').checked) pre.scrollTop = pre.scrollHeight;
    }
  } catch (e) {
    $('#log-view').textContent = '读取日志失败: ' + cleanErr(e);
  }
}

/* ==========================================================================
   Settings
   ========================================================================== */
function applyAppearanceFromSettings(s) {
  if (!s) return;
  document.body.dataset.accent = s.accent || 'cyan';
  document.body.classList.toggle('bg-fx-off', s.backgroundFx === false);
  document.body.classList.toggle('reduce-motion', !!s.reduceMotion);
}

async function loadSettings(showToast = false) {
  try {
    const payload = await bridge.invoke('get_settings');
    ui.settingsPayload = payload;
    ui.dirChoices = {};
    try {
      ui.gpus = (await bridge.invoke('list_gpus')) || [];
    } catch (_) {
      ui.gpus = [];
    }
    applyAppearanceFromSettings(payload.settings);
    fillSettingsForm(payload);
    if (showToast) toast('已重新读取设置', 'info', 1800);
  } catch (e) {
    toast('读取设置失败: ' + cleanErr(e), 'error');
  }
}

function renderGpuOptions(selected = 0) {
  const sel = $('#set-gpu-device');
  if (!sel) return;
  const gpus = ui.gpus || [];
  const gb = (mb) => (mb ? ` · ${Math.round(mb / 1024)} GB` : '');
  const first = gpus.find((g) => Number(g.index) === 0) || gpus[0];
  const opts = [
    `<option value="0">${first ? `默认显卡（显卡 0 · ${esc(first.name)}${gb(first.totalMb)}）` : '自动（默认显卡）'}</option>`,
  ];
  gpus
    .filter((g) => Number(g.index) > 0)
    .forEach((g) => {
      opts.push(`<option value="${Number(g.index)}">显卡 ${Number(g.index)} · ${esc(g.name)}${gb(g.totalMb)}</option>`);
    });
  sel.innerHTML = opts.join('');
  const want = String(Number(selected) || 0);
  sel.value = [...sel.options].some((o) => o.value === want) ? want : '0';
  sel.disabled = gpus.length === 0;
}

function fillSettingsForm(payload) {
  const s = payload.settings || {};
  $('#set-tela-exe').value = s.telaExe || '';
  $('#set-port').value = s.portBase || 18760;
  $('#set-conns').value = s.conns || 16;
  const installCmd = payload.installHint || 'irm https://raw.githubusercontent.com/sfumato-ai/tela/main/install.ps1 | iex';
  $('#install-cmd').textContent = installCmd;
  $('#install-cmd').title = installCmd;
  $$('#accent-row .accent-swatch').forEach((b) => b.classList.toggle('active', b.dataset.accent === (s.accent || 'cyan')));
  $('#set-bgfx').dataset.on = s.backgroundFx === false ? 'false' : 'true';
  $('#set-motion').dataset.on = s.reduceMotion ? 'true' : 'false';
  $('#set-vram-budget').value = s.vramBudget || '';
  $('#set-ram-budget').value = s.ramBudget || '';
  $('#set-spill-dir').value = s.spillDir || '';
  $('#set-sound').dataset.on = s.completionSound === false ? 'false' : 'true';
  renderGpuOptions(Number(s.gpuDevice) || 0);
  $('#about-version').textContent = ui.status?.appVersion || '1.0.0';
  renderPathTable();
}

function renderPathTable() {
  const payload = ui.settingsPayload;
  if (!payload) return;
  const p = payload.paths || {};
  const s = payload.settings || {};
  const cur = (id) => ($(id)?.value || '').trim();
  const pickState = (id, key, resolved) => {
    const c = cur(id);
    const saved = String(s[key] || '').trim();
    if (c && c !== saved) return { val: c, tag: ['ok', '已选择 · 待保存'] };
    if (saved) return { val: resolved, tag: ['ok', '自定义'] };
    return { val: resolved, tag: null };
  };
  const dirState = (kind, key, resolved) => {
    const chosen = ui.dirChoices[kind];
    const saved = String(s[key] || '').trim();
    if (chosen) {
      return chosen !== saved
        ? { val: chosen, tag: ['ok', '已选择 · 待保存'] }
        : { val: resolved, tag: ['ok', '自定义'] };
    }
    if (saved) return { val: resolved, tag: ['ok', '自定义'] };
    return { val: resolved, tag: null };
  };
  const row = (label, val, cls, text, pick, title) => `<div class="path-row ${pick ? 'pickable' : ''}"${pick ? ` data-pick="${pick}" title="${esc(title || '点击选择目录')}"` : ''}>
      <span class="path-label">${esc(label)}</span>
      <span class="path-val" title="${esc(val)}">${esc(val || '--')}</span>
      <span class="exists-tag ${cls}">${esc(text)}</span>
      ${pick ? '<span class="row-pick"><span class="ico" data-icon="folder"></span></span>' : ''}
    </div>`;

  let rows = '';
  const tela = pickState('#set-tela-exe', 'telaExe', p.telaExe);
  const telaTag = tela.tag || (p.telaExists ? ['ok', '自动探测'] : ['bad', '缺失']);
  rows += row('tela.exe', tela.val, telaTag[0], telaTag[1], 'tela', '点击选择 tela.exe');

  rows += row('安装目录', p.installDir, 'ok', '预设 / 资源');
  rows += row('视频组件', p.ffmpeg, p.ffmpegExists ? 'ok' : 'bad', p.ffmpegExists ? '可用' : '未找到');

  const models = dirState('models', 'modelsDir', p.models);
  const modelsTag = models.tag || (p.modelsExists ? ['ok', '默认可写'] : ['bad', '缺失']);
  rows += row('模型目录', models.val, modelsTag[0], modelsTag[1], 'models', '点击选择模型目录');
  (p.modelRoots || []).slice(1).forEach((r) => {
    rows += row('ComfyUI 回退', r, 'ok', '只读');
  });

  const outputs = dirState('outputs', 'outputsDir', p.outputs);
  const outputsTag = outputs.tag || ['ok', '默认归档'];
  rows += row('输出目录', outputs.val, outputsTag[0], outputsTag[1], 'outputs', '点击选择输出目录');

  const cache = dirState('cache', 'cacheDir', p.cache);
  const cacheTag = cache.tag || ['ok', '默认缓存'];
  rows += row('缓存目录', cache.val, cacheTag[0], cacheTag[1], 'cache', '点击选择缓存目录');

  const logs = dirState('logs', 'logsDir', p.logs);
  const logsTag = logs.tag || ['ok', '应用日志'];
  rows += row('日志目录', logs.val, logsTag[0], logsTag[1], 'logs', '点击选择日志目录');

  const ex = dirState('examples', 'examplesDir', p.examples);
  const exHas = !!ui.dirChoices.examples || !!String(s.examplesDir || '').trim();
  const exTag = ex.tag || (p.examplesExists ? ['ok', '已启用'] : ['bad', '可选 · 未启用']);
  rows += row('示例目录', exHas ? ex.val : (p.examplesExists ? p.examples : '未启用（可选）'), exTag[0], exTag[1], 'examples', '点击选择示例目录（可选）');

  rows += p.manifestExists
    ? row('模型清单', p.manifest, 'ok', '自定义')
    : row('模型清单', '内置 models.json（随应用打包）', 'ok', '内置');
  $('#path-table').innerHTML = rows;
  hydrateIcons($('#path-table'));

  const telaCur = cur('#set-tela-exe');
  const savedTela = String(s.telaExe || '').trim();
  if (telaCur && telaCur !== savedTela) $('#tela-detect-note').textContent = '已选择 · 待保存';
  else if (p.telaExists) $('#tela-detect-note').textContent = savedTela ? '使用手动指定的 tela.exe' : '自动探测成功';
  else $('#tela-detect-note').textContent = '留空自动探测';

  const cands = payload.candidates || [];
  $('#candidate-row').innerHTML = cands.length
    ? cands.map((c) => `<button class="cand-chip" data-cand="${esc(c)}" type="button">${esc(c)}</button>`).join('')
    : `<span class="hint">未检测到 tela.exe，默认安装位置：${esc(payload.detectedTela || '%LOCALAPPDATA%\\tela\\bin\\tela.exe')}</span>`;
  const targetDir =
    ui.installDirChoice || String(s.installDir || '').trim() || payload.defaultInstallDir || '%LOCALAPPDATA%\\tela';
  $('#tela-install-target').textContent = targetDir;
  $('#tela-install-target').title = targetDir;
  const telaPending = !!cur('#set-tela-exe') && cur('#set-tela-exe') !== String(s.telaExe || '').trim();
  $('#tela-missing-banner').hidden = p.telaExists || telaPending;
  const installPending = !!ui.installDirChoice && ui.installDirChoice !== String(s.installDir || '').trim();
  const dirPending = Object.keys(ui.dirChoices).length > 0;
  const pendingHint = $('#paths-pending-hint');
  if (pendingHint) {
    const pendingAny = telaPending || installPending || dirPending;
    pendingHint.textContent = pendingAny ? '有未保存的路径变更' : '目录变更后点击保存生效';
    pendingHint.classList.toggle('warn', pendingAny);
  }
  renderInstallPanel();
}

async function saveSettings() {
  const btn = $('#btn-save-settings');
  const settings = {
    ...(ui.settingsPayload?.settings || {}),
    conns: clamp(Number($('#set-conns').value) || 16, 1, 64),
    portBase: clamp(Number($('#set-port').value) || 18760, 1024, 60000),
    accent: $('#accent-row .accent-swatch.active')?.dataset.accent || 'cyan',
    backgroundFx: $('#set-bgfx').dataset.on === 'true',
    reduceMotion: $('#set-motion').dataset.on === 'true',
    vramBudget: $('#set-vram-budget').value || '',
    ramBudget: $('#set-ram-budget').value || '',
    spillDir: $('#set-spill-dir').value.trim(),
    gpuDevice: Number($('#set-gpu-device')?.value) || 0,
    completionSound: $('#set-sound')?.dataset.on === 'true',
  };
  const old = btn.innerHTML;
  btn.disabled = true;
  btn.textContent = '保存中…';
  try {
    const res = await bridge.invoke('update_settings', { settings });
    ui.settingsPayload = res;
    applyAppearanceFromSettings(res.settings);
    fillSettingsForm(res);
    await Promise.allSettled([refreshStatus({ spin: true }), refreshModels(true), loadExamples(), loadRefmods(), refreshHistory()]);
    toast('设置已保存并应用', 'ok');
  } catch (e) {
    toast('保存失败: ' + cleanErr(e), 'error', 4600);
  } finally {
    btn.disabled = false;
    btn.innerHTML = old;
    hydrateIcons(btn);
  }
}

async function saveDirectories() {
  const base = ui.settingsPayload?.settings || {};
  const pickDir = (kind, key) =>
    ui.dirChoices[kind] != null ? ui.dirChoices[kind] : base[key] || '';
  const settings = {
    ...base,
    telaExe: $('#set-tela-exe').value.trim(),
    installDir: ui.installDirChoice != null ? ui.installDirChoice : base.installDir || '',
    modelsDir: pickDir('models', 'modelsDir'),
    outputsDir: pickDir('outputs', 'outputsDir'),
    cacheDir: pickDir('cache', 'cacheDir'),
    logsDir: pickDir('logs', 'logsDir'),
    examplesDir: pickDir('examples', 'examplesDir'),
  };
  const btn = $('#btn-save-paths');
  try {
    btn.disabled = true;
    const res = await bridge.invoke('update_settings', { settings });
    ui.settingsPayload = res;
    ui.dirChoices = {};
    ui.installDirChoice = null;
    fillSettingsForm(res);
    await Promise.allSettled([refreshStatus({ spin: true }), refreshModels(true), loadExamples(), loadRefmods(), refreshHistory()]);
    toast('目录设置已保存并应用', 'ok');
  } catch (e) {
    toast('保存失败: ' + cleanErr(e), 'error', 4600);
  } finally {
    btn.disabled = false;
  }
}

async function browseTelaExe() {
  try {
    const f = await bridge.invoke('pick_tela_exe');
    if (f) {
      $('#set-tela-exe').value = f;
      renderPathTable();
    }
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

function telaCompatBlocked() {
  const c = ui.settingsPayload?.telaCompat;
  return !!(c && !c.ok);
}

function renderTelaCompat() {
  const c = ui.settingsPayload?.telaCompat;
  const note = $('#tela-compat-note');
  if (!note) return;
  if (!c) {
    note.hidden = true;
    return;
  }
  note.hidden = false;
  if (c.ok) {
    const bits = [];
    if (c.gpuName) bits.push(c.gpuName);
    if (c.computeCap) bits.push('算力 ' + c.computeCap);
    if (c.driverCuda) bits.push('驱动 CUDA ' + c.driverCuda);
    note.className = 'tmb-compat';
    note.textContent = `将下载适配当前显卡的官方版本${bits.length ? ' · ' + bits.join(' · ') : ''}`;
  } else {
    note.className = 'tmb-compat bad';
    note.textContent = c.reason || '当前机器不满足 tela 运行要求';
  }
}

function renderInstallPanel() {
  const panel = $('#tela-install-panel');
  if (!panel) return;
  const inst = ui.install;
  const btn = $('#btn-download-tela');
  const active = !!(inst && inst.active);
  const blocked = telaCompatBlocked();
  if (btn) {
    btn.disabled = active || blocked;
    btn.title = blocked ? (ui.settingsPayload?.telaCompat?.reason || '') : '';
    btn.innerHTML = active
      ? '<span class="ico" data-icon="download"></span>正在下载…'
      : blocked
      ? '<span class="ico" data-icon="alert"></span>当前显卡不兼容'
      : '<span class="ico" data-icon="download"></span>下载 tela';
    hydrateIcons(btn);
  }
  renderTelaCompat();
  if (!inst || inst.phase === 'done') {
    panel.hidden = true;
    return;
  }
  panel.hidden = false;
  panel.classList.toggle('error', inst.phase === 'error');
  const title = $('#tela-install-title');
  const pct = $('#tela-install-pct');
  const bar = $('#tela-install-bar');
  const text = $('#tela-install-text');
  if (inst.phase === 'error') {
    title.textContent = 'tela 下载失败';
    pct.textContent = '';
    bar.style.width = '0%';
    text.textContent = inst.error || '未知错误';
    text.classList.add('tip-err');
    return;
  }
  text.classList.remove('tip-err');
  const pctVal = Math.max(0, Math.min(100, Number(inst.pct) || 0));
  title.textContent =
    inst.phase === 'extracting'
      ? '正在解压并安装 tela…'
      : inst.phase === 'starting'
      ? '正在准备下载 tela…'
      : `正在下载官方 tela 安装包`;
  pct.textContent = inst.phase === 'extracting' ? '' : `${pctVal.toFixed(0)}%`;
  bar.style.width = `${inst.phase === 'extracting' ? 100 : pctVal}%`;
  text.textContent = inst.text || '';
}

function handleInstallProgress(p) {
  if (!p) return;
  if (p.phase === 'downloading') {
    ui.install = { ...(ui.install || {}), active: true, phase: 'downloading', pct: p.pct || 0, text: p.text || '', variant: p.variant || null };
  } else if (p.phase === 'extracting') {
    ui.install = { ...(ui.install || {}), active: true, phase: 'extracting', pct: 100, text: p.text || '正在解压安装包…', variant: p.variant || null };
  } else if (p.phase === 'error') {
    if (ui.install?.active) {
      ui.install = { active: false, phase: 'error', pct: 0, error: p.error || '下载失败' };
    }
  } else if (p.phase === 'done') {
    return;
  }
  renderInstallPanel();
}

async function startInstallTela() {
  if (ui.install?.active) {
    setPage('settings');
    return;
  }
  if (telaCompatBlocked()) {
    toast(`无法安装 tela：${ui.settingsPayload?.telaCompat?.reason || '当前机器不兼容'}`, 'error', 5600);
    setPage('runtime');
    return;
  }
  setPage('settings');
  ui.install = { active: true, phase: 'starting', pct: 0, text: '正在连接下载服务器…', error: null };
  renderInstallPanel();
  try {
    const installDir = ui.installDirChoice || String(ui.settingsPayload?.settings?.installDir || '').trim();
    const res = await bridge.invoke('install_tela', { variant: 'auto', installDir });
    ui.install = { active: false, phase: 'done', pct: 100, exePath: res.exePath, installDir: res.installDir, variant: res.variant };
    ui.installDirChoice = null;
    renderInstallPanel();
    toast(`tela 安装完成：${res.exePath}`, 'ok', 4600);
    await loadSettings(false);
    await refreshStatus({ spin: true });
  } catch (e) {
    ui.install = { active: false, phase: 'error', pct: 0, error: cleanErr(e) };
    renderInstallPanel();
    toast('tela 下载失败: ' + cleanErr(e), 'error', 4600);
  }
}

async function loadRefmods() {
  try {
    ui.refmods = await bridge.invoke('list_refmods');
  } catch (_) {
    ui.refmods = [];
  }
  renderRefmodUI();
}

/* ==========================================================================
   Sidebar collapse
   ========================================================================== */
const SIDEBAR_KEY = 'tela.sidebarCollapsed';

function applySidebarCollapsed(collapsed) {
  document.body.classList.toggle('sidebar-collapsed', collapsed);
  const btn = $('#btn-sidebar-toggle');
  if (btn) {
    const label = collapsed ? '展开菜单' : '收起菜单';
    btn.title = label;
    btn.setAttribute('aria-label', label);
  }
}

function sidebarPreference() {
  try { return localStorage.getItem(SIDEBAR_KEY); } catch (_) { return null; }
}

function initSidebarCollapse() {
  const pref = sidebarPreference();
  const collapsed = pref === null ? window.innerWidth <= 1100 : pref === '1';
  applySidebarCollapsed(collapsed);
  window.addEventListener('resize', () => {
    if (sidebarPreference() === null) applySidebarCollapsed(window.innerWidth <= 1100);
  });
}

/* ==========================================================================
   Navigation / Toast
   ========================================================================== */
function setPage(name) {
  if (!PAGE_META[name]) return;
  ui.page = name;
  document.body.classList.toggle('studio-page', name === 'studio');
  $$('#nav .nav-item').forEach((b) => b.classList.toggle('active', b.dataset.page === name));
  $$('.page').forEach((p) => p.classList.toggle('active', p.id === 'page-' + name));
  $('#page-title').textContent = PAGE_META[name].title;
  $('#page-subtitle').textContent = PAGE_META[name].sub;
  $('#page-scroll').scrollTo({ top: 0 });
  if (name === 'examples') renderExamples();
  if (name === 'models') {
    refreshModels(true);
    renderModels();
  }
  if (name === 'runtime') {
    renderPathTable();
    renderInstallPanel();
    renderRuntime(ui.status);
    if (ui.status?.telaOk && !ui.doctor && !ui.doctorError) loadDoctor(false);
    else renderDoctor();
  }
  if (name === 'logs') {
    renderRuntime(ui.status);
    fetchLog(true);
  }
  if (name === 'settings') loadSettings(false);
}

function toast(msg, kind = 'info', ms = 3600) {
  const stack = $('#toast-stack');
  if (!stack) return;
  const el = document.createElement('div');
  el.className = 'toast ' + kind;
  const icon = kind === 'ok' ? 'check' : kind === 'error' ? 'alert' : kind === 'warn' ? 'alert' : 'info';
  el.innerHTML = `<span class="ico" data-icon="${icon}"></span><div>${esc(msg)}</div>`;
  hydrateIcons(el);
  stack.appendChild(el);
  setTimeout(() => {
    el.classList.add('out');
    setTimeout(() => el.remove(), 300);
  }, ms);
}

/* ==========================================================================
   Event binding
   ========================================================================== */

/* ==========================================================================
   Image workbench (Ideogram 4.6)
   ========================================================================== */
const IMG_SIZE_LABELS = {
  '1024x1024': '1:1',
  '1024x1408': '3:4',
  '1408x1024': '4:3',
  '1024x1536': '2:3',
  '1536x1024': '3:2',
  '2048x2048': '1:1',
};

function renderImageRefs() {
  const wrap = $('#img-ref-list');
  if (!wrap) return;
  const refs = ui.images.refs;
  wrap.innerHTML = refs
    .map(
      (r, i) => `<div class="ref-card" data-idx="${i}">
        <div class="ref-media"><img src="${esc(r.url)}" alt="" draggable="false"><span class="ref-idx">${i + 1}</span>
          <div class="ref-actions">
            <button data-img-ref-remove class="rm" title="移除" type="button"><span class="ico" data-icon="x"></span></button>
          </div>
        </div>
        <div class="ref-name" title="${esc(r.name)}">${esc(r.name)}</div>
      </div>`
    )
    .join('');
  hydrateIcons(wrap);
  const n = refs.length;
  const refEmpty = $('#img-ref-empty');
  if (refEmpty) refEmpty.hidden = n > 0;
  const snapBlock = $('#img-snapback-block');
  if (snapBlock) snapBlock.hidden = n === 0;
  const multi = n > 1;
  $$('#img-snapback-seg button').forEach((b) => {
    b.disabled = multi;
    b.classList.toggle('active', b.dataset.snap === (multi ? 'off' : ui.images.snapback));
  });
  if (multi) ui.images.snapback = 'off';
  const lockBg = n === 1 && ui.images.snapback === 'on';
  const seg = $('#img-size-seg');
  if (seg) seg.classList.toggle('is-disabled', lockBg);
  const note = $('#img-size-note');
  if (note) {
    note.textContent = lockBg
      ? '锁定原背景时自动按原图尺寸输出'
      : multi
      ? '多图融合按所选尺寸输出（背景自由重绘）'
      : '';
  }
  const modeNote = $('#img-mode-note');
  if (modeNote) {
    modeNote.textContent = n
      ? '改图：说明要改什么，以及需要保持不变的部分'
      : '直接描述画面内容、风格与文字';
  }
  const snapNote = $('#img-snapback-note');
  if (snapNote) {
    snapNote.textContent = multi
      ? '多图融合时固定为自由重绘'
      : '单图改图时决定未修改区域是否保持原样';
  }
  updateImageBusy();
}

function renderImageResults() {
  const gallery = $('#img-gallery');
  const empty = $('#img-empty');
  if (!gallery || !empty) return;
  const items = ui.images.results || [];
  if (!items.length) {
    empty.hidden = false;
    gallery.hidden = true;
    gallery.innerHTML = '';
    $('#img-result-meta').textContent = '';
    return;
  }
  empty.hidden = true;
  gallery.hidden = false;
  gallery.innerHTML = items
    .map(
      (it) => `<figure class="img-result-item">
        <div class="img-result-media"><img src="${esc(bridge.asset(it.path))}" alt="" draggable="false"></div>
        <figcaption>
          <span class="img-result-name" title="${esc(it.path)}">${esc(it.name)}</span>
          <span class="img-result-size">${fmtBytes(it.size)}</span>
          <button class="mini-btn" data-img-open="${esc(it.path)}" type="button">打开位置</button>
        </figcaption>
      </figure>`
    )
    .join('');
  const m = ui.images.meta;
  $('#img-result-meta').textContent = m
    ? `${m.mode === 'edit' ? '改图' : '文生图'} · ${m.outputSize || ''} · ${fmtDur((m.elapsedMs || 0) / 1000)}`
    : '';
}

function renderImageAvailability() {
  const prof = imgCurrentProfile();
  const box = $('#img-missing');
  if (!box) return;
  const missing = prof?.missing || [];
  if (prof && missing.length) {
    box.hidden = false;
    $('#img-missing-text').textContent = `缺少 ${missing.length} 个图像模型文件：${missing.map((m) => basename(m)).join('、')}`;
  } else {
    box.hidden = true;
  }
  updateImageBusy();
}

function updateImageBusy() {
  const btn = $('#btn-image-generate');
  if (!btn) return;
  const prof = imgCurrentProfile();
  const missing = (prof?.missing || []).length > 0;
  btn.disabled = ui.images.busy || missing;
  btn.classList.toggle('busy', ui.images.busy);
  $('#img-gen-label').textContent = ui.images.busy ? '正在生成图像…' : '生成图像';
  const hint = $('#img-gen-hint');
  if (hint) {
    const cfg = imgCfg();
    hint.textContent = ui.images.busy
      ? `本地引擎正在生成，${cfg.note}`
      : ui.images.refs.length
      ? '参考图改图 · 首次使用会自动加载图像模型'
      : imgProfileId() === 'img_h3_hd'
      ? '首次使用会自动加载超清图像模型（约 12 GB）'
      : '首次使用会自动加载图像模型（约 9 GB）';
  }
}

async function pickImageRefs() {
  try {
    const picks = await bridge.invoke('pick_media', { kind: 'image' });
    if (!picks || !picks.length) return;
    let added = 0;
    for (const p of picks) {
      if ((p.kind || kindFromExt(p.path)) !== 'image') continue;
      if (ui.images.refs.length >= 4) {
        toast('参考图片最多 4 张', 'warn');
        break;
      }
      ui.images.refs.push(mediaItem(p));
      added++;
    }
    if (added) renderImageRefs();
  } catch (e) {
    toast(cleanErr(e), 'error');
  }
}

async function startImageGenerate() {
  if (ui.images.busy) return;
  primeAudio();
  const prof = imgCurrentProfile();
  if (prof && (prof.missing || []).length) {
    toast(`缺少 ${prof.missing.length} 个图像模型文件，已在模型库中定位`, 'warn');
    gotoMissingModels(prof);
    return;
  }
  const prompt = $('#img-prompt').value.trim();
  if (!prompt) {
    toast('请先填写画面描述', 'warn');
    $('#img-prompt').focus();
    return;
  }
  const nRefs = ui.images.refs.length;
  const snapbackOn = nRefs === 1 && ui.images.snapback === 'on';
  const seedVal = Number($('#img-seed').value);
  const stepsVal = Math.max(1, Math.min(imgProfileId() === 'img_h3_hd' ? 20 : 40, Math.round(Number($('#img-steps').value) || imgCfg().defaultSteps)));
  const countVal = Math.max(1, Math.min(4, Number($('#img-count').value) || 1));
  ui.images.busy = true;
  updateImageBusy();
  try {
    const res = await bridge.invoke('generate_image', {
      request: {
        prompt,
        profileId: imgProfileId(),
        size: snapbackOn ? null : ui.images.size,
        seed: Number.isFinite(seedVal) ? Math.trunc(seedVal) : -1,
        steps: stepsVal,
        n: countVal,
        refs: ui.images.refs.map((r) => r.path),
        snapback: snapbackOn,
      },
    });
    ui.images.results = res.items || [];
    ui.images.meta = res;
    renderImageResults();
    playChime(true);
    toast(`已生成 ${res.items?.length || 0} 张图像 · ${fmtDur((res.elapsedMs || 0) / 1000)}`, 'ok', 4200);
  } catch (e) {
    playChime(false);
    toast('图像生成失败：' + cleanErr(e), 'error', 6800);
  } finally {
    ui.images.busy = false;
    updateImageBusy();
  }
}

/* ==========================================================================
   Model quantization (tela quantize)
   ========================================================================== */
function updateQuantPlaceholder() {
  const src = $('#quant-input')?.value || '';
  const fmt = $('#quant-format .active')?.dataset.format || 'int4';
  const inp = $('#quant-out-name');
  if (!inp) return;
  const stem = src.replace(/\.safetensors$/i, '');
  inp.placeholder = stem ? `自动生成：${stem}-${fmt}.safetensors` : '自动生成';
}

async function loadQuantSources() {
  const cp = $('#quant-input');
  const lora = $('#quant-lora');
  if (!cp || !lora) return;
  try {
    const res = await bridge.invoke('list_quant_sources');
    ui.quant.sources = res;
    const cps = res.checkpoints || [];
    const loras = res.loras || [];
    cp.innerHTML = cps.length
      ? cps.map((c) => `<option value="${esc(c.name)}">${esc(c.name)} · ${fmtBytes(c.size)}</option>`).join('')
      : '<option value="">未找到可量化的模型（请先下载模型）</option>';
    lora.innerHTML =
      '<option value="">不合并</option>' +
      loras.map((l) => `<option value="${esc(l.name)}">${esc(l.name)} · ${fmtBytes(l.size)}</option>`).join('');
    $('#quant-out-name').value = '';
    updateQuantPlaceholder();
    const startBtn = $('#btn-quantize-start');
    if (startBtn) startBtn.disabled = !cps.length || ui.quant.busy;
  } catch (e) {
    toast('读取可量化模型失败：' + cleanErr(e), 'error');
  }
}

function setQuantBusy(busy) {
  ui.quant.busy = busy;
  const startBtn = $('#btn-quantize-start');
  const closeBtn = $('#btn-quantize-close');
  const cancelBtn = $('#btn-quantize-cancel');
  if (startBtn) {
    startBtn.disabled = busy || !$('#quant-input')?.value;
    $('#quant-start-label').textContent = busy ? '正在量化…' : '开始量化';
  }
  if (closeBtn) closeBtn.disabled = busy;
  if (cancelBtn) cancelBtn.disabled = busy;
}

async function startQuantize() {
  if (ui.quant.busy) return;
  const input = $('#quant-input')?.value || '';
  if (!input) {
    toast('请先选择要量化的源模型', 'warn');
    return;
  }
  const format = $('#quant-format .active')?.dataset.format || 'int4';
  const lora = $('#quant-lora')?.value || '';
  const outName = $('#quant-out-name')?.value.trim() || '';
  setQuantBusy(true);
  try {
    const res = await bridge.invoke('quantize_model', {
      input,
      format,
      lora: lora || null,
      outName: outName || null,
    });
    toast(`量化完成：${res.name}（${fmtBytes(res.size)}）`, 'ok', 6000);
    $('#quantize-modal').hidden = true;
    refreshModels(true);
  } catch (e) {
    toast('量化失败：' + cleanErr(e), 'error', 7200);
  } finally {
    setQuantBusy(false);
  }
}

function openQuantizeModal() {
  $('#quantize-modal').hidden = false;
  setQuantBusy(false);
  loadQuantSources();
}

/* 图像方案：Ideogram 4.6（像素档）与 H3 超清（megapixel 档） */
const IMG_PROFILES = {
  img_ideogram: {
    sizes: [
      ['1024x1024', '1:1 · 1024²'],
      ['1024x1408', '3:4 · 竖版'],
      ['1408x1024', '4:3 · 横版'],
      ['1024x1536', '2:3 · 长竖'],
      ['1536x1024', '3:2 · 长横'],
      ['2048x2048', '2K · 2048²'],
    ],
    defaultSize: '1024x1024',
    defaultSteps: 12,
    note: '1K 约数秒、2K 约十几秒',
  },
  img_h3_hd: {
    sizes: [
      ['4mp', '4MP · 约 2000²'],
      ['8mp', '8MP · 约 2900²'],
      ['12mp', '12MP · 约 3500²'],
      ['16mp', '16MP · 约 4000² 极限'],
    ],
    defaultSize: '4mp',
    defaultSteps: 6,
    note: '6 步原生出大图，4MP 约十几秒、16MP 约一分钟',
  },
};
const imgProfileId = () => (IMG_PROFILES[ui.images.profile] ? ui.images.profile : 'img_ideogram');
const imgCfg = () => IMG_PROFILES[imgProfileId()];
const imgCurrentProfile = () => ui.status?.profiles?.[imgProfileId()];

/* 按当前图像方案渲染尺寸档、步数与提示；切方案时把尺寸/步数重置为该方案默认值 */
function renderImageProfileUI() {
  const cfg = imgCfg();
  const seg = $('#img-size-seg');
  if (seg) {
    if (!cfg.sizes.some(([v]) => v === ui.images.size)) ui.images.size = cfg.defaultSize;
    seg.innerHTML = cfg.sizes
      .map(([v, label]) => `<button data-size="${v}" class="${v === ui.images.size ? 'active' : ''}" type="button">${label}</button>`)
      .join('');
  }
  const note = $('#img-size-note');
  if (note) note.textContent = imgProfileId() === 'img_h3_hd' ? '越大越慢，16MP 需较多显存' : '最高 2K · 2048²';
  const stepsEl = $('#img-steps');
  if (stepsEl) {
    stepsEl.max = imgProfileId() === 'img_h3_hd' ? '20' : '40';
    stepsEl.value = String(ui.images.steps);
  }
  $$('#img-profile-seg button').forEach((b) => b.classList.toggle('active', b.dataset.profile === imgProfileId()));
}

const IMG_SAMPLE_PROMPTS = [
  'Minimalist Swiss typographic exhibition poster on textured warm off-white cotton paper. Bold black grotesque headline reading "MILANO DESIGN WEEK" across the top, smaller clean subhead "14–20 APRIL · BRERA DISTRICT", a crisp crimson geometric arch in the center, flat studio lighting.',
  'Editorial street-style portrait photograph of a young woman in a tailored charcoal wool coat walking across a quiet cobblestone courtyard in overcast morning light, 35mm documentary lens, natural skin texture.',
];

function updateImagePromptChars() {
  const el = $('#img-prompt');
  const cnt = $('#img-prompt-chars');
  if (el && cnt) cnt.textContent = String(el.value.length);
}

function bindImageQuantEvents() {
  // 创作台「图像」模式
  $('#img-drop')?.addEventListener('click', pickImageRefs);
  $('#img-prompt')?.addEventListener('input', updateImagePromptChars);
  $('#btn-img-prompt-clear')?.addEventListener('click', () => {
    const el = $('#img-prompt');
    if (!el) return;
    el.value = '';
    updateImagePromptChars();
    el.focus();
  });
  let imgSampleIdx = 0;
  $('#btn-img-prompt-sample')?.addEventListener('click', () => {
    const el = $('#img-prompt');
    if (!el) return;
    el.value = IMG_SAMPLE_PROMPTS[imgSampleIdx % IMG_SAMPLE_PROMPTS.length];
    imgSampleIdx++;
    updateImagePromptChars();
    toast('已插入示例描述', 'info', 1800);
  });
  $('#btn-img-refs-clear')?.addEventListener('click', (e) => {
    e.stopPropagation();
    ui.images.refs = [];
    renderImageRefs();
  });
  $('#img-ref-list')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-img-ref-remove]');
    const card = e.target.closest('.ref-card');
    if (!btn || !card) return;
    ui.images.refs.splice(Number(card.dataset.idx), 1);
    renderImageRefs();
  });
  $('#img-size-seg')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-size]');
    if (!btn) return;
    const n = ui.images.refs.length;
    if (n === 1 && ui.images.snapback === 'on') {
      toast('锁定原背景时按原图尺寸输出；要改变尺寸请选择「自由重绘」', 'warn', 2600);
      return;
    }
    ui.images.size = btn.dataset.size;
    $$('#img-size-seg button').forEach((b) => b.classList.toggle('active', b === btn));
  });
  $('#img-snapback-seg')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-snap]');
    if (!btn || btn.disabled) return;
    ui.images.snapback = btn.dataset.snap;
    renderImageRefs();
  });
  $('#btn-image-generate')?.addEventListener('click', startImageGenerate);
  $('#btn-img-to-models')?.addEventListener('click', () => gotoMissingModels(imgCurrentProfile()));
  $('#img-profile-seg')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-profile]');
    if (!btn || ui.images.busy) return;
    const id = btn.dataset.profile;
    if (id === ui.images.profile) return;
    ui.images.profile = id;
    ui.images.size = imgCfg().defaultSize;
    ui.images.steps = imgCfg().defaultSteps;
    ui.images.results = [];
    ui.images.meta = null;
    renderImageProfileUI();
    renderImageResults();
    renderImageAvailability();
    toast(id === 'img_h3_hd' ? '已切换到 H3 超清生图（4–16MP）' : '已切换到 Ideogram 4.6', 'info', 1800);
  });
  $('#btn-img-open-outputs')?.addEventListener('click', async () => {
    const p = ui.status?.outputsDir || ui.settingsPayload?.paths?.outputs;
    if (!p) return;
    try {
      await bridge.invoke('reveal_path', { path: p });
    } catch (e) {
      toast(cleanErr(e), 'error');
    }
  });
  $('#img-gallery')?.addEventListener('click', async (e) => {
    const btn = e.target.closest('[data-img-open]');
    if (!btn) return;
    try {
      await bridge.invoke('reveal_path', { path: btn.dataset.imgOpen });
    } catch (err) {
      toast(cleanErr(err), 'error');
    }
  });

  // 量化弹窗
  $('#btn-open-quantize')?.addEventListener('click', openQuantizeModal);
  const closeQuant = () => {
    if (ui.quant.busy) return;
    $('#quantize-modal').hidden = true;
  };
  $('#btn-quantize-close')?.addEventListener('click', closeQuant);
  $('#btn-quantize-cancel')?.addEventListener('click', closeQuant);
  $('#quantize-modal')?.addEventListener('click', (e) => {
    if (e.target === e.currentTarget) closeQuant();
  });
  $('#quant-format')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-format]');
    if (!btn || ui.quant.busy) return;
    $$('#quant-format button').forEach((b) => b.classList.toggle('active', b === btn));
    updateQuantPlaceholder();
  });
  $('#quant-input')?.addEventListener('change', updateQuantPlaceholder);
  $('#btn-quantize-start')?.addEventListener('click', startQuantize);
}

function bindEvents() {
  // Navigation
  $('#nav').addEventListener('click', (e) => {
    const btn = e.target.closest('.nav-item');
    if (btn) setPage(btn.dataset.page);
  });
  $('#btn-example-quick').addEventListener('click', () => setPage('examples'));

  // Sidebar collapse
  $('#btn-sidebar-toggle').addEventListener('click', () => {
    const next = !document.body.classList.contains('sidebar-collapsed');
    applySidebarCollapsed(next);
    try { localStorage.setItem(SIDEBAR_KEY, next ? '1' : '0'); } catch (_) {}
  });

  // Mode
  $('#mode-tabs').addEventListener('click', (e) => {
    const btn = e.target.closest('.mode-tab');
    if (btn && btn.dataset.mode !== ui.mode) setMode(btn.dataset.mode);
  });

  // Media pickers
  $('#drop-first').addEventListener('click', (e) => {
    if (e.target.closest('[data-clear]')) return;
    pickForSlot('first');
  });
  $('#drop-last').addEventListener('click', (e) => {
    if (e.target.closest('[data-clear]')) return;
    pickForSlot('last');
  });
  $$('[data-clear]').forEach((b) =>
    b.addEventListener('click', (e) => {
      e.stopPropagation();
      const slot = b.dataset.clear;
      ui.media[slot] = null;
      ui.loadedExample = null;
      renderMedia();
      updatePromptMeta();
      renderEstimate();
    })
  );
  $('#drop-refs').addEventListener('click', (e) => {
    if (e.target.closest('#btn-clear-refs')) return;
    pickRefs();
  });
  $('#btn-clear-refs').addEventListener('click', (e) => {
    e.stopPropagation();
    ui.media.refs = [];
    ui.loadedExample = null;
    renderMedia();
    updatePromptMeta();
    renderEstimate();
  });
  $('#ref-list').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-ref-action]');
    const card = e.target.closest('.ref-card');
    if (!btn || !card) return;
    const idx = Number(card.dataset.idx);
    const action = btn.dataset.refAction;
    if (action === 'remove') ui.media.refs.splice(idx, 1);
    else if (action === 'left' && idx > 0) {
      const t = ui.media.refs[idx - 1];
      ui.media.refs[idx - 1] = ui.media.refs[idx];
      ui.media.refs[idx] = t;
    } else if (action === 'right' && idx < ui.media.refs.length - 1) {
      const t = ui.media.refs[idx + 1];
      ui.media.refs[idx + 1] = ui.media.refs[idx];
      ui.media.refs[idx] = t;
    }
    ui.loadedExample = null;
    renderMedia();
    updatePromptMeta();
    renderEstimate();
  });

  // Prompt
  $('#prompt').addEventListener('input', () => {
    updatePromptMeta();
    updateRefPop();
  });
  $('#prompt').addEventListener('keydown', (e) => {
    if (!ui.refPop.open) return;
    const n = ui.refPop.items?.length || 0;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (!n) return;
      e.preventDefault();
      const step = e.key === 'ArrowDown' ? 1 : -1;
      ui.refPop.index = (ui.refPop.index + step + n) % n;
      renderRefPop();
    } else if (e.key === 'Enter' || e.key === 'Tab') {
      if (!n) return;
      e.preventDefault();
      chooseRefPop(ui.refPop.index);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closeRefPop();
    }
  });
  $('#prompt').addEventListener('blur', () => setTimeout(closeRefPop, 120));
  $('#ref-pop').addEventListener('mousedown', (e) => {
    e.preventDefault();
    const row = e.target.closest('[data-ref-idx]');
    if (row) chooseRefPop(Number(row.dataset.refIdx));
  });
  $('#btn-six-toggle').addEventListener('click', () => {
    const row = $('#six-row');
    row.hidden = !row.hidden;
  });
  $('#btn-advanced').addEventListener('click', () => {
    const group = $('#advanced-group');
    group.hidden = !group.hidden;
    $('#btn-advanced').classList.toggle('active', !group.hidden);
    $('#btn-advanced').textContent = group.hidden ? '高级参数' : '收起高级';
  });
  $('#btn-prompt-sample').addEventListener('click', () => {
    closeRefPop();
    $('#prompt').value = SAMPLE_PROMPTS[ui.mode] || '';
    updatePromptMeta();
    toast('已插入示例提示词', 'info', 1800);
  });
  $('#btn-prompt-clear').addEventListener('click', () => {
    closeRefPop();
    $('#prompt').value = '';
    updatePromptMeta();
  });
  $('#six-row').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-section]');
    if (btn) insertSection(btn.dataset.section);
  });

  // Console
  $('#profile-grid').addEventListener('click', (e) => {
    const card = e.target.closest('[data-profile]');
    if (card) selectProfile(card.dataset.profile);
  });
  const changeSteps = (n) => {
    const p = currentProfile();
    if (!p) return;
    const v = clamp(Math.round(Number(n) || p.steps), 1, 64);
    ui.modeParams[ui.mode].steps = v;
    syncModeInputsFromState();
    renderStepsUI();
    renderEstimate();
    updateGenerateButton();
  };
  $('#steps-minus').addEventListener('click', () => changeSteps(currentSteps() - 1));
  $('#steps-plus').addEventListener('click', () => changeSteps(currentSteps() + 1));
  $('#steps-input').addEventListener('change', (e) => changeSteps(e.target.value));
  $('#steps-chips').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-steps]');
    if (btn) changeSteps(btn.dataset.steps);
  });
  const changeCfg = (v) => {
    const p = currentProfile();
    if (!p || p.lora) return;
    const val = Math.round(clamp(Number(v) || 0, 0, 20) * 100) / 100;
    ui.modeParams[ui.mode].cfg = val;
    $('#cfg-input').value = val;
    updateGenerateButton();
  };
  $('#cfg-minus').addEventListener('click', () => changeCfg(currentCfg() - 0.1));
  $('#cfg-plus').addEventListener('click', () => changeCfg(currentCfg() + 0.1));
  $('#cfg-input').addEventListener('change', (e) => changeCfg(e.target.value));
  $('#ratio-grid').addEventListener('click', (e) => {
    const tile = e.target.closest('[data-size]');
    if (!tile) return;
    ui.params.size = tile.dataset.size;
    renderRatio();
    renderEstimate();
  });
  $('#duration-row').addEventListener('click', (e) => {
    const chip = e.target.closest('[data-frames]');
    if (!chip) return;
    ui.params.frames = Number(chip.dataset.frames);
    renderDuration();
    renderEstimate();
  });
  $('#seed-dice').addEventListener('click', () => {
    const arr = new Uint32Array(1);
    if (window.crypto?.getRandomValues) window.crypto.getRandomValues(arr);
    else arr[0] = Math.floor(Math.random() * 0x7fffffff);
    const v = arr[0] % 2147483647;
    $('#seed-input').value = String(v);
    ui.params.seed = v;
  });
  $('#audio-seg').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-audio]');
    if (!btn || btn.hidden) return;
    ui.params.audio = btn.dataset.audio;
    renderAudio();
    renderEstimate();
  });
  $('#ref-mp-seg').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-mp]');
    if (!btn) return;
    ui.params.refMp = btn.dataset.mp || '';
    renderRefMp();
    renderEstimate();
  });
  $('#refmod-chips').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-refmod]');
    if (!btn) return;
    const name = btn.dataset.refmod;
    const idx = ui.selectedRefmods.indexOf(name);
    if (idx >= 0) ui.selectedRefmods.splice(idx, 1);
    else ui.selectedRefmods.push(name);
    renderRefmodUI();
  });
  // 长视频分窗 / 续写（--window-frames / --window-overlap / --extend）
  $('#wf-input').addEventListener('change', (e) => {
    const v = clamp(Math.round(Number(e.target.value) || 0), 0, 1200);
    ui.params.windowFrames = v;
    e.target.value = String(v);
  });
  $('#wo-input').addEventListener('change', (e) => {
    const v = clamp(Math.round(Number(e.target.value) || 0), 0, 300);
    ui.params.windowOverlap = v;
    e.target.value = String(v);
  });
  $('#btn-extend-pick').addEventListener('click', async () => {
    try {
      const picks = await bridge.invoke('pick_media', { kind: 'video' });
      if (picks && picks.length) {
        ui.params.extendPath = picks[0].path;
        ui.params.extendName = picks[0].name || basename(picks[0].path);
        renderLongVideoUI();
        toast(`续写视频：${ui.params.extendName}`, 'info', 2200);
      }
    } catch (e) {
      toast(cleanErr(e), 'error');
    }
  });
  $('#extend-input').addEventListener('dblclick', () => {
    if (!ui.params.extendPath) return;
    ui.params.extendPath = '';
    ui.params.extendName = '';
    renderLongVideoUI();
  });

  // 参考预设创建
  const sanitizeRefmodName = (raw) =>
    String(raw || '')
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, '_')
      .replace(/^_+|_+$/g, '')
      .slice(0, 40);
  const refmodStartBtn = $('#btn-refmod-start');
  const openRefmodModal = () => {
    const firstImg = (ui.media.refs || []).find((r) => r.kind === 'image');
    $('#refmod-image').value = firstImg?.path || '';
    const base = firstImg ? sanitizeRefmodName(basename(firstImg.path).replace(/\.[^.]+$/, '')) : '';
    $('#refmod-name').value = base ? `${base}_ref`.slice(0, 48) : '';
    $('#refmod-desc').value = '';
    $('#refmod-concept').value = 'character';
    $('#refmod-retention').value = 'fully_preserved';
    refmodStartBtn.disabled = false;
    refmodStartBtn.innerHTML = '<span class="ico" data-icon="sparkles"></span>开始创建';
    hydrateIcons(refmodStartBtn);
    $('#refmod-modal').hidden = false;
  };
  const closeRefmodModal = () => {
    if (refmodStartBtn.disabled) return;
    $('#refmod-modal').hidden = true;
  };
  $('#btn-refmod-bake').addEventListener('click', openRefmodModal);
  $('#btn-refmod-close').addEventListener('click', closeRefmodModal);
  $('#btn-refmod-cancel').addEventListener('click', closeRefmodModal);
  $('#refmod-modal').addEventListener('click', (e) => {
    if (e.target === e.currentTarget) closeRefmodModal();
  });
  $('#btn-refmod-pick').addEventListener('click', async () => {
    try {
      const picks = await bridge.invoke('pick_media', { kind: 'image' });
      if (picks && picks.length) $('#refmod-image').value = picks[0].path;
    } catch (e) {
      toast(cleanErr(e), 'error');
    }
  });
  refmodStartBtn.addEventListener('click', async () => {
    const name = $('#refmod-name').value.trim();
    const imagePath = $('#refmod-image').value.trim();
    if (!/^[A-Za-z0-9_-]{1,48}$/.test(name)) {
      toast('参考预设名称只能包含字母、数字、下划线、连字符（1–48 字符）', 'warn');
      $('#refmod-name').focus();
      return;
    }
    if (!imagePath) {
      toast('请先选择参考图片', 'warn');
      return;
    }
    refmodStartBtn.disabled = true;
    refmodStartBtn.textContent = '正在创建…（约 1–3 分钟）';
    try {
      const res = await bridge.invoke('bake_refmod', {
        name,
        imagePath,
        concept: $('#refmod-concept').value,
        retention: $('#refmod-retention').value,
        description: $('#refmod-desc').value.trim(),
      });
      $('#refmod-modal').hidden = true;
      toast(`参考预设已创建：${res.name}（${fmtBytes(res.size || 0)}）`, 'ok', 4600);
      await loadRefmods();
      if (!ui.selectedRefmods.includes(res.name)) ui.selectedRefmods.push(res.name);
      renderRefmodUI();
    } catch (e) {
      toast('创建参考预设失败：' + cleanErr(e), 'error', 6400);
    } finally {
      refmodStartBtn.disabled = false;
      refmodStartBtn.innerHTML = '<span class="ico" data-icon="sparkles"></span>开始创建';
      hydrateIcons(refmodStartBtn);
    }
  });

  // 超分 2×
  const upscaleStartBtn = $('#btn-upscale-start');
  const closeUpscaleModal = () => {
    if (upscaleStartBtn.disabled) return;
    $('#upscale-modal').hidden = true;
  };
  $('#btn-upscale').addEventListener('click', () => {
    const src = ui.job.rec?.outputPath || '';
    if (!src) {
      toast('当前成片还没有输出路径，无法放大', 'warn');
      return;
    }
    $('#upscale-src').textContent = `当前成片：${src}`;
    upscaleStartBtn.disabled = false;
    upscaleStartBtn.innerHTML = '<span class="ico" data-icon="zap"></span>开始放大';
    hydrateIcons(upscaleStartBtn);
    $('#upscale-modal').hidden = false;
  });
  $('#btn-upscale-close').addEventListener('click', closeUpscaleModal);
  $('#btn-upscale-cancel').addEventListener('click', closeUpscaleModal);
  $('#upscale-modal').addEventListener('click', (e) => {
    if (e.target === e.currentTarget) closeUpscaleModal();
  });
  $('#upscale-engine').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-engine]');
    if (!btn) return;
    $$('#upscale-engine button').forEach((b) => b.classList.toggle('active', b === btn));
  });
  upscaleStartBtn.addEventListener('click', async () => {
    const src = ui.job.rec?.outputPath || '';
    if (!src) {
      toast('当前成片还没有输出路径，无法放大', 'warn');
      return;
    }
    const engine = $('#upscale-engine .active')?.dataset.engine || 'relayvsr';
    upscaleStartBtn.disabled = true;
    upscaleStartBtn.textContent = '正在放大…（首次会准备所需模型，可能数分钟）';
    try {
      const res = await bridge.invoke('upscale_video', { inputPath: src, engine });
      $('#upscale-modal').hidden = true;
      toast(`放大完成：${res.name}（已保存到输出目录）`, 'ok', 5600);
    } catch (e) {
      toast('放大失败：' + cleanErr(e), 'error', 6400);
    } finally {
      upscaleStartBtn.disabled = false;
      upscaleStartBtn.innerHTML = '<span class="ico" data-icon="zap"></span>开始放大';
      hydrateIcons(upscaleStartBtn);
    }
  });

  $('#btn-generate').addEventListener('click', startGenerate);

  // Theater
  $('#btn-cinema').addEventListener('click', openCinema);
  $('#btn-cinema-close').addEventListener('click', closeCinema);
  $('#cinema-overlay').addEventListener('click', (e) => {
    if (e.target === e.currentTarget) closeCinema();
  });
  $('#btn-cancel-job').addEventListener('click', cancelCurrentJob);
  $('#btn-error-retry').addEventListener('click', async () => {
    const rec = ui.job.rec;
    if (rec && rec.prompt && !isBusy()) {
      const ok = await applyRecordToForm(rec);
      if (ok) await startGenerate();
    } else {
      startGenerate();
    }
  });
  $('#btn-export').addEventListener('click', exportCurrent);
  $('#btn-reveal-output').addEventListener('click', () => {
    const p = ui.job.rec?.outputPath;
    if (p) revealPath(p);
    else toast('暂无可打开的归档文件', 'warn');
  });
  $('#btn-open-outputs').addEventListener('click', () => {
    const p = ui.status?.outputsDir;
    if (p) revealPath(p);
  });
  $('#btn-regen').addEventListener('click', regenCurrent);
  $('#empty-example-chips').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-example]');
    if (btn) applyExample(btn.dataset.example);
  });
  $('#history-rail').addEventListener('click', async (e) => {
    const del = e.target.closest('[data-hist-del]');
    if (del) {
      e.stopPropagation();
      try {
        await bridge.invoke('remove_history', { id: del.dataset.histDel, deleteFile: false });
        await refreshHistory();
        toast('已移除历史记录（归档文件保留）', 'info', 2200);
      } catch (err) {
        toast(cleanErr(err), 'error');
      }
      return;
    }
    const card = e.target.closest('[data-hist]');
    if (card) {
      const rec = ui.history.find((h) => h.id === card.dataset.hist);
      if (rec) showRecord(rec);
    }
  });

  // Examples
  $('#example-filters').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-filter]');
    if (!btn) return;
    ui.exampleFilter = btn.dataset.filter;
    $$('#example-filters .chip-btn').forEach((b) => b.classList.toggle('active', b === btn));
    renderExamples();
  });
  $('#examples-grid').addEventListener('click', (e) => {
    const card = e.target.closest('[data-example]');
    if (card) applyExample(card.dataset.example);
  });

  // Models
  $('#btn-models-refresh').addEventListener('click', () => refreshModels(false));
  $('#btn-download-missing').addEventListener('click', downloadMissing);
  $('#btn-cancel-download').addEventListener('click', cancelDownload);
  $('#btn-toggle-optional').addEventListener('click', () => {
    const el = $('#optional-models-list');
    el.hidden = !el.hidden;
    $('#btn-toggle-optional').textContent = el.hidden ? '展开' : '收起';
  });
  const onDownloadClick = (e) => {
    const btn = e.target.closest('[data-dl]');
    if (!btn || btn.disabled) return;
    startDownload([btn.dataset.dl]);
  };
  $('#models-list').addEventListener('click', onDownloadClick);
  $('#optional-models-list').addEventListener('click', onDownloadClick);

  // Runtime
  $('#runtime-list').addEventListener('click', async (e) => {
    const btn = e.target.closest('[data-rt-action]');
    if (!btn) return;
    const id = btn.dataset.id;
    const action = btn.dataset.rtAction;
    if (action === 'log') {
      ui.logProfile = id;
      setPage('logs');
      $('#log-profile').value = id;
      fetchLog(true);
      return;
    }
    try {
      if (action === 'start') {
        await bridge.invoke('switch_profile', { profileId: id });
        toast(`正在切换引擎：${ui.status?.profiles?.[id]?.label || id}`, 'info', 2400);
        setTimeout(() => refreshStatus(), 400);
      } else if (action === 'stop') {
        await bridge.invoke('stop_backends');
        toast('已停止引擎，显存已释放', 'ok');
        refreshStatus();
      }
    } catch (err) {
      toast(cleanErr(err), 'error');
    }
  });
  $('#btn-doctor-refresh').addEventListener('click', () => loadDoctor(true));
  $('#log-profile').addEventListener('change', (e) => {
    ui.logProfile = e.target.value;
    fetchLog(true);
  });
  $('#log-autoscroll').addEventListener('change', () => fetchLog(true));

  // Settings
  $('#btn-browse-tela').addEventListener('click', browseTelaExe);
  $('#btn-download-tela').addEventListener('click', startInstallTela);
  $('#candidate-row').addEventListener('click', (e) => {
    const chip = e.target.closest('[data-cand]');
    if (!chip) return;
    $('#set-tela-exe').value = chip.dataset.cand;
    renderPathTable();
    toast('已填入 tela.exe 路径，点击「保存并应用」生效', 'info', 2200);
  });
  $('#path-table').addEventListener('click', async (e) => {
    const row = e.target.closest('[data-pick]');
    if (!row) return;
    const pick = row.dataset.pick;
    if (pick === 'tela') {
      await browseTelaExe();
      return;
    }
    const titles = {
      models: '选择模型目录（TELA_MODELS）',
      outputs: '选择输出目录（TELA_OUTPUT_DIR）',
      cache: '选择缓存目录（TELA_CACHE）',
      logs: '选择日志目录',
      examples: '选择示例目录（可选）',
    };
    try {
      const dir = await bridge.invoke('pick_directory', { title: titles[pick] || '选择目录' });
      if (!dir) return;
      ui.dirChoices[pick] = dir;
      renderPathTable();
      toast('已选择目录，点击「保存并应用」生效', 'info', 2200);
    } catch (err) {
      toast(cleanErr(err), 'error');
    }
  });
  $('#set-tela-exe').addEventListener('input', () => renderPathTable());
  $('#btn-change-install-dir').addEventListener('click', async () => {
    try {
      const dir = await bridge.invoke('pick_directory', { title: '选择 tela 下载安装目录' });
      if (!dir) return;
      ui.installDirChoice = dir;
      renderPathTable();
      toast(`安装目录已设为：${dir}`, 'info', 2600);
    } catch (e) {
      toast(cleanErr(e), 'error');
    }
  });
  $('#btn-copy-install').addEventListener('click', async () => {
    const cmd = $('#install-cmd').textContent.trim();
    try {
      await navigator.clipboard.writeText(cmd);
      toast('已复制安装命令', 'ok', 1800);
    } catch (_) {
      toast('请手动复制：' + cmd, 'info', 4200);
    }
  });
  $('#accent-row').addEventListener('click', (e) => {
    const sw = e.target.closest('.accent-swatch');
    if (!sw) return;
    $$('#accent-row .accent-swatch').forEach((b) => b.classList.toggle('active', b === sw));
    document.body.dataset.accent = sw.dataset.accent;
  });
  const toggleSwitch = (id, onChange) => {
    const el = $(id);
    el.addEventListener('click', () => {
      const on = el.dataset.on !== 'true';
      el.dataset.on = on ? 'true' : 'false';
      if (onChange) onChange(on);
    });
  };
  toggleSwitch('#set-bgfx', (on) => document.body.classList.toggle('bg-fx-off', !on));
  toggleSwitch('#set-motion', (on) => document.body.classList.toggle('reduce-motion', on));
  toggleSwitch('#set-sound');
  $('#btn-save-settings').addEventListener('click', saveSettings);
  $('#btn-reload-settings').addEventListener('click', () => loadSettings(true));
  $('#btn-save-paths').addEventListener('click', saveDirectories);
  const openAbout = () => {
    $('#about-version').textContent = ui.status?.appVersion || '1.0.0';
    $('#about-modal').hidden = false;
  };
  const closeAbout = () => {
    $('#about-modal').hidden = true;
  };
  $('#btn-about').addEventListener('click', openAbout);
  $('#btn-about-close').addEventListener('click', closeAbout);
  $('#btn-about-ok').addEventListener('click', closeAbout);
  $('#about-modal').addEventListener('click', (e) => {
    if (e.target === e.currentTarget) closeAbout();
  });

  // Topbar
  $('#btn-refresh').addEventListener('click', () => {
    refreshStatus({ spin: true });
    if (ui.page === 'models') refreshModels(true);
    if (ui.page === 'logs') fetchLog(true);
    refreshHistory();
  });
  $('#btn-engine-runtime').addEventListener('click', () => setPage('runtime'));
  $('#btn-stop-backend').addEventListener('click', async () => {
    try {
      await bridge.invoke('stop_backends');
      toast('已停止引擎并释放显存', 'ok');
      refreshStatus();
    } catch (e) {
      toast(cleanErr(e), 'error');
    }
  });

  // Keyboard
  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey && e.key === 'Enter') {
      e.preventDefault();
      if (ui.page === 'studio') {
        if (ui.mode === 'image') startImageGenerate();
        else startGenerate();
      }
    } else if (e.ctrlKey && ['1', '2', '3', '4'].includes(e.key)) {
      e.preventDefault();
      const m = { '1': 'i2v', '2': 'ref', '3': 't2v', '4': 'image' }[e.key];
      if (ui.page === 'studio' && m) setMode(m);
    } else if (e.key === 'Escape') {
      $('#drag-overlay').hidden = true;
      const cinema = $('#cinema-overlay');
      if (cinema && !cinema.hidden) closeCinema();
      const about = $('#about-modal');
      if (about && !about.hidden) about.hidden = true;
    }
  });

  // HTML5 drag fallback for browser preview only
  if (!HAS_TAURI) {
    document.addEventListener('dragover', (e) => {
      e.preventDefault();
      $('#drag-overlay').hidden = false;
    });
    document.addEventListener('dragleave', (e) => {
      if (!e.relatedTarget) $('#drag-overlay').hidden = true;
    });
    document.addEventListener('drop', (e) => {
      e.preventDefault();
      $('#drag-overlay').hidden = true;
      toast('浏览器预览模式不支持读取本地文件路径，请在 Tauri 应用中使用拖拽', 'warn', 3200);
    });
  }
}

function setupEventListeners() {
  bridge.listen('studio://status', () => refreshStatus());
  bridge.listen('job://update', (payload) => handleJobUpdate(payload));
  bridge.listen('submit://stage', (payload) => handleSubmitStage(payload));
  bridge.listen('download://progress', (payload) => handleDownloadSnapshot(payload));
  bridge.listen('tela-install://progress', (payload) => handleInstallProgress(payload));
  bridge.listen('backend://error', (payload) => {
    if (payload?.message) toast(payload.message, 'error', 4200);
  });
  const overlay = $('#drag-overlay');
  bridge.listen('tauri://drag-enter', () => {
    overlay.hidden = false;
  });
  bridge.listen('tauri://drag-over', () => {
    overlay.hidden = false;
  });
  bridge.listen('tauri://drag-leave', () => {
    overlay.hidden = true;
  });
  bridge.listen('tauri://drag-drop', async (payload) => {
    overlay.hidden = true;
    const paths = payload?.paths || [];
    if (paths.length) await handleDropPaths(paths);
  });
}

/* ==========================================================================
   Boot
   ========================================================================== */
async function boot() {
  hydrateIcons();
  initSidebarCollapse();
  bindEvents();
  bindImageQuantEvents();
  setupEventListeners();
  setMode('i2v', { force: true });

  try {
    const payload = await bridge.invoke('get_settings');
    ui.settingsPayload = payload;
    applyAppearanceFromSettings(payload.settings);
    fillSettingsForm(payload);
    $('#conns-display').textContent = String(payload.settings?.conns ?? 16);
  } catch (_) {}

  await Promise.allSettled([
    refreshStatus({ spin: false }),
    refreshHistory(),
    loadExamples(),
    refreshModels(true),
    loadRefmods(),
  ]);
  renderHistory();
  renderModels();
  setPage('studio');

  // Optional deep links for preview / QA: ?mock=1&page=models, ?mock=1&demo=done|run
  const qp = new URLSearchParams(location.search);
  if (qp.get('page') && PAGE_META[qp.get('page')]) setPage(qp.get('page'));
  if (qp.get('demo') === 'done' && ui.history[0]) showRecord(ui.history[0]);
  if (qp.get('demo') === 'run' && ui.examples[0]) {
    await applyExample(ui.examples[0].id);
    setTimeout(() => startGenerate(), 500);
  }
  if (qp.get('demo') === 'download') {
    setPage('models');
    setTimeout(() => startDownload(['dit_singularity_int8', 'lora_anyflow_ref2va']), 300);
  }

  setInterval(() => refreshStatus(), 2500);
  setInterval(() => {
    if (ui.page === 'logs' && $('#log-follow').checked) fetchLog();
  }, 1500);
  setInterval(() => {
    if (['preparing', 'running', 'archiving'].includes(ui.job.phase)) updateRunningUI();
  }, 120);
  setInterval(() => {
    if (ui.page === 'models' && ui.download?.active) renderDownloadPanel(ui.download);
  }, 1000);
}

boot();
