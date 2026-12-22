// node decodage.mjs : lit YouTube, passe au décodage par le processeur puis revient à la carte graphique avec les boutons des
// paramètres, sans relancer bBrowser, et vérifie à chaque fois le décodeur utilisé. CPU=x,y et GPU=x,y : la place des boutons.
import fs from 'node:fs'; import { spawn, execFileSync } from 'node:child_process';
import { DIR, ICI, PORT, ROOT, programme } from './commun.mjs';
const URL_ = 'https://www.youtube.com/watch?v=aqz-KE-bpKQ', EXE = programme(), log = `${DIR}/bbrowser.log`;
const wait = ms => new Promise(r => setTimeout(r, ms)), place = (name, usual) => (process.env[name] ?? usual).split(',').map(Number);
const ui = (...a) => execFileSync('python', ['-I', `${ICI}/ui.py`, ...a.map(String)], { encoding: 'utf8', timeout: 20000 }).trim();
// La page YouTube en lecture : son décodeur, puis ce qui a été lu en 2 secondes.
async function look() {
  for (let i = 0; i < 50; i++) {
    let ws; try {
      const t = (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find(t => t.type === 'page' && t.url.includes('youtube.com/watch')); if (!t) throw 0;
      ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((r, n) => { ws.onopen = r; ws.onerror = n; });
      let id = 0; const waiting = new Map(), props = {};
      ws.onmessage = m => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d.result); if (d.method === 'Media.playerPropertiesChanged') for (const p of d.params.properties) props[p.name] = p.value; };
      const send = (method, params = {}) => Promise.race([new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); }), wait(12000)]);
      const run = async expression => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true }))?.result?.value;
      await send('Media.enable'); const state = await run(fs.readFileSync(`${ICI}/page/play.js`, 'utf8')); if (!/lecture/.test(state ?? '')) throw 0;
      await wait(1500);
      const played = await run(`(async()=>{const v=document.querySelector('#movie_player video'),q=()=>v.getVideoPlaybackQuality(),t=v.currentTime,n=q().totalVideoFrames,l=q().droppedVideoFrames;await new Promise(r=>setTimeout(r,2000));return{avance:+(v.currentTime-t).toFixed(1),images:q().totalVideoFrames-n,perdues:q().droppedVideoFrames-l,taille:v.videoWidth+'x'+v.videoHeight,format:document.querySelector('#movie_player').getStatsForNerds().codecs.slice(0,4)}})()`);
      if (!(played?.avance > 1)) throw 0; ws.close(); return { decodeur: props.kVideoDecoderName, ...played };
    } catch { ws?.close(); await wait(400); }
  }
  return { decodeur: 'aucune lecture' };
}
fs.writeFileSync(`${DIR}/config.toml`, `extra_browser_args = '--mute-audio --autoplay-policy=no-user-gesture-required --remote-debugging-port=${PORT}'\nrestore_session = false\ntray_icon = false\nauto_update = false\nlanguage = "fr"\n`);
fs.writeFileSync(`${DIR}/session.json`, '{"tabs":[],"active":0,"window":{"width":1400.0,"height":900.0,"maximized":false}}'); fs.rmSync(log, { force: true });
const env = { ...process.env, BBROWSER_DATA: DIR }, start = url => { const p = spawn(EXE, [url], { env, stdio: 'ignore', detached: true }); p.unref(); return p; };
const app = start(URL_); let code = 1;
try {
  const first = await look(); console.log('départ     ', JSON.stringify(first));
  const main = ui('list', app.pid).match(/^\((\d+)/)[1];
  start('bbrowser://settings'); await wait(1500); ui('shot', main, `${ROOT}/parametres.png`);
  {
    const engines = () => (fs.readFileSync(log, 'utf8').match(/creating WebView2 environment/g) ?? []).length;
    const change = async (label, at) => { const n = engines(), t = Date.now(); ui('click', main, ...at); while (engines() === n && Date.now() - t < 14000) await wait(50); const took = Date.now() - t; await wait(600); ui('shot', main, `${ROOT}/parametres-${label}.png`); ui('click', main, 110, 22); const seen = await look(); console.log(label.padEnd(11), JSON.stringify(seen), `| nouveau moteur après ${took} ms`); ui('click', main, 340, 22); await wait(700); return seen; };
    const cpu = await change('processeur', place('CPU', '954,495')), gpu = await change('carte', place('GPU', '754,495'));
    const hardware = s => /D3D11|MojoVideoDecoder|DXVA/.test(s.decodeur ?? '');
    code = hardware(first) && !hardware(cpu) && cpu.avance > 1 && hardware(gpu) ? 0 : 1; console.log(code ? 'ÉCHEC' : 'OK : le choix marche dans les deux sens');
  }
} catch (e) { console.log('essai interrompu :', e.message); }
console.log(fs.readFileSync(log, 'utf8').split(/\r?\n/).filter(l => /engine|environment|ERROR|panic/i.test(l)).map(l => '  ' + l.slice(12, 200)).join('\n'));
try { execFileSync('taskkill', ['/PID', String(app.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {}
process.exit(code);
