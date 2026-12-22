// node detail.mjs [Mo] : ce qui remplit la mémoire de la copie de test ouverte (mesure.mjs --garde), processus par processus, au-dessus de 3 Mo.
import { PORT } from './commun.mjs';
const least = Number(process.argv[2] ?? 3), wait = ms => new Promise(r => setTimeout(r, ms));
const v = await (await fetch(`http://127.0.0.1:${PORT}/json/version`)).json(), ws = new WebSocket(v.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
let id = 0, done; const waiting = new Map(), events = [], ended = new Promise(r => done = r);
ws.onmessage = m => { const d = JSON.parse(m.data); if (d.method === 'Tracing.dataCollected') events.push(...d.params.value); else if (d.method === 'Tracing.tracingComplete') done(); else waiting.get(d.id)?.(d.result ?? d.error); };
const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
await send('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['disabled-by-default-memory-infra'], excludedCategories: ['*'], memoryDumpConfig: { triggers: [] } } });
await wait(500); const dump = await Promise.race([send('Tracing.requestMemoryDump', { deterministic: false, levelOfDetail: 'detailed' }), wait(25000)]); if (!dump?.success) console.log('relevé refusé', dump);
await send('Tracing.end'); await Promise.race([ended, wait(15000)]);
const names = {}; for (const e of events) if (e.name === 'process_name') names[e.pid] = e.args.name;
const mb = hex => parseInt(hex, 16) / 2 ** 20, sums = {};
for (const e of events) {
  const d = e.args?.dumps; if (!d) continue; const p = sums[e.pid] ??= { all: {}, total: 0 };
  if (d.process_totals?.private_footprint_bytes) p.total = mb(d.process_totals.private_footprint_bytes);
  for (const [name, a] of Object.entries(d.allocators ?? {})) { const s = a.attrs?.size?.value ?? a.attrs?.effective_size?.value; if (s) p.all[name] = Math.max(p.all[name] ?? 0, mb(s)); }
}
for (const [pid, p] of Object.entries(sums).sort((a, b) => b[1].total - a[1].total)) {
  console.log(`\n${names[pid] ?? pid} : ${p.total.toFixed(0)} Mo`);
  // Les deux premiers niveaux seulement : le reste les répète en plus petit. Les objets anonymes (0x…) sont additionnés.
  const rows = {}; for (const [name, size] of Object.entries(p.all)) { const parts = name.split('/'); if (parts.length > 3) continue; const key = parts.map(x => /^(0x)?[0-9a-f_]{5,}$|\d{3,}/i.test(x) ? '*' : x).join('/'); (rows[key] ??= [0, 0])[0] += size; rows[key][1]++; }
  for (const [name, [size, count]] of Object.entries(rows).filter(r => r[1][0] >= least).sort((a, b) => b[1][0] - a[1][0]).slice(0, 26)) console.log(`  ${size.toFixed(1).padStart(7)}  ${name}${count > 1 ? ` (${count})` : ''}`);
}
process.exit(0);
