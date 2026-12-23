// Menu du site, autorisations, élément masqué, mode sombre forcé, sécurité renforcée, côte à côte.
import http from 'node:http'; import https from 'node:https'; import fs from 'node:fs';
import { start, wait, until, ok, hand, failures, client, R, S, ICI, keys } from './banc.mjs';
const P = 8650, port = 9431;
const page = (q, r) => { r.writeHead(200, { 'content-type': 'text/html' }); r.end(`<!doctype html><title>${q.headers.host.split('.')[0]}</title><body style="background:#fff;color:#000;margin:20px"><h1>${q.headers.host}</h1><div class="colonne"><div class="grand-pub" style="width:300px;height:120px;background:#fc0"><p class="pub">PUBLICITE</p></div></div><p id="x">texte</p></body>`); };
https.createServer({ ...keys() }, page).listen(P);
const b = await start({ dir: 'e2', port, args: ` --ignore-certificate-errors --host-resolver-rules="MAP *.essai.fr:443 127.0.0.1:${P}"`, urls: ['https://un.essai.fr/'], cfg: "language = 'fr'\nforce_dark = true\nlog_level = 'debug'\n" });
const m = hand(b); const tab = async n => client((await until(async () => (await b.pages()).find(t => t.url.includes(n)))).webSocketDebuggerUrl);
let p = await tab('un.essai'); await wait(1500);
const icon = () => m.click(140, 63); const menu0 = m.menu; m.menu = c => { for (let i = 0; i < 3; i++) { const r = menu0(c); if (r !== 'AUCUN MENU') return r; console.log('(menu pas venu, nouvel essai)', b.log().split('\n').filter(l => /ui /.test(l)).pop()?.slice(1, 90)); icon(); } return 'AUCUN MENU'; };
const color = async q => { const s = (await q('Page.captureScreenshot', { clip: { x: 500, y: 300, width: 2, height: 2, scale: 1 } })).result?.data; fs.writeFileSync(`${S}/c.png`, Buffer.from(s, 'base64')); const { execFileSync } = await import('node:child_process'); return execFileSync('python', ['-I', '-c', `from PIL import Image;print(Image.open(r'${S}/c.png').convert('RGB').getpixel((0,0))[0])`], { encoding: 'utf8' }).trim(); };
ok('page assombrie', Number(await color(p)) < 80, await color(p));
await p.ev(`location.href='https://deux.essai.fr/';1`, true); await wait(1500); p = await tab('deux.essai'); ok('assombrie après changement de site', Number(await color(p)) < 80, await color(p));
await p.ev(`location.href='https://un.essai.fr/';1`, true); await wait(1200); p = await tab('un.essai');
icon(); console.log(m.menu());
await wait(300); icon(); console.log(m.menu('Garder les couleurs')); await wait(700); ok('couleurs gardées sur demande', Number(await color(p)) > 200, await color(p));
icon(); console.log(m.menu('Notifications > Autoriser')); await wait(700); ok('notifications autorisées', await p.ev(`navigator.permissions.query({name:'notifications'}).then(x=>x.state)`) === 'granted', await p.ev(`navigator.permissions.query({name:'notifications'}).then(x=>x.state)`));
icon(); console.log(m.menu('Caméra > Refuser')); await wait(700); ok('caméra refusée', await p.ev(`navigator.permissions.query({name:'camera'}).then(x=>x.state)`) === 'denied'); icon(); console.log(m.menu());
// élément masqué
await wait(300); icon(); console.log(m.menu('Masquer un')); await wait(800);
const at = JSON.parse(await p.ev(`JSON.stringify((r=>[r.left+30,r.top+100])(document.querySelector('.grand-pub').getBoundingClientRect()))`));
const mouse = (type, more = {}) => p('Input.dispatchMouseEvent', { type, x: at[0], y: at[1], ...more });
await mouse('mouseMoved'); await wait(200); await mouse('mouseMoved', { x: at[0] + 3 }); await wait(300); fs.writeFileSync(`${S}/e2-choix.png`, Buffer.from((await p('Page.captureScreenshot')).result.data, 'base64'));
await mouse('mousePressed', { button: 'left', clickCount: 1 }); await mouse('mouseReleased', { button: 'left', clickCount: 1 }); await wait(500);
const hid = () => p.ev(`getComputedStyle(document.querySelector('.grand-pub')).display`); ok('élément masqué aussitôt', await hid() === 'none', await hid());
await p('Page.reload'); await wait(1300); ok('toujours masqué après rechargement', await hid() === 'none', await hid()); console.log(fs.readFileSync(`${b.data}/sites.json`, 'utf8').replace(/\s+/g, ' '));
icon(); console.log(m.menu('Remettre')); await wait(1300); ok('élément remis', await hid() === 'block', await hid());
// sécurité renforcée : le moteur repart
const loop = `(()=>{const t=performance.now();let s=0;for(let i=0;i<3e7;i++){s=(s+i*3)|0}return Math.round(performance.now()-t)})()`;
const fast = await p.ev(loop); icon(); console.log(m.menu('Sécurité renforcée')); await wait(4500); p = await tab('un.essai'); await wait(1500); const slow = await p.ev(loop); ok('scripts non compilés', slow > 3 * fast, `${fast} ms puis ${slow} ms`);
console.log(b.log().split('\n').filter(l => /ending|created|panick/.test(l)).join('\n')); m.shot(`${S}/e2-fin.png`);
console.log('échecs', failures()); b.stop(); process.exit(failures() ? 1 : 0);
