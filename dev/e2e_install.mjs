// E2E: tela missing -> one-click download/install -> directory override -> generate.
// Usage: node dev/e2e_install.mjs --port 9341 --out dev/shots [--expect-install <dir>] [--logs-override <dir>]
import { writeFileSync, mkdirSync, existsSync, statSync } from 'node:fs';
import { resolve, join } from 'node:path';

const args = process.argv.slice(2);
const argVal = (name, def) => {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : def;
};
const PORT = argVal('--port', '9341');
const OUT = resolve(argVal('--out', 'dev/shots'));
mkdirSync(OUT, { recursive: true });
const EXPECT_INSTALL = argVal('--expect-install', process.env.TELA_INSTALL_DIR || 'F:/Workspace/Rust/TelaStudio/dev/install-test/install');
const CUSTOM_INSTALL = argVal('--custom-install', 'F:/Workspace/Rust/TelaStudio/dev/install-test/custom-install');
const LOGS_OVERRIDE = argVal('--logs-override', 'F:/Workspace/Rust/TelaStudio/dev/install-test/custom-logs');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function getTarget() {
  for (let i = 0; i < 120; i++) {
    try {
      const arr = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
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
    if (r.exceptionDetails) throw new Error('page exception: ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text));
    return r.result?.value;
  }
  async shot(name) {
    const r = await this.send('Page.captureScreenshot', { format: 'png' });
    const buf = Buffer.from(r.data, 'base64');
    writeFileSync(join(OUT, name), buf);
    console.log(`  [shot] ${name}`);
  }
}

async function waitFor(cdp, expr, timeoutMs = 30000, label = 'condition') {
  const t0 = Date.now();
  while (Date.now() - t0 < timeoutMs) {
    try {
      const v = await cdp.eval(expr);
      if (v) return v;
    } catch (_) {}
    await sleep(250);
  }
  throw new Error('waitFor timeout: ' + label);
}

const target = await getTarget();
console.log('CDP target:', target.url);
const cdp = new CDP(target.webSocketDebuggerUrl);
await cdp.open();
await cdp.send('Page.enable');
await cdp.send('Runtime.enable');

// 1) Boot with tela missing.
await waitFor(cdp, `document.querySelector('#chip-backend-text')?.textContent === 'tela.exe 缺失' && document.querySelectorAll('#profile-grid .profile-card').length === 4`, 20000, 'missing-tela boot');
const boot = await cdp.eval(`({
  chip: document.querySelector('#chip-backend-text').textContent,
  gpuChip: document.querySelector('#chip-gpu-text').textContent,
  chip: document.querySelector('#chip-backend-text').textContent,
  warnVisible: !document.querySelector('#console-warn').hidden,
  warnBtns: [...document.querySelectorAll('#console-warn [data-action]')].map(b => b.dataset.action),
  hasTauri: !!(window.__TAURI__ && window.__TAURI__.core)
})`);
console.log('BOOT (tela missing):', JSON.stringify(boot, null, 2));
await cdp.shot('install-01-missing-studio.png');

// 2) Settings page: missing banner + row tags.
await cdp.eval(`document.querySelector('[data-page="settings"]').click()`);
await sleep(1000);
const before = await cdp.eval(`({
  bannerVisible: !document.querySelector('#tela-missing-banner').hidden,
  downloadBtn: !!document.querySelector('#btn-download-tela'),
  pickBtn: !!document.querySelector('#btn-pick-tela-2'),
  telaTag: document.querySelector('#path-table .path-row .exists-tag')?.textContent,
  telaPath: document.querySelector('#path-table .path-row .path-val')?.textContent,
  rows: document.querySelectorAll('#path-table .path-row').length,
  pickable: [...document.querySelectorAll('#path-table .path-row.pickable')].map(r => r.dataset.pick)
})`);
console.log('SETTINGS BEFORE INSTALL:', JSON.stringify(before, null, 2));
await cdp.shot('install-02-missing-settings.png');

// 2.5) Default install target is shown in the missing banner (更改路径 uses a native folder picker).
const targetText = await cdp.eval(`document.querySelector('#tela-install-target').textContent`);
console.log('INSTALL TARGET BEFORE DOWNLOAD:', targetText);
await cdp.shot('install-02b-target.png');

// 3) One-click download & install tela.
await cdp.eval(`document.querySelector('#btn-download-tela').click()`);
const progressSeen = [];
let installed = false;
const t0 = Date.now();
while (Date.now() - t0 < 40000) {
  const st = await cdp.eval(`({
    panelHidden: document.querySelector('#tela-install-panel').hidden,
    title: document.querySelector('#tela-install-title').textContent,
    pct: document.querySelector('#tela-install-pct').textContent,
    text: document.querySelector('#tela-install-text').textContent,
    telaTag: document.querySelector('#path-table .path-row .exists-tag')?.textContent,
    bannerHidden: document.querySelector('#tela-missing-banner').hidden,
    chip: document.querySelector('#chip-backend-text').textContent
  })`);
  const key = `${st.panelHidden}|${st.title}|${st.pct}|${st.telaTag}`;
  if (!progressSeen.length || progressSeen[progressSeen.length - 1].key !== key) {
    progressSeen.push({ key, ...st, at: Date.now() - t0 });
    console.log(`  [${((Date.now() - t0) / 1000).toFixed(1)}s] panelHidden=${st.panelHidden} title=${st.title} pct=${st.pct} telaTag=${st.telaTag} text=${st.text.slice(0, 60)}`);
    if (!st.panelHidden && !progressSeen.some((p) => p.shot)) {
      progressSeen.some((p) => p.shot) || (progressSeen[progressSeen.length - 1].shot = true);
      await cdp.shot('install-03-progress.png');
    }
  }
  if (['存在', '自动探测', '自定义', '已安装'].includes(st.telaTag) && st.bannerHidden) {
    installed = true;
    break;
  }
  await sleep(200);
}
if (!installed) throw new Error('tela install did not complete');
await sleep(600);
const after = await cdp.eval(`(async () => {
  const p = await window.__TAURI__.core.invoke('get_settings');
  const st = await window.__TAURI__.core.invoke('get_status');
  return {
    settingsTelaExe: p.settings.telaExe,
    settingsInstallDir: p.settings.installDir,
    resolvedTelaExe: p.paths.telaExe,
    telaExists: p.paths.telaExists,
    installDir: p.paths.installDir,
    statusTelaOk: st.telaOk,
    bannerHidden: document.querySelector('#tela-missing-banner').hidden,
    telaTag: document.querySelector('#path-table .path-row .exists-tag')?.textContent,
    detectNote: document.querySelector('#tela-detect-note').textContent
  };
})()`);
console.log('AFTER INSTALL:', JSON.stringify(after, null, 2));
const exeOnDisk = join(EXPECT_INSTALL, 'bin', 'tela.exe');
console.log(`  installed exe exists=${existsSync(exeOnDisk)} size=${existsSync(exeOnDisk) ? statSync(exeOnDisk).size : 0} path=${exeOnDisk}`);
if (!existsSync(exeOnDisk)) throw new Error('installed tela.exe missing on disk');
await cdp.shot('install-04-installed-settings.png');

// 4) Directory override via settings API (path rows themselves open native folder pickers).
const override = await cdp.eval(`(async () => {
  const cur = await window.__TAURI__.core.invoke('get_settings');
  const next = { ...cur.settings, logsDir: ${JSON.stringify(LOGS_OVERRIDE)} };
  const res = await window.__TAURI__.core.invoke('update_settings', { settings: next });
  return {
    settingsLogsDir: res.settings.logsDir,
    resolvedLogs: res.paths.logs,
    pickable: [...document.querySelectorAll('#path-table .path-row.pickable')].map(r => r.dataset.pick)
  };
})()`);
console.log('DIR OVERRIDE:', JSON.stringify(override, null, 2));
console.log(`  override logs dir exists=${existsSync(LOGS_OVERRIDE)}`);

// 5) Generate with the freshly installed tela.
await cdp.eval(`document.querySelector('[data-page="studio"]').click()`);
await sleep(600);
await cdp.eval(`document.querySelector('#empty-example-chips [data-example="i2v-01_milan_cafe"]').click()`);
await waitFor(cdp, `document.querySelector('#prompt').value.length > 100 && document.querySelector('#drop-first').classList.contains('has-media')`, 12000, 'example loaded');
await sleep(400);
await cdp.eval(`document.querySelector('#btn-generate').click()`);
await sleep(1000);
let done = null;
const t1 = Date.now();
while (Date.now() - t1 < 45000) {
  const st = await cdp.eval(`({ pill: document.querySelector('#job-status-pill').textContent, pct: document.querySelector('#run-pct').textContent, title: document.querySelector('#run-title').textContent, err: document.querySelector('#error-msg').textContent })`);
  if (st.pill === '已完成') {
    done = st;
    break;
  }
  if (st.pill === '失败') throw new Error('generation failed: ' + st.err);
  await sleep(250);
}
if (!done) throw new Error('generation timed out');
await sleep(1400);
const result = await cdp.eval(`(async () => {
  const hist = await window.__TAURI__.core.invoke('list_history');
  return {
    title: document.querySelector('#result-title').textContent,
    pill: document.querySelector('#job-status-pill').textContent,
    videoReady: document.querySelector('#result-video').readyState,
    hist: hist.map(h => ({ status: h.status, outputPath: h.outputPath, thumbPath: h.thumbPath, elapsedS: h.elapsedS, tela: h.tela }))
  };
})()`);
console.log('GENERATE RESULT:', JSON.stringify(result, null, 2));
for (const h of result.hist) {
  if (h.outputPath) console.log(`  output exists=${existsSync(h.outputPath)} size=${existsSync(h.outputPath) ? statSync(h.outputPath).size : 0} path=${h.outputPath}`);
  if (h.thumbPath) console.log(`  thumb exists=${existsSync(h.thumbPath)} size=${existsSync(h.thumbPath) ? statSync(h.thumbPath).size : 0} path=${h.thumbPath}`);
}
await cdp.shot('install-05-generated.png');

// 6) Custom install directory through the backend API (the UI path is a native folder picker).
const customInstall = await cdp.eval(`(async () => {
  const res = await window.__TAURI__.core.invoke('install_tela', { variant: 'auto', installDir: ${JSON.stringify(CUSTOM_INSTALL)} });
  const p = await window.__TAURI__.core.invoke('get_settings');
  const st = await window.__TAURI__.core.invoke('get_status');
  return {
    res,
    settingsInstallDir: p.settings.installDir,
    settingsTelaExe: p.settings.telaExe,
    resolvedTelaExe: p.paths.telaExe,
    telaExists: p.paths.telaExists,
    statusTelaOk: st.telaOk
  };
})()`);
console.log('CUSTOM INSTALL:', JSON.stringify(customInstall, null, 2));
const customExe = join(CUSTOM_INSTALL, 'bin', 'tela.exe');
console.log(`  custom exe exists=${existsSync(customExe)} size=${existsSync(customExe) ? statSync(customExe).size : 0} path=${customExe}`);

console.log('E2E_INSTALL_OK');
process.exit(0);
