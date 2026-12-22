// Où vivent les essais : hors du dépôt, avec un profil neuf à part. BBROWSER_ESSAIS choisit un autre dossier et PORT_ESSAIS un autre port, pour plusieurs copies à la fois.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
export const ICI = path.dirname(fileURLToPath(import.meta.url)).replaceAll('\\', '/');
export const ROOT = (process.env.BBROWSER_ESSAIS ?? path.join(os.tmpdir(), 'bbrowser-essais')).replaceAll('\\', '/');
export const DIR = `${ROOT}/profil`, PORT = Number(process.env.PORT_ESSAIS ?? 9331);
fs.mkdirSync(DIR, { recursive: true });

// Une copie nommée bb.exe : la compilation n'est pas bloquée, et rien ne se confond avec le bBrowser de l'utilisateur.
export function programme() {
  if (process.env.EXE) return process.env.EXE;
  const built = ['release', 'debug'].map(k => `${ICI}/../../target/${k}/bBrowser.exe`).filter(p => fs.existsSync(p)).sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)[0];
  const copy = `${ROOT}/bb.exe`;
  if (built && (!fs.existsSync(copy) || fs.statSync(copy).mtimeMs < fs.statSync(built).mtimeMs)) fs.copyFileSync(built, copy);
  return copy;
}
