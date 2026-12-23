// Une mise à jour est prête, puis une version plus récente sort : « Rechercher » reste possible et la remplace, sans jamais perdre celle qui attend.
// EXE doit être une version debug : l'autre n'écoute que le vrai GitHub.
import fs from 'node:fs'; import http from 'node:http'; import crypto from 'node:crypto'; import { execFileSync } from 'node:child_process';
import { start, wait, until, ok, hand, failures, py, ICI, R, S } from './banc.mjs';
const P = 9431, dir = `${R}/maj-suivante`, exe = `${dir}/prog/bbsuite.exe`; fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(`${dir}/prog`, { recursive: true });
const base = fs.readFileSync(process.env.EXE ?? `${R}/bbt.exe`); fs.writeFileSync(exe, base);
// Le même programme, avec quelques octets de plus : on reconnaît ainsi celui qui a été installé.
const corps = v => Buffer.concat([base, Buffer.from(`version ${v}`)]), sha = b => crypto.createHash('sha256').update(b).digest('hex');
let offre = '9.0.0', abime = false, telecharges = 0;
http.createServer((q, r) => {
  if (q.url.startsWith('/exe/')) { telecharges++; return r.end(corps(q.url.slice(5))); }
  r.end(JSON.stringify({ tag_name: `v${offre}`, assets: [{ name: 'bBrowser.exe', browser_download_url: `http://127.0.0.1:${P}/exe/${offre}`, digest: `sha256:${abime ? sha(base) : sha(corps(offre))}` }] }));
}).listen(P, '127.0.0.1');
const b = await start({ exe, dir: 'maj-suivante', port: 9432, cfg: "language = 'fr'\n", env: { BBROWSER_RELEASES: `http://127.0.0.1:${P}/latest` } }), m = hand(b);
const pids = () => [...b.log().matchAll(/pid (\d+), exe/g)].map(x => +x[1]);
process.on('exit', () => { for (const p of pids()) try { if (execFileSync('tasklist', ['/FI', `PID eq ${p}`, '/FO', 'CSV', '/NH'], { encoding: 'utf8' }).includes('bbsuite')) execFileSync('taskkill', ['/PID', String(p), '/T', '/F'], { stdio: 'ignore' }); } catch {} });
const prete = `${b.data}/update/bBrowser.exe`, est = v => fs.existsSync(prete) && fs.readFileSync(prete).equals(corps(v)), compte = re => (b.log().match(re) ?? []).length;
await wait(2500); m.click(1077, 63); console.log(m.menu('Paramètres')); await wait(1000); m.ghost();
const image = f => m.shot(`${S}/${f}.png`), bas = async () => { for (let i = 0; i < 3; i++) { py(`${ICI}/../ui.py`, 'wheel', String(m.main()), '600', '400', '-60'); await wait(60); } await wait(400); };
// Les boutons de la ligne « Version actuelle », la page étant tout en bas : seul, puis à gauche de « Redémarrer maintenant ».
const seul = [808, 350], agauche = [615, 350], redemarrer = [815, 350];
await bas(); image('maj-0'); m.click(...seul); ok('9.0.0 téléchargée', await until(() => /update 9\.0\.0 downloaded/.test(b.log()) && est('9.0.0'), 20000));
await wait(500); await bas(); image('maj-1'); m.click(...agauche); ok('recherche possible : rien de plus récent', await until(() => compte(/no update available/g) === 1, 8000)); await wait(500); image('maj-2');
ok('rien retéléchargé', telecharges === 1, String(telecharges));
offre = '9.2.0'; abime = true; m.click(...agauche); ok('9.2.0 abîmée : refusée', await until(() => /update 9\.2\.0 not downloaded, keeping/.test(b.log()), 15000)); ok('9.0.0 toujours prête', est('9.0.0')); await wait(500); await bas(); image('maj-3');
offre = '9.1.0'; abime = false; m.click(...agauche); ok('9.1.0 téléchargée à la place', await until(() => /update 9\.1\.0 downloaded/.test(b.log()) && est('9.1.0'), 15000)); await wait(500); await bas(); image('maj-4');
m.click(...redemarrer); ok('redémarrage : 9.1.0 installée', await until(() => { for (const p of pids()) try { py(`${ICI}/fantome.py`, String(p)); } catch {} return /installed a staged update; relaunching[\s\S]*starting; data dir/.test(b.log()) && fs.readFileSync(exe).equals(corps('9.1.0')); }, 25000));
console.log('échecs', failures()); process.exit(failures() ? 1 : 0);
