// Puts the page's main video in the small window, or takes it back. The main video is the one
// playing, or the largest. Answers "on", "off", "none" (no video), "plain: why" (the full window is
// refused: ask again for the plain one), "frame: aspect" (see below) or "error: why".
//
// The full window takes the site's whole player: subtitles, buttons and all. The plain one is the
// engine's own, with the picture only. A player that is another site's page in a frame can be neither
// looked into nor moved without starting over: it is spread over its own page instead, and bBrowser
// puts that page in the small window ("frame", undone by `frame_back.js`).
const full = window.documentPictureInPicture;
if (full?.window) { full.window.close(); return 'off'; }
if (document.pictureInPictureElement) { await document.exitPictureInPicture(); return 'off'; }

const videos = [], frames = [];
const walk = root => {
  videos.push(...root.querySelectorAll('video'));
  for (const e of root.querySelectorAll('*')) {
    if (e.shadowRoot) walk(e.shadowRoot);
    if (e.tagName !== 'IFRAME') continue;
    let inside = null;
    try { inside = e.contentDocument; } catch {}
    if (inside) walk(inside); else frames.push(e);
  }
};
walk(document);
const score = v => v.clientWidth * v.clientHeight + (v.paused ? 0 : 1e9);
const video = videos.filter(v => v.readyState > 0).sort((a, b) => score(b) - score(a))[0];
// Players ask for full screen; advertisements in frames do not.
const area = e => e.clientWidth * e.clientHeight;
const frame = frames.filter(f => (f.allowFullscreen || /fullscreen/.test(f.allow)) && f.clientWidth >= 200 && f.clientHeight >= 110 && f.checkVisibility()).sort((a, b) => area(b) - area(a))[0];
if (frame && (!video || ((video.paused || video.muted) && area(frame) > area(video)))) {
  const aspect = frame.clientWidth / frame.clientHeight;
  await liftFrame(frame);
  return `frame:${aspect}`;
}
if (!video) return 'none';

if (options.full && full && video.getRootNode() === document) {
  try {
    await openFullWindow(video);
    if (options.lowerQuality) lowerQuality(video, full.window, 'pagehide');
    return 'on';
  } catch (e) { return `plain: ${e.name} ${e.message}`; }
}
try {
  video.disablePictureInPicture = false;
  await video.requestPictureInPicture();
  if (options.lowerQuality) lowerQuality(video, video, 'leavepictureinpicture');
  return 'on';
} catch (e) { return `error: ${e.name} ${e.message}`; }

// A small window needs no more than 720p: YouTube's player is held to that until `end` comes, then
// goes back to what it was allowed before.
function lowerQuality(video, source, end) {
  const player = video.closest('.html5-video-player');
  if (!player?.setPlaybackQualityRange) return;
  const levels = player.getAvailableQualityLevels?.() ?? [];
  const low = ['hd720', 'large', 'medium', 'small', 'tiny'];
  const before = player.getPreferredQuality?.() ?? 'auto';
  if (!levels.includes('hd720') || low.includes(levels[0]) || low.includes(before)) return;
  // Asked for 720p itself, YouTube changes at once. Given a range, it first plays all it has loaded,
  // which is enough to keep a video that is already lower from going up.
  // YouTube notes it as the user's choice for every video to come: its note is put back as it was.
  const note = 'yt-player-quality', noted = localStorage.getItem(note);
  player.setPlaybackQualityRange(low.includes(player.getPlaybackQuality?.()) ? 'tiny' : 'hd720', 'hd720');
  if (noted === null) localStorage.removeItem(note); else localStorage.setItem(note, noted);
  source.addEventListener(end, () => player.setPlaybackQualityRange(before, before), { once: true });
}

// The site's player around the video: the largest parent that is no bigger than the video.
function playerOf(video) {
  const known = video.closest('.html5-video-player');
  if (known) return known;
  const box = video.getBoundingClientRect();
  let player = video;
  for (let e = video.parentElement; e && e !== document.body; e = e.parentElement) {
    const b = e.getBoundingClientRect();
    if (b.width > box.width * 1.02 + 4 || b.height > box.height * 1.02 + 4) break;
    if (b.width && b.height) player = e;
  }
  return player;
}

