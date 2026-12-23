// Signed out, YouTube asks Google once, in an invisible frame, whether an account is open there, then
// keeps the frame. It costs a process of its own, some 20 MB, so it goes once it has had its answer.
// The frame of signed-in pages, which renews the session, has another address and stays.
const answered = new WeakMap();
document.addEventListener("load", ({ target }) => {
  if (!(target instanceof HTMLIFrameElement) || !/^https:\/\/accounts\.google\.com\/ServiceLogin\?.*\bpassive=true\b/.test(target.src)) return;
  clearTimeout(answered.get(target));
  answered.set(target, setTimeout(() => { if (!target.offsetWidth) target.remove(); }, 10000));
}, true);
