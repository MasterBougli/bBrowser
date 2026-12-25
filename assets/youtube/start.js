// What the YouTube features share. `src/youtube.rs` puts this first, then the features that are on,
// and closes the function; other sites leave on the second line.
const isYouTube = (host) => /(^|\.)youtube(-nocookie)?\.com$/.test(host);
if (!isYouTube(location.hostname)) {
  // YouTube borrows a clean `fetch` from an empty frame: that one gets ours as well.
  try { if (location.href === "about:blank" && isYouTube(parent.location.hostname)) window.fetch = parent.fetch; } catch {}
  return;
}

const styles = {};
function addStyle(name, css) {
  if (!styles[name]) {
    styles[name] = new CSSStyleSheet();
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, styles[name]];
  }
  styles[name].replaceSync(css);
}

// Runs `action` on every page; YouTube changes page without loading a new document.
function onPage(action) {
  document.addEventListener("DOMContentLoaded", action);
  document.addEventListener("yt-navigate-finish", action);
}

// Lets `change` edit the object the page puts in a global variable.
function onGlobal(name, change) {
  let value;
  Object.defineProperty(window, name, {
    configurable: true,
    get: () => value,
    set: (v) => { try { change(v); } catch {} value = v; },
  });
}

// Lets `change` edit the text of the server's answers whose address matches `pattern`.
const changes = [];
const onAnswer = (pattern, change) => changes.push({ pattern, change });
const changesFor = (address) => changes.filter((c) => c.pattern.test(address));
const edit = (list, text) => list.reduce((t, c) => { try { return c.change(t); } catch { return t; } }, text);
const addressOf = (request) => String(request?.url ?? request);

window.fetch = new Proxy(window.fetch, {
  async apply(fetch, self, args) {
    const response = await Reflect.apply(fetch, self, args);
    const list = changesFor(addressOf(args[0]));
    // YouTube reads made-up answers (`data:`) to see whether they come back changed: only real ones are edited.
    if (!response.ok || !list.length || !/^https?:/.test(response.url)) return response;
    const { status, statusText, headers, url } = response;
    const edited = new Response(edit(list, await response.text()), { status, statusText, headers });
    Object.defineProperty(edited, "url", { value: url });
    return edited;
  },
});

const requests = new WeakMap();
XMLHttpRequest.prototype.open = new Proxy(XMLHttpRequest.prototype.open, {
  apply(open, xhr, args) {
    const list = changesFor(addressOf(args[1]));
    if (list.length) requests.set(xhr, { list });
    else requests.delete(xhr);
    return Reflect.apply(open, xhr, args);
  },
});
for (const name of ["response", "responseText"]) {
  const original = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, name);
  Object.defineProperty(XMLHttpRequest.prototype, name, {
    ...original,
    get() {
      const body = original.get.call(this);
      const request = requests.get(this);
      if (!request || this.readyState !== 4 || typeof body !== "string") return body;
      return (request.edited ??= edit(request.list, body));
    },
  });
}
