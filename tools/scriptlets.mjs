// Turns uBlock Origin's scriptlets, and the harmless stand-ins it serves for some blocked files, into the format the `adblock` crate reads.
//   node tools/scriptlets.mjs <unpacked uBlock Origin folder>
// writes assets/filters/scriptlets.json. Run it again to follow a new uBlock Origin release.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const source = path.resolve(process.argv[2]);
const version = JSON.parse(fs.readFileSync(path.join(source, 'manifest.json'), 'utf8')).version;
const { builtinScriptlets } = await import(pathToFileURL(path.join(source, 'js/resources/scriptlets.js')));
const base64 = (text) => Buffer.from(text).toString('base64');

const resources = builtinScriptlets.map((s) => ({
  name: s.name,
  aliases: s.aliases ?? [],
  // ".fn" entries are only the building blocks of the others.
  kind: { mime: s.name.endsWith('.fn') ? 'fn/javascript' : 'application/javascript' },
  content: base64(s.fn.toString()),
  dependencies: (s.dependencies ?? []).map((d) => (typeof d === 'string' ? d : d.name)),
  // Only uBlock's own lists may use the "trusted" ones; see TRUSTED in src/adblock.
  permission: s.requiresTrust ? 1 : 0,
}));
const { default: standIns } = await import(pathToFileURL(path.join(source, 'js/redirect-resources.js')));
const mimes = { js: 'application/javascript', gif: 'image/gif', png: 'image/png', html: 'text/html', css: 'text/css',
  json: 'application/json', txt: 'text/plain', xml: 'text/xml', mp3: 'audio/mp3', mp4: 'video/mp4' };
for (const [name, { alias, params }] of standIns) {
  const file = path.join(source, 'web_accessible_resources', name);
  if (params || !fs.existsSync(file)) continue;
  resources.push({
    name,
    aliases: [alias ?? []].flat(),
    kind: { mime: mimes[name.split('.').pop()] ?? 'text/plain' },
    content: fs.readFileSync(file).toString('base64'),
  });
}
fs.writeFileSync('assets/filters/scriptlets.json', JSON.stringify(resources));
console.log(`uBlock Origin ${version}: ${resources.length} resources, ${resources.filter((r) => r.permission).length} trusted`);
console.log(resources.slice(0, 5).map((r) => [r.name, r.aliases.join(' '), r.dependencies.join(' ')].join(' | ')).join('\n'));
