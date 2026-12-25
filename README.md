# bBrowser

Navigateur web pour Windows, écrit en Rust, conçu pour remplacer Opera GX en utilisant moins de mémoire.

L'interface est native ([Slint](https://slint.dev)) et les pages sont affichées par Microsoft Edge WebView2, le moteur Chromium déjà présent dans Windows 11. Les sites fonctionnent donc comme dans Chrome ou Edge, sans embarquer une copie de Chromium.

> Projet personnel en cours de développement. Garde un autre navigateur sous la main.

## Fonctions

- **Mémoire maîtrisée** : les onglets inactifs sont gelés, puis déchargés selon une limite que tu choisis. Un clic droit sur un onglet permet de le garder toujours actif. La consommation est affichée en permanence.
- **Import d'Opera GX** : favoris, accès rapide, historique, mots de passe, sessions, données de sites, onglets ouverts et saisie automatique.
- **Vidéo en PiP avec sous-titres et boutons** : la petite fenêtre reprend tout le lecteur du site et reste au premier plan, même quand ce lecteur vient d'un autre site (Vidmoly, VOE…). Bouton dans la barre d'outils ou Alt+P.
- **Anti-pub intégré**, sans extension : les listes et les scripts d'uBlock Origin, exécutés par un moteur en Rust.
- **YouTube à ta façon** : masque les Shorts, le chat, les écrans de fin… et lis une playlist à l'envers.
- **Icône près de l'horloge** et notifications Windows des sites et des téléchargements.
- **Deux pages côte à côte**, depuis le menu ⋮ ou un clic droit sur un onglet.
- **Sélecteur d'élément** : montre une partie d'une page, elle reste masquée sur ce site.
- **Autorisations par site** (caméra, micro, position, notifications…), derrière l'icône à gauche de l'adresse.
- **Mode sombre forcé** sur tous les sites, si tu l'actives.
- **Nouveaux épisodes sur Anime-Sama** : bBrowser prévient quand sort la suite d'un animé que tu as commencé, ou un nouvel animé. Rien n'est demandé au site si tu n'y vas pas.
- **Mises à jour automatiques** depuis GitHub, avec une notification quand l'installation doit se faire à la main.
- **Plusieurs langues** : un fichier par langue dans [`lang`](lang), modifiable avec un simple éditeur de texte.
- **Extensions** du Chrome Web Store et des modules Edge.
- Onglets épinglés et privés, historique, favoris avec dossiers, gestionnaire de mots de passe, mode sombre.

## Sécurité et vie privée