async function openFullWindow(video) {
  const player = playerOf(video);
  const ratio = video.videoWidth && video.videoHeight ? video.videoWidth / video.videoHeight : 16 / 9;
  const pip = await full.requestWindow({ width: 480, height: Math.round(480 / ratio) });
  const doc = pip.document;
  dress(doc, pip);

  // A marker keeps the player's place in the page.
  const place = document.createComment('bbrowser-pip');
  player.before(place);
  const style = player.getAttribute('style');
  const controls = video.controls;
  if (player === video) video.controls = true;
  const slot = doc.createElement('div');
  slot.className = 'bb-slot';
  doc.body.append(slot, bar(doc, () => { pip.chrome?.webview?.postMessage('pip-back'); pip.close(); }, () => pip.close()));
  // What is between the player and its video may have no size of its own.
  const between = [];
  for (let e = video.parentElement; player.contains(e) && e !== player; e = e.parentElement) between.push(e);
  between.forEach(e => e.classList.add('bb-between'));
  slot.append(player);
  doc.addEventListener('keydown', e => keys(e, video, player, pip));

  const fit = () => window.dispatchEvent(new Event('resize'));
  pip.addEventListener('resize', fit);
  pip.addEventListener('pagehide', () => {
    if (style === null) player.removeAttribute('style'); else player.setAttribute('style', style);
    between.forEach(e => e.classList.remove('bb-between'));
    video.controls = controls;
    if (place.isConnected) place.replaceWith(player);
    fit();
  }, { once: true });
  fit();
}

// Spreads the frame over the whole page, above everything, without moving it: moved, it would load again.
async function liftFrame(frame) {
  // Frames may be nested in frames of the page's own site: each fills the one around it.
  for (let f = frame; f; f = f.ownerDocument.defaultView.frameElement) {
    const doc = f.ownerDocument, root = doc.documentElement;
    if (doc.fullscreenElement) await doc.exitFullscreen();
    for (const e of [f, root]) e.setAttribute('data-bb-pip', e.getAttribute('style') ?? '');
    force(root, { overflow: 'hidden', 'scrollbar-gutter': 'auto' });
    f.popover = 'manual';
    force(f, {
      display: 'block', visibility: 'visible', opacity: '1', position: 'fixed', inset: '0', width: '100vw', height: '100vh', 'min-width': '0', 'min-height': '0',
      'max-width': 'none', 'max-height': 'none', margin: '0', padding: '0', border: '0', 'border-radius': '0', transform: 'none', background: '#000',
    });
    f.showPopover();
  }
  const host = document.createElement('div');
  host.setAttribute('data-bb-pip-bar', '');
  host.popover = 'manual';
  force(host, { position: 'fixed', inset: '0 0 auto', width: '100vw', height: '34px', 'max-width': 'none', margin: '0', padding: '0', border: '0', background: 'none', overflow: 'visible' });
  const say = what => window.chrome?.webview?.postMessage(`lb:pip-${what}`);
  const shadow = host.attachShadow({ mode: 'closed' }), sheet = new CSSStyleSheet(), strip = bar(document, () => say('back'), () => say('close'));
  sheet.replaceSync(`${barCss()} .bb-bar.bb-seen { opacity: 1; }`);
  shadow.adoptedStyleSheets = [sheet];
  shadow.append(strip);
  strip.addEventListener('pointerdown', e => { if (e.isTrusted && e.button === 0 && e.target === strip) say('move'); });
  document.documentElement.append(host);
  host.showPopover();
  // Seen at first, then for a moment each time the mouse moves over it. The frame keeps to itself what the mouse does inside it.
  let timer;
  const show = () => {
    if (!host.isConnected) return frame.removeEventListener('pointerover', show);
    strip.classList.add('bb-seen');
    clearTimeout(timer);
    timer = setTimeout(() => strip.classList.remove('bb-seen'), 2500);
  };
  host.addEventListener('pointermove', show);
  frame.addEventListener('pointerover', show);
  show();
}

