# Prompt à donner à ChatGPT pour les maquettes

Copie tout ce qui est sous la ligne dans une nouvelle conversation ChatGPT. Il commence par 3 directions visuelles : choisis-en une, puis il produit les écrans un par un. Dépose ensuite les images et le bloc de valeurs final dans ce dossier `design/`.

---

Tu es directeur artistique et designer UI/UX senior, spécialiste des logiciels de bureau. Crée les maquettes haute fidélité de **bBrowser**, un navigateur web pour Windows 11. Génère de vraies images d'interface, pas des descriptions.

## Le produit

bBrowser est un navigateur personnel écrit en Rust. Il existe parce qu'Opera GX consomme trop de RAM. Sa promesse : **un navigateur rapide et discret, où l'on voit et maîtrise la mémoire utilisée.** Les onglets inactifs sont gelés, puis déchargés automatiquement.

Utilisateur : un joueur et développeur qui quitte Opera GX. Il aime les interfaces sombres et affirmées, mais en a assez des panneaux promotionnels, des animations inutiles et des fonctions qu'il n'a pas demandées. L'interface doit s'effacer devant la page web.

## Déroulement

**Étape 1.** Propose 3 directions visuelles nettement différentes. Pour chacune, une image de la fenêtre principale avec le même contenu, un nom et deux phrases d'intention. Puis arrête-toi et attends mon choix.

**Étape 2.** Une fois la direction choisie, génère les écrans ci-dessous dans l'ordre, une image par écran, en gardant exactement les mêmes composants, couleurs, espacements et icônes d'une image à l'autre.

**Étape 3.** Termine par la planche de composants et le bloc de valeurs.

## Format

- Images de 1440 × 900 px, vue de face, fenêtre plein cadre. Pas de perspective, pas de mockup d'ordinateur, pas de décor autour.
- Mode sombre pour tous les écrans. Refais l'écran 1 en mode clair.
- Tous les textes en français, lisibles et sans faute. Pas de faux texte.
- Contenu crédible : GitHub, YouTube, Twitch, Discord, Gmail, docs.rs. Identifiants fictifs, comme `alex@exemple.fr`. Mots de passe toujours masqués.

## Écrans

1. **Fenêtre principale.** Barre d'onglets, barre d'adresse, barre de favoris, page web et barre d'état. Montre 7 onglets avec tous les états : actif, chargé, gelé, déchargé, épinglé (icône seule), avec du son, en chargement. On doit distinguer au premier regard un onglet qui consomme de la RAM d'un onglet déchargé.
2. **Nouvel onglet.** Champ de recherche, sites les plus visités, et un rappel discret de la mémoire utilisée. Aucune actualité, aucune publicité.
3. **Panneau mémoire**, ouvert depuis la barre d'état, par-dessus la page. Mémoire totale utilisée par rapport à la limite, curseur pour régler cette limite, liste des onglets triés par consommation avec un bouton « Décharger » pour chacun, et « Tout décharger sauf l'onglet actif ». C'est l'écran signature du produit.
4. **Barre d'adresse active**, avec suggestions : onglet déjà ouvert, favori, historique, recherche.
5. **Import depuis Opera GX.** Cases à cocher : favoris, historique, mots de passe, sessions, données de sites, onglets ouverts, saisie automatique. Montre deux états côte à côte : avant l'import, et le résultat ligne par ligne. Prévois aussi le message « Opera GX est encore ouvert ».
6. **Mots de passe.** Recherche, liste avec icône du site, identifiant, mot de passe masqué, boutons afficher et copier.
7. **Historique**, regroupé par jour, avec recherche.
8. **Favoris**, avec dossiers et recherche.
9. **Extensions.** Champ pour coller une adresse du Chrome Web Store, puis liste avec interrupteur et suppression.
10. **Paramètres.** Sections : Apparence, Mémoire, Navigation, Confidentialité, Système, Données.
11. **Menus.** Menu principal, clic droit sur un onglet, et fenêtre d'onglet privé reconnaissable immédiatement.
12. **États particuliers.** Page introuvable, page qui a planté, premier lancement sans aucune donnée.

## Contraintes techniques

L'interface est codée en **Slint** et dessinée par le processeur, justement pour économiser la RAM. Respecte ces limites :

- Pas de flou d'arrière-plan, de verre dépoli, de particules, ni de fond animé ou vidéo.
- Aplats, bordures fines, coins arrondis et dégradés simples. Ombres rares et légères.
- Icônes au trait, monochromes, sur une grille de 24 px.
- Une seule famille de caractères, disponible sous Windows ou libre de droits.
- Hauteur totale de la barre d'onglets, de la barre d'adresse et des favoris : 110 px au maximum.
- Les boutons de fenêtre Windows (réduire, agrandir, fermer) sont en haut à droite.
- La page web occupe un rectangle plein, sans élément d'interface flottant dessus, sauf les menus et panneaux ouverts par l'utilisateur.

## Exigences de design

- Une seule couleur d'accent, facile à remplacer. Ne copie ni le rouge, ni le logo, ni les formes d'Opera GX, et évite le violet-bleu dégradé des interfaces générées par IA.
- Contraste d'au moins 4,5:1 pour le texte. Aucun état signalé par la couleur seule.
- Cibles cliquables de 32 px au minimum, états survol, focus clavier et désactivé visibles.
- N'invente aucune fonction absente de cette liste : ni assistant IA, ni fil d'actualité, ni boutique, ni compte utilisateur.

## Livrable final

Après les écrans, donne :

1. Une **planche de composants** en image : onglet dans tous ses états, boutons, champs, interrupteurs, cases à cocher, lignes de liste, menus, jauge de mémoire, icônes.
2. Un **bloc JSON** avec les valeurs exactes, pour que le développeur reproduise les maquettes :
   - couleurs hexadécimales, en sombre et en clair : fond de fenêtre, surface, surface survolée, bordure, texte principal, texte secondaire, accent, texte sur accent, succès, avertissement, erreur ;
   - police, tailles, graisses et hauteurs de ligne ;
   - espacements, rayons, épaisseurs de bordure ;
   - hauteur de chaque barre, largeur minimale et maximale d'un onglet ;
   - durée des transitions, 150 ms au maximum.
3. Pour chaque écran, trois phrases au plus sur les choix d'ergonomie qui ne se voient pas dans l'image.

Commence maintenant par l'étape 1.
