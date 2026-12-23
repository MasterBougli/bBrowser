// Deux pages côte à côte.
import https from 'node:https'; import fs from 'node:fs';
import { start, wait, until, ok, hand, py, failures, client, R, S, ICI, keys } from './banc.mjs';
const P = 8660, port = 9441;
https.createServer({ ...keys() }, (q, r) => { r.writeHead(200, { 'content-type': 'text/html' }); r.end(`<!doctype html><title>${q.headers.host.split('.')[0]}</title><body style="background:#eef"><h1>${q.headers.host}</h1><button onclick="document.documentElement.requestFullscreen()">plein</button></body>`); }).listen(P);
const b = await start({ dir: 'e3', port, args: ` --ignore-certificate-errors --host-resolver-rules="MAP *.essai.fr:443 127.0.0.1:${P}"`, urls: ['https://un.essai.fr/'], cfg: "language = 'fr'\nsuspend_after_secs = 5\n" });
const m = hand(b); const tab = async n => client((await until(async () => (await b.pages()).find(t => t.url.includes(n)), 8000)).webSocketDebuggerUrl);
let un = await tab('un.essai'); await wait(1200);
await un.ev(`window.open('https://deux.essai.fr/');1`, true); let deux = await tab('deux.essai'); await wait(1200);
const size = async () => [await un.ev('document.visibilityState+" "+innerWidth'), await deux.ev('document.visibilityState+" "+innerWidth')]; console.log('avant', await size());
const more = () => m.click(1077, 63);
more(); console.log(m.menu('Deux pages')); await wait(900); let s = await size(); ok('les deux pages visibles, moitié chacune', s.every(x => /^visible 5[34]\d/.test(x)), s); m.shot(`${S}/e3-1.png`);
await wait(9000); s = await size(); ok('aucune gelée après 9 s', !/frozen/.test(b.log().split('switched').pop()) && s.every(x => x.startsWith('visible')), s);
// un clic dans l'autre page en fait la page active : fenêtre du moteur, prise de focus demandée par la page
const act = () => b.log().split('\n').filter(l => /switched/.test(l)).pop()?.match(/tab (\d+)/)[1];
const souris = (...a) => py(`${ICI}/souris.py`, ...a.map(String)).trim();
console.log(souris('page', m.main(), 800, 400)); await wait(900); ok('cliquer dans l’autre page la rend active', act() === '1', `onglet ${act()}`); m.shot(`${S}/e3-2.png`);
souris('drag', m.main(), 550, 400, 750, 400); await wait(700); s = await size(); ok('glisser la séparation', s[0] === 'visible 347' && s[1] === 'visible 747', s); m.shot(`${S}/e3-5.png`);
souris('drag', m.main(), 750, 400, 550, 400); await wait(500);
m.click(80, 20); await wait(700); s = await size(); ok('changer d’onglet de la paire garde les deux', s.every(x => x.startsWith('visible 5')), s); m.shot(`${S}/e3-3.png`);
m.click(498, 20); await wait(900); s = await size(); ok('un troisième onglet les cache', s.every(x => x.startsWith('hidden')), s); m.click(80, 20); await wait(900); s = await size(); ok('la paire revient', s.every(x => x.startsWith('visible 5')), s);
more(); console.log(m.menu('Ne plus afficher')); await wait(700); s = await size(); ok('fin du côte à côte', /^visible 1[01]\d\d/.test(s[0]) && s[1].startsWith('hidden'), s);
more(); console.log(m.menu('Deux pages')); await wait(900); m.click(224, 21); await wait(900); s = [await deux.ev('document.visibilityState+" "+innerWidth')]; ok('fermer un onglet rend toute la place', /^visible 1/.test(s[0]), s); m.shot(`${S}/e3-4.png`);
console.log(b.log().split('\n').filter(l => /panick|switched|frozen|closed/.test(l)).map(l => l.slice(26, 130)).join('\n')); console.log('échecs', failures()); b.stop(); process.exit(failures() ? 1 : 0);
