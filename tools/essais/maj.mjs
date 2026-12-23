// EXE=<bBrowser.exe de debug> node maj.mjs : un faux GitHub sur ce PC propose la version 9.0.0 à une copie de test.
// NOTIF=1 ne fait qu'un cas, fenêtre réduite, et garde une image de la notification Windows.
// Vérifie l'installation automatique, puis les cas où il faut prévenir. Il faut une version debug : l'autre n'écoute que le vrai GitHub.
import fs from 'node:fs'; import http from 'node:http'; import crypto from 'node:crypto'; import { spawn, execFileSync } from 'node:child_process'; import { Worker, isMainThread, workerData, parentPort } from 'node:worker_threads';
import { ICI, ROOT } from './commun.mjs';
const wait = ms => new Promise(r => setTimeout(r, ms));
// Le faux GitHub a son propre fil : lancer cinq copies bloque celui-ci, parfois plus longtemps que les 30 s que bBrowser attend.
if (!isMainThread) {
  const { port, body, next, slow, signature } = workerData;
  http.createServer(async (q, r) => { if (slow) await wait(5000); if (q.url === '/exe') return r.end(next); if (q.url === '/sig') return r.end(signature); if (!body) { r.statusCode = 404; return r.end('{}'); } r.end(body); }).listen(port, '127.0.0.1', () => parentPort.postMessage('prêt'));
  await new Promise(() => {});
}
const built = fs.readFileSync(process.env.EXE), digest = 'sha256:' + crypto.createHash('sha256').update(built).digest('hex');
// La version proposée est la même, avec quelques octets de plus à la fin : on reconnaît ainsi celle qui a été installée.
const next = Buffer.concat([built, Buffer.from('version 9')]), nextDigest = 'sha256:' + crypto.createHash('sha256').update(next).digest('hex');
const ui = (...a) => execFileSync('python', ['-I', `${ICI}/ui.py`, ...a.map(String)], { encoding: 'utf8', timeout: 20000 }).trim();
// Une clé jetable, écrite comme Windows écrit les siennes, et ce que signe tools/signature.ps1.
const pair = crypto.generateKeyPairSync('ec', { namedCurve: 'P-256' }), jwk = pair.publicKey.export({ format: 'jwk' });
const key = Buffer.concat([Buffer.from('ECS1'), Buffer.from([32, 0, 0, 0]), Buffer.from(jwk.x, 'base64url'), Buffer.from(jwk.y, 'base64url')]).toString('base64');
const sign = version => crypto.sign('sha256', Buffer.from(`bBrowser ${version} ${nextDigest.slice(7)}`), { key: pair.privateKey, dsaEncoding: 'ieee-p1363' }).toString('base64');
const user = process.env.USERNAME, notif = !!process.env.NOTIF;
async function run(name, port, { release, signature, readOnly = false, expect, installs = false }) {
  const dir = `${ROOT}/maj-${name}`; fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(`${dir}/prog`, { recursive: true }); fs.mkdirSync(`${dir}/data`);
  const exe = `${dir}/prog/bbmaj-${name}.exe`, log = `${dir}/data/bbrowser.log`; fs.writeFileSync(exe, built);
  fs.writeFileSync(`${dir}/data/config.toml`, `tray_icon = ${notif}\n` + 'restore_session = false\nadblock = false\nlanguage = "fr"\n');
  const server = new Worker(new URL(import.meta.url), { workerData: { port, next, signature, slow: notif, body: release && JSON.stringify(release(`http://127.0.0.1:${port}/exe`)) } });
  await new Promise((r, no) => { server.once('message', r); server.once('error', no); });
  const env = { ...process.env, BBROWSER_DATA: `${dir}/data`, BBROWSER_RELEASES: `http://127.0.0.1:${port}/latest`, ...(signature !== undefined && { BBROWSER_UPDATE_KEY: key }) };
  const text = () => fs.existsSync(log) ? fs.readFileSync(log, 'utf8') : '';
  const until = async (what, s = 45) => { for (let i = 0; i < s * 4 && !what.test(text()); i++) await wait(250); return what.test(text()); };
  const pids = []; const start = () => { const p = spawn(exe, [], { env, stdio: 'ignore', detached: true }); p.unref(); pids.push(p.pid); return p; };
  const stop = () => { for (const m of text().matchAll(/pid (\d+), exe/g)) pids.push(+m[1]); for (const p of new Set(pids)) try { if (execFileSync('tasklist', ['/FI', `PID eq ${p}`, '/FO', 'CSV', '/NH'], { encoding: 'utf8' }).includes('bbmaj-')) execFileSync('taskkill', ['/PID', String(p), '/T', '/F'], { stdio: 'ignore' }); } catch {} pids.length = 0; };
  let ok = false, detail = '';
  try {
    if (readOnly) execFileSync('icacls', [`${dir}/prog`.replaceAll('/', '\\'), '/deny', `${user}:(WD,AD)`], { stdio: 'ignore' });
    const app = start(); if (notif) { let w; for (let i = 0; i < 60 && !w; i++) { await wait(200); w = ui('list', app.pid).match(/^\((\d+), 'Window Class'/m); } await wait(1500); ui('minimize', w[1]); }
    ok = await until(expect); await wait(1200); if (notif) ui('corner', `${dir}/notification.png`);
    try { const w = ui('list', app.pid).match(/^\((\d+)/); if (w) ui('shot', w[1], `${dir}/fenetre.png`); } catch {}
    stop(); await wait(1500);
    if (ok && installs) { start(); ok = await until(/installed a staged update; relaunching[\s\S]*starting; data dir/); ok &&= fs.readFileSync(exe).equals(next); await wait(1500); stop(); }
    detail = text().split(/\r?\n/).filter(l => /update/.test(l)).map(l => l.slice(0, 170)).join('\n    ');
  } finally { stop(); await server.terminate(); if (readOnly) execFileSync('icacls', [`${dir}/prog`.replaceAll('/', '\\'), '/remove:d', user], { stdio: 'ignore' }); }
  return `${ok ? 'OK   ' : 'ÉCHEC'} ${name}\n    ${detail}`;
}
const release = (sum, assets = true, signed = false) => url => ({ tag_name: 'v9.0.0', draft: false, assets: assets ? [{ name: 'bBrowser.exe', browser_download_url: url, digest: sum }, ...(signed ? [{ name: 'bBrowser.exe.sig', browser_download_url: url.replace('/exe', '/sig') }] : [])] : [] });
// Tous à la fois : chaque copie a ses propres données, son port et son dossier.
const results = await Promise.all([
  ['rien-de-publie', { expect: /no update available/ }],
  ['automatique', { release: release(nextDigest), expect: /update 9\.0\.0 downloaded/, installs: true }],
  ['fichier-abime', { release: release(digest), expect: /by hand: .*(empreinte)/ }],
  ['signee', { release: release(nextDigest, true, true), signature: sign('9.0.0'), expect: /update 9\.0\.0 downloaded/, installs: true }],
  ['mal-signee', { release: release(nextDigest, true, true), signature: sign('8.0.0'), expect: /REFUSED/ }],
  ['pas-encore-signee', { release: release(nextDigest), signature: '', expect: /not signed yet/ }],
  ['sans-programme', { release: release('', false), expect: /by hand: .*(ne contient pas)/ }],
  ['dossier-protege', { release: release(nextDigest), readOnly: true, expect: /by hand: .*(protégé)/ }],
].filter(([name]) => !notif || name === 'sans-programme').map(([name, how], i) => run(name, 9411 + i, how).catch(e => `ÉCHEC ${name}\n    ${e.message}`)));
console.log(results.join('\n'));
process.exit(results.every(r => r.startsWith('OK')) ? 0 : 1);