function force(e, style) {
  for (const [name, value] of Object.entries(style)) e.style.setProperty(name, value, 'important');
}

// The page's own styles, so the player looks the same, then ours.
function dress(doc, pip) {
  for (const [from, to] of [[document.documentElement, doc.documentElement], [document.body, doc.body]]) {
    for (const { name, value } of from.attributes) if (name !== 'style') to.setAttribute(name, value);
  }
  // Built sheets rather than <style> elements, which some sites' security policy refuses.
  const add = (css, media = '') => {
    const sheet = new pip.CSSStyleSheet({ media });
    sheet.replaceSync(css);
    doc.adoptedStyleSheets = [...doc.adoptedStyleSheets, sheet];
  };
  for (const sheet of [...document.styleSheets, ...document.adoptedStyleSheets]) {
    try {
      add([...sheet.cssRules].map(r => r.cssText).join('\n'), sheet.media.mediaText);
    } catch {
      // Another site's file, which may be used but not read.
      if (!sheet.href) continue;
      const link = doc.createElement('link');
      link.rel = 'stylesheet';
      link.href = sheet.href;
      link.media = sheet.media.mediaText;
      doc.head.append(link);
    }
  }
  add(`
    html, body { margin: 0 !important; padding: 0 !important; width: 100% !important; height: 100% !important; min-width: 0 !important; overflow: hidden !important; background: #000 !important; }
    .bb-slot { position: fixed; inset: 0; }
    .bb-slot > *, .bb-between { position: absolute !important; inset: 0 !important; width: 100% !important; height: 100% !important; max-width: none !important; max-height: none !important; margin: 0 !important; padding: 0 !important; transform: none !important; }
    .bb-slot video { left: 0 !important; top: 0 !important; width: 100% !important; height: 100% !important; object-fit: contain !important; }
    ${barCss()}
    html:hover .bb-bar { opacity: 1; }`);
}

function barCss() {
  return `
    .bb-bar { position: fixed; inset: 0 0 auto; height: 34px; padding: 0 4px; display: flex; align-items: center; justify-content: flex-end; gap: 2px;
      background: linear-gradient(#000b, #0000); opacity: 0; transition: opacity .15s; z-index: 2147483647; app-region: drag; cursor: move; }
    .bb-bar button { all: unset; app-region: no-drag; width: 30px; height: 26px; border-radius: 6px; cursor: pointer; display: grid; place-items: center; }
    .bb-bar button:hover { background: #fff3; }
    .bb-bar svg { width: 16px; height: 16px; fill: none; stroke: #fff; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }`;
}

// The strip that moves the window, with "back to the tab" and "close".
function bar(doc, back, close) {
  const bar = doc.createElement('div');
  bar.className = 'bb-bar';
  const button = (label, lines, action) => {
    const b = doc.createElement('button');
    b.title = label;
    const svg = doc.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 16 16');
    const path = doc.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('d', lines);
    svg.append(path);
    b.append(svg);
    b.addEventListener('click', action);
    bar.append(b);
  };
  button(options.back, 'M2 6V3h12v10H9M7 9H2m0 0 2.5-2.5M2 9l2.5 2.5', back);
  button(options.close, 'M4 4l8 8M12 4l-8 8', close);
  return bar;
}

// The usual keys, unless the site's player has already used them.
function keys(e, video, player, pip) {
  if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
  const actions = {
    ' ': () => video.paused ? video.play() : video.pause(),
    k: () => video.paused ? video.play() : video.pause(),
    ArrowLeft: () => { video.currentTime -= 5; },
    ArrowRight: () => { video.currentTime += 5; },
    ArrowUp: () => { video.volume = Math.min(1, video.volume + 0.05); },
    ArrowDown: () => { video.volume = Math.max(0, video.volume - 0.05); },
    m: () => { video.muted = !video.muted; },
    c: () => player.querySelector?.('.ytp-subtitles-button')?.click(),
    Escape: () => pip.close(),
  };
  const action = actions[e.key.length === 1 ? e.key.toLowerCase() : e.key];
  if (action) { e.preventDefault(); action(); }
}
