// Capture a render(f) page frame by frame with the pinned chrome-headless-shell
// (software GL: no GPU memory, no window), over the DevTools protocol on a pipe
// (--remote-debugging-pipe: no TCP port). No npm packages.
//
//   node capture.mjs PAGE.html OUTDIR stills F,F,F    PNG per frame + layout-F.json (window.LAYOUT())
//   node capture.mjs PAGE.html OUT.mp4 render         every frame, piped to ffmpeg (no frame files)
//
// Exits 1 on any page error, console error or failed request, so a broken page
// cannot make a video. The system Chromium is not used: with it frame capture
// stalls after a few seconds (design note, 2026-12-22).
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync, rmSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { chromePath } from './lib/paths.mjs';

const sleep = ms => new Promise(r => setTimeout(r, ms));

const TIMEOUT_MS = 60000;
// The sandbox is on unless NO_SANDBOX=1 (see docs/release-video.md for when this machine needs it).
const sandboxFlag = process.env.RELEASE_VIDEO_NO_SANDBOX === '1' ? ['--no-sandbox'] : [];

// DevTools over --remote-debugging-pipe: chrome reads fd 3 and writes fd 4, messages end in a NUL.
function pipeClient(chrome) {
  const to = chrome.stdio[3], from = chrome.stdio[4];
  let id = 0, buf = '', dead = null;
  const pending = new Map(), listeners = [];
  const fail = err => { dead ||= err; for (const [, p] of pending) { clearTimeout(p.timer); p.reject(dead); } pending.clear(); };
  from.on('data', d => {
    buf += d.toString('utf8');
    let i;
    while ((i = buf.indexOf('\0')) >= 0) {
      const raw = buf.slice(0, i); buf = buf.slice(i + 1);
      let m; try { m = JSON.parse(raw); } catch { continue; }
      if (m.id && pending.has(m.id)) {
        const p = pending.get(m.id); pending.delete(m.id); clearTimeout(p.timer);
        m.error ? p.reject(new Error(`${p.method}: ${m.error.message}`)) : p.resolve(m.result);
      } else for (const l of listeners.slice()) l(m);
    }
  });
  from.on('close', () => fail(new Error('the browser closed its DevTools pipe')));
  from.on('error', e => fail(new Error('DevTools pipe error: ' + e.message)));
  to.on('error', e => fail(new Error('DevTools pipe error: ' + e.message)));
  chrome.once('exit', code => fail(new Error(`the browser exited (${code})`)));
  return {
    on: fn => { listeners.push(fn); return () => listeners.splice(listeners.indexOf(fn), 1); },
    send: (method, params = {}, sessionId, timeout = TIMEOUT_MS) => new Promise((resolve, reject) => {
      if (dead) return reject(dead);
      const i = ++id;
      const timer = setTimeout(() => { pending.delete(i); reject(new Error(`${method}: no answer in ${timeout / 1000} s`)); }, timeout);
      pending.set(i, { resolve, reject, timer, method });
      to.write(JSON.stringify({ id: i, method, params, ...(sessionId ? { sessionId } : {}) }) + '\0', e => { if (e) fail(e); });
    }),
  };
}

