import http from 'node:http'; import https from 'node:https'; import net from 'node:net'; import fs from 'node:fs'; import { execFileSync } from 'node:child_process';
import { start, wait, until, ok, hand, failures, R, S, ICI, keys } from './banc.mjs';
const P = 8600;
const BACK = [380, 501], OPEN = [540, 501]; const seen = []; const page = (q, r) => { seen.push(`${Date.now() % 100000} ${q.socket.encrypted ? 'https' : 'http'}://${q.headers.host}${q.url} ${q.method}`);
  if (q.headers.host.startsWith('boucle') && q.socket.encrypted) { r.writeHead(301, { location: `http://${q.headers.host}${q.url}` }); return r.end(); }
  r.writeHead(200, { 'content-type': 'text/html' }); r.end(`<title>${q.headers.host}</title><body style="background:#fff;color:#000;margin:20px"><h1 class="titre">Page</h1><div class="bloc grand-pub"><p class="pub">PUBLICITE</p></div><p id="x">texte</p><form method=post action="/envoi?utm_source=f"><button>go</button></form>`); };
http.createServer(page).listen(P); https.createServer({ ...keys() }, page).listen(P+1); net.createServer(() => {}).listen(P+2);
const rules = [`MAP oui.essai.fr:443 127.0.0.1:${P+1}`,`MAP boucle.essai.fr:443 127.0.0.1:${P+1}`,`MAP non.essai.fr:443 127.0.0.1:1`,`MAP muet.essai.fr:443 127.0.0.1:${P+2}`,`MAP *.essai.fr:80 127.0.0.1:${P}`].join(', ');
const port = 9421, exe = `${R}/bbt.exe`;
const b = await start({ exe, dir: 'e1', port, args: ` --ignore-certificate-errors --host-resolver-rules="${rules}"`, urls: ['https://oui.essai.fr/?utm_source=a&id=3&fbclid=zz'], cfg: "language = 'fr'\n" });
const pages = async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).filter(t => t.type === 'page');
const { client } = await import('./banc.mjs'); const p = await until(async () => { const t = (await pages()).find(t => t.url.includes('essai')); return t && client(t.webSocketDebuggerUrl); }); const m = hand(b);
if (!p) { console.log(b.log().slice(-1500)); process.exit(1); }
await wait(1200); ok('lien nettoyé', await p.ev('location.search') === '?id=3', await p.ev('location.href')); ok('traceur jamais envoyé', !seen.some(s => s.includes('utm')), seen.join(' | '));
const go = u => p.ev(`location.href=${JSON.stringify(u)};1`, true); m.shot(`${S}/e1-0.png`);
await go('http://oui.essai.fr/deux'); await wait(1500); ok('http devient https', (await p.ev('location.href')) === 'https://oui.essai.fr/deux', await p.ev('location.href')); ok('jamais demandé en http', !seen.some(s => s.includes(' http://oui')));
await go('http://non.essai.fr/a'); await wait(1500); ok('sans https : rien demandé en clair', !seen.some(s => s.includes('non.essai')), await p.ev('location.href')); m.shot(`${S}/e1-non.png`);
m.click(...BACK); await wait(1200); ok('bouton Revenir', (await p.ev('location.href')) === 'https://oui.essai.fr/deux', await p.ev('location.href')); m.shot(`${S}/e1-retour.png`);
await go('http://non.essai.fr/a'); await wait(1500); m.click(...OPEN); await wait(1500); ok('bouton Ouvrir quand même', (await p.ev('location.href')) === 'http://non.essai.fr/a', await p.ev('location.href'));
await go('http://non.essai.fr/encore'); await wait(1000); ok('pas de deuxième avertissement', (await p.ev('location.href')) === 'http://non.essai.fr/encore'); await go('https://oui.essai.fr/deux'); await wait(800);
await go('http://boucle.essai.fr/b'); await wait(2000); console.log('boucle', await p.ev('location.href'), seen.filter(s => s.includes('boucle'))); m.shot(`${S}/e1-boucle.png`);
fs.writeFileSync(`${S}/e1.pid`, String(b.pid));
await go('https://oui.essai.fr/trois'); await wait(1000); const t0 = Date.now(); await go('http://muet.essai.fr/c'); await wait(11500); m.shot(`${S}/e1-muet.png`); console.log('muet', await p.ev('location.href'));
await go('https://oui.essai.fr/form'); await wait(1200); await p.ev('document.querySelector("form").submit()', true); await wait(1200); ok('formulaire envoyé entier', seen.some(s => s.includes('/envoi?utm_source=f POST')), seen.slice(-2).join(' | '));
console.log('échecs', failures()); b.stop(); process.exit(failures() ? 1 : 0);
