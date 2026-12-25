// node youtube-refus.mjs : YouTube refuse la vidéo à cause de l'anti-pub (refus simulé, sans compte). Contournée, elle doit se voir ; vraiment refusée, elle doit garder son message. Une pub qui passe (simulée aussi) va à x2, et la vidéo d'après à x1.
import fs from 'node:fs'; import { failures, ok, start, until, wait } from './banc.mjs';
const PORT = Number(process.env.PORT_ESSAIS ?? 9481), HELP = 'https://support.google.com/youtube/answer/3037019', KEY = 'var ytInitialPlayerResponse = ';
const link = { text: 'En savoir plus', navigationEndpoint: { commandMetadata: { webCommandMetadata: { url: HELP, webPageType: 'WEB_PAGE_TYPE_UNKNOWN' } }, urlEndpoint: { url: HELP } } };
const refused = { status: 'UNPLAYABLE', reason: 'Refus simulé', errorScreen: { playerErrorMessageRenderer: { reason: { simpleText: 'Refus simulé' }, subreason: { runs: [link] } } } };
// Remplace la réponse du serveur écrite dans la page par un refus.
function refuse(html) {
  const from = html.indexOf(KEY) + KEY.length; if (from < KEY.length) return null;
  let i = from, depth = 0, text = false;
  for (; i < html.length; i++) { const c = html[i]; if (text) { if (c === '\\') i++; else if (c === '"') text = false; } else if (c === '"') text = true; else if (c === '{') depth++; else if (c === '}' && --depth === 0) { i++; break; } }
  const answer = { ...JSON.parse(html.slice(from, i)), playabilityStatus: refused }; delete answer.streamingData;
  return html.slice(0, from) + JSON.stringify(answer).replaceAll('</', '<\\/') + html.slice(i);
}
const b = await start({ dir: 'youtube-refus', port: PORT, keep: true, args: ' --mute-audio --autoplay-policy=no-user-gesture-required' });
const lists = await until(() => fs.existsSync(`${b.data}/filters/engine.dat`), 25000, 300); ok('les listes anti-pub sont là', lists); await wait(500);
const target = await until(async () => (await b.pages())[0]), ws = new WebSocket(target.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
let id = 0, placed = false, cut = false; const waiting = new Map(), send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
ws.onmessage = async m => {
  const d = JSON.parse(m.data); if (d.id) return waiting.get(d.id)?.(d.result ?? d);
  if (d.method !== 'Fetch.requestPaused') return;
  const { requestId, resourceType, responseHeaders, responseStatusCode } = d.params;
  if (resourceType !== 'Document') return cut ? send('Fetch.failRequest', { requestId, errorReason: 'Failed' }) : send('Fetch.continueRequest', { requestId });
  const got = await send('Fetch.getResponseBody', { requestId }), html = refuse(Buffer.from(got.body, got.base64Encoded ? 'base64' : 'utf8').toString()); placed = !!html;
  send('Fetch.fulfillRequest', { requestId, responseCode: responseStatusCode, responseHeaders: responseHeaders.filter(h => !/content-(length|encoding)/i.test(h.name)), body: html ? Buffer.from(html).toString('base64') : got.body });
};
await send('Network.enable'); await send('Emulation.setFocusEmulationEnabled', { enabled: true }); await send('Network.setBypassServiceWorker', { bypass: true }); await send('Network.setCacheDisabled', { cacheDisabled: true });
await send('Network.setCookie', { name: 'SOCS', value: 'CAI', domain: '.youtube.com', path: '/', secure: true, expires: Date.now() / 1000 + 86400 }); // les cookies sont refusés
await send('Fetch.enable', { patterns: [{ urlPattern: 'https://www.youtube.com/watch*', resourceType: 'Document', requestStage: 'Response' }, { urlPattern: '*/youtubei/v1/player*', requestStage: 'Request' }] });
const look = async () => JSON.parse((await send('Runtime.evaluate', { returnByValue: true, expression: `(() => { const m = document.getElementById('movie_player'), v = m?.querySelector('video'), r = v?.getBoundingClientRect(); return JSON.stringify({ temps: v?.currentTime ?? 0, refus: !!document.querySelector('ytd-watch-flexy[player-unavailable]'), message: (document.querySelector('ytd-watch-flexy #error-screen')?.offsetHeight ?? 0) > 0, image: !!r?.width && m.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)) }); })()` })).result.value);
for (cut of [false, true]) {
  placed = false; await send('Page.navigate', { url: 'https://www.youtube.com/watch?v=' + (cut ? 'aqz-KE-bpKQ' : 'dQw4w9WgXcQ') });
  let s = {}; const done = await until(async () => { s = await look(); return s.refus && (cut ? s.message : s.temps > 2); }, 20000, 500); await wait(1500); s = await look();
  ok('le refus est dans la page', placed && !!done, JSON.stringify(s));
  if (cut) ok('vraiment refusée : le message reste', s.message && !s.image && s.temps === 0); else ok("contournée : l'image se voit et se clique", !!await until(async () => { s = await look(); return s.refus && s.image && !s.message && s.temps > 2; }, 12000, 500), JSON.stringify(s));
}
// Une pub : le lecteur porte la classe « ad-showing » tant qu'elle dure.
await send('Fetch.disable'); await send('Page.navigate', { url: 'https://www.youtube.com/watch?v=aqz-KE-bpKQ' });
const speed = async (js = '') => (await send('Runtime.evaluate', { returnByValue: true, expression: `(() => { const m = document.getElementById('movie_player'), v = m?.querySelector('video'); ${js}; return v && v.currentTime > 1 ? v.playbackRate : 0; })()` })).result.value;
ok('une vidéo se lit à x1', await until(async () => await speed() === 1, 15000, 300));
await speed("m.classList.add('ad-showing')"); ok('une pub passe à x2, pas plus', await until(async () => await speed() === 2, 3000, 100));
await speed("m.classList.remove('ad-showing'); m.loadVideoById('dQw4w9WgXcQ')"); await wait(1500); ok("la vidéo d'après revient à x1", await until(async () => await speed() === 1, 12000, 300));
process.exit(failures() ? 1 : 0);
