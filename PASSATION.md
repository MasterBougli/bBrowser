# Passation de bBrowser

Ce fichier s'adresse à Claude, sur un PC où la conversation d'origine n'existe pas. Il date du 22 décembre 2026. Il dit ce que l'utilisateur veut, où en est le projet, ce qui a été mesuré et ce qui reste à faire.

Le dépôt est **public** : ne jamais y mettre `app/`, un profil de navigateur, un mot de passe, un cookie, une adresse e-mail ou un historique.

## L'utilisateur et ses choix

Il parle français, et on se tutoie. Il est sur Windows 11 et veut quitter Opera GX, qui prend trop de mémoire. La mémoire est la raison d'être du projet.

Ses demandes, avec les décisions prises :

| Demande | Décision |
|---|---|
| Un navigateur en Rust qui récupère tout d'Opera GX | Dérivé de [LiteBrowser](https://github.com/linzeyan/LiteBrowser) (GPL-3, Rust + Slint + WebView2) |
| Un fichier par fonctionnalité | **Sa priorité n°1** : une modification ne doit faire lire que le fichier concerné, pour dépenser peu de tokens |
| Un fichier de traduction par langue, facile à modifier | `lang/fr.toml` et `lang/en.toml` |
| PiP avec les sous-titres | Petite fenêtre à nous, avec tout le lecteur du site |
| uBlock Origin | « Tout intégré », sans extension : le moteur `adblock` de Brave avec les listes et scripts d'uBlock |
| Unhook et YouTube Playlist Reverser | Réécrits de zéro. Ne pas copier leur code : la licence d'Unhook l'interdit et l'autre n'en a pas |
| « Il faut les redev en Rust » | Logique et réglages en Rust. Seul ce qui modifie la page YouTube reste un petit script, une page n'accepte rien d'autre |
| Moins de 500 Mo avec une vidéo YouTube | Annoncé comme prioritaire, voir plus bas |
| Notifications et icône près de l'horloge | Faites. L'icône est activée par défaut (`tray_icon = true`) et la croix ferme complètement bBrowser |
| Choisir GPU ou processeur pour décoder les vidéos | Voir « En cours » |
| Maquettes de l'interface par ChatGPT | Le prompt est dans `design/PROMPT-CHATGPT.md`. L'interface sera refaite quand il enverra les maquettes |

Ses réglages Unhook, à remettre dans `config.toml` sur un nouveau PC :

```toml
[youtube]
hide = ["shorts", "cards", "chat", "endscreen", "mixes", "explore", "more_youtube", "search_extras", "shop"]
```

## Où en est le projet

### Vérifié en vrai

