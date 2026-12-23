// Où vivent les essais : hors du dépôt, avec un profil neuf à part. BBROWSER_ESSAIS choisit un autre dossier et PORT_ESSAIS un autre port, pour plusieurs copies à la fois.
import fs from 'node:fs'; import net from 'node:net'; import os from 'node:os'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
export const ICI = path.dirname(fileURLToPath(import.meta.url)).replaceAll('\\', '/');
export const ROOT = (process.env.BBROWSER_ESSAIS ?? path.join(os.tmpdir(), 'bbrowser-essais')).replaceAll('\\', '/');
export const DIR = `${ROOT}/profil`, PORT = Number(process.env.PORT_ESSAIS ?? 9331);
// La copie d'un essai précédent peut mettre quelques secondes à rendre le port : la suivante serait alors injoignable.
// Pas pour detail.mjs et total.mjs, qui se connectent à une copie ouverte.
if (!/(detail|total)\.mjs$/.test(process.argv[1] ?? '')) for (let i = 0; i < 80; i++) {
  const free = await new Promise(r => { const s = net.createServer().once('error', () => r(false)).once('listening', () => s.close(() => r(true))); s.listen(PORT, '127.0.0.1'); });
  if (free) break; await new Promise(r => setTimeout(r, 250));
}
fs.mkdirSync(DIR, { recursive: true });

// Une copie nommée bb.exe : la compilation n'est pas bloquée, et rien ne se confond avec le bBrowser de l'utilisateur.
export function programme() {
  if (process.env.EXE) return process.env.EXE;
  const built = ['release', 'debug'].map(k => `${ICI}/../../target/${k}/bBrowser.exe`).filter(p => fs.existsSync(p)).sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)[0];
  const copy = `${ROOT}/bb.exe`;
  if (built && (!fs.existsSync(copy) || fs.statSync(copy).mtimeMs < fs.statSync(built).mtimeMs)) fs.copyFileSync(built, copy);
  return copy;
}
