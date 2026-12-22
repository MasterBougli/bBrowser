// node pip.mjs [garde] : ouvre une copie de test sur YouTube, met la vidéo en PiP, recouvre la fenêtre puis la réduit, et dit si la lecture et l'image continuent.
// MODE=moteur essaie le PiP simple du moteur, MODE=icone ferme la fenêtre vers l'icône près de l'horloge au lieu de la réduire.
// Contrairement à mesure.mjs, rien n'est coupé dans le moteur : la détection des fenêtres cachées peut être en cause.
import fs from 'node:fs'; import { spawn, execFileSync } from 'node:child_process';
import { DIR, ICI, PORT, ROOT, programme } from './commun.mjs';
const URL_ = process.env.PAGE ?? 'https://www.youtube.com/watch?v=aqz-KE-bpKQ', [BX, BY] = (process.env.BOUTON ?? '1305,63').split(',').map(Number);
const MODE = process.env.MODE ?? '', tray = MODE === 'icone';
const wait = ms => new Promise(r => setTimeout(r, ms));
const ui = (...a) => execFileSync('python', ['-I', `${ICI}/ui.py`, ...a.map(String)], { encoding: 'utf8', timeout: 20000 }).trim();
const windows = pid => ui('list', pid).split(/\r?\n/).filter(Boolean).map(l => ({ hwnd: Number(l.match(/^\((\d+)/)[1]), pip: l.includes("'bBrowserPip'"), line: l }));
async function client(url) {
  const ws = new WebSocket(url); let id = 0; const waiting = new Map();
  ws.onmessage = m => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); };
  await new Promise((r, n) => { ws.onopen = r; ws.onerror = n; });
  return async expression => {
    const answer = new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true, userGesture: true } })); });
    const r = await Promise.race([answer, wait(12000)]);
    return r?.result?.exceptionDetails ? 'erreur ' + r.result.exceptionDetails.exception?.description?.slice(0, 200) : r?.result?.result?.value ?? 'sans réponse';
  };
}
async function page() {
  for (let i = 0; i < 60; i++) { try { const t = (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find(t => t.type === 'page' && t.url.startsWith('http')); if (t) return client(t.webSocketDebuggerUrl); } catch {} await wait(300); }
  throw new Error('la page ne répond pas');
}
// Le lecteur, où qu'il soit : dans la page ou dans la petite fenêtre. Mesuré sur 2 secondes.
const PROBE = `(async () => {
  const pip = window.documentPictureInPicture?.window, doc = pip?.document ?? document;
  const v = doc.querySelector('video') ?? document.querySelector('#movie_player video'); if (!v) return JSON.stringify({ video: false, pip: !!pip });
  const t = v.currentTime, f = v.getVideoPlaybackQuality().totalVideoFrames; let drawn = 0, stop = false;
  const tick = () => { drawn++; if (!stop) (pip ?? window).requestAnimationFrame(tick); }; (pip ?? window).requestAnimationFrame(tick);
  await new Promise(r => setTimeout(r, 2000)); stop = true; const q = v.getVideoPlaybackQuality();
  return JSON.stringify({ pip: !!pip, pause: v.paused, avance: +(v.currentTime - t).toFixed(1), images: q.totalVideoFrames - f, dessins: drawn, page: document.visibilityState, petite: pip?.document.visibilityState, taille: v.videoWidth + 'x' + v.videoHeight, moteur: !!document.pictureInPictureElement });
})()`;
fs.writeFileSync(`${DIR}/config.toml`, `extra_browser_args = '--mute-audio --autoplay-policy=no-user-gesture-required --remote-debugging-port=${PORT} ${process.env.OPTIONS ?? ''}'\nrestore_session = false\ntray_icon = ${tray}\nclose_to_tray = ${tray}\npip_full = ${MODE !== 'moteur'}\nlog_level = "trace"\n`);
fs.writeFileSync(`${DIR}/session.json`, '{"tabs":[],"active":0,"window":{"width":1400.0,"height":900.0,"maximized":false}}');
const app = spawn(programme(), [URL_], { env: { ...process.env, BBROWSER_DATA: DIR }, stdio: 'ignore', detached: true }); app.unref();
fs.writeFileSync(`${ROOT}/pid.txt`, String(app.pid)); console.log('pid', app.pid);
let code = 1;
try {
  const p = await page(); await wait(1500);
  // La fenêtre des cookies met la vidéo en pause : le choix le plus discret.
  let cookies = ''; for (let i = 0; i < 12 && cookies !== 'refusés'; i++) { cookies = await p(`(()=>{const b=[...document.querySelectorAll('button')].find(b=>/tout refuser|reject all/i.test(b.innerText+' '+(b.ariaLabel??'')));if(b){b.click();return 'refusés'}return 'pas demandés'})()`); await wait(400); }
  console.log('cookies :', cookies);
  await wait(2000);
  let state = ''; for (let i = 0; i < 5 && !/lecture/.test(state); i++) state = await p(fs.readFileSync(`${ICI}/page/play.js`, 'utf8'));
  console.log('vidéo :', state);
  const main = windows(app.pid).find(w => !w.pip);
  if (!BX) { ui('shot', main.hwnd, `${ROOT}/fenetre.png`); console.log('BOUTON=x,y manque ; image :', `${ROOT}/fenetre.png`, main.line); }
  else {
    ui('click', main.hwnd, BX, BY); await wait(3000);
    // La petite fenêtre du moteur appartient à son propre processus.
    const v = await (await fetch(`http://127.0.0.1:${PORT}/json/version`)).json(), ws = new WebSocket(v.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
    const engine = await new Promise(r => { ws.onmessage = m => r(JSON.parse(m.data).result.processInfo.find(p => p.type === 'browser').id); ws.send('{"id":1,"method":"SystemInfo.getProcessInfo"}'); }); ws.close();
    const small = () => MODE === 'moteur' ? windows(engine).find(w => w.line.trim().endsWith('True)')) : windows(app.pid).find(w => w.pip);
    const look = async label => {
      const info = JSON.parse(await p(PROBE)), w = small(); let picture = 'pas de petite fenêtre';
      if (w) { for (const n of [1, 2]) { ui('grab', w.hwnd, `${ROOT}/pip-${label}-${n}.png`); await wait(900); }
        picture = execFileSync('python', ['-I', '-c', 'import sys;from PIL import Image,ImageChops,ImageStat;a,b=[Image.open(p).convert("L") for p in sys.argv[1:]];print("ecart %.2f, clarte %.0f"%(ImageStat.Stat(ImageChops.difference(a,b)).mean[0],ImageStat.Stat(b).mean[0]))', ...[1, 2].map(n => `${ROOT}/pip-${label}-${n}.png`)], { encoding: 'utf8' }).trim(); }
      console.log(label.padEnd(10), JSON.stringify(info), '|', picture); const moves = !!w && Number(picture.match(/ecart ([\d.]+)/)[1]) > 0.3;
      return !info.pause && info.avance > 1.3 && info.images > 20 && moves;
    };
    const before = await look('ouverte'); const cover = spawn('python', ['-I', `${ICI}/ui.py`, 'cover', String(main.hwnd), '14'], { stdio: 'ignore' }); await wait(3500);
    const covered = await look('recouverte'); cover.kill(); await wait(1000); const hide = () => tray ? ui('click', main.hwnd, 1377, 20) : ui('minimize', main.hwnd); hide(); await wait(700);
    const at3 = await look('reduite3'); await wait(Number(process.env.ATTENTE ?? 3) * 1000);
    const later = await look('reduite'); let back = true, closed = true;
    if (!tray) {
      ui('restore', main.hwnd); await wait(700); ui('shot', main.hwnd, `${ROOT}/rendue.png`); back = await look('rendue');
      // Le PiP fermé pendant que la fenêtre est réduite : la page doit revenir entière, avec son lecteur.
      hide(); await wait(1500); await p('(async()=>{documentPictureInPicture.window?.close(); if(document.pictureInPictureElement) await document.exitPictureInPicture()})()'); await wait(1200);
      ui('restore', main.hwnd); await wait(1500); ui('shot', main.hwnd, `${ROOT}/fermee-1.png`); const info = JSON.parse(await p(PROBE)); ui('shot', main.hwnd, `${ROOT}/fermee-2.png`);
      const moved = execFileSync('python', ['-I', '-c', 'import sys;from PIL import Image,ImageChops,ImageStat;a,b=[Image.open(p).convert("L").crop((16,155,960,690)) for p in sys.argv[1:]];print("%.2f"%ImageStat.Stat(ImageChops.difference(a,b)).mean[0])', `${ROOT}/fermee-1.png`, `${ROOT}/fermee-2.png`], { encoding: 'utf8' }).trim();
      closed = !small() && !info.pip && !info.moteur && info.page === 'visible' && info.avance > 1.3 && Number(moved) > 0.3; console.log('PiP fermé ', JSON.stringify(info), '| ecart', moved);
    }
    console.log((code = before && covered && at3 && later && back && closed ? 0 : 1) ? 'ÉCHEC' : 'OK : le PiP continue');
  }
} catch (e) { console.log('essai interrompu :', e.message); }
if (process.argv[2] !== 'garde') try { execFileSync('taskkill', ['/PID', String(app.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {}
process.exit(code);
