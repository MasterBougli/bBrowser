// node mesure.mjs [--garde] "nom=options" … : une copie de test à la fois, sur la même vidéo en 1080p.
// OFF:a,b coupe des fonctions du moteur ; CFG:cle=valeur règle bBrowser ; CACHE:selecteur masque une partie de la page ; S:n attend n secondes de lecture.
import fs from 'node:fs'; import os from 'node:os'; import { spawn, execFileSync } from 'node:child_process';
import { DIR, ICI, PORT, ROOT, programme } from './commun.mjs';
const URL_ = process.env.PAGE ?? 'https://www.youtube.com/watch?v=aqz-KE-bpKQ', EXE = programme();
const wait = ms => new Promise(r => setTimeout(r, ms));
const py = (...a) => execFileSync('python', ['-I', `${ICI}/w.py`, ...a], { encoding: 'utf8', timeout: 30000 }).trim();
async function client(url) {
  const ws = new WebSocket(url); let id = 0; const waiting = new Map();
  ws.onmessage = m => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); };
  await new Promise((r, n) => { ws.onopen = r; ws.onerror = n; });
  const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  return { send, close: () => ws.close(), eval: async expression => { const r = await Promise.race([send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true }), wait(15000)]); return r?.result?.result?.value ?? 'sans réponse'; } };
}
async function page() {
  for (let i = 0; i < 50; i++) { try { const l = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); const t = l.find(t => t.type === 'page' && t.url.startsWith('http')); if (t) return client(t.webSocketDebuggerUrl); } catch {} await wait(400); }
  throw new Error('la page ne répond pas');
}
const keep = process.argv[2] === '--garde';
for (const test of process.argv.slice(keep ? 3 : 2)) {
  let free = 0; for (let i = 0; i < 60 && (free = os.freemem() / 2 ** 20) < 950; i++) await wait(5000);
  if (free < 950) { console.log(`${test.split('=')[0]} : abandonné, ${free | 0} Mo libres`); continue; }
  const cut = test.indexOf('='), name = test.slice(0, cut); let flags = test.slice(cut + 1), off = 'msWebOOUI,msPdfOOUI,CalculateNativeWinOcclusion', cfg = '', hidden = '', secs = 22;
  flags = flags.replace(/OFF:([\w,]+)/g, (_, f) => (off += ',' + f, '')).replace(/CFG:(\S+)/g, (_, c) => (cfg += c + '\n', '')).replace(/CACHE:(\S+)/g, (_, c) => (hidden = c, '')).replace(/S:(\d+)/, (_, n) => (secs = +n, '')).trim();
  fs.writeFileSync(`${DIR}/config.toml`, `extra_browser_args = '--mute-audio --autoplay-policy=no-user-gesture-required --remote-debugging-port=${PORT} --disable-features=${off} ${flags}'\nrestore_session = false\nauto_update = false\ntray_icon = ${process.env.ICONE ?? 'false'}\n${cfg}`);
  fs.writeFileSync(`${DIR}/session.json`, '{"tabs":[],"active":0,"window":{"width":1400.0,"height":900.0,"maximized":false}}');
  const app = spawn(EXE, [URL_], { env: { ...process.env, BBROWSER_DATA: DIR }, stdio: 'ignore', windowsHide: true, detached: true }); app.unref();
  fs.writeFileSync(`${ROOT}/pid.txt`, String(app.pid));
  try {
    const p = await page();
    py('move', String(app.pid));
    let state = ''; for (let i = 0; i < 6 && !/lecture/.test(state); i++) state = await p.eval(fs.readFileSync(`${ICI}/page/play.js`, 'utf8'));
    if (hidden) await p.eval(`document.head.appendChild(Object.assign(document.createElement('style'), { textContent: ${JSON.stringify(hidden + '{display:none!important}')} })); 1`);
    await wait((secs - 8) * 1000);
    const b = await client((await (await fetch(`http://127.0.0.1:${PORT}/json/version`)).json()).webSocketDebuggerUrl);
    const seen = [];
    for (let n = 0; n < 5; n++) {
      const procs = (await b.send('SystemInfo.getProcessInfo')).result.processInfo;
      const sizes = Object.fromEntries(py('sizes', [app.pid, ...procs.map(q => q.id)].join(',')).split(/\s+/).map(l => l.split('=').map(Number)));
      const s = { total: sizes[app.pid], app: sizes[app.pid], page: 0, gpu: 0, moteur: 0, nombre: procs.length, cpu: procs.reduce((c, q) => c + q.cpuTime, 0) };
      for (const q of procs) { const m = sizes[q.id] ?? 0; s.total += m; if (q.type === 'renderer') s.page = Math.max(s.page, m); if (q.type === 'GPU') s.gpu = m; if (q.type === 'browser') s.moteur = m; }
      s.reste = s.total - s.app - s.page - s.gpu - s.moteur;
      seen.push(s); await wait(4000);
    }
    const avg = k => Math.round(seen.reduce((c, s) => c + s[k], 0) / seen.length);
    const now = await p.eval(`(()=>{const p=document.querySelector('#movie_player'),v=p&&p.querySelector('video');if(!v)return location.href;const q=v.getVideoPlaybackQuality();return v.videoWidth+'x'+v.videoHeight+' '+p.getStatsForNerds().codecs.slice(0,4)+' t='+v.currentTime.toFixed(0)+'s perdues='+q.droppedVideoFrames+'/'+q.totalVideoFrames+(v.paused?' PAUSE':'')+' js='+(performance.memory.usedJSHeapSize>>20)})()`);
    console.log(`${name.padEnd(9)} total ${avg('total')} (${seen.map(s => s.total).join(' ')}) | page ${avg('page')} | gpu ${avg('gpu')} | moteur ${avg('moteur')} | reste ${avg('reste')} | bBrowser ${avg('app')} | ${avg('nombre')} processus | cpu ${((seen.at(-1).cpu - seen[0].cpu)).toFixed(1)}s || ${now}`); b.close();
    p.close();
  } catch (e) { console.log(`${name} : ${e.message}`); }
  if (!keep) { try { execFileSync('taskkill', ['/PID', String(app.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {} await wait(1500); }
}
process.exit(0);
