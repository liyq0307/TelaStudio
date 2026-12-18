// Drives the REAL Tauri app through WebView2's remote debugging port (CDP).
// Usage: node dev/e2e_cdp.mjs [--port 9333] [--out dev/shots]
import { writeFileSync, mkdirSync, existsSync, statSync } from 'node:fs';
import { resolve } from 'node:path';

const args = process.argv.slice(2);
const argVal = (name, def) => {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : def;
};
const PORT = argVal('--port', '9333');
const OUT = resolve(argVal('--out', 'dev/shots'));
mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function getTarget() {
  for (let i = 0; i < 120; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${PORT}/json/list`);
      const arr = await r.json();
      const page = arr.find((t) => t.type === 'page' && t.webSocketDebuggerUrl);
      if (page) return page;
    } catch (_) {}
    await sleep(500);
  }
  throw new Error('CDP target not found on port ' + PORT);
}

class CDP {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.id = 0;
    this.pending = new Map();
    this.ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(JSON.stringify(msg.error)));
        else resolve(msg.result);
      }
    };
  }
  async open() {
    if (this.ws.readyState === 1) return;
    await new Promise((res, rej) => {
      this.ws.onopen = res;
      this.ws.onerror = (e) => rej(new Error('ws error ' + (e.message || '')));
    });
  }
  send(method, params = {}) {
    return new Promise((resolve, reject) => {
      const mid = ++this.id;
      this.pending.set(mid, { resolve, reject });
      this.ws.send(JSON.stringify({ id: mid, method, params }));
      setTimeout(() => {
        if (this.pending.has(mid)) {
          this.pending.delete(mid);
          reject(new Error(`CDP timeout: ${method}`));
        }
      }, 30000);
    });
  }
  async eval(expression) {
    const r = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) {
      throw new Error('page exception: ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text));
    }
    return r.result?.value;
  }
  async shot(name) {
    const r = await this.send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    const buf = Buffer.from(r.data, 'base64');
    writeFileSync(resolve(OUT, name), buf);
    console.log(`  [shot] ${name} (${buf.length} bytes)`);
  }
}

async function waitFor(cdp, expr, timeoutMs = 30000, label = 'condition') {
  const t0 = Date.now();
  while (Date.now() - t0 < timeoutMs) {
    try {
      const v = await cdp.eval(expr);
      if (v) return v;
    } catch (_) {}
    await sleep(300);
  }
  throw new Error('waitFor timeout: ' + label);
}

const target = await getTarget();
console.log('CDP target:', target.url);
const cdp = new CDP(target.webSocketDebuggerUrl);
await cdp.open();
await cdp.send('Page.enable');
await cdp.send('Runtime.enable');

// 1) Wait for the app to boot (real IPC status arrives).
await waitFor(cdp, `document.querySelectorAll('#profile-grid .profile-card').length === 4`, 20000, 'profile cards');
await sleep(1500);
const boot = await cdp.eval(`({
  title: document.querySelector('#page-title').textContent,
  chip: document.querySelector('#chip-backend-text').textContent,
  gpuChip: document.querySelector('#chip-gpu-text').textContent,
  gpu: document.querySelector('#chip-gpu-text').textContent,
  profiles: [...document.querySelectorAll('#profile-grid .profile-card')].map(e => e.querySelector('.pc-name').textContent),
  examples: document.querySelectorAll('#examples-grid .ex-card').length,
  models: document.querySelector('#models-ready').textContent + '/' + document.querySelector('#models-total').textContent,
  history: document.querySelector('#history-count').textContent,
  hasTauri: !!(window.__TAURI__ && window.__TAURI__.core)
})`);
console.log('BOOT:', JSON.stringify(boot, null, 2));
console.log('NOTE: history count above should include jobs persisted from previous runs.');
await cdp.shot('real-01-studio.png');

// 2) Load an example.
await cdp.eval(`document.querySelector('[data-example="i2v-01_milan_cafe"]').click()`);
await waitFor(cdp, `document.querySelector('#prompt').value.length > 100 && document.querySelector('#drop-first').classList.contains('has-media')`, 12000, 'example loaded');
await sleep(600);
const loaded = await cdp.eval(`({
  promptLen: document.querySelector('#prompt').value.length,
  firstSrc: document.querySelector('#prev-first').src,
  firstVisible: !document.querySelector('#prev-first').hidden,
  size: document.querySelector('.ratio-tile.active')?.dataset.size,
  frames: document.querySelector('.dur-chip.active')?.dataset.frames,
  seed: document.querySelector('#seed-input').value,
  profile: document.querySelector('.profile-card.selected')?.dataset.profile,
  estimate: document.querySelector('#estimate-val').textContent,
  genTitle: document.querySelector('#gen-title').textContent
})`);
console.log('EXAMPLE LOADED:', JSON.stringify(loaded, null, 2));
await cdp.shot('real-02-example-loaded.png');

// 3) Generate and observe progress events from the real Rust backend + mock tela.
await cdp.eval(`document.querySelector('#btn-generate').click()`);
await sleep(1200);
await cdp.shot('real-03-running.png');
const seen = [];
let done = null;
const t0 = Date.now();
while (Date.now() - t0 < 45000) {
  const st = await cdp.eval(`({
    pill: document.querySelector('#job-status-pill').textContent,
    phase: document.querySelector('#run-phase').textContent,
    pct: document.querySelector('#run-pct').textContent,
    title: document.querySelector('#run-title').textContent,
    elapsed: document.querySelector('#run-elapsed').textContent,
    err: document.querySelector('#error-msg').textContent
  })`);
  const key = `${st.pill}|${st.phase}|${st.pct}`;
  if (!seen.length || seen[seen.length - 1].key !== key) {
    seen.push({ key, ...st, at: Date.now() - t0 });
    console.log(`  [${((Date.now() - t0) / 1000).toFixed(1)}s] pill=${st.pill} phase=${st.phase} pct=${st.pct}% title=${st.title} elapsed=${st.elapsed}`);
  }
  if (st.pill === '已完成') {
    done = st;
    break;
  }
  if (st.pill === '失败') {
    throw new Error('generation failed: ' + st.err);
  }
  await sleep(250);
}
if (!done) throw new Error('generation timed out');
await sleep(1500);
await cdp.shot('real-04-done.png');

const result = await cdp.eval(`(async () => {
  const hist = await window.__TAURI__.core.invoke('list_history');
  return {
    resultTitle: document.querySelector('#result-title').textContent,
    metrics: [...document.querySelectorAll('#result-metrics .metric-card')].map(e => e.querySelector('span').textContent + '=' + e.querySelector('b').textContent),
    videoSrc: document.querySelector('#result-video').src.slice(0, 140),
    videoReady: document.querySelector('#result-video').readyState,
    videoDuration: document.querySelector('#result-video').duration,
    historyCount: document.querySelector('#history-count').textContent,
    hist: hist.map(h => ({ id: h.id, status: h.status, outputPath: h.outputPath, thumbPath: h.thumbPath, elapsedS: h.elapsedS, tela: h.tela }))
  };
})()`);
console.log('RESULT:', JSON.stringify(result, null, 2));
for (const h of result.hist) {
  if (h.outputPath) {
    const ok = existsSync(h.outputPath);
    console.log(`  output exists=${ok} size=${ok ? statSync(h.outputPath).size : 0} path=${h.outputPath}`);
  }
  if (h.thumbPath) {
    const ok = existsSync(h.thumbPath);
    console.log(`  thumb exists=${ok} size=${ok ? statSync(h.thumbPath).size : 0} path=${h.thumbPath}`);
  }
}

// 4) Check models page renders with real list_models scan.
await cdp.eval(`document.querySelector('[data-page="models"]').click()`);
await sleep(1500);
const models = await cdp.eval(`({
  ready: document.querySelector('#models-ready').textContent + '/' + document.querySelector('#models-total').textContent,
  rows: document.querySelectorAll('#models-list .model-row').length,
  optional: document.querySelectorAll('#optional-models-list .model-row').length,
  firstStatus: document.querySelector('#models-list .status-tag')?.textContent,
  missing: document.querySelector('#models-missing-count').textContent
})`);
console.log('MODELS PAGE:', JSON.stringify(models));
await cdp.shot('real-05-models.png');

// 5) Runtime page: doctor + logs + backend row state.
await cdp.eval(`document.querySelector('[data-page="runtime"]').click()`);
await sleep(2200);
const runtime = await cdp.eval(`({
  rows: document.querySelectorAll('#runtime-list .rt-row').length,
  activeRow: document.querySelector('#runtime-list .rt-row.active .rt-name')?.textContent || '',
  logLen: document.querySelector('#log-view').textContent.length,
  logHasStart: document.querySelector('#log-view').textContent.includes('start:'),
  doctorCards: document.querySelectorAll('#doctor-grid .doc-card').length,
  doctorErr: document.querySelector('#doctor-grid .doc-error')?.textContent || ''
})`);
console.log('RUNTIME PAGE:', JSON.stringify(runtime, null, 2));
await cdp.shot('real-06-runtime.png');

// 6) Settings page renders real paths.
await cdp.eval(`document.querySelector('[data-page="settings"]').click()`);
await sleep(1000);
const settings = await cdp.eval(`({
  telaExeInput: document.querySelector('#set-tela-exe').value,
  detectNote: document.querySelector('#tela-detect-note').textContent,
  pathRows: document.querySelectorAll('#path-table .path-row').length,
  telaTag: document.querySelector('#path-table .path-row .exists-tag')?.textContent,
  telaResolved: document.querySelector('#path-table .path-row .path-val')?.textContent,
  installDir: document.querySelector('#path-table .path-row:nth-child(2) .path-val')?.textContent,
  modelsDir: document.querySelector('#path-table .path-row:nth-child(4) .path-val')?.textContent,
  candidates: [...document.querySelectorAll('#candidate-row .cand-chip')].map(b => b.dataset.cand),
  beforeStyle: document.body.dataset.accent
})`);
console.log('SETTINGS PAGE:', JSON.stringify(settings, null, 2));
await cdp.shot('real-07-settings.png');

// 6.5) Cancel a running job (should stop the backend process and mark the job cancelled).
await cdp.eval(`document.querySelector('[data-page="studio"]').click()`);
await sleep(500);
await cdp.eval(`document.querySelector('#btn-generate').click()`);
await waitFor(cdp, `document.querySelector('#job-status-pill').textContent === '生成中'`, 15000, 'second job running');
await sleep(500);
await cdp.eval(`document.querySelector('#btn-cancel-job').click()`);
await waitFor(cdp, `document.querySelector('#job-status-pill').textContent === '失败'`, 15000, 'cancel result');
await sleep(900);
const cancelled = await cdp.eval(`({
  pill: document.querySelector('#job-status-pill').textContent,
  err: document.querySelector('#error-msg').textContent,
  chip: document.querySelector('#chip-backend-text').textContent,
  chip: document.querySelector('#chip-backend-text').textContent
})`);
console.log('CANCEL FLOW:', JSON.stringify(cancelled, null, 2));
await cdp.shot('real-08-cancelled.png');
const stillRunning = await cdp.eval(`(async () => {
  const st = await window.__TAURI__.core.invoke('get_status');
  return st.active;
})()`);
console.log('ACTIVE BACKEND AFTER CANCEL:', stillRunning);

// 7) Stop backend via topbar button (if still running) and confirm standby.
const hadStop = await cdp.eval(`!document.querySelector('#btn-stop-backend').hidden`);
if (hadStop) {
  await cdp.eval(`document.querySelector('#btn-stop-backend').click()`);
  await sleep(1500);
}
const afterStop = await cdp.eval(`({
  chip: document.querySelector('#chip-backend-text').textContent,
  chip: document.querySelector('#chip-backend-text').textContent,
  stopHidden: document.querySelector('#btn-stop-backend').hidden
})`);
console.log('AFTER STOP (hadStop=' + hadStop + '):', JSON.stringify(afterStop));

console.log('E2E_OK');
process.exit(0);
