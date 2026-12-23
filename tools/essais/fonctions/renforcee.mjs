// Sécurité renforcée : gardée au lancement suivant, retirée sur demande, sans toucher aux autres sites. Et anciens réglages repris.
import https from 'node:https'; import fs from 'node:fs'; import { start, wait, until, ok, hand, failures, R, S, ICI, keys } from './banc.mjs';
const P = 8670, port = 9466; https.createServer({ ...keys() }, (q, r) => { r.writeHead(200, { 'content-type': 'text/html' }); r.end('<!doctype html><title>x</title>x'); }).listen(P);
const o = { dir: 'e8', port, args: ` --ignore-certificate-errors --host-resolver-rules="MAP *.essai.fr:443 127.0.0.1:${P}"`, urls: ['https://un.essai.fr/'], cfg: "language = 'fr'\ndiscard_after_mins = 15\n" };
const loop = `(()=>{const t=performance.now();let s=0;for(let i=0;i<3e7;i++){s=(s+i*3)|0}return Math.round(performance.now()-t)})()`;
let b = await start(o), m = hand(b); let p = await b.page('un.essai'); await wait(1500); ok('15 minutes deviennent 5', /discard_after_mins: 5\b/.test(b.log())); m.click(80, 20); await wait(500);
const flip = async () => { for (let i = 0; i < 3; i++) { m.click(140, 63); if (m.menu('Sécurité renforcée').startsWith('choisi')) break; } await wait(4000); };
const both = async () => { const r = []; for (const n of ['un', 'deux']) { m.click(n === 'un' ? 80 : 320, 20); await wait(900); const q = await b.page(n + '.essai'); r.push(await q.ev(loop)); q.close(); } return r; };
const two = async () => { const p = await b.page('un.essai'); await wait(800); await p.ev(`window.open('https://deux.essai.fr/');1`, true); await wait(1200); }; await two(); const normal = await both(); m.click(80, 20); await wait(500); await flip(); b.stop(); await wait(2000);
b = await start({ ...o, keep: true, cfg: "language = 'fr'\nversion = 1\ndiscard_after_mins = 15\n" }); m = hand(b); await wait(2500); ok('15 choisi exprès est gardé', /discard_after_mins: 15\b/.test(b.log().split('starting;').pop()));
await two(); const strict = await both(); ok('gardée au lancement suivant, un seul site', strict[0] > 3 * normal[0] && strict[1] < 2 * normal[1], `${normal} puis ${strict}`);
m.click(80, 20); await wait(500); await flip(); const back = await both(); ok('retirée', back[0] < 2 * normal[0], back); console.log('échecs', failures()); b.stop(); process.exit(failures() ? 1 : 0);
