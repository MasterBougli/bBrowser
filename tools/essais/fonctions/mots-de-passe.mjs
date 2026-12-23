// Mots de passe inventés : Windows Hello simulé, recherche de fuites réelle.
import fs from 'node:fs'; import crypto from 'node:crypto'; import { start, wait, until, ok, hand, failures, py, R, S, ICI, keys } from './banc.mjs';
const hello = process.argv[2] ?? 'yes', dir = `e4-${hello}`, port = hello === 'yes' ? 9451 : 9452;
let o = { dir, port, urls: ['https://example.com/'], cfg: "language = 'fr'\n", env: { BBROWSER_HELLO: hello } };
let b = await start(o); await wait(3000); b.stop(); await wait(1500);
fs.writeFileSync(`${b.data}/faux.csv`, `name,url,username,password\nA,https://site-a.example/,moi-a,password\nB,https://site-b.example/,moi-b,${crypto.randomBytes(12).toString('hex')}\nC,https://site-c.example/,moi-c,123456\n`);
fs.writeFileSync(`${b.data}/pending-import.json`, JSON.stringify({ password_csvs: [`${b.data}/faux.csv`] }));
b = await start({ ...o, keep: true }); const m = hand(b); await wait(2500);
m.click(1077, 63); m.menu('Mots de passe'); await wait(1200); m.shot(`${S}/${dir}-1.png`);
if (hello === 'yes') { m.click(840, 170); await wait(3500); m.shot(`${S}/${dir}-2.png`); }
m.click(850, 250); await wait(900); m.shot(`${S}/${dir}-3.png`);
const l = b.log(); console.log(l.split('\n').filter(x => /password|panick|leak/.test(x) && !/Config/.test(x)).map(x => x.slice(26, 170)).join('\n')); ok('rien de secret dans le journal', !/123456|moi-a/.test(l)); if (hello === 'yes') ok('2 fuites sur 3', /checked for leaks: 2 of 3/.test(l)); fs.rmSync(`${b.data}/faux.csv`);
b.stop(); process.exit(failures() ? 1 : 0);