- **Mémoire** : la même vidéo YouTube en 1080p60 prend environ 520 Mo, contre 800 au départ.
- **Anti-pub** : sur une vidéo YouTube, 0 emplacement de pub contre 10 sans lui. jeuxvideo.com se charge, sans cadre de pub visible (vérifié jusqu'à sa fenêtre des cookies).
- **PiP** : image, sous-titres, barre avec retour et fermeture. La lecture continue quand on change d'onglet, y compris après le délai de gel.
- **Unhook et playlist à l'envers** : vérifiés sur YouTube.
- **Icône près de l'horloge** : icône, clic, fermeture vers l'icône et retour.
- **Import d'Opera GX** : testé sur un vrai profil, en 37 secondes. Favoris, historique, mots de passe, cookies, données de sites, saisie automatique et onglets. Les cartes bancaires sont exclues exprès.

### En cours : choisir GPU ou processeur pour décoder les vidéos

- Réglage `video_decoding = "gpu" | "cpu"` dans `src/config.rs`. Le mode processeur ajoute `--disable-accelerated-video-decode`.
- Deux boutons dans Paramètres, partie Vidéo (`ui/pages/settings.slint`).
- `src/app/video_decoding.rs` applique le choix sans redémarrer bBrowser : il ferme les pages, attend la fin du processus du moteur, puis en relance un. S'il y a un téléchargement, un texte non envoyé ou un onglet privé, le choix attend le prochain démarrage.
- Le code est sur la branche `choix-decodage-video`. **Il n'a jamais été compilé ni testé** : l'utilisateur a voulu reprendre sur un autre PC avant la fin de la compilation. `main` ne le contient pas et reste sain.
- **Commencer par là** : passer sur la branche, lancer `cargo clippy` et `cargo test`, corriger, puis fusionner dans `main`.
- **À vérifier en vrai** : changer de mode dans les deux sens avec YouTube ouvert, puis contrôler le décodeur avec `tools/essais/media.mjs` (`D3D11VideoDecoder` en mode GPU, un autre en mode processeur).

### Pas encore vu fonctionner

- Les notifications Windows : elles étaient coupées dans les réglages du PC de test. bBrowser prévient dans ce cas.

### Version installée chez l'utilisateur

Sur son PC d'origine, `app/bBrowser.exe` est la version finale du commit `a4e55f1`, sans le choix GPU ou processeur. Il n'avait pas encore lancé l'import d'Opera GX.

### Idées pour la suite

- Refaire l'interface d'après les maquettes.
- Désactiver `SkiaGraphite` dans le moteur : environ 24 Mo à gagner, pas essayé.
- `--enable-low-end-device-mode` : même gain que le réglage actuel avec moins de processeur, mais les effets sur la qualité ne sont pas vérifiés.
- Anti-pub : sélecteur d'élément et choix des listes.

## Installer sur un nouveau PC

1. Installer [Rust](https://rustup.rs) (stable), les outils C++ de Visual Studio, Node 22 ou plus, et Python 3 avec Pillow (pour les essais).
2. Cloner le dépôt, puis `git remote add upstream https://github.com/linzeyan/LiteBrowser` pour suivre la base.
3. Régler l'auteur Git sur l'adresse `noreply` de GitHub, comme dans les commits existants : le dépôt est public.
4. `cargo build --release`. Compter une demi-heure la première fois. Sur un PC à court de mémoire, lancer plutôt le workflow « Build » sur GitHub (`gh workflow run build.yml --ref <branche>`) : il fait le contrôle du style, les tests et la version finale.
5. Créer `app/`, y copier `target/release/bBrowser.exe` et un dossier `data` vide : c'est la version portable que l'utilisateur ouvre. `app/` est ignoré par Git.
6. Importer Opera GX depuis le menu ⋮, Opera GX fermé. Les mots de passe ne se déchiffrent que sur le PC et la session Windows d'où vient le profil : un profil copié d'un autre PC ne suffit pas.

## Se repérer dans le code

La première ligne de chaque fichier dit ce qu'il fait. Lire cette ligne avant d'ouvrir le reste.

| Pour toucher à… | Ouvrir |
|---|---|
| Un simple interrupteur des réglages | `src/app/switches.rs`, `src/config.rs` et les deux fichiers de `lang` |
| Les options du moteur | `Config::browser_args` dans `src/config.rs` |
| Les échanges avec WebView2 | `src/webview.rs` |
| L'anti-pub | `src/filters.rs`, `src/app/filter_lists.rs`, `src/adblock.rs`, `assets/filters/` |
| YouTube | `src/youtube.rs`, `assets/youtube/` |
| Le PiP | `src/app/pip.rs`, `src/pip_window.rs`, `assets/pip/toggle.js` |
| L'icône et les notifications | `src/tray.rs`, `src/app/tray_icon.rs` |
| L'import | `src/import/`, `src/app/import_opera.rs`, `src/app/import_page.rs` |
| Geler et décharger les onglets | `src/tabs.rs`, `src/app/memory_policy.rs` |
| L'interface | `ui/app.slint`, `ui/pages/` |

Les textes s'écrivent `tr!("cle", nom = valeur)` en Rust et `T.la-cle` dans Slint. Une clé doit exister dans les deux langues ; un test le contrôle, et `python tools/textes.py` montre les écarts.

## Mémoire : ce qui a été mesuré

PC avec une GTX 1060, qui ne décode pas l'AV1. Somme de la mémoire privée de tous les processus, même vidéo en 1080p60.

| Réglage | Total | Verdict |
|---|---|---|
| Départ : AV1 décodé par le processeur | environ 800 Mo | |
| VP9 décodé par la carte (`assets/youtube/hardware.js`) | 590 à 610 Mo | gardé |
| et `--js-flags=--optimize-for-size` | environ 520 Mo | gardé, réglage `save_memory` |
| Mode processeur, VP9 | environ 530 Mo | pas de gain, bien plus d'images perdues (PC très chargé pendant la mesure) |
| Mode processeur, AV1 | environ 660 Mo | trois fois plus de processeur que la carte |
| `--heap-growing-percent=30` | environ 610 Mo | sans effet |
| `--force-gpu-mem-available-mb=256` | | la page ne répond plus |
| Signal de pression mémoire, limite du tampon vidéo, bfcache et processus de réserve coupés | | sans effet |

YouTube seul occupe la plus grande partie de ce qui reste.

## Essayer et mesurer

Tout est dans `tools/essais`. Ces outils ont servi pendant tout le projet, mais leurs chemins viennent d'être changés pour marcher sur n'importe quel PC, et ils n'ont pas été relancés depuis. Les essais utilisent un profil neuf dans le dossier temporaire et une copie nommée `bb.exe`, donc jamais le bBrowser ni les données de l'utilisateur.

```powershell
node tools/essais/mesure.mjs "actuel=S:35"
```

- `--garde` laisse la fenêtre ouverte, sur le port 9331. `S:35` attend 35 secondes, `CFG:cle=valeur` change un réglage, `OFF:nom` coupe une fonction du moteur.
- `cdp.mjs 9331 "<expression ou fichier.js>"` évalue du code dans la page. Les scripts prêts sont dans `tools/essais/page` : pubs, éléments masqués, playlist.
- `media.mjs` donne le décodeur vidéo, `total.mjs` le détail de la mémoire.
- `ui.py list <pid>`, `shot`, `click` et `close` pilotent la fenêtre sans prendre la souris.
- Fermer avec `taskkill /IM bb.exe /T /F`. Ne jamais arrêter `bBrowser.exe` : c'est celui de l'utilisateur.

Pièges rencontrés :

- Un seul essai à la fois. Sous 1 Go de mémoire libre, les mesures sont fausses et le PC rame.
- La première visite de YouTube montre la fenêtre des cookies, qui met la vidéo en pause. Choisir « Tout refuser » dans le profil d'essai.
- Une fenêtre placée hors de l'écran ne redessine ni l'onglet ni l'adresse. Ce n'est pas un bug.
- WebView2 n'écoute que la dernière option d'un même nom. `browser_args` fusionne donc les nôtres et celles de l'utilisateur.
- L'interface Slint est longue à compiler. Changer un texte de `lang` ne la recompile pas.

## Règles de travail

- Mesurer la mémoire avant et après une fonction lourde. Pas de processus ni de page permanents.
- Montrer des comptes, jamais des valeurs, quand on touche aux mots de passe ou aux cookies.
- Demander avant de fermer un programme de l'utilisateur.

## Avant de publier

```powershell
cargo clippy --all-targets -- -D warnings
```

```powershell
cargo test
```

Chercher ensuite des données personnelles dans ce qui part. Installer dans `app/` seulement quand l'utilisateur a fermé bBrowser, et garder l'ancienne version à côté.
