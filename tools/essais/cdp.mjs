// node cdp.mjs <port> <fichier.js | expression> : évalue dans la page YouTube (ou la première page) de mon instance de test
import fs from 'node:fs';
const [port, what, match = 'youtube.com'] = process.argv.slice(2);
let list = []; for (let i = 0; i < 40; i++) { try { list = await (await fetch(`http://127.0.0.1:${port}/json`)).json(); if (list.some(t => t.type === 'page' && t.url.includes(match))) break; } catch {} await new Promise(r => setTimeout(r, 400)); }
const page = list.find(t => t.type === 'page' && t.url.includes(match)) ?? list.find(t => t.type === 'page');
if (!page) { console.log('aucune page', list.map(t => t.type + ' ' + t.url)); process.exit(1); }
const expression = fs.existsSync(what) ? fs.readFileSync(what, 'utf8') : what;
const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0; const waiting = new Map();
const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
ws.onmessage = m => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); };
await new Promise(r => ws.onopen = r);
setTimeout(() => { console.log('trop long'); process.exit(2); }, 40000);
if (what === 'shot') { const s = await send('Page.captureScreenshot', { format: 'png' }); fs.writeFileSync(process.argv[5], Buffer.from(s.result.data, 'base64')); console.log('image'); process.exit(0); }
const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true });
const v = r.result?.exceptionDetails ? r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text : r.result?.result?.value;
console.log(typeof v === 'string' ? v : JSON.stringify(v, null, 1)); process.exit(0);
