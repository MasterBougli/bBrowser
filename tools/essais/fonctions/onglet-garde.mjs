// « Ne jamais mettre en pause ni décharger » : l'onglet gardé continue pendant que les autres sont gelés puis déchargés, et revient seul au démarrage.
// Cachée, une page n'est réveillée qu'une fois par seconde : un minuteur d'une seconde pile en manquerait parfois une sur deux, d'où 250 ms.
// LONG=1 (7 minutes, LIMITE=500) : son rythme après 5 minutes cachées, où le moteur ralentit d'habitude les pages, puis son retour après un plantage.
import http from 'node:http'; import fs from 'node:fs'; import { start, wait, until, ok, hand, py, failures, client, S, ICI } from './banc.mjs';
const long = !!process.env.LONG, N = Number(process.env.N ?? (long ? 1 : 0)), P = 8740 + N, port = 9470 + N, signes = {};
http.createServer((q, r) => { const n = q.headers.host.split('.')[0]; if (q.url === '/vie') { (signes[n] ??= []).push(Date.now()); return r.end(); } r.setHeader('content-type', 'text/html'); r.end(`<title>${n}</title><h1>${n}</h1><script>setInterval(() => fetch('/vie', { cache: 'no-store' }), 250)</script>`); }).listen(P, '127.0.0.1');
const depuis = (n, s) => (signes[n] ?? []).filter(t => Date.now() - t < s * 1000).length;
const o = { dir: `garde${N}`, port, restore: true, urls: [], tabs: ['garde', 'autre', 'actif'].map(n => ({ url: `http://${n}.fr/`, title: n, pinned: false })), active: 2, args: `${process.env.ARGS ?? ''} --host-resolver-rules="MAP *:80 127.0.0.1:${P}"` };
const regle = grace => `language = 'fr'\nhttps_first = false\nadblock = false\nsuspend_after_secs = 5\nmax_live_tabs = 1\ndiscard_grace_mins = ${grace}\n`;
let b = await start({ ...o, cfg: regle(5) }), m = hand(b);
const menu = c => { py(`${ICI}/../ui.py`, 'rclick', String(m.main()), '80', '20'); return m.menu(c); }, LIGNE = 'Ne jamais mettre en pause';
await until(() => depuis('actif', 3) > 1); m.ghost(); ok('au départ, seul l’onglet affiché est chargé', !signes.garde && !signes.autre);
console.log(menu(LIGNE)); ok('coché : il se charge derrière, sans prendre la place', await until(() => depuis('garde', 5) > 2) && b.log().match(/switched/g).length === 1);
ok('la case est cochée dans le menu', menu().includes(`[x] ${LIGNE}`));
if (long) {
  for (let i = 0; i < 13; i++) { await wait(30000); console.log(`${(i + 1) / 2} min : ${depuis('garde', 30)} signes en 30 s`); }
  ok('même rythme après 6 minutes', depuis('garde', 60) > 50, String(depuis('garde', 60)));
  const c = await client((await b.pages()).find(t => t.url.includes('garde')).webSocketDebuggerUrl); c('Page.crash'); await wait(1500); ok('page plantée', depuis('garde', 1) === 0);
  ok('il revient seul', await until(() => depuis('garde', 3) > 1, 15000));
} else {
  m.click(320, 20); await until(() => depuis('autre', 3) > 1); m.click(560, 20); await wait(15000);
  ok('l’autre est gelé, pas lui', depuis('autre', 5) === 0 && depuis('garde', 5) >= 4, `autre ${depuis('autre', 5)}, gardé ${depuis('garde', 5)} en 5 s`);
  py(`${ICI}/../ui.py`, 'minimize', String(m.main())); await wait(6000); ok('continue fenêtre réduite', depuis('garde', 4) >= 3, String(depuis('garde', 4)));
  ok('noté dans la session', await until(() => { const t = JSON.parse(fs.readFileSync(`${b.data}/session.json`)).tabs; return t[0].kept === true && !t[1].kept; }, 12000)); b.stop(); await wait(2500);
  for (const n in signes) delete signes[n];
  b = await start({ ...o, keep: true, cfg: regle(0) }); m = hand(b); ok('au redémarrage il se charge seul, pas l’autre', await until(() => depuis('garde', 3) > 1, 20000) && !signes.autre); m.ghost();
  m.click(320, 20); await until(() => depuis('autre', 3) > 1); m.click(560, 20); ok('limites dépassées : l’autre est déchargé', await until(() => /tab 2: discarded/.test(b.log().split('starting;').pop()), 8000)); await wait(5000); ok('pas lui', depuis('garde', 4) >= 3); m.shot(`${S}/garde.png`);
  menu(LIGNE); ok('décoché : traité comme les autres', await until(() => /tab 1: (discarded|frozen)/.test(b.log().split('no longer kept').pop()) && depuis('garde', 3) === 0, 12000));
}
console.log('échecs', failures()); process.exit(failures() ? 1 : 0);