- **HTTPS d'abord** : bBrowser essaie la version chiffrée de chaque site et prévient quand il n'y en a pas.
- **Liens nettoyés** : les paramètres qui servent à te suivre (`utm_source`, `fbclid`…) sont retirés.
- **Windows Hello** avant de montrer ou de copier un mot de passe.
- **Mots de passe fuités** : une fois par semaine, bBrowser cherche les tiens dans les listes de [Have I Been Pwned](https://haveibeenpwned.com/Passwords). Seuls les 5 premiers caractères de leur empreinte sont envoyés, jamais un mot de passe.
- **Sécurité renforcée** au choix, site par site : le JavaScript n'y est plus compilé, ce qui bloque la plupart des attaques contre le moteur mais le ralentit.

Tout se règle ou se coupe dans les paramètres.

## Mémoire avec une vidéo YouTube

Même vidéo 1080p à 60 images par seconde, mémoire privée de tous les processus additionnée, sur un PC avec une GTX 1060 :

| Version | Mémoire |
|---|---|
| Avant optimisation | environ 800 Mo |
| Maintenant | environ 510 Mo |

L'essentiel du gain vient du format vidéo. YouTube envoie de l'AV1, que les cartes graphiques d'avant 2020 ne savent pas décoder : le processeur s'en charge et garde beaucoup d'images en mémoire. bBrowser demande alors du VP9, décodé par la carte. En échange, la vidéo consomme un peu plus de connexion. L'option « Éviter le format vidéo AV1 » se trouve dans les paramètres, partie YouTube.

Dans la partie Vidéo des paramètres, deux boutons choisissent ce qui décode les vidéos : la carte graphique (par défaut) ou le processeur seulement. Le changement est immédiat. Le mode processeur sert en cas d'image noire ou qui scintille ; il ne réduit pas la mémoire et saute plus d'images sur un PC chargé.

## Installation

Il faut Windows 10 ou 11 et [WebView2 Runtime](https://go.microsoft.com/fwlink/p/?LinkId=2124703), déjà installé sur Windows 11.

Pour compiler le programme, installe [Rust](https://rustup.rs) et les outils C++ de Visual Studio, puis :

```powershell
cargo build --release
```

Le programme se trouve dans `target\release\bBrowser.exe`. C'est un fichier unique, sans installateur.

Les données sont stockées dans `%LOCALAPPDATA%\bBrowser`. Pour une version portable, crée un dossier `data` à côté de `bBrowser.exe`.

## Importer depuis Opera GX

1. Ferme complètement Opera GX, y compris son icône près de l'horloge.
2. Dans bBrowser, ouvre le menu ⋮, puis « Importer depuis Opera GX ou un autre navigateur… ».
3. Coche ce que tu veux récupérer et clique sur « Tout importer ». bBrowser redémarre pour terminer.

À savoir :

- Tout se passe sur ton PC. Le profil d'Opera GX est lu, jamais modifié.
- Les mots de passe sont déchiffrés avec ta session Windows, puis chiffrés aussitôt avec la clé de bBrowser. Ils ne sont écrits en clair nulle part.
- Certains sites lient la session au navigateur et redemanderont une connexion.
- Les cartes bancaires et les extensions ne sont pas importées.

## Raccourcis

| Touches | Action |
|---|---|
| Ctrl+T, Ctrl+W | Nouvel onglet, fermer l'onglet |
| Ctrl+Shift+T | Rouvrir l'onglet fermé |
| Ctrl+Shift+N | Onglet privé |
| Ctrl+L | Barre d'adresse |
| Alt+P | Vidéo en PiP |
| Ctrl+D, Ctrl+H, Ctrl+J | Favori, historique, téléchargements |
| F11, F12 | Plein écran, outils de développement |

## Limites connues

- L'import d'Opera GX peut demander une minute sur un gros profil, sans fenêtre visible pendant une partie du temps.
- Les boutons d'extensions n'apparaissent pas dans la barre d'outils, une limite de WebView2.
- L'anti-pub n'a pas encore toutes les fonctions d'uBlock Origin : pas de listes au choix.
- La mémoire utilisée dépend surtout des pages ouvertes : un site lourd le reste dans tous les navigateurs.

## Mettre à jour les scripts d'uBlock Origin

Les listes se téléchargent toutes seules, tous les 4 jours. Les scripts qu'elles utilisent sont dans `assets/filters/scriptlets.json` (version actuelle : uBlock Origin 1.78.2), à refaire de temps en temps depuis un dossier d'uBlock Origin :

```powershell
node tools/scriptlets.mjs <dossier-ublock-origin>
```

## Origine et licence

bBrowser est dérivé de [LiteBrowser](https://github.com/linzeyan/LiteBrowser) de linzeyan, dont il reprend l'architecture, la gestion des onglets et l'interface d'origine. Principales différences : import d'Opera GX, PiP, interface en français, anti-pub d'uBlock Origin, réglages YouTube, port de débogage fermé par défaut.

L'anti-pub repose sur :

- [uBlock Origin](https://github.com/gorhill/uBlock) de Raymond Hill et ses contributeurs (GPL-3.0) : listes, scripts et fichiers de remplacement ;
- [EasyList et EasyPrivacy](https://easylist.to) (GPL-3.0 ou CC BY-SA 3.0) ;
- [adblock-rust](https://github.com/brave/adblock-rust) de Brave (MPL-2.0), le moteur de filtrage.

Distribué sous licence [GPL-3.0](LICENSE), comme le projet d'origine.
