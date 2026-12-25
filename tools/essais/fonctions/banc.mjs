// Banc d'essai : ouvre une copie de bBrowser invisible sur l’écran, la pilote, l'arrête.
import fs from 'node:fs'; import path from 'node:path'; import { spawn, execFileSync } from 'node:child_process';
export const ICI = path.dirname(decodeURIComponent(new URL(import.meta.url).pathname.slice(1)));
export const wait = ms => new Promise(r => setTimeout(r, ms));
export const R = process.env.TEMP.replaceAll('\\', '/') + '/bbrowser-essais';
export const S = `${R}/images`; fs.mkdirSync(S, { recursive: true });
// Un certificat jetable pour les sites d'essai de ce PC, fait par l'openssl livré avec Git.
export function keys() { const k = `${S}/k.pem`, c = `${S}/c.pem`; if (!fs.existsSync(c)) execFileSync(process.env.OPENSSL ?? 'openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', k, '-out', c, '-days', '365', '-subj', '/CN=essai.fr'], { stdio: 'ignore' }); return { key: fs.readFileSync(k), cert: fs.readFileSync(c) }; }
const W = `${ICI}/../w.py`;
export const py = (...a) => execFileSync('python', ['-I', ...a], { encoding: 'utf8' });
export async function until(f, ms = 15000, step = 150) { const t = Date.now(); while (Date.now() - t < ms) { try { const v = await f(); if (v) return v; } catch {} await wait(step); } return null; }
export async function client(url) {
  const ws = new WebSocket(url); let id = 0; const w = new Map(); ws.onmessage = m => { const d = JSON.parse(m.data); w.get(d.id)?.(d); w.delete(d.id); };
  await new Promise((r, x) => { ws.onopen = r; ws.onerror = x; });
  const send = (method, params = {}) => new Promise(r => { w.set(++id, r); ws.send(JSON.stringify({ id, method, params })); setTimeout(() => { if (w.delete(id)) r({ error: 'délai' }); }, 60000).unref(); });
  send.ev = async (expression, userGesture = false) => { const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture }); return r.error ? `ERREUR ${JSON.stringify(r.error)}` : r.result.exceptionDetails ? 'ERREUR ' + (r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text) : r.result.result.value; };
  send.close = () => ws.close(); return send;
}
export async function start({ exe = process.env.EXE ?? `${R}/bbt.exe`, dir, cfg = '', urls = ['about:blank'], port, prefs, args = '', env = {}, keep = false, restore = false, tabs = [], active = 0 }) {
  const data = `${R}/${dir}/profil`; if (!keep) fs.rmSync(data, { recursive: true, force: true }); fs.mkdirSync(data, { recursive: true });
  fs.writeFileSync(`${data}/config.toml`, `extra_browser_args = '--remote-debugging-port=${port}${args}'\nrestore_session = ${restore}\ntray_icon = false\nauto_update = false\n${cfg}`);
  if (!keep || !restore) fs.writeFileSync(`${data}/session.json`, JSON.stringify({ tabs, active, window: { width: 1100, height: 760, maximized: false } }));
  if (prefs) { const d = `${data}/webview2/EBWebView/Default`; fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(`${d}/Preferences`, JSON.stringify(prefs)); }
  const app = spawn(exe, urls, { env: { ...process.env, BBROWSER_DATA: data, ...env }, stdio: 'ignore', detached: true }); app.unref();
  const move = () => { try { py(`${ICI}/fantome.py`, String(app.pid)); } catch {} };
  for (let i = 0; i < 8; i++) { move(); await wait(100); }
  const pages = async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).filter(t => t.type === 'page');
  const b = { pid: app.pid, data, port, pages, move,
    page: async (m, ms = 20000) => { const t = await until(async () => (await pages()).find(t => t.url.includes(m)), ms); return t && client(t.webSocketDebuggerUrl); },
    log: () => { try { return fs.readFileSync(`${data}/bbrowser.log`, 'utf8'); } catch { return ''; } },
    stop: () => { try { execFileSync('taskkill', ['/PID', String(app.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {} } };
  process.on('exit', b.stop);
  return b;
}
let bad = 0; export const ok = (name, good, more = '') => { if (!good) bad++; console.log(good ? 'OK   ' : 'ÉCHEC', name, more); }; export const failures = () => bad;
const GHOST = `${ICI}/fantome.py`, UI = `${ICI}/../ui.py`, MENU = `${ICI}/menu.py`;
export function hand(b) { // la souris et les menus de la fenêtre, sans toucher à l'écran de l'utilisateur
  const main = () => Number(py(W, 'windows', String(b.pid)).split('\n').find(l => l.includes('bBrowser') && !l.includes('bBrowserPip'))?.match(/\((\d+)/)?.[1]);
  return { main, click: (x, y) => py(UI, 'click', String(main()), String(Math.round(x)), String(Math.round(y))), ghost: () => py(GHOST, String(b.pid)), shot: f => py(UI, 'shot', String(main()), f), menu: c => py(MENU, String(b.pid), ...(c ? [c] : [])).trim() };
}
setTimeout(() => { console.log('garde-temps : essai trop long'); process.exit(2); }, Number(process.env.LIMITE ?? 75) * 1000).unref();
