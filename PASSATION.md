# Passation de bBrowser

Ce fichier s'adresse à Claude, sur un PC où la conversation d'origine n'existe pas. Il date du 23 décembre 2026. Il dit ce que l'utilisateur veut, où en est le projet, ce qui a été mesuré et ce qui reste à faire.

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
| Choisir GPU ou processeur pour décoder les vidéos | Fait, la carte graphique par défaut |
| Mises à jour automatiques, ou une notification si c'est impossible | Fait, activé par défaut |
| Le PiP ne doit pas se couper quand la fenêtre est réduite | Corrigé |
| Douze idées de sécurité, de mémoire et de confort | « Tout », sauf la barre de messageries (Discord, WhatsApp, Snapchat) |
| Maquettes de l'interface par ChatGPT | Le prompt est dans `design/PROMPT-CHATGPT.md`. L'interface sera refaite quand il enverra les maquettes |

Ses réglages Unhook, à remettre dans `config.toml` sur un nouveau PC :

```toml
[youtube]
hide = ["shorts", "cards", "chat", "endscreen", "mixes", "explore", "more_youtube", "search_extras", "shop"]
```

## Où en est le projet

### Vérifié en vrai

- **Mémoire** : la même vidéo YouTube en 1080p60 prend environ 510 Mo, contre 800 au départ.
- **Anti-pub** : sur une vidéo YouTube, 0 emplacement de pub contre 10 sans lui. jeuxvideo.com se charge, sans cadre de pub visible (vérifié jusqu'à sa fenêtre des cookies).
- **PiP** : image, sous-titres, barre avec retour et fermeture. La lecture continue quand on change d'onglet, y compris après le délai de gel.
- **Unhook et playlist à l'envers** : vérifiés sur YouTube.
- **Icône près de l'horloge** : icône, clic, fermeture vers l'icône et retour.
- **Import d'Opera GX** : testé sur un vrai profil, en 37 secondes. Favoris, historique, mots de passe, cookies, données de sites, saisie automatique et onglets. Les cartes bancaires sont exclues exprès.

### Ajouté et vérifié le 22 décembre 2026

Essayé sur un second PC (Quadro RTX 6000, qui ne décode pas l'AV1 non plus).

- **GPU ou processeur pour décoder les vidéos** : réglage `video_decoding`, deux boutons dans Paramètres. `src/app/video_decoding.rs` relance seulement le moteur, en 0,8 seconde environ. S'il y a un téléchargement, un texte non envoyé ou un onglet privé, le choix attend le prochain démarrage.
- **PiP avec la fenêtre réduite** : l'image devenait noire, car WebView2 cache une page dont la fenêtre est réduite. La page attend maintenant dans la petite fenêtre, hors de vue (`layout_views` dans `src/app/views.rs`), aussi quand bBrowser est fermé vers l'icône.
- **Mises à jour** : `src/update.rs` et `src/app/updates.rs`. Recherche au démarrage puis toutes les 6 heures, installation au redémarrage. Si c'est impossible, notification Windows et bandeau avec un bouton vers la page de téléchargement, une fois par version. Activé par défaut ; un `config.toml` plus ancien garde `auto_update = false`.
- **Scripts absents de certaines pages** : une page ouverte sans attendre que ses scripts soient enregistrés venait parfois sans eux (2 fois sur 20), donc avec de l'AV1, des pubs YouTube et les éléments masqués. Elle attend maintenant l'événement `ViewReady` : 40 fois sur 40.
- **Page absente après un plantage** : si bBrowser redémarre juste après un arrêt brutal, l'ancien moteur tient encore le profil et WebView2 répond « occupé » (0x800700AA). Réessayer avec le même environnement WebView2 ne sert à rien, il reste cassé même quand plus aucun moteur ne tourne : `on_engine_busy` dans `src/app/startup.rs` en crée un neuf. Présent dans la 0.2.0, corrigé après.
- **Page lente quand on rouvre bBrowser aussitôt** : WebView2 attend que l'ancien moteur soit fini. Son travail prend 1 à 3 secondes, mais le dernier fil de chacun de ses processus est en priorité 4 (arrière-plan) et passait après tout le reste sur un PC saturé, jusqu'à 10 secondes. `src/engine_exit.rs` le remonte une fois le processus en train de finir, donc sans rien couper ; il faut le faire aussi pour les processus enfants, que le principal attend. Sur un PC saturé et avec le réseau séparé : 10 réouvertures lentes sur 16 avant, 1 sur 16 après. Le réseau intégré (`save_memory`) évitait déjà presque tout. bBrowser reste pour cela un instant après sa fenêtre, 20 secondes au plus. Corrigé dans la 0.2.2.
- **PiP du moteur saccadé quand le processeur est saturé** (réglage `pip_full = false`) : une page cachée passait après les autres programmes. Réglé par `--disable-renderer-backgrounding`.
- **Vraie mise à jour** : une copie 0.1.0 a trouvé la 0.2.0 sur GitHub et l'a installée, avec la bonne empreinte.
- **Notifications Windows** : vues en vrai.

### Ajouté le 23 décembre 2026, publié dans la 0.3.0

Essayé en vrai avec les scripts de `tools/essais/fonctions`, sauf mention contraire.

- **Déchargement à 5 minutes** au lieu de 15. Un ancien `config.toml` à 15 passe une fois à 5 (`version = 1` le retient) ; 15 choisi ensuite est gardé.
- **PiP en 720p** : `lowerQuality` dans `assets/pip/toggle.js`. Demander exactement `hd720` change tout de suite ; donner seulement une limite laisse d'abord YouTube jouer tout ce qu'il a chargé, plus d'une minute. YouTube note ce choix pour les vidéos suivantes : sa note est remise comme avant.
- **HTTPS d'abord** : `src/https_first.rs`, `src/app/https_first.rs`. Sans réponse en https (8 secondes au plus), une page prévient avant d'ouvrir en clair. Les adresses du réseau local ne sont pas concernées.
- **Liens nettoyés** des paramètres de suivi : `src/clean_links.rs`. Un formulaire envoyé n'est jamais touché.
- **Autorisations par site**, sécurité renforcée, couleurs et éléments masqués : menu derrière l'icône à gauche de l'adresse, `src/app/site_menu.rs`. Les choix par site sont dans `sites.json`, sauf les autorisations, gardées par WebView2.
- **Sécurité renforcée** : JavaScript sans compilation sur un site. WebView2 n'a pas de fonction pour cela : `src/engine_prefs.rs` l'écrit dans les préférences du moteur avant son départ, d'où un redémarrage du moteur. Cinq à sept fois plus lent sur ce site, rien ailleurs.
- **Mode sombre forcé** : `src/app/dark_pages.rs`, désactivé par défaut.
- **Sélecteur d'élément** : `assets/picker/pick.js`, `src/app/picker.rs`. Molette ou flèches pour agrandir, Échap pour abandonner. Un onglet privé ne garde rien.
- **Deux pages côte à côte** : `src/app/split_view.rs`, `ui/split_strip.slint`. En plein écran, seule la page active reste ; ce cas n'a pas été essayé en vrai.
- **Windows Hello** avant de montrer ou copier un mot de passe : `src/hello.rs`, `src/app/hello.rs`, valable 60 secondes. Si Hello n'est pas configuré, rien n'est demandé. Essayé avec une réponse simulée (`BBROWSER_HELLO`, version debug) ; la vraie fenêtre de Windows reste à voir par l'utilisateur.
- **Mots de passe fuités** : `src/leaks.rs`, une fois par semaine et sur demande. Seuls les 5 premiers caractères de l'empreinte partent chez Have I Been Pwned.
- **Mises à jour signées** : voir « Signer une version ».

### Publié dans la 0.3.1 : Anime-Sama

`src/anime_sama.rs` (lecture du site, tri), `src/app/anime_sama.rs` (quand et comment prévenir), essai : `tools/essais/fonctions/anime.mjs` (`VRAI=1` pour le vrai site).

- **Profil** : le site le garde dans le `localStorage` de la page (`histoUrl`, `histoEp`, `vuUrl`). bBrowser le lit quand une page du site est ouverte, jamais dans un onglet privé, et garde le nécessaire dans `anime-sama.json`. Aucun compte ni mot de passe. L'historique d'Opera GX n'est pas repris : l'utilisateur se connecte sur le site, ou passe par « exporter » puis « importer » dans son profil.
- **Vérification** : toutes les 30 minutes, une seule page, `/nouveautes/?type=episodes` (60 épisodes, environ 4 jours). Un PC éteint plus longtemps peut manquer un épisode. Rien n'est demandé tant que le profil est vide. Le premier passage ne prévient de rien.
- **On prévient** pour un animé commencé ou marqué vu, dans la langue regardée, si l'épisode n'est pas déjà vu ; et pour l'épisode 1 de la saison 1 d'un animé inconnu, dans une langue que l'utilisateur regarde. La langue vient de l'adresse, pas du drapeau de la carte, parfois différent.
- **Adresses** : quand le site ne répond plus, la liste officielle est relue sur `anime-sama.pw`. Cette page cite aussi les faux sites : seuls son bouton et sa liste de domaines comptent. Une adresse officielle disparue (`.fr`, `.eu`) mène à la même page sur l'adresse en service. Les autres redirigent seules, et c'est le site qui transfère le profil.

### Publié dans la 0.3.1 : PiP des lecteurs venus d'un autre site

Vidmoly, VOE et les autres lecteurs d'Anime-Sama sont la page d'un autre site dans un cadre : on ne peut ni y lire la vidéo, ni déplacer le cadre sans tout recharger. `liftFrame` (`assets/pip/toggle.js`) étale donc le cadre sur toute la page (`popover`, qui passe au-dessus de tout sans recharger), puis bBrowser met la page elle-même dans la petite fenêtre (`lend_page` dans `src/app/pip.rs`). L'onglet affiche un message pendant ce temps. `assets/pip/frame_back.js` remet la page exactement comme avant.

- Un cadre compte comme lecteur s'il a le droit au plein écran et fait au moins 200 × 110 ; le plus grand gagne.
- La fenêtre se déplace par la bande du haut, visible quand la souris y passe. Ce déplacement n'a pas été essayé avec une vraie souris.
- Essai : `tools/essais/fonctions/pip-cadre.mjs`, ou `VRAI=<adresse d'un épisode>` pour le vrai site.

### Publié dans la 0.3.2 : chercher encore quand une mise à jour attend

Une version téléchargée arrêtait toute recherche jusqu'au redémarrage. Maintenant le bouton reste, et la recherche des 6 heures continue : une version plus récente remplace celle qui attend, et un téléchargement raté la laisse en place. Essai : `tools/essais/fonctions/maj-suivante.mjs` (version debug).

### Publié dans la 0.3.3 : garder un onglet toujours actif

Clic droit sur un onglet, « Ne jamais mettre en pause ni décharger » (`src/app/kept_tabs.rs`, champ `kept`). L'onglet échappe au gel, au déchargement, aux limites de mémoire et à la fermeture près de l'horloge. Il est noté dans la session, se charge seul au démarrage une fois l'onglet affiché prêt, et revient seul après un plantage, au plus une fois par minute. Il compte dans le nombre d'onglets gardés en mémoire, comme un onglet épinglé. Sans `IntensiveWakeUpThrottling` désactivé (`src/config.rs`), le moteur ne laissait plus une page cachée travailler qu'une fois par minute après 5 minutes ; mesuré avec `LONG=1`. Essai : `tools/essais/fonctions/onglet-garde.mjs`.

### Publié dans la 0.3.4 : scripts d'uBlock Origin 1.78.2

`assets/filters/scriptlets.json` refait avec `tools/scriptlets.mjs`. Une seule fonction change depuis la 1.78.0, `trap-property-access.fn` : elle appelait les propriétés natives sans leur objet, donc une valeur écrite par la page était perdue. La version des scripts est notée dans le README.

### Publié dans la 0.3.6 : le mur anti-pub de YouTube
Le grand message « Les bloqueurs de publicité ne respectent pas les conditions d'utilisation ». Pour certains comptes, la réponse du serveur est bonne mais porte ce message en réserve (`auxiliaryUi.messageRenderers.bkaEnforcementMessageViewModel`). La page fait alors une série de tests ; **un seul** qui voit le bloqueur suffit à couper la vidéo. Lu dans le code de YouTube, puis mesuré : trois tests nous voyaient dans la 0.3.5, plus aucun maintenant.
- **Fausse réponse relue** (`j.s_`, `f.i_`) : elle doit ressortir avec ses pubs. `ads.js` empêche les règles d'uBlock de changer `JSON.parse` (les vraies réponses sont déjà corrigées par nous) et `start.js` ne touche plus aux réponses `data:`.
- **Faux blocs de pub** (`e.h_`) : un `<div id="player-ads">` vide doit rester visible. Ne jamais cacher `#player-ads` ou `#masthead-ad` sans leur parent.
- **Demande d'identifiant de pub** (`b.f_`, seulement dans le rapport à YouTube) : la réponse vide d'uBlock était refusée par le moteur à cause de `Access-Control-Allow-Origin: *`. `filters::allowed_reader` nomme le site ; vaut pour tous les sites.
- **Une pub qui passe** va à x2 et non plus x16, et « Ignorer » n'est plus cliqué à sa place : le lecteur donne l'alarme pour une pub finie en moins de 40 % de sa durée, et pour un clic qui ne vient pas d'une main.
- **Pas vérifié avec un vrai compte** : le mur est ajouté aux réponses par l'essai. `tools/essais/fonctions/youtube-mur.mjs` allume tous les tests de YouTube et affiche chacun (0 = bloqueur vu) : à relancer en premier si le mur revient.
- Si le mur revient alors que tout est à 1 : chercher `m.p_` et `onAbnormalityDetected` dans le lecteur (le serveur annonce une pub que la réponse n'a plus). Une seule alarme marque la page jusqu'au rechargement. Sans compte, rien ne l'écoute.

### Publié dans la 0.3.5 : YouTube contre les bloqueurs

- **Le refus reste affiché** : quand YouTube refuse une vidéo à cause de l'anti-pub, les règles d'uBlock la redemandent autrement et elle joue, mais la page garde son message noir par-dessus. `assets/youtube/ads.js` montre l'image dès que le temps de la vidéo avance ; une vidéo vraiment refusée garde son message.
- **Une pub qui passe quand même** allait à x16, la vitesse la plus haute que le moteur accepte (x2 depuis la 0.3.6). L'ancien saut vers la fin était pire que rien : YouTube répond par 7 secondes de noir et une autre pub. Mesuré sur une vraie pub de 20 secondes : 3,9 secondes, chargement compris.
- **Jamais vu en vrai avec un compte** : sans compte, YouTube n'a refusé aucune vidéo, le refus est donc simulé. Essai : `tools/essais/fonctions/youtube-refus.mjs`.
- Pour un essai sur YouTube : `Network.enable` avant `setBypassServiceWorker`, sinon la page vient de la réserve du site et rien n'est intercepté ; et refuser les cookies d'avance, sinon la vidéo se met en pause derrière leur fenêtre.

### Signer une version

But : si le compte GitHub est piraté, une fausse mise à jour est refusée. La clé ne doit donc **jamais** être sur GitHub, même en secret. Elle reste dans le magasin de clés Windows de l'utilisateur, qui confirme chaque signature. Tant que `assets/update-key.txt` est vide, rien n'est exigé.

1. Une seule fois, par l'utilisateur : `tools\signature.ps1 -Creer`. Le script écrit la clé publique dans `assets/update-key.txt`, à envoyer dans le dépôt.
2. Après chaque publication : `tools\signature.ps1 -Signer X.Y.Z`. Sans cela, les copies installées attendent et réessaient plus tard.
3. La clé ne se copie pas. Si ce PC est perdu, les copies installées ne peuvent plus se mettre à jour seules : il faut une nouvelle clé et une installation à la main.

Limite connue : quand bBrowser ne peut pas remplacer son programme (dossier protégé), il renvoie vers la page de téléchargement sans avoir contrôlé la signature.

Versions publiées : **0.2.0**, **0.2.1**, **0.2.2**, **0.2.3**, **0.3.0**, **0.3.1**, **0.3.2**, **0.3.3**, **0.3.4**, **0.3.5**, puis **0.3.6** (sans clé de signature). Pour en publier une autre : changer `version` dans `Cargo.toml` et `Cargo.lock`, puis pousser l'étiquette du même numéro (`v0.3.7`). Le numéro affiché dans les propriétés Windows du programme suit `Cargo.toml` (`build.rs`) ; jusqu'à la 0.2.2 il restait à 0.1.0. Le workflow refuse une étiquette différente. Demander à l'utilisateur avant.

### Version installée chez l'utilisateur

Sur son PC d'origine, `app/bBrowser.exe` est la version finale du commit `a4e55f1`, sans le choix GPU ou processeur. Il n'avait pas encore lancé l'import d'Opera GX.

### Idées pour la suite

- Refaire l'interface d'après les maquettes.
- Anti-pub : choix des listes.
- Anti-pub : uBlock renouvelle sa liste d'urgence `quick-fixes` toutes les 12 heures, bBrowser tous les 4 jours (`MAX_AGE` dans `src/filters.rs`).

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
| Ce qui est vérifié à chaque page ouverte (liens, https, notifications) | `src/guard.rs` |
| Les choix propres à un site | `src/site_rules.rs`, `src/app/site_menu.rs` |
| L'anti-pub | `src/filters.rs`, `src/app/filter_lists.rs`, `src/adblock.rs`, `assets/filters/` |
| YouTube | `src/youtube.rs`, `assets/youtube/` |
| Le PiP | `src/app/pip.rs`, `src/pip_window.rs`, `assets/pip/toggle.js` |
| La fin du moteur à la fermeture | `src/engine_exit.rs` |
| Les mises à jour | `src/update.rs`, `src/app/updates.rs`, `src/signature.rs` |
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

Sur le second PC (Quadro RTX 6000), les totaux sont plus hauts ; seuls les écarts se comparent :

| Réglage | Écart | Verdict |
|---|---|---|
| Sans `SkiaGraphite` | environ 27 Mo de moins | gardé, dans `save_memory` |
| `--enable-low-end-device-mode` | environ 13 Mo de moins | pas gardé, effets sur la qualité inconnus |
| `--num-raster-threads=1` | rien de plus | |
| `NetworkServiceInProcess2` : le réseau dans le processus principal du moteur | environ 15 Mo de moins | gardé, dans `save_memory`. Ce processus n'était pas isolé, mais s'il plante, tout le moteur redémarre |
| Sans `D3D12VideoEncodeAccelerator` : YouTube demande ce que la carte sait encoder, et le moteur chargeait Direct3D 12 pour répondre | environ 30 Mo de moins | gardé, dans `save_memory`. L'encodage par la carte reste possible par Media Foundation, vérifié |
| Cadre invisible `accounts.google.com/ServiceLogin` retiré 10 secondes après sa réponse (`assets/youtube/signin.js`) | environ 18 Mo de moins, un processus entier | gardé, avec `save_memory`. Seulement quand on n'est pas connecté : le cadre des pages connectées a une autre adresse et reste |
| `--disable-direct-composition` | environ 35 Mo de moins | pas gardé : un quart des images perdues, quatre fois plus de processeur |
| Redémarrer le processus graphique pendant la lecture | 85 Mo de moins | pas gardé : 60 Mo reviennent dès qu'on fait défiler la page, c'est le pilote NVIDIA qui prépare le dessin |
| `--in-process-gpu` | environ 85 Mo de moins | pas gardé : un quart des images perdues, quatre fois plus de processeur |
| `--disable-gpu-rasterization` | environ 13 à 25 Mo de moins | pas gardé, risque de défilement moins fluide, pas vérifié |
| Sans `AudioServiceOutOfProcess`, `SpareRendererForSitePerProcess`, `MemoryCacheStrongReference` ou `PartitionAllocLargeThreadCacheSize` ; `--disable-breakpad` ; `--no-maglev` ; `--gpu-rasterization-msaa-sample-count=0` ; lumière d'ambiance de YouTube masquée ; `--mse-video-buffer-size-limit-mb` ; sans `StorageServiceOutOfProcess` ; `--no-sparkplug --max-lazy --single-threaded-gc` ; sans cache des shaders ; `--v8-cache-options=none` ; `--disable-lcd-text` ; `--jitless` ; mode sombre forcé (`WebContentsForceDark`) ; ménage demandé à la page (ramasse-miettes, pression mémoire) | rien de net | |

Un même réglage varie de 10 à 20 Mo d'un essai à l'autre : comparer plusieurs copies lancées ensemble, sur au moins deux tours.

Comparaison finale, deux copies de chaque version ensemble, six essais : 506 Mo en moyenne (499 à 510), contre 544 pour la 0.2.2 (531 à 587).

Avec les douze fonctions du 23 décembre : 515 Mo en moyenne contre 510 pour la 0.2.3, quatre essais de chaque lancés ensemble. L'écart est dans la variation normale.

Ce qui reste : la page YouTube (environ 225 Mo, dont 60 à 80 de JavaScript, 27 de scripts et 28 de vidéo en avance) et le processus graphique (environ 200 Mo, contre 82 sur une page simple).

### Qualité de la vidéo

Même vidéo, même copie : 513 Mo en 1080p, 472 en 720p, 446 en 480p, 435 en 360p.

### Plusieurs onglets

Mémoire de la page seule, sans compte connecté, au premier plan puis gelée :

| Site | Devant | Gelé |
|---|---|---|
| Page simple | | 24 Mo |
| Wikipédia, « France » | 163 Mo | 145 Mo |
| GitHub | 102 Mo | 92 Mo |
| Le Monde | 66 Mo | 61 Mo |
| Discord, connexion | 195 Mo | 177 Mo |
| WhatsApp Web, connexion | 177 Mo | 175 Mo |
| Reddit | 38 Mo | 32 Mo |
| Twitch, liste | 211 Mo | 203 Mo |

**Geler ne libère presque rien, seul décharger libère vraiment** ; le réglage qui compte est donc `discard_after_mins` (5 minutes par défaut, 15 jusqu'à la 0.2.3). Un ramasse-miettes demandé avant le gel gagnerait une dizaine de Mo de plus sur les gros sites. `Memory.forciblyPurgeJavaScriptMemory` gagne davantage, mais ne pas s'en servir : il arrête les scripts de la page.

## Essayer et mesurer

Tout est dans `tools/essais`. Les essais utilisent un profil neuf dans le dossier temporaire et une copie nommée `bb.exe`, donc jamais le bBrowser ni les données de l'utilisateur.

```powershell
node tools/essais/mesure.mjs "actuel=S:35"
```

- `--garde` laisse la fenêtre ouverte, sur le port 9331. `S:35` attend 35 secondes, `CFG:cle=valeur` change un réglage, `OFF:nom` coupe une fonction du moteur.
- `cdp.mjs 9331 "<expression ou fichier.js>"` évalue du code dans la page. Les scripts prêts sont dans `tools/essais/page` : pubs, éléments masqués, playlist.
- `media.mjs` donne le décodeur vidéo, `total.mjs` le détail de la mémoire.
- `pip.mjs` vérifie le PiP, fenêtre recouverte puis réduite. `MODE=moteur` et `MODE=icone` font les deux autres cas.
- `detail.mjs` montre ce qui remplit la mémoire de chaque processus d'une copie ouverte avec `mesure.mjs --garde`.
- `rouvre.ps1 -Exe <copie> -Dir <dossier>` ferme normalement, rouvre aussitôt et mesure le temps jusqu'à la page. À faire avec un processeur saturé, sinon le défaut ne se voit pas.
- `relance.ps1 -Exe <copie> -Dir <dossier> -How force -Rounds 12` arrête et redémarre aussitôt, puis compte les pages absentes.
- `decodage.mjs` change de décodeur dans les deux sens avec les boutons des paramètres.
- `maj.mjs` essaie les mises à jour avec un faux GitHub local ; il lui faut une version debug dans `EXE`. `NOTIF=1` garde une image de la notification.
- `fonctions/` essaie les fonctions du 23 décembre, une par fichier : `node tools/essais/fonctions/site.mjs`. Il leur faut une version debug nommée `bbt.exe` dans le dossier des essais, et l'`openssl` de Git dans le PATH. La fenêtre est sur l'écran mais invisible, derrière les autres et sans prendre la souris (`fantome.py`) ; `pip-720.mjs` et `selecteur.mjs` veulent un profil où les cookies de YouTube sont déjà refusés. Relire une page juste après un rechargement donne parfois l'ancienne : attendre une seconde.
- `BBROWSER_ESSAIS` et `PORT_ESSAIS` donnent un autre dossier et un autre port, pour lancer plusieurs copies à la fois.
- `ui.py list <pid>`, `shot`, `click` et `close` pilotent la fenêtre sans prendre la souris.
- Fermer avec `taskkill /IM bb.exe /T /F`. Ne jamais arrêter `bBrowser.exe` : c'est celui de l'utilisateur.

Pièges rencontrés :

- Un seul essai à la fois sur un PC à court de mémoire. Sous 1 Go de mémoire libre, les mesures sont fausses et le PC rame.
- La première visite de YouTube montre la fenêtre des cookies, qui met la vidéo en pause. Choisir « Tout refuser » dans le profil d'essai.
- Une fenêtre placée hors de l'écran ne redessine ni l'onglet ni l'adresse. Ce n'est pas un bug.
- `mesure.mjs` coupe la détection des fenêtres cachées : ne pas s'en servir pour un problème de fenêtre réduite ou recouverte.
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
