// PiP en 720p : node e5.mjs <profil> <port> <choix> <complet>
import { start, wait, until, ok, hand, failures, R, S, ICI, keys } from './banc.mjs';
const [dir = 'm0', port = 9461, choice = 'hd1080', full = 'true'] = process.argv.slice(2);
const b = await start({ dir, port, keep: true, args: ' --mute-audio --autoplay-policy=no-user-gesture-required', urls: ['https://www.youtube.com/watch?v=aqz-KE-bpKQ'], cfg: `language = 'fr'\npip_full = ${full}\n` });
const m = hand(b), p = await b.page('youtube.com/watch');
const P = `(document.querySelector('#movie_player')??documentPictureInPicture.window?.document.querySelector('#movie_player'))`;
const st = async () => JSON.parse(await p.ev(`(()=>{const pl=${P};const v=pl.querySelector('video');return JSON.stringify({t:v.videoWidth+'x'+v.videoHeight,pause:v.paused,s:Math.round(v.currentTime),pip:!!(documentPictureInPicture.window||document.pictureInPictureElement),pref:pl.getPreferredQuality?.(),q:pl.getPlaybackQuality()})})()`));
await until(async () => (await st()).s > 1, 15000); if (choice !== 'auto') await p.ev(`${P}.setPlaybackQualityRange('${choice}','${choice}');1`);
await until(async () => (await st()).t === '1920x1080', choice === 'auto' ? 4000 : 14000); const a = await st(); console.log(dir, 'avant', JSON.stringify(a));
m.click(1077, 63); console.log(m.menu('Vidéo en PiP')); await wait(800); m.ghost();
await until(async () => { const s = await st(); return s.pip && s.t === '1280x720'; }, 15000); const c = await st(); console.log(dir, 'après', c.s - a.s, 's de vidéo'); console.log(dir, 'pip', JSON.stringify(c)); ok(`${dir} PiP au plus en 720p`, c.pip && Number(c.t.split('x')[1]) <= 720 && !c.pause);
console.log('gardé', await p.ev(`localStorage['yt-player-quality']??'rien'`)); for (let i = 0; i < 3; i++) { m.click(1077, 63); if (m.menu('Vidéo en PiP').startsWith('choisi')) break; } await until(async () => { const s = await st(); return !s.pip && s.t === a.t; }, choice === 'auto' ? 6000 : 15000); await wait(3000); const d = await st(); console.log(dir, 'après', JSON.stringify(d)); ok(`${dir} qualité rendue`, !d.pip && (choice === 'auto' || d.t === a.t) && d.pref === a.pref); console.log('gardé', await p.ev(`localStorage['yt-player-quality']??'rien'`)); ok(`${dir} lecture au même endroit`, !d.pause && d.s >= c.s && d.s < c.s + 25);
console.log(b.log().split('\n').filter(l => /pip|panick/i.test(l) && !/Config/.test(l)).slice(-6).map(l => l.slice(26, 150)).join('\n')); b.stop(); process.exit(failures() ? 1 : 0);
