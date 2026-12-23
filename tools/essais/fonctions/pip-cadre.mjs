// PiP d'un lecteur venu d'un autre site, dans un cadre (Vidmoly, Sibnet…) : la vidéo continue sans se recharger, puis revient à sa place.
// VRAI=<adresse d'un épisode> LECTEUR=<nom> : le vrai Anime-Sama. Donne alors des images à regarder, le contenu du lecteur n'étant pas à nous.
import http from 'node:http'; import { start, wait, until, ok, hand, failures, client, py, ICI, S } from './banc.mjs';
const vrai = process.env.VRAI, N = Number(process.env.N ?? 0), P = 8730 + N, port = (vrai ? 9460 : 9451) + N; let chargements = 0;
const lecteur = `<body style="margin:0;background:#000"><video controls muted autoplay style="width:100%;height:100vh"></video><script>const c=Object.assign(document.createElement('canvas'),{width:640,height:360}),x=c.getContext('2d');let n=0;setInterval(()=>{x.fillStyle='hsl('+(n++*9%360)+' 80% 50%)';x.fillRect(0,0,640,360);x.fillStyle='#fff';x.font='80px sans-serif';x.fillText(n,240,200)},40);document.querySelector('video').srcObject=c.captureStream(25);</script>`;
const site = `<title>site</title><body style="margin:0;background:#224"><div style="height:120px;color:#fff">En-tête</div><div style="transform:scale(1);opacity:.98;overflow:hidden;width:800px;margin:auto"><iframe id="pub" src="http://pub.com/" width="300" height="120"></iframe><iframe id="l" style="width:800px;height:450px;border:3px solid red" src="http://lecteur.com/" allowfullscreen></iframe></div><div style="height:2000px"></div>`;
if (!vrai) http.createServer((q, r) => { r.setHeader('content-type', 'text/html; charset=utf-8'); if (q.headers.host === 'lecteur.com' && q.url === '/') chargements++; r.end(q.headers.host === 'lecteur.com' ? lecteur : q.headers.host === 'site.fr' ? site : 'pub'); }).listen(P, '127.0.0.1');
const b = await start({ dir: (vrai ? 'pip-vrai' : 'pip-cadre') + N, port, urls: [vrai ?? 'http://site.fr/'], cfg: "language = 'fr'\nhttps_first = false\n", args: ` --mute-audio --autoplay-policy=no-user-gesture-required${vrai ? '' : ` --host-resolver-rules="MAP *:80 127.0.0.1:${P}"`}` });
const m = hand(b), cibles = async () => (await fetch(`http://127.0.0.1:${port}/json`)).json();
const petite = () => { const l = py(`${ICI}/../w.py`, 'windows', String(b.pid)).split('\n').find(l => l.includes('bBrowserPip')); return l && { hwnd: Number(l.match(/\((\d+)/)[1]), r: l.match(/\((-?\d+), (-?\d+), (-?\d+), (-?\d+)\)/).slice(1).map(Number) }; };
const shot = (h, f) => py(`${ICI}/../ui.py`, 'shot', String(h), `${S}/${f}`), pip = () => m.click(1005, 63);
const p = await b.page(vrai ? 'anime-sama' : 'site.fr');
if (vrai) {
  await wait(4000); console.log('page :', await p.ev('document.title'));
  console.log('lecteurs :', await p.ev(`[...document.querySelectorAll('#selectLecteurs option')].map(o => o.text.trim()).join(' | ')`));
  for (const o of (process.env.LECTEUR ?? '').split(',').filter(Boolean)) await p.ev(`(() => { const s = document.querySelector('#selectLecteurs'), i = [...s.options].findIndex(o => o.text.trim().toLowerCase().includes(${JSON.stringify(o.toLowerCase())})); if (i >= 0) { s.selectedIndex = i; s.dispatchEvent(new Event('change', { bubbles: true })); } return i; })()`, true);
  await wait(6000); console.log('cadre :', await p.ev(`(() => { const f = document.querySelector('#playerDF'); return f && new URL(f.src).host + ' ' + f.clientWidth + 'x' + f.clientHeight; })()`));
  // La vidéo du lecteur, où qu'elle soit parmi les cadres : lancée sans le son, puis suivie.
  const cadres = await Promise.all((await cibles()).filter(t => t.type === 'iframe').map(t => client(t.webSocketDebuggerUrl).catch(() => null))); let film;
  for (const c of cadres.filter(Boolean)) if (await c.ev(`(async () => { const v = document.querySelector('video'); if (!v) return false; v.muted = true; try { await v.play(); } catch {} return true; })()`, true) === true) film = c;
  const avance = () => film?.ev(`(async () => { const v = document.querySelector('video'), t = v.currentTime; await new Promise(r => setTimeout(r, 2000)); return JSON.stringify({ pause: v.paused, avance: +(v.currentTime - t).toFixed(1), taille: v.videoWidth + 'x' + v.videoHeight, large: innerWidth }); })()`);
  await wait(4000); console.log('vidéo dans la page :', await avance());
  m.ghost(); shot(m.main(), 'vrai-avant.png'); const src = await p.ev(`document.querySelector('#playerDF').src`);
  pip(); const w = await until(petite, 6000); m.ghost(); await wait(2500); ok('petite fenêtre', !!w, JSON.stringify(w)); console.log('vidéo dans la petite fenêtre :', await avance()); if (w) shot(w.hwnd, 'vrai-pip.png'); shot(m.main(), 'vrai-onglet.png');
  pip(); await wait(1500); ok('fermée', !petite()); console.log('vidéo revenue dans la page :', await avance()); ok('même lecteur', src === await p.ev(`document.querySelector('#playerDF').src`)); shot(m.main(), 'vrai-apres.png');
} else {
  const cadre = await until(async () => { const t = (await cibles()).find(t => t.url.includes('lecteur.com')); return t && client(t.webSocketDebuggerUrl); });
  await until(() => b.log().includes('ad filter lists updated'), 25000); // les listes anti-pub occupent longtemps une version debug
  const video = `(async () => { const v = document.querySelector('video'), t = v.currentTime; await new Promise(r => setTimeout(r, 1500)); return { avance: +(v.currentTime - t).toFixed(1), large: innerWidth, vue: document.visibilityState }; })()`;
  const html = `document.documentElement.outerHTML`; await wait(800); const avant = await p.ev(html), v0 = await cadre.ev(video); await p.ev('scrollTo(0, 60)');
  const t0 = Date.now(); pip(); const w = await until(petite, 15000), temps = Date.now() - t0; m.ghost(); ok('petite fenêtre ouverte', !!w, `${temps} ms ${JSON.stringify(w)}`); if (!w) { shot(m.main(), 'cadre-echec.png'); console.log(b.log().slice(-1500)); b.stop(); process.exit(1); } await wait(700);
  const v1 = await cadre.ev(video); ok('la vidéo continue, à la taille de la petite fenêtre', v1.avance > 1 && Math.abs(v1.large - (w.r[2] - w.r[0] - 8)) < 3, JSON.stringify([v0, v1])); ok('rien rechargé', chargements === 1);
  shot(w.hwnd, 'cadre-pip.png'); shot(m.main(), 'cadre-onglet.png');
  // Un autre onglet, puis la fenêtre réduite.
  py(`${ICI}/../ui.py`, 'minimize', String(m.main())); await wait(1200); const v2 = await cadre.ev(video); ok('continue fenêtre réduite', v2.avance > 1 && v2.vue === 'visible', JSON.stringify(v2)); py(`${ICI}/../ui.py`, 'restore', String(m.main())); await wait(600); m.ghost();
  // La croix de la bande, à droite. La souris passe par la petite fenêtre elle-même.
  const barre = await p.ev(`(() => { const h = document.querySelector('[data-bb-pip-bar]'); return h && h.matches(':popover-open') && h.getBoundingClientRect().height; })()`); ok('bande présente', barre === 34, String(barre));
  await p('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 200, y: 15 }); await wait(400); shot(w.hwnd, 'cadre-bande.png'); const clair = f => Number(py('-c', 'import sys;from PIL import Image;i=Image.open(sys.argv[1]).convert("L");print(sum(i.getpixel((x,6)) for x in range(20,460,20))/sum(i.getpixel((x,60)) for x in range(20,460,20)))', `${S}/${f}`)); ok('bande vue au passage de la souris', clair('cadre-bande.png') < 0.8, String(clair('cadre-bande.png'))); await p('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 200, y: 150 }); await wait(3200); shot(w.hwnd, 'cadre-sans-bande.png'); ok('puis cachée', clair('cadre-sans-bande.png') > 0.95, String(clair('cadre-sans-bande.png')));
  const clic = async (x, y) => { for (const type of ['mousePressed', 'mouseReleased']) await p('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }); };
  await clic(150, 15); await wait(300); ok('appui sur la bande sans dégât', !!petite());
  await clic(v1.large - 19, 15); ok('croix : fermée', await until(() => !petite(), 4000)); await wait(800);
  const apres = await p.ev(html), ici = [...avant].findIndex((c, i) => c !== apres[i]); ok('page remise comme avant', avant === apres, avant === apres ? '' : `${avant.slice(Math.max(0, ici - 60), ici + 120)} >>> ${apres.slice(Math.max(0, ici - 60), ici + 120)}`); ok('défilement gardé', await p.ev('scrollY') === 60); const v3 = await cadre.ev(video); ok('vidéo toujours en route dans la page', v3.avance > 1 && v3.large === 800, JSON.stringify(v3)); ok('jamais rechargé', chargements === 1); shot(m.main(), 'cadre-apres.png');
  pip(); await until(petite, 5000); m.ghost(); await wait(500); await p.ev('location.reload()'); ok('page rechargée : petite fenêtre fermée', await until(() => !petite(), 5000)); await wait(800); ok('page de nouveau dans la fenêtre', (await p.ev('innerWidth')) > 1000, String(await p.ev('innerWidth')));
  pip(); await until(petite, 5000); m.ghost(); m.click(268, 28); await wait(1500); const cadre2 = await client((await cibles()).find(t => t.url.includes('lecteur.com')).webSocketDebuggerUrl), v4 = await cadre2.ev(video);
  ok('continue dans un autre onglet', !!petite() && v4.avance > 1 && v4.vue === 'visible', JSON.stringify(v4)); shot(m.main(), 'cadre-deux-onglets.png');
  m.click(20, 28); await wait(700); m.click(232, 28); ok('onglet fermé : petite fenêtre fermée', await until(() => !petite(), 3000)); shot(m.main(), 'cadre-onglet-ferme.png');
}
console.log(b.log().split('\n').filter(l => /panic|picture/.test(l)).join('\n')); console.log('échecs', failures()); b.stop(); process.exit(failures() ? 1 : 0);
