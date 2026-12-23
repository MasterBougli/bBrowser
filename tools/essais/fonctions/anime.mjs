// Anime-Sama : profil lu dans la page, site qui a changé d'adresse, bandeau et bouton Voir, adresse disparue. VRAI=1 : le vrai site à la place des faux.
// Il faut une version debug : l'autre n'écoute que le vrai site.
import http from 'node:http'; import https from 'node:https'; import fs from 'node:fs';
import { start, wait, until, ok, hand, failures, py, ICI, S, keys } from './banc.mjs';
const vrai = !!process.env.VRAI, P = vrai ? 8720 : 8710, port = vrai ? 9442 : 9441, asked = [];
const card = (nom, path, label) => `<div class="as-carte as-carte-anime" data-nom="${nom}"><a class="as-carte-lien" href="/catalogue/${path}/"><div class="as-carte-info"><svg></svg><span>${label}</span><span class="as-carte-temps">19:18</span></div></a></div>`;
const cards = [card('Commencé', 'commence/saison1/vostfr', 'S1 · Épisode 4'), card('Pas regardé', 'autre/saison1/vostfr', 'S1 · Épisode 4'), card('Commencé', 'commence/saison1/vf', 'S1 · Épisode 2'), card('Tout neuf', 'neuf/saison1/vostfr', 'S1 · Épisode 1'), card('Vieux', 'vieux/saison1/vostfr', 'S1 · Épisode 9')].join('');
const officiel = `<a class="btn-primary" href="https://anime-sama.si">Accéder</a>anime-sama.vip <script>[{ name: 'anime-sama.si' },{ name: 'anime-sama.tv' },{ name: 'anime-sama.to' },{ name: 'anime-sama.fr' }]</script>`;
// Ce que bBrowser demande lui-même : le nom du site est le début du chemin. L'ancienne adresse répond, mais sans épisodes.
http.createServer((q, r) => { asked.push(q.url); r.setHeader('content-type', 'text/html; charset=utf-8'); r.end(q.url.startsWith('/anime-sama.pw') ? officiel : q.url.startsWith('/anime-sama.tv/nouveautes') ? cards : '<p>déménagé</p>'); }).listen(P, '127.0.0.1');
https.createServer({ ...keys() }, (q, r) => { r.setHeader('content-type', 'text/html; charset=utf-8'); r.end(`<title>${q.url}</title><h1>${q.headers.host}${q.url}</h1>`); }).listen(P + 1, '127.0.0.1');
const rules = `MAP anime-sama.tv:443 127.0.0.1:${P + 1}, MAP anime-sama.to:443 127.0.0.1:${P + 1}, MAP anime-sama.fr ~NOTFOUND`;
// Le bouton est à 73 points du bord droit de la fenêtre.
const bouton = pid => { const r = py(`${ICI}/../w.py`, 'windows', String(pid)).split('\n').find(l => l.includes('bBrowser')).match(/\((-?\d+), (-?\d+), (-?\d+), (-?\d+)\)/).map(Number); return [r[3] - r[1] - 16 - 73, 111]; };
const dir = vrai ? 'anime-vrai' : 'anime', cfg = "language = 'fr'\nnotifications = false\n";
const opts = { dir, port, cfg, args: vrai ? '' : ` --ignore-certificate-errors --host-resolver-rules="${rules}"`, env: vrai ? {} : { BBROWSER_ANIME_SAMA: `http://127.0.0.1:${P}` } };
const site = 'https://anime-sama.tv/'; const b = await start({ ...opts, urls: [site] });
const etat = () => { try { return JSON.parse(fs.readFileSync(`${b.data}/anime-sama.json`, 'utf8')); } catch { return null; } };
const p = await b.page('anime-sama.tv'); await wait(1500);
ok('profil vide : rien de gardé, rien de demandé', !etat() && !asked.length);
await p.ev(`(() => { const s = (k, v) => localStorage.setItem(k, JSON.stringify(v)); s('histoUrl', ['/catalogue/commence/saison1/vostfr/', '/catalogue/one-piece/scan/vf/']); s('histoNom', ['Commencé', 'One Piece']); s('histoEp', ['Episode 3', 'Chapitre 1100']); s('histoImg', ['', '']); s('histoType', ['Saison 1', 'Scans']); s('histoLang', ['VOSTFR', 'VF']); s('histoNum', [2, 1099]); s('histoT', [1, 2]); location.reload(); return 1; })()`);
const suivi = await until(etat, 12000); ok('profil lu dans la page', suivi?.followed?.length === 1 && suivi.followed[0].episode === 3, JSON.stringify(suivi?.followed));
const poids = () => Number(py(`${ICI}/../w.py`, 'sizes', String(b.pid)).split('=')[1]);
if (vrai) {
  await wait(6000); const avant = poids();
  const vu = await until(() => etat()?.seen?.length && etat(), 40000); ok('vrai site lu', vu?.seen.length > 30 && vu.news.length === 0, `${vu?.host}, ${vu?.seen.length} épisodes, ${vu?.known.length} animés`);
  await wait(3000); console.log(`programme bBrowser seul : ${avant} Mo avant la vérification, ${poids()} après`);
} else {
  // Comme si bBrowser avait déjà regardé le site hier, à son ancienne adresse.
  const premier = await until(() => etat()?.host === 'anime-sama.tv' && etat(), 40000); ok('premier passage silencieux', premier && !premier.news.length && premier.seen.length === 5);
  b.stop(); await wait(1200); fs.writeFileSync(`${b.data}/anime-sama.json`, JSON.stringify({ ...premier, host: 'anime-sama.to', seen: ['/catalogue/vieux/saison1/vostfr/ S1 · Épisode 9'], known: ['vieux'] })); asked.length = 0;
  const c = await start({ ...opts, keep: true, urls: ['https://anime-sama.fr/catalogue/commence/'] }), m = hand(c);
  ok('adresse disparue : même page à la nouvelle', !!(await until(async () => (await c.pages()).some(t => t.url === 'https://anime-sama.to/catalogue/commence/'), 12000)));
  const fin = await until(() => etat()?.news?.length && etat(), 40000);
  ok('nouvelle adresse trouvée', fin?.host === 'anime-sama.tv' && !asked.some(u => u.includes('.vip')), asked.join(' '));
  ok('seulement ce qui compte', JSON.stringify(fin?.news.map(n => [n.name, n.premiere])) === '[["Tout neuf",true],["Commencé",false]]', JSON.stringify(fin?.news.map(n => n.name + ' ' + n.path)));
  await wait(1200); m.ghost(); m.shot(`${S}/anime-bandeau.png`);
  { m.click(...bouton(c.pid)); await wait(2500); m.shot(`${S}/anime-ouvert.png`);
    const urls = (await c.pages()).map(t => t.url); ok('Voir ouvre un épisode, l’autre attend', urls.some(u => u.startsWith('https://anime-sama.tv/catalogue/')), urls.join(' ')); ok('nouveautés vues', etat().news.length === 0); }
  console.log(c.log().split('\n').filter(l => /Anime-Sama|panic/.test(l)).join('\n')); c.stop();
}
console.log('échecs', failures()); b.stop(); process.exit(failures() ? 1 : 0);
