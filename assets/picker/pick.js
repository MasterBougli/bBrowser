// Lets the user point at a part of the page, hides it, and answers with its CSS selector; with an
// empty text when they give up.
return new Promise(done => {
  const make = css => {
    const e = document.createElement('div');
    e.style.cssText = `all: initial; position: fixed; z-index: 2147483647; pointer-events: none; ${css}`;
    document.documentElement.append(e);
    return e;
  };
  const frame = make('border: 2px solid #ff4d4f; background: #ff4d4f33; border-radius: 3px; box-sizing: border-box; display: none;');
  const help = make('left: 50%; bottom: 24px; transform: translateX(-50%); padding: 10px 16px; border-radius: 10px; background: #1f1f1f; color: #fff; font: 14px "Segoe UI", sans-serif; box-shadow: 0 4px 20px #0008;');
  help.textContent = options.help;

  // The part under the mouse, and the larger ones chosen with the wheel or the up arrow.
  let under = null, wider = 0;
  const chosen = () => {
    let e = under;
    for (let i = 0; i < wider && e?.parentElement && e.parentElement !== document.body; i++) e = e.parentElement;
    return e;
  };
  const draw = () => {
    const e = chosen();
    if (!e) return void (frame.style.display = 'none');
    const b = e.getBoundingClientRect();
    Object.assign(frame.style, { display: 'block', left: `${b.left}px`, top: `${b.top}px`, width: `${b.width}px`, height: `${b.height}px` });
  };
  const widen = by => {
    const before = wider;
    wider = Math.max(0, wider + by);
    if (by > 0 && before && chosen()?.parentElement === document.body) wider = before;
    draw();
  };

  const on = {
    mousemove(e) {
      const now = document.elementFromPoint(e.clientX, e.clientY);
      if (now === under || !now || now === document.body || now === document.documentElement) return;
      under = now;
      wider = 0;
      draw();
    },
    wheel(e) { widen(e.deltaY < 0 ? 1 : -1); },
    keydown(e) {
      if (e.key === 'Escape') end('');
      else if (e.key === 'ArrowUp') widen(1);
      else if (e.key === 'ArrowDown') widen(-1);
      else if (e.key === 'Enter') take();
    },
    click: () => take(),
    // The page must not act on the click that chooses.
    mousedown() {}, mouseup() {}, pointerdown() {}, pointerup() {}, auxclick() {}, contextmenu() { end(''); },
  };
  const listen = (e) => {
    if (!e.isTrusted) return;
    if (e.type !== 'mousemove') { e.preventDefault(); e.stopImmediatePropagation(); }
    on[e.type](e);
  };
  const how = { capture: true, passive: false };
  for (const type in on) addEventListener(type, listen, how);
  addEventListener('scroll', draw, how);

  function end(selector) {
    for (const type in on) removeEventListener(type, listen, how);
    removeEventListener('scroll', draw, how);
    frame.remove();
    help.remove();
    done(selector);
  }
  function take() {
    const e = chosen();
    if (!e) return;
    const selector = selectorOf(e);
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(`${selector}{display:none!important}`);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    end(selector);
  }
});

// A selector for this part alone, as short as possible so that it still fits on the next visit.
function selectorOf(element) {
  const alone = s => { try { return document.querySelectorAll(s).length === 1; } catch { return false; } };
  // Names made up by a build tool or for one visit change each time.
  const lasting = name => name.length < 40 && !/\d{3,}/.test(name) && !/^(css|sc|jsx|_)[-_]?/i.test(name) && !/[a-z][A-Z0-9][a-z0-9]*[A-Z]/.test(name);
  const own = e => {
    if (e.id && lasting(e.id)) return `#${CSS.escape(e.id)}`;
    const classes = [...e.classList].filter(lasting).slice(0, 3).map(c => `.${CSS.escape(c)}`).join('');
    return e.localName + classes;
  };
  const place = e => {
    const alike = [...(e.parentElement?.children ?? [])].filter(o => o.localName === e.localName);
    return alike.length > 1 ? `:nth-of-type(${alike.indexOf(e) + 1})` : '';
  };
  let path = own(element);
  if (alone(path)) return path;
  path = own(element) + place(element);
  for (let e = element.parentElement; e && e !== document.documentElement; e = e.parentElement) {
    if (alone(path)) return path;
    if (e.id && lasting(e.id) && alone(`${own(e)} > ${path}`)) return `${own(e)} > ${path}`;
    path = `${own(e)}${e === document.body || e.id && lasting(e.id) ? '' : place(e)} > ${path}`;
  }
  return path;
}