export async function capture({ page, out, mode, frames = [], onFrame, ffmpegOut, crf = process.env.CRF || '18' }) {
  const chromeBin = chromePath();
  if (!existsSync(chromeBin)) throw new Error(`no browser at ${chromeBin}; run make release-video-doctor`);
  const profile = resolve(`${out}.chrome-${process.pid}-${Date.now()}`);
  const chrome = spawn(chromeBin, ['--remote-debugging-pipe', `--user-data-dir=${profile}`,
    '--hide-scrollbars', '--enable-unsafe-swiftshader', '--use-angle=swiftshader', ...sandboxFlag,
    '--disable-renderer-backgrounding', '--disable-background-timer-throttling', '--force-color-profile=srgb',
    '--font-render-hinting=none', '--disable-lcd-text', 'about:blank'], { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
  chrome.on('error', () => {});
  let ff, ffGone;
  const finish = async () => {
    if (chrome.exitCode === null && chrome.signalCode === null) {
      const gone = new Promise(r => chrome.once('exit', r));
      chrome.kill();
      await Promise.race([gone, sleep(5000).then(() => chrome.kill('SIGKILL'))]);
    }
    rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  };
  try {
    const cdp = pipeClient(chrome);
    const problems = [];
    let target;
    try { target = await cdp.send('Target.createTarget', { url: 'about:blank' }, undefined, 20000); }
    catch (e) { throw new Error(`the browser did not start (${e.message}; missing system libraries or the sandbox? set RELEASE_VIDEO_NO_SANDBOX=1 to test)`); }
    const { sessionId } = await cdp.send('Target.attachToTarget', { targetId: target.targetId, flatten: true });
    cdp.on(m => {
      if (m.sessionId !== sessionId) return;
      if (m.method === 'Runtime.exceptionThrown') problems.push('exception: ' + (m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text));
      if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') problems.push('console: ' + m.params.args.map(a => a.value ?? a.description).join(' '));
      if (m.method === 'Network.loadingFailed') problems.push('load failed: ' + m.params.errorText + ' ' + (m.params.blockedReason || ''));
    });
    const send = (method, params = {}) => cdp.send(method, params, sessionId);
    const evaluate = async expr => {
      const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
      return r.result?.value;
    };
    for (const d of ['Page', 'Runtime', 'Network']) await send(d + '.enable');
    await send('Emulation.setFocusEmulationEnabled', { enabled: true });
    await send('Page.bringToFront');
    await send('Emulation.setDeviceMetricsOverride', { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
    const loaded = new Promise(r => { const off = cdp.on(m => { if (m.sessionId === sessionId && m.method === 'Page.loadEventFired') { off(); r(); } }); });
    await send('Page.navigate', { url: pathToFileURL(resolve(page)).href + '?capture' });
    await loaded;
    await evaluate('window.ready.then(() => 1)');
    if (problems.length) throw new Error('page: ' + problems.join('; '));
    const v = await evaluate('window.VIDEO');
    await send('Emulation.setDeviceMetricsOverride', { width: v.width, height: v.height, deviceScaleFactor: 1, mobile: false });
    const list = mode === 'render' ? Array.from({ length: v.frames }, (_, i) => i) : frames;

    if (mode === 'render') {
      mkdirSync(resolve(ffmpegOut, '..'), { recursive: true });
      ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', `${v.fps_num}/${v.fps_den}`, '-c:v', 'png', '-i', '-',
        '-vf', 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p', '-color_range', 'tv', '-c:v', 'libx264', '-preset', 'slow', '-crf', String(crf), '-profile:v', 'high',
        '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-r', `${v.fps_num}/${v.fps_den}`, '-movflags', '+faststart', '-an', ffmpegOut],
        { stdio: ['pipe', 'inherit', 'inherit'] });
      ff.stdin.on('error', () => {}); ff.on('error', () => {});
      ffGone = new Promise(r => ff.once('exit', r)); ffGone.catch(() => {});
    } else mkdirSync(out, { recursive: true });

    const t0 = Date.now();
    for (const f of list) {
      // Drawn and decoded, then two animation frames so that the compositor has the new picture before it is captured
      // (a capture taken a moment early showed the previous frame's picture once in a while). Bounded: a page that never
      // gets an animation frame is captured after a quarter of a second.
      await evaluate(`window.renderAt(${f}).then(() => new Promise(r => { const t = setTimeout(r, 250); requestAnimationFrame(() => requestAnimationFrame(() => { clearTimeout(t); r(1); })); }))`);
      const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
      const png = Buffer.from(shot.data, 'base64');
      if (mode === 'render') { if (!ff.stdin.write(png)) await Promise.race([new Promise(r => ff.stdin.once('drain', r)), ffGone.then(c => { throw new Error(`ffmpeg exited ${c}`); })]); }
      else writeFileSync(`${out}/${String(f).padStart(6, '0')}.png`, png);
      if (onFrame) await onFrame(f, evaluate);
      if (problems.length) throw new Error(`frame ${f}: ` + problems.join('; '));
      if (mode === 'render' && f % 240 === 0) console.log(`render: frame ${f}/${v.frames}`);
    }
    if (mode === 'render') {
      ff.stdin.end();
      const code = await ffGone;
      if (code !== 0) throw new Error(`ffmpeg exited ${code}`);
    }
    console.log(`capture: ${list.length} frames of ${v.width}x${v.height} at ${v.fps_num}/${v.fps_den} fps in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
    return v;
  } finally { try { ff?.kill(); } catch {} await finish(); }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [page, out, mode, list = ''] = process.argv.slice(2);
  if (!page || !out || !['stills', 'render'].includes(mode)) { console.error('usage: node capture.mjs PAGE.html OUT stills F,F,F | render'); process.exit(2); }
  const frames = mode === 'stills' ? list.split(',').filter(Boolean).map(Number) : [];
  capture({ page, out, mode, frames, ffmpegOut: out,
    onFrame: mode === 'stills' ? async (f, ev) => writeFileSync(`${out}/layout-${String(f).padStart(6, '0')}.json`, JSON.stringify(await ev('window.LAYOUT()'))) : undefined })
    .catch(e => { console.error('capture: ' + e.message); process.exit(1); });
}
