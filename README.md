# bBrowser

Navigateur web pour Windows, écrit en Rust, conçu pour remplacer Opera GX en utilisant moins de mémoire.

L'interface est native ([Slint](https://slint.dev)) et les pages sont affichées par Microsoft Edge WebView2, le moteur Chromium déjà présent dans Windows 11. Les sites fonctionnent donc comme dans Chrome ou Edge, sans embarquer une copie de Chromium.

> Projet personnel en cours de développement. Garde un autre navigateur sous la main.

## Fonctions

- **Mémoire maîtrisée** : les onglets inactifs sont gelés, puis déchargés selon une limite que tu choisis. La consommation est affichée en permanence.
- **Import d'Opera GX** : favoris, accès rapide, historique, mots de passe, sessions, données de sites, onglets ouverts et saisie automatique.
- **Vidéo en PiP** : bouton dans la barre d'outils ou Alt+P.
- **Blocage des publicités et des traqueurs**, par liste de domaines.
- **Extensions** du Chrome Web Store et des modules Edge.
- Onglets épinglés et privés, historique, favoris avec dossiers, gestionnaire de mots de passe, mode sombre.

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

- L'import d'Opera GX est écrit mais n'a pas encore été testé sur un vrai profil.
- Les boutons d'extensions n'apparaissent pas dans la barre d'outils, une limite de WebView2.
- Le bloqueur filtre par domaine. Il n'arrête pas les publicités vidéo de YouTube.
- La mémoire utilisée dépend surtout des pages ouvertes : un site lourd le reste dans tous les navigateurs.

## Origine et licence

bBrowser est dérivé de [LiteBrowser](https://github.com/linzeyan/LiteBrowser) de linzeyan, dont il reprend l'architecture, la gestion des onglets et l'interface d'origine. Principales différences : import d'Opera GX, PiP, interface en français, port de débogage fermé par défaut.

Distribué sous licence [GPL-3.0](LICENSE), comme le projet d'origine.
