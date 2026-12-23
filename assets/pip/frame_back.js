// Puts a player that `toggle.js` had lifted over its page back in its place. What to put back is
// noted on the elements themselves.
(() => {
  document.querySelector('[data-bb-pip-bar]')?.remove();
  if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
  const back = root => {
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) back(e.shadowRoot);
      if (!e.hasAttribute('data-bb-pip')) continue;
      const style = e.getAttribute('data-bb-pip');
      // Read before it is removed, or the engine leaves an empty one.
      e.getAttribute('style');
      if (e.tagName === 'IFRAME') {
        e.removeAttribute('popover');
        try { if (e.contentDocument) back(e.contentDocument); } catch {}
      }
      e.removeAttribute('data-bb-pip');
      if (style) e.setAttribute('style', style); else e.removeAttribute('style');
    }
  };
  back(document);
})()
