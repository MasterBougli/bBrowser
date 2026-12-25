// node youtube-mur.mjs : le mur anti-pub que YouTube garde prêt pour certains comptes est ajouté à ses réponses (sans compte), et tous ses tests de bloqueur sont allumés. Aucun ne doit rien voir, et la vidéo cliquée ensuite doit se lire sans pub.
import fs from 'node:fs'; import { failures, ok, start, until, wait } from './banc.mjs';
const PORT = Number(process.env.PORT_ESSAIS ?? 9483), FIRST = 'aqz-KE-bpKQ';
const WALL = '"auxiliaryUi":{"messageRenderers":{"bkaEnforcementMessageViewModel":{"displayType":"ENFORCEMENT_MESSAGE_VIEW_MODEL_DISPLAY_TYPE_PLAYER","title":{"content":"Mur simulé"},"isVisible":true}}},';
const placed = { page: 0, answer: 0, code: 0 };
const addWall = (text, where) => text.replace(/"playabilityStatus":\{/g, (m) => { placed[where]++; return WALL + m; });
// Le code de YouTube change de noms à chaque version : seuls ses mots en clair servent de repères.
const openTests = (js) => { const open = js
  .replace(/(\w+\.increment\((\w),(\w)\);)(\3===0&&\(\w=!0\))/, '(window.__tests??={})[$2]=$3;$1$4')
  .replace(/([\w$]+)(=async function\(\)\{(?:(?!async function)[^]){0,120}Promise\.all\(\[[\w$]+\(\),\s?[\w$]+\(\),\s?[\w$]+\(\),\s?[\w$]+\(\)\]\))/, (m, name, rest) => `${name}=window.__test${rest}`)
  .replace(/([\w$]+)(=async function\(\w\)\{(?:(?!async function)[^]){0,120}\("b\.f_")/, (m, name, rest) => `${name}=window.__report${rest}`)
  .replace(/\b[\w$]+\("(ab_pl_man|ab_fk_sk_cl|ab_det_apb_b|ab_det_sc_inj_enf|web_enable_ab_rsp_cl|ab_det_sc_inj|ab_det_el_h_v2|ab_det_sb_lo)"\)/g, '!0');
  if (open !== js) placed.code++; return open; };
const b = await start({ dir: 'youtube-mur', port: PORT, keep: true, args: ' --mute-audio --autoplay-policy=no-user-gesture-required' });
ok('les listes anti-pub sont là', await until(() => fs.existsSync(`${b.data}/filters/engine.dat`), 25000, 300)); await wait(500);
const target = await until(async () => (await b.pages())[0]), ws = new WebSocket(target.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
let id = 0; const waiting = new Map(), send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
ws.onmessage = async m => {
  const d = JSON.parse(m.data); if (d.id) return waiting.get(d.id)?.(d.result ?? d);
  if (d.method !== 'Fetch.requestPaused') return;
  const { requestId, request, responseHeaders = [], responseStatusCode } = d.params, got = await send('Fetch.getResponseBody', { requestId });
  if (got.body === undefined) return send('Fetch.continueRequest', { requestId });
  const text = Buffer.from(got.body, got.base64Encoded ? 'base64' : 'utf8').toString(), url = request.url;
  const body = url.includes('/_/js/') ? openTests(text) : addWall(text, url.includes('/watch?') ? 'page' : 'answer');
  send('Fetch.fulfillRequest', { requestId, responseCode: responseStatusCode, responseHeaders: responseHeaders.filter(h => !/content-(length|encoding)/i.test(h.name)), body: Buffer.from(body).toString('base64') });
};
await send('Network.enable'); await send('Emulation.setFocusEmulationEnabled', { enabled: true }); await send('Network.setBypassServiceWorker', { bypass: true }); await send('Network.setCacheDisabled', { cacheDisabled: true });
// Les cookies sont refusés, et le thème choisi d'avance : sinon la page se recharge toute seule au bout de quelques secondes.
for (const [name, value] of [['SOCS', 'CAI'], ['PREF', 'f6=40000000']]) await send('Network.setCookie', { name, value, domain: '.youtube.com', path: '/', secure: true, expires: Date.now() / 1000 + 86400 });
await send('Fetch.enable', { patterns: ['*/s/_/ytmainappweb/_/js/*', 'https://www.youtube.com/watch*', '*/youtubei/v1/player?*', '*/youtubei/v1/get_watch*'].map(urlPattern => ({ urlPattern, requestStage: 'Response' })) });
const run = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.value;
const look = async () => JSON.parse(await run(`(() => { const m = document.getElementById('movie_player'), v = m?.querySelector('video'), w = document.querySelector('ytd-watch-flexy'), a = w?.playerData; return JSON.stringify({ video: m?.getVideoData?.()?.video_id, temps: Math.round(v?.currentTime ?? 0), pub: !!m?.classList.contains('ad-showing'), pubs: ['adPlacements', 'adSlots', 'playerAds'].filter(k => a?.[k]), pret: !!a?.auxiliaryUi?.messageRenderers?.bkaEnforcementMessageViewModel, mur: !!w?.querySelector('yt-enforcement-message-view-model, ytd-enforcement-message-view-model'), refus: !!w?.hasAttribute('player-unavailable') }); })()`) ?? '{}');
const plays = (s) => s.temps > 2 && !s.mur && !s.refus && !s.pub && !s.pubs.length;
await send('Page.navigate', { url: 'https://www.youtube.com/watch?v=' + FIRST });
await until(() => run('typeof __test === "function" && typeof __report === "function" && !!document.querySelector(\'ytd-watch-flexy #related a[href^="/watch?v="]\')'), 25000, 300);
const seen = JSON.parse(await run(`Promise.race([__test(), new Promise(r => setTimeout(r, 9000, 'trop long'))]).then(v => JSON.stringify({ vu: v, ...window.__tests }))`) ?? '{}');
ok('aucun test du mur ne voit le bloqueur', seen.vu === false && 'j.s_' in seen && !Object.values(seen).includes(0), JSON.stringify(seen));
const told = JSON.parse(await run(`(async () => { const r = {}; await Promise.race([__report((v, k) => { r[k] = v; }), new Promise(r => setTimeout(r, 7000))]); return JSON.stringify(r); })()`) ?? '{}');
ok('aucun test du rapport non plus', Object.keys(told).length > 8 && !Object.values(told).includes(0), JSON.stringify(told));
await run(`[...document.querySelectorAll('ytd-watch-flexy #related a[href^="/watch?v="]')].find(a => !/list=|${FIRST}/.test(a.href)).click()`);
let s = {}; await until(async () => { s = await look(); return s.video !== FIRST && (plays(s) || s.mur); }, 15000, 400);
ok('la vidéo cliquée se lit, le mur restant caché', s.video !== FIRST && plays(s) && s.pret, JSON.stringify({ ...s, ...placed }));
process.exit(failures() ? 1 : 0);
