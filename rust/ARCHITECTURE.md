# Axolithe en Rust : les décisions

Ce fichier fait foi pour tout le portage (avec `claude_design/reecriture-rust/PLAN.md` et la fiche des agents).
Une décision qui manque se demande au chef ; une décision changée s'écrit ici, dans le même commit.
Ce qui a été porté, et ce qui a été laissé de côté exprès : `rust/PORTAGE.md`. Les essais à convertir : `rust/juge/ESSAIS.md`.

## 1. Le workspace

`rust/` est un workspace Cargo (édition 2024, Rust 1.89 au moins). Une partie = une crate, dans `rust/crates/` :

| Crate | Ce qu'elle fait | Dépend de | Étapes |
|---|---|---|---|
| `axolithe-core` | erreurs et textes, dossiers, écritures sûres, signal d'arrêt, fil d'événements, file de travail | — | 1 |
| `axolithe-store` | la base SQLite, ses migrations, la reprise de l'ancien dossier, les fiches ; les créations coupées reprises au lancement (§ 11) | core | 1, 2 |
| `axolithe-calcul` | la feuille de calcul, sans disque ni réseau : les lignes du modèle lues, comprises (unités, conversions faites deux fois), calculées deux fois par deux chemins, et rendues en textes prêts à montrer. La page ne calcule rien : elle montre ces textes, les mêmes partout | — | feuille |
| `axolithe-essais` | ce que les bancs d'essai partagent (le dossier temporaire effacé à la fin du fil, l'attente d'un état, des ports à eux) ; dépendance d'essai seulement, rien dans le programme | — | — |
| `axolithe-net` | le client HTTP partagé (reqwest, rustls avec ring, racines du système ; https seulement, http vers 127.0.0.1 pour les essais), les téléchargements qui reprennent (`.partie`, `Range` + `If-Range`) et se vérifient (SHA-256) | core | 3, 4 |
| `axolithe-machine` | cartes, mémoire, disque, processus liés à Axolithe, fichiers et dossiers du système, renommer sans jamais écraser (`renommer`), où mène un chemin écrit dans une réponse (`chemins` ; `POST /api/chemins/dossier` n’ouvre que des dossiers) | core | 3, 4 |
| `axolithe-models` | GGUF, safetensors, placement, bibliothèque, versions, téléchargements, builds llama.cpp | core, machine, net | 3 |
| `axolithe-engines` | llama.cpp du chat, moteur Python des créations, dictée, voix | core, machine, net, models | 4 |
| `axolithe-media` | vignettes, ondes, films des prises, export des bobines avec FFmpeg, ZIP | core, machine, net | 7 |
| `axolithe-agent` | en fonctions pures (les données entrent, le texte sort) : le texte envoyé aux modèles, les outils et leur catalogue (le workflow d'un appel, le Studio), les passages dédiés | core, store, models | 5, 6 |
| `axolithe-outils` | les outils d'agent, repris d'Agentix, donnés au chat quand la capacité Agent est allumée (allumée par défaut depuis le 21/12, réglage `agent`) : lire, écrire, modifier et chercher des fichiers, lancer une commande ; la frontière du Workspace (dedans, dehors, sans Workspace), la taille des résultats réglée sur la fenêtre du modèle, la réparation des arguments, l'accord demandé à une pièce donnée de l'extérieur (l'outil ne montre rien) | core, calcul, machine, net, extensions | agent |
| `axolithe-extensions` | le client MCP : une extension lancée sur cet ordinateur ou jointe par le réseau, ses outils lus et appelés, son arbre arrêté (§ 10) | core, machine, net | agent |
| `axolithe-distants` | les modèles de chat distants (ChatGPT, Claude, OpenRouter, « Autre service ») : connexions, clés au coffre, demandes et flux, l'interface `Fournisseur` | core, net, store, agent | 6 |
| `axolithe-create` | propositions, créations, séries, reprises, Studio, maquette, cloud (§ 11) | core, store, machine, models, engines, media, net, agent | 5 |
| `axolithe-boucle` | la boucle d'une demande au serveur (le tour, ses états, ses effets), outils d'agent compris | core, store, engines, net, agent, create, outils | 6 |
| `axolithe-server` | HTTP, sécurité, page, événements, routes, assemblage | toutes | 1, puis chaque étape |
| `axolithe` | le programme : la fenêtre (sans argument), `axolithe serve`, `axolithe --navigateur`, `axolithe relancer`, `axolithe lire-pdf` | server, app | 1, 8 |
| `axolithe-app` | la fenêtre Tauri (trait `fenetre`, Rust 1.92 : GTK 0.19) et le lanceur (trouver, reprendre, remplacer, lancer le serveur ; le conduire) | core, machine | 8 |
| `axolithe-setup` | l'installeur (fenêtre wry ou terminal), le lanceur, les paquets, les manifestes signés, les mises à jour, réparer, désinstaller ; il configure l'Axolithe installé (sa base : moteur et modèle du chat, connexions en ligne) | core, machine, net, store, models, engines, media, distants | 9 |

Règles :
- Une dépendance (vers une autre crate ou une bibliothèque) s'ajoute dans le commit qui l'utilise : Cargo signale
  celles qui ne servent pas. Le tableau dit les dépendances prévues ; aucune flèche ne remonte (core ne dépend de
  rien, store ne connaît pas les moteurs, etc.).
- Les routes HTTP d'un domaine vivent dans `axolithe-server/src/routes/<domaine>.rs` (`donnees`, `machine`, `modeles`,
  `moteurs`, `creation`, `agent`, `distants`, `medias`, `installation`, `systeme`) : deux agents ne touchent jamais le même
  fichier. Une route appelle sa crate ; elle ne contient pas la logique du domaine.
- Les bibliothèques (`[workspace.dependencies]`) : connues, entretenues, MIT / Apache-2.0 / BSD / ISC / Zlib /
  domaine public. `cargo deny check` (fichier `rust/deny.toml`) le vérifie, jamais GPL.
- Lints du workspace (`Cargo.toml`, `clippy.toml`) : pas de `unwrap`, `expect`, `panic!` hors essais, pas de `_` sur
  une énumération, pas de `unsafe` (sauf `axolithe-machine/processus`, isolé et commenté). Avant chaque commit :
  `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Version du programme : celle du workspace (`0.7.0-dev`), dite par `/api/bootstrap`.

## 2. Décisions de base

- **tokio + axum**, HTTP/1.1 par hyper (comme Node) : 15 s pour recevoir les en-têtes, 10 min pour un corps entier.
- **SQLite par rusqlite** (`bundled` : rien à installer), une connexion sous un verrou, utilisée hors du fil des
  demandes (`Base::avec`). Assez tant que les écritures sont courtes ; un groupe de connexions de lecture
  s'ajoutera si une mesure le demande.
- **`serde_json` avec `preserve_order`** partout : un objet se relit et se réécrit avec ses clés dans leur ordre.
  Les textes envoyés aux modèles sont des fichiers à part (`axolithe-agent/textes/`), recopiés au caractère près.
- **127.0.0.1 seulement.** Jamais d'écoute sur le réseau.
- **Les icônes** : l'icône près de l'horloge suit le mode de la barre des tâches (`SystemUsesLightTheme`, réveil par le
  registre, sans boucle) ; une installation ou une mise à jour fait relire les icônes à Windows (`axolithe-machine/src/icones.rs`).
- **Un seul programme, deux processus** : `axolithe` (la fenêtre) lance `axolithe serve --controle` à part
  (`lancer_detache` : hors de tout Job, son propre groupe, sans console ; sa sortie dans `journaux/serveur.log`, celle du lancement d'avant dans `serveur.precedent.log`) et le
  retrouve par `axolithe.instance` ; la fenêtre peut planter sans arrêter une création, le serveur n'est pas tué avec
  elle. Elle le conduit par `/api/lifecycle` (`axolithe-server/src/controle.rs`) : flux perdu, le serveur attend 2 s une
  reconnexion, finit ce qui tourne (la file, et une réponse pendant une commande de l’agent), puis s'arrête après 60 s sans travail ni fenêtre ; lancé pour une
  fenêtre (`--controle`), il s'arrête aussi si aucune ne le prend en 15 s, et démarre le modèle de chat local
  enregistré. Dernière ligne du flux : `restarting` pour une relance ou une mise à jour (`Controle::annoncer_relance`,
  la fenêtre attend alors 3 min le serveur suivant, même port), `stopped` sinon (la fenêtre se ferme). Flux coupé sans
  dernière ligne et plus rien sur le port : panne, dite par la fenêtre avec la fin du journal et « Relancer ». Un
  serveur lancé à la main (`axolithe serve`) n'est pas conduit : la fenêtre le surveille et le laisse ouvert en partant.
  Le programme livré sous Windows n'a pas de console ; lancé avec des arguments, il prend celle du terminal.
- **Les médias restent des fichiers** (sorties, pièces jointes, références, vignettes, sons), avec leurs réglages
  dedans comme aujourd'hui ; la base dit où ils sont.
- **Processus enfants liés à Axolithe** (`axolithe-machine::processus`) : sous Windows, chaque programme lancé
  (llama-server, Python, FFmpeg) entre dans un Job Object à lui avec « tuer à la fermeture » ; il est créé suspendu
  et relâché une fois dans son Job : le serveur mort, le système tue l'arbre entier (ffmpeg compris). Sous Linux et
  Mac : l'enfant est lancé par `axolithe garde <pid> -- programme …`, un petit processus du même programme, chef d'un
  groupe neuf, qui surveille le serveur (Linux : `pidfd_open` et `poll` ; Mac : kqueue, `NOTE_EXIT` ; à défaut, son
  parent regardé) et tue le groupe entier s'il disparaît, petits-enfants compris. Pas de `PR_SET_PDEATHSIG` : il suit
  la mort du fil qui a lancé, et laisse les petits-enfants. Partout, quand le programme (ou son gardien) finit, ce
  qu'il a lancé et qui tourne encore est tué. Une commande écrite par le modèle (`Commande::de_l_agent`) est en plus
  suivie, pour que le serveur ne lui réponde pas (§ 3) ; sous Linux, son gardien adopte ce qu'elle détache
  (`PR_SET_CHILD_SUBREAPER`) et le tue à sa fin et à celle du serveur (compilé, jamais essayé). L'arrêt propre arrête d'abord chaque moteur par son protocole, puis
  `SIGTERM` au groupe (que le gardien laisse au programme), puis la force.
- **Clés d'API** (OpenRouter, Claude, Runware, le jeton Hugging Face, le compte ChatGPT) : dans le coffre du système
  (Gestionnaire d'identification Windows, Trousseau Mac, Secret Service Linux), par la bibliothèque `keyring`, sous
  le service « Axolithe ». Sans coffre (un Linux sans Secret Service) : un fichier `cles.json` du dossier des données,
  lisible par l'utilisateur seul (0600), et Paramètres le dit en clair (« Coffre du système indisponible : vos clés
  sont dans un fichier de vos données »). La page n'apprend jamais une clé, seulement qu'il y en a une.
  Les outils de fichiers du modèle (`read`, `grep`, `write`, `edit`, tout ce qui passe par `Workspace::resoudre`)
  refusent `cles.json` et `media-secret` à tous les niveaux d'autorisation (`Dossiers::secrets`). **Une commande, elle,
  peut lire `cles.json` ; et le coffre du système ne l'arrête pas non plus** : sous Windows comme sous Linux, il s'ouvre à
  tout programme du même compte (c'est ainsi que `git` et `gh` y prennent leurs mots de passe). Seul un bac à sable des
  commandes le changerait ; il a été écarté.
  Le coffre de Windows perd des clés quand on y écrit à plusieurs, en répondant « fait » (mesuré le 26/12/2026 : jusqu'à six
  sur huit entre deux fils, une sur cent entre deux programmes). Axolithe y touche donc un seul à la fois, et une clé qui
  change de nom garde son ancienne place jusqu'à ce qu'une séance suivante la retrouve sous le nouveau.
  Le module : `axolithe_core::coffre` (`Coffre`, une entrée par `NomDeCle`), choisi au lancement (`Options::coffre`,
  `AXOLITHE_COFFRE` pour `serve` et `reprendre`) ; les essais prennent un coffre en mémoire (`memoire`), le juge
  `cles.json` de son dossier de travail (`fichier` : la reprise et le serveur sont deux processus), jamais celui
  de l'utilisateur. Les connexions du chat : une entrée pour Claude, une pour OpenRouter (un fournisseur de la liste
  n'a qu'une connexion), une par connexion d'un autre service (`NomDeCle::Connexion(id)`) ; le compte ChatGPT est un
  JSON dans l'entrée `chatgpt`.
- **Fournisseurs distants pour les essais** : le faux fournisseur de § 10 (`axolithe_net::service::faux_fournisseur`),
  le même pour le chat et les créations cloud : `axolithe_distants::adresses` y met Claude sous `/anthropic`, ChatGPT sous
  `/chatgpt`, OpenRouter sous `/openrouter` ; aucun navigateur ne s'ouvre alors.
- **Claude sans sa bibliothèque** : `@anthropic-ai/sdk` est remplacée par les mêmes appels HTTP (mêmes corps, en-têtes
  utiles, réessais) ; une demande qui a pu être comptée n'est jamais renvoyée (ni après une réponse commencée, ni
  après une erreur du réseau une fois la connexion ouverte).

## 3. Les routes

**Toutes les routes d'aujourd'hui gardent leur chemin, leur méthode et la forme de leur JSON** : la page n'en sait
rien. L'inventaire complet (191 routes de `server.mjs`, `lib/voice-routes.mjs`, `lib/model-routes.mjs`,
`lib/cloud/creations.mjs`) est porté en entier (le 15/12), moins les cinq du premier lancement de la page
(`/api/setup`, `/api/setup/python`, `/api/setup/folder`, `/api/shortcut`), parties avec lui : l'installeur le remplace,
et cinq que plus rien n'appelait (25/12 : `/api/gallery/analysis`, `review` et `read`, `/api/resources/read`, `/api/tools/series`) ; leur liste, méthode et chemin, est gardée dans
`axolithe-server/tests/anciennes-routes.txt`, et un essai du serveur vérifie que chacune répond autre chose que 404 (celles
qui agissent hors du dossier de données, une fenêtre, le navigateur, un téléchargement, la relance, et les médias,
dont un fichier absent répond 404 comme un chemin inconnu : leur route est cherchée dans le code). Ce qu'aucune route
ne prend : `ailleurs.rs` (un fichier de la page, ou ce que l'ancien serveur répondait).

| Domaine (fichier) | Crate | Étape | Routes |
|---|---|---|---|
| systeme | server | 1 (8 pour `/api/lifecycle`, `/api/relaunch`) | 5 |
| donnees | store | 2 | 47 |
| machine | machine | 3 | 6 |
| modeles | models | 3 | 20 |
| llama (llama.cpp, LLM conseillé) | models | 3 | 7 |
| moteurs | engines | 4 | 22 |
| creation | create | 5 | 20 |
| cloud (`routes/cloud.rs`, domaine creation) | create | 5 | 13 |
| agent | agent | 6 | 10 |
| distants (`/api/remote/*`) | agent | 6 | 15 |
| medias | media | 7 | 16 |
| installation | setup | 9 | 7 |

Portées à l'étape 1 : `GET /api/bootstrap` (et `?brief=1`), `GET /api/status`, `POST /api/shutdown`, la page.

Ce qui change, décidé :
- Une erreur dit aussi son code : `{"error": "<phrase d'origine>", "code": "<clé>"}` (et `busy`, `stale`, `held`
  comme avant). Le juge ignore `code`.
- Nouvelle route `GET /api/events` (le fil d'événements, § 6).
- Nouvelles routes `GET /api/changements/{conversation}`, `GET …/{reponse}?sens=`, `POST …/{reponse}/remettre` et `/retablir` (§ 7, « Revenir en arrière »).
- La page : toute la page de `public/` d'un type connu (html, js, mjs, css, svg, ico, png, woff2, ttf) est servie,
  `index.html` à `/` seulement, les licences (`.txt`, `.LICENSE`) non ; plus de liste à tenir dans le serveur. Les
  fichiers sont lus au lancement et gardés : la page reste celle du serveur jusqu'à son arrêt.
- `public/app.js` ne fait que brancher : l'état de la page, ses parties (un module par domaine, `axolithe`) et ce qu'elle donne à chaque
  lieu. `public/studio.mjs` fait de même pour le Studio (`studio`, son état dans `etat`). La règle est dans `public/LISEZ-MOI.md`,
  « Les parties de la page » ; `tests/parties.mjs` la tient.
- **Une demande reçue va au bout, même lâchée par sa page, comme avec Node.** hyper abandonne la future d'une demande
  dont la connexion se ferme (page rechargée, fermée), à n'importe quel `.await` : une création restait « checking »
  en tenant la carte, un export perdait son film. Chaque demande est donc traitée dans sa propre tâche
  (`serveur::service_jusqu_au_bout`), que la connexion attend ; l'arrêt du serveur attend ces tâches (au plus 30 s),
  après avoir arrêté le travail. Une réponse en flux (`/api/events`, `/api/lifecycle`, un média) rend la main dès ses
  en-têtes : son corps s'arrête avec la connexion. Seules les routes que l'ancien serveur arrêtait au départ de leur
  page (`res.once('close', …)`) s'arrêtent encore avec elle : `LACHEES_AVEC_LEUR_PAGE` (la fenêtre de choix d'un
  fichier, la dictée et son aperçu, le guide d'une maquette, `/api/chat`, `/api/context`, la baguette, les mots et le plan d'une
  bobine, « Animer »). Une nouvelle route de ce genre s'y ajoute.
- `GET` prend aussi `HEAD` (axum) : `HEAD /api/bootstrap` répond 200 là où Node répondait 401 ou 405.
- `installationId` : l'empreinte du dossier des données (et non plus du dossier du programme) ; `sourceRevision` :
  celle de la version et des fichiers de la page.
- `/api/bootstrap` sur une base neuve : les réglages par défaut d'aujourd'hui, `models: []`, `warning: ""`.
- Les mises à jour (`/api/updates*`, mêmes formes) : un manifeste de canal signé (Ed25519, clé publique dans
  `axolithe-setup/cle-publique.txt`) lu sur la branche `canal` du dépôt, plus `main` ; la version installée à côté pendant
  qu'Axolithe continue, le redémarrage quand plus rien ne tourne (`waiting`, puis `ready` : la page donne ce qui est
  ouvert), la bascule par le lanceur, retour à la précédente si elle ne répond pas avec sa version et son jeton
  (`updateNonce`), ou si rien n'a pu se faire. Un
  programme qui n'a pas été installé par l'installeur ne se met pas à jour (`standalone: true`) : la page le dit, avec l'adresse
  de l'installeur, jamais « À jour ».

**Une commande du modèle ne parle pas au serveur** (`axolithe-server/src/client.rs`, `axolithe-machine/src/processus/agent.rs`).
« Tout autoriser » vaut pour les commandes et les fichiers, ni pour les accords ni pour l'argent. Tant qu'une commande
tourne, chaque connexion qui demande quelque chose sous `/api/` (`bootstrap` compris) est rapportée à son programme par le
système, une fois par connexion : la table TCP et le Job de la commande (Windows), `/proc` et les descendants de son
gardien (Linux, compilé, jamais essayé). Dans l'arbre d'une commande, même détaché, même avec la clé : 403. Si le système
ne nomme personne deux fois de suite, seul ce qui donne la clé, un droit, un service ou une création est refusé. Un
en-tête n'y compte pas : une commande écrit ceux qu'elle veut. Aucune commande en cours : rien n'est cherché.
Un programme laissé en marche (§ 7) est une commande jusqu'à sa fin : la règle dure autant que lui. Mesuré le 24/12
(Windows, sans optimisation) : 0,17 ms par connexion, pour un programme ou huit ; 4 ms avec 4 000 connexions ouvertes ;
rien au repos.
- La table TCP nomme qui a ouvert la connexion, même fini : une commande ouvrait la sienne, la léguait à un autre de ses
  programmes et finissait ; l'héritier passait pour un inconnu et recevait la clé (essayé le 24/12). Un propriétaire ne
  compte donc que s'il vit et s'il est né avant la connexion ; sinon, elle est à la commande. Né « plus tard que maintenant »,
  c'est l'horloge du système qui a reculé : il compte. Un service dont le système ne laisse rien lire est dans le doute.
- La clé ne se donne qu'à `127.0.0.1`, d'où Axolithe ouvre toujours sa page ; `http://localhost:<port>/` y renvoie. Au nom de
  `localhost`, un programme peut écouter sur `[::1]` au port d'Axolithe, y servir sa page, puis se taire : pour le navigateur,
  c'est le même site, et cette page, restée ouverte même après lui, lirait la clé. (À `127.0.0.1`, Windows lui refuse ce port.)

Ce qu'un programme du même compte peut toujours faire, commande du modèle comprise :
- demander le travail à un programme qu'elle n'a pas lancé, donc hors de son arbre : WMI, une tâche planifiée,
  l'explorateur, `systemd-run --user`, un conteneur, un navigateur déjà ouvert et pilotable ; sous Linux, tuer son gardien ;
- lire la mémoire d'Axolithe ou de sa fenêtre, y simuler des clics, changer ses fichiers (sa base, sa page) ;
- lire les clés des services (§ 2) et dépenser chez eux sans passer par Axolithe.
Mac : non couvert, une commande y prend encore la clé de session. Rien ne remplace donc de relire une commande.

**La protection, portée telle quelle** (`axolithe-server/src/securite.rs`, même ordre) : `Host` est
`127.0.0.1:<port>` ou `localhost:<port>` (403 « Hôte refusé. » ; la clé, à la première seulement) ; une `Origin` donnée est l'une des deux adresses
(403) ; `Sec-Fetch-Site: cross-site` refusé (403) ; sous `/api/`, sauf `GET /api/bootstrap`, la clé de la page
`Authorization: Bearer <jeton>` (64 hexadécimaux tirés à chaque lancement, comparés en temps constant ; 401 « Accès
refusé. Rechargez la page. ») ; les adresses des médias signées `?key=` = HMAC-SHA256(`media-secret`, `id/partie`)
(`cle_media`, même formule, même fichier de secret, 401 « Accès refusé. »). En-têtes de toute réponse :
`X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, la même `Content-Security-Policy`,
`Cache-Control: no-store` sauf si la route en dit un autre (les médias immuables : `private, max-age=31536000,
immutable`). Limites, reprises de server.mjs : JSON 20 Mo (40 Mo pour `/api/updates/install`), pièce jointe 64 Mo,
vignette 400 Ko, dictée `DICTATION_BYTES`, guide `GUIDE_MOST_BYTES`, référence 64 Mo par image et 512 Mo par vidéo.

## 4. La base

Un fichier, `axolithe.sqlite`, dans le dossier des données. WAL, `synchronous = FULL`, clés étrangères, attente de
5 s. `secure_delete`, et le journal vidé après ce qui s'efface (`effacement::finir`) : les mots effacés quittent
le fichier. Le format est `PRAGMA user_version` ; `axolithe-store/migrations/NNNN.sql`, une par format, chacune dans une
transaction (ratée : la base reste au format d'avant). **Avant toute migration d'une base qui a déjà un format, une
copie entière** (`axolithe.sqlite.format-<n>.sauvegarde`, API de sauvegarde de SQLite), rangée ensuite avec les autres (« Les copies de la
base », plus bas). Une base d'un format plus
récent que le programme est laissée telle quelle (erreur `base-trop-recente`). **Jusqu'à la première version livrée,
`0001.sql` se corrige sur place** (aucune base réelle n'existe) ; ensuite, tout changement est une nouvelle migration.

Le format 1 (`migrations/0001.sql`, commenté table par table) : `reglages` (un objet JSON par clé, un ancien
fichier de réglages = une ligne), `projets` (avec `inbox`), `conversations` (titre, nommée par qui, révision,
corbeille), `messages` (**chaque message dans sa forme JSON exacte**, par rang), `versions_conversation` (partie au
format 17), `journal` (history-journal), `creations` et `sorties` (un
« run » et ses sorties à leur rang, jamais redonné ; numéro de prise, favori, avis, corbeille des prises),
`compteurs_prises` et `prises_effacees`, `references_projet` et `compteurs_references` (un numéro n'est jamais redonné),
`bobines` (leur texte JSON exact, une ligne par copie mise de côté) et `distribution` (un membre par ligne, à son rang),
`vignettes` (version, couleurs), `tours` (§ 7), `reprises`, `depenses_cloud` (le registre des dépenses des créations cloud : une
ligne JSON par création, écrite avant l'envoi, réglée après). Dates : texte ISO 8601 UTC à la milliseconde.

Le format 2 (`migrations/0002.sql`, 20/12/2026) : `projets.workspace`, le dossier que l'agent lit et modifie pour toutes
les conversations du projet (NULL : tout l'ordinateur), repris du réglage `agent` (`workspaces`), qui ne le garde plus.
Le format 3 (`migrations/0003.sql`) : `accords`, ce qui est retenu pour un projet (par « Toujours autoriser » jusqu'au 27/12 : une commande
exacte, écrire hors du Workspace, écrire sur tout l'ordinateur sans Workspace), oublié quand son Workspace change ou
qu'il est retiré ; jamais repris d'un autre dossier. Depuis le 27/12, seul ce qui valait pour l'ancien dossier s'oublie quand il change
(`accords::oublier_du_dossier` : une commande, lire ou écrire dedans, hors de lui, partout) ; un site, une recherche, un autre dossier
nommé restent.

Le format 4 (`migrations/0004.sql`, 21/12/2026) : `arrivees`, la boîte d'arrivée de chaque conversation (ci-dessous,
§ 7) ; jamais reprise d'un autre dossier, vidée avec sa conversation.

Le format 6 (`migrations/0006.sql`, 21/12/2026) : les Autorisations. `accords` prend trois genres de plus (lire hors du
Workspace, lire sur tout l'ordinateur, écrire dans le Workspace), ses lignes gardées ; l'ancien réglage général
`accords` du réglage `agent` devient, une fois, un niveau par fournisseur connu (`niveaux`, § 7, l'agent).

Le format 7 (`migrations/0007.sql`, 21/12/2026) : lire une page du web. `accords` prend le genre `site` (« Toujours
autoriser » un site pour le projet, son hôte gardé dans `commande`), ses lignes gardées.

Le format 8 (`migrations/0008.sql`, 21/12/2026) : chercher sur le web. `accords` prend le genre `recherche` (« Toujours
autoriser les recherches », demandé au niveau « Toujours demander » seulement), ses lignes gardées.

Le format 10 (`migrations/0010.sql`, 22/12/2026) : `traces`, une création lancée à la main (Studio, Bobine) du départ à sa
ligne dans la conversation (`trace` de `POST /api/tools/execute`, `routes/traces.rs`). Le serveur écrit lui-même la ligne,
l'appel et son résultat, réussie ou ratée, page fermée ou Axolithe relancé ; arrêtée par l'utilisateur, rien.

Le format 11 (`migrations/0011.sql`, 22/12/2026) : `file_creations` et `file_pause`, la file des créations de la carte
(`axolithe-store/src/file_creations.rs`, `routes/file.rs`). Une ligne par création : `attend`, `encours`, `echec` ; un film
prend une place. `routes/file/pompe.rs` les fait partir l'une après l'autre. Le départ est écrit AVANT de partir, avec
l'appel sous lequel la prise sera rangée : au lancement, cet appel retrouve la prise faite, sinon la création repart ;
coupée deux fois (`DEPARTS_COUPES`), elle est dite `echec`. Une création du Chat y tient un billet en mémoire
(`routes/file/billets.rs`), son tour l'attend. Jamais de création cloud. Rien ne part tant qu'une réponse du Chat a besoin
de la même carte (`Boucle::une_reponse_avance`) : un message n'attend que la création déjà commencée. Celle dont la
conversation reçoit un message en l'attendant devient une ligne de la file (`routes/file/chat.rs`) ; son résultat prend
dans la conversation la place de `queued`.

Le format 12 (`migrations/0012.sql`, 22/12/2026) : un accord retenu peut se limiter à un dossier hors du Workspace
(`lecture-dossier`, `ecriture-dossier`), son chemin réel gardé à la place de la commande. Ceux d'avant, valables partout,
sont gardés et honorés.
Le format 13 (`migrations/0013.sql`, 24/12/2026) : `programmes`, ceux que l'agent laisse tourner (§ 7) ; la boîte d'arrivée
prend l'origine `programme`, l'avis de leur fin.
Le format 14 (`migrations/0014.sql`, 24/12/2026) : `lectures` et `fichiers_lus`, la même question posée à chaque fichier (§ 7) ; parties
avec leur conversation.
Le format 15 (`migrations/0015.sql`, 25/12/2026) : la mémoire (§ 7). `souvenirs`, une ligne par chose dite ; `rappels`, ce que le
modèle en a lu dans une conversation, tel quel et avec quel message ; `a_retenir`, les messages où il reste à chercher. Rien n'en
est copié dans les messages.

Le format 16 (`migrations/0016.sql`, 25/12/2026) : retrouver une ancienne conversation (`axolithe-store/src/recherche.rs`, § 7). `passages` :
un par échange, au numéro qui ne change jamais ; `passages_mots` : leurs mots, un index FTS5 dont `rowid` est
`(fiche << 20) | echange`, pour compter les conversations d'un mot sans rien lire d'autre. `ecrire_messages` les suit dans sa
transaction ; des déclencheurs en retirent une conversation effacée ou un sous-agent, et `secure-delete` leurs mots du fichier. La
corbeille y reste, écartée à la recherche. `passages_a_faire` : celles d'avant, remplies en fond au lancement
(`routes/recherche.rs`). `indices` : celles dites au modèle avec un message. `accords` accepte `conversations`.
Le format 18 (`migrations/0018.sql`, 26/12/2026) : une bobine n'est à aucun projet. Son identifiant la dit seul ; deux de même
identifiant dans deux projets : la dernière changée le garde, l'autre en reçoit un, dit aussi dans son texte et dans la file
(`bobines/d_avant.rs`). Elle montre des prises de tous les projets, et rien de ce qui arrive à un projet ne la change. Ce qui se
crée depuis elle va dans la conversation et le projet où l'on est au clic, écrits dans la ligne de la file. Une prise d'un autre
projet que celui où l'on est dit son nom : « Prise 12 (Le renard) ». Le modèle la lit sous un numéro d'emprunt, au-dessus de
1 000, rendu avant tout ce que l'utilisateur lit (`axolithe-agent/src/passages/arrangeur/ailleurs.rs`) ; une bobine du seul projet
où l'on est lui est dite comme avant, octet pour octet.

Le format 17 (`migrations/0017.sql`, 26/12/2026) : `versions_conversation` part, un message modifié n'a jamais existé.
`programmes.orphelin` : la réponse qui l'avait lancé est partie pendant qu'il tournait, sa ligne part avec sa fin.

Le format 19 (`migrations/0019.sql`, 27/12/2026) : `dossiers`, hors d'un projet le dossier de chaque conversation
(`axolithe_store::dossiers`). Une table à part : il se choisit avant le premier message, quand la conversation n'a pas de ligne ; celui
d'une conversation jamais enregistrée part au lancement. Celles d'avant gardent toutes le dossier qu'elles partageaient. Dans un
projet, il reste commun (`projets.workspace`). Une conversation qui change de projet laisse le sien ; revenue, elle repart sans dossier.
Choisir un dossier dans l'une oublie les accords de « hors projet » donnés pour un dossier, comme avant : aucun ne vaut dans un autre.

Le format 20 (`migrations/0020.sql`, 28/12/2026) oublie une fois « écrire sur tout l'ordinateur » des conversations sans projet : sans
dossier choisi, seuls leurs travaux s'écrivent sans demander (§ 7).

Un GGUF que le moteur ne lit pas se convertit à côté de l'original (`axolithe-models/src/conversion.rs`,
`routes/conversion.rs`) : `runner/convert.py` dans une commande à part, sur le processeur, écrit sous un nom de travail, relu,
puis nommé. `conversion.json` dit au lancement ce qu'un arrêt a laissé, pour l'effacer.
Un fichier téléchargé dont la source dit `convert` finit par la même conversion (`telechargements/preparation.rs`, lot 407), toujours au processeur et en priorité
basse : une création garde la carte et passe devant. Il arrive sous `<nom>.a-preparer`, un nom qu'aucun modèle ni aucun fichier de l'utilisateur ne porte : lui seul
s'efface, sa version relue et dite venir de lui. Tout est pris d'abord, puis préparé fichier par fichier ; arrêté ou coupé, seule la préparation en cours recommence.
Tout original en 16 ou 32 bits se convertit aussi, connu ou non (Léo, 27/12 : aucune règle par modèle ni par licence) : ses blocs se trouvent par leur forme
et leur répétition. D'un modèle qu'Axolithe ne sait pas faire tourner, la page ne dit que le poids et les couches. Un refus vient toujours du fichier : illisible,
déjà en 8 bits ou moins, sans bloc répété. La page « Lab » passe par `routes/lab.rs` (`/api/lab`) :
fichiers et pourquoi non, prévision (`axolithe_models::lab`, où s'ajoute une autre méthode sans changer les routes), conversion,
« L'utiliser », dossier ouvert, original supprimé. La page ne compte rien : la prévision dit d'un coup toutes les tailles de la glissière
(tient, part en mémoire vive, « il tient déjà », qualité de 0 à 3, version déjà faite) et les couches du fichier (`lab/couches.rs`, trouvées
par leur forme). « Automatique » prend la première carte (port PCI). Ce qu'une création prend à côté de son modèle est dit par sa famille (`memory` :
`works`, `least`), vérifié contre le compte du moteur (`runner/tests/test_family_memory.py`) ; une famille qui ne le dit pas se convertit aussi, et la page dit seulement
le poids final et s'il tient en entier. Le temps annoncé vient de la dernière
conversion réussie (`conversion-vitesse.json`).

Le Lab convertit aussi tout GGUF en 16 ou 32 bits, ou en Q8 quand rien n'y est sous 8 bits (`lab::chat::original`, Léo, 29/12/2026 : certains modèles ne se trouvent qu'ainsi), qui n'est pas d'une famille de création (`axolithe_models::lab::chat`, `routes/lab_chat.rs`) : aucun
nom de modèle ni d'architecture n'y est écrit. `llama-quantize --dry-run` dit les tenseurs et ceux qu'il sait arrondir, les couches sont la suite numérotée la
plus lourde, un refus porte les mots de llama.cpp. Le type de chaque tenseur est choisi chez nous et donné à `llama-quantize` un par un
(`--tensor-type-file`) : ce que la page montre est ce qui est écrit. Le même choix que `--target-size`, comparé dans les essais (12 tailles, 201 tenseurs).
`llama-fit-params` compte la place de chaque contexte, en 8 bits, sur la première carte quand elle n'est pas à une création : sans elle, il compte les calculs du processeur (647 Mio au lieu de 1 256
pour Qwen 4 à 512 K), et l'étude se recompte dès qu'elle est là. `llama-quantize` tourne carte cachée. Aucun des deux n'attend une création. Ce qu'ils disent est
gardé par l'empreinte du fichier (`lab/<empreinte>/etude.json` des données). **Le nom d'une version** (`lab/chat/version.rs`, à côté de l'original) est celui sous lequel elle se publie : `<Modèle>-<RECETTE>-8.8GB-Q4_K_M.gguf`, la recette quand
elle l'a suivie d'un bout à l'autre, son poids tel que Hugging Face l'écrit, et le mélange connu qu'elle vaut, à la fin, où leur site et llama.cpp lisent le genre d'un fichier. Il ne se sait qu'une fois
le fichier entier : la conversion l'écrit sous un nom à elle, puis le pose sous celui que rend son `Convertisseur`. Écrite sans les cartes, elle n'en porte que le poids. **Sa marque, dans l'en-tête, la
reconnaît, jamais son nom** (`origine::Marque` : l'original, la taille, le contexte, la recette et son numéro, et ce que les autres programmes tenaient de la carte : commencée, elle se finit telle que la page l'a
dite, quoi qu'ils fassent ensuite) ; elle est écrite en tête, où « Vos LLM » la lit (`facts.quant`, `facts.base`).
**L'étude d'un modèle de chat** (364, 28/12) apprend ce que coûte chaque type de chaque tenseur, une fois ; tout partage se calcule ensuite en quelques millisecondes.
`axolithe-engines/src/llama/atelier/etude` : une façon d'étudier est un `trait Facon` (`etude/facons/`), une suite de `trait Etape` (`etude/etapes/`) ; celle des cartes d'abord
(`par_les_cartes`), sinon la meilleure de celles qui se font au processeur (`par_l_outil`). En ajouter une ne touche ni au partage, ni à l'écriture, ni aux routes, ni à la page : toutes rendent les mêmes `Notes` (`axolithe-models/src/lab/chat/notes.rs`).
`ParLesCartes`, quand elles ont **la fabrique** (367, 29/12 ; `axolithe-engines/src/python/fabrique.rs`, `runner/factory`, `runner/README.md`) et portent une version du modèle, même légère : elles
l'écrivent (l'original lui-même, quand il y tient), lui font lire nos textes (une seule carte, dès qu'elle porte 4 bits : deux se passent le relais, et une version plus fidèle n'étudie pas mieux ; `etapes/alleger.rs`, `ASSEZ`), jugent sur un échantillon de l'original tous les types que les cartes savent arrondir (`runner/factory/rounding/types.py`, la seule liste), puis bougent chaque matrice et comparent les réponses. Celles des experts bougent par bandes de quatre couches, d'une erreur placée comme l'arrondi la laisse (`runner/factory/shaping.py`) : chacune seule fait moins que le tremblement du modèle. Un modèle plus gros que la machine est ainsi mesuré, pas
estimé. Un original qui est un fichier du moteur et tient sur elles lit lui-même. Elle rend une note par sorte de texte (`notes::fabrique`, lissée entre couches voisines), chacune comptant pour sa part
de tout ce qu'elle perdrait : ajoutées telles quelles, une phrase sue par cœur décidait seule (le partage jugé 20 % moins fidèle). La perte suit l'erreur tant qu'elle est petite ; une matrice qui fait un
dixième d'une perte est mesurée à chacun de ses types (`runner/factory/weighing.py`). Huit versions de SmolLM3 jugées à part sont prévues à moins de 10 % l'une de l'autre, sauf la plus fine (29/12). Ce que l'arrondi fin gagne se mesure sur ce modèle, sur des textes tenus
à part (`Notes::gains`). Ses lignes se suivent (`Pas`), et ce qu'elle signale va au journal.
**Ce qui s'affirme d'une version ne vient pas d'une somme** (29/12, `notes/entieres.rs`, `runner/factory/whole.py`). Ajouté matrice par matrice, ce qu'elle perd partage bien les bits, mais ne dit pas le
plancher d'un modèle qui choisit entre ses experts : l'original de Qwen 4 lu contre lui-même, son attention seulement calculée autrement, s'en écarte déjà de 10 millièmes. Une fois su le prix de chaque
matrice, la fabrique revient donc lire d'un coup les six mélanges connus de l'outil et cinq des nôtres, de la plus légère à la plus fidèle, toutes leurs matrices bougées à la fois, sur les mêmes morceaux.
De là viennent le rang, le nom, les tokens identiques et les tokens sûrs prévus ; la somme ne sert plus qu'à placer une taille entre les deux lues qui l'entourent. (Annoncés avant d'être mesurés à
part, sur Qwen 4 : le Q6_K à 34 millièmes pour 33,1, le Q8_0 à 21 pour 23,5, notre version de 42,1 Go à 54 pour 58,2.) Deux règles à part : une version ne prend le nom d'un mélange qu'à 10 % d'avance, l'erreur de la comparaison comptée morceau par morceau ; elle vaut
celui dont elle est à moins de 10 % en prenant moins à la carte (`equals`, décidé sur `card` : ce que la carte porte, sans la table lue sur le disque). Plus légère que tout ce qui a été lu, elle garde au plus les
tokens sûrs de la dernière lue (« Moins de N »). Sans cette lecture (l'outil du moteur, au processeur), la somme parle seule.
**Une table qui attend sur le disque** (`Tenseur::sur_disque`, la seule que le moteur lise à la demande) ne prend rien à la carte. Elle est sondée à chacun de ses types, à part des autres : elle peut
perdre plus qu'eux tous. Elle prend le type le plus léger qui n'ajoute pas un dixième à ce que perd le reste (`partage.rs`, `A_COTE`), 8 bits au plus, quelle que soit la place du disque : elle dit seulement si la version peut s'écrire (`short`). La table des mots d'un modèle qui a une sortie à lui reste en mémoire vive (`original::Lieu`) : elle monte
avec les autres tant que la carte n'est pas pleine, sans rien lui prendre.
**À quoi sert surtout une partie** (`notes/familles.rs`, `serves`) se dit par familles de sortes, écrites dans la recette : les seules que deux mesures faites sur d'autres textes séparent pareil. Une matrice
seule n'en dit rien, sondée sur si peu de texte ; ses voisines ont lu d'autres morceaux et servent à la même chose. Neuf parties nommées sur dix le sont aussi par une mesure dix fois plus longue (SmolLM3,
29/12) ; les autres servent « un peu à tout ».
**La recette** (`donnees/etude/recette.json`, `notes/recette.rs`) est le seul endroit où vivent ses réglages, avec un nom et un numéro : la part de chaque sorte de texte, la longueur d'un morceau, le nettoyage des
corrélations (d'autant plus fort que peu de tokens ont parlé de beaucoup de colonnes), les familles. Des méthodes connues, réglées ensemble. Rien n'y est propre à un modèle ; une étude et une fiche disent par laquelle elles sont faites, et celle d'une autre est à refaire. Les textes qui la
jugent n'y entrent jamais. Son numéro change avec elle ; il ne se montre pas.
`Sondee`, quand les cartes portent l'original en 16 bits : importance de chaque colonne, chaque tenseur essayé seul à 2 bits (`llama-imatrix --dkl-probe`, douze morceaux), puis ce que chaque
type abîme (`llama-quantize --state-file`). `Legere`, sinon : une version légère, la plus fine qui tienne, lit à sa place, et l'ordre dans lequel le moteur remonte les tenseurs de taille en taille
(128 `--dry-run --target-size`) devient nos prix ; aucune de ses règles n'est recopiée. Ses réponses n'ont pas été comparées : la page garde « estimation », sans nombre.
Les textes lus existaient déjà (règle de Léo : jamais un texte produit par un modèle ou un agent) : `axolithe-models/donnees/etude/textes.txt`, chacun après une ligne qui dit sa sorte, leurs auteurs dans `THIRD_PARTY_NOTICES.md`.
**Écrite, la version apprend** (30/12, `runner/factory/tuning`, `routes/lab_chat/lecon.rs`). L'arrondi rapproche chaque matrice de la sienne, seule ; ce qui reste s'ajoute ensuite de couche en couche. Les échelles de ses blocs, et rien d'autre du fichier,
bougent alors de quelques millièmes pour que ses réponses se rapprochent de celles que l'étude a gardées (`lab/<empreinte>/lecons.npz`). Rien n'y est propre à un modèle : le moteur montre lui-même son calcul, opération par opération,
PyTorch le refait à rebours d'une coupure à l'autre, et une opération inconnue est prise comme le moteur la trouve. Un morceau sur douze ne sert qu'à voir ce qu'elle y gagne, de temps en temps. Puis elle répond, avant et après, aux textes que l'étude n'a pas lus (`comparing`) : rien n'est écrit si elle ne s'est pas rapprochée là aussi. Les réponses sont celles
du modèle qui a lu les textes : l'original quand il tient, sa version légère sinon. Mesuré au juge, aux types de la version d'Unsloth du même poids : Qwen 4 164,2 → 151,2 millièmes (la leur : 156,1). Chaque matrice va à son pas : un bit de plus par poids,
deux fois moins loin ; le même pas pour toutes défaisait celles de 4 et 5 bits.
**C'est un travail à part** (0.7.380) : la version a déjà son nom quand elle commence (`conversion::Suite`), et peut apprendre de nouveau quand on veut (`POST /api/lab/learn`, `Conversions::faire_apprendre`), sans rien étudier ni écrire
d'autre. La fabrique le fait dans une commande neuve (`--learn`), qui part avec toute la mémoire que l'écriture tenait encore : 10 Go le 30/12, et la leçon de Léo avait sauté pour cela. Quand les cartes n'ont pas la place de la version et de ce que
PyTorch prend à côté, une part de ses matrices reste dans son fichier, et les cartes l'y lisent à chaque passage (`tuning/placing.py`) : elle apprend pareil, plus lentement. La place qui manque se compte sur toutes les cartes à la fois, et sous Windows sur
ce qui peut encore être promis (`room.together`). Si elle n'a pas pu, la fiche garde pourquoi (`fiche::Sans`), la page le dit et propose de recommencer. Rien de tout cela ne touche au fichier avant la fin, ni s'il n'y gagne rien.
Elle s'arrête quand elle n'y gagne presque plus rien, ou quand l'utilisateur le veut : ce qui est gardé est la moyenne des échelles par où elle est passée, la meilleure mesurée, aussi bonne à tout moment. Après chaque pas, la fabrique dit où elle en est,
ce qu'elle a gagné et ce qui viendrait (`conversion::Apprentissage`) ; la page en fait une courbe et des minutes (`public/lab/lecon.mjs`, `arret.mjs`), et le pas choisi revient par `POST /api/generation/conversion/learning`
jusqu'à l'entrée du programme (`runner/factory/orders.py`). La fiche garde ce qu'elle y a gagné.
À deux cartes, la fabrique se passe des segments de mémoire extensibles de PyTorch, qui cassent sous Windows au milieu d'une étude (`room.cards`) ; et quand la mémoire a manqué, elle est relancée d'elle-même, deux fois, là où
elle en était (`python/fabrique.rs`, `RELANCES`).
**La fiche d'une version** (`lab/chat/fiche.rs`, `lab/<empreinte>/versions/`) garde tout ce qu'on en sait, pour un programme : de chaque partie, son type, ce qu'il abîme et ce que chaque sorte de texte en
sent ; de l'ensemble, l'écart prévu, et celui du mélange ordinaire de l'outil (Q4_K_M), pesés avec la même étude. Elle part avec la version, ou avec l'original. **Écrite, la version est comptée pour de
vrai** quand l'original tient sur les cartes : il a répondu pendant l'étude à d'autres textes (`donnees/etude/juges.txt`, que l'étude ne lit pas ; `lab/<empreinte>/reponses.npz`), elle y répond à son
tour, avant et après avoir appris (`runner/factory/comparing.py`). La fiche garde ce qui a changé ; la page n'en lit qu'un nombre,
les tokens sûrs gardés sur mille (`safe`). D'un original trop gros pour y répondre, la page garde ce que la lecture directe avait prévu, dit comme prévu. Une version qui ne sait pas répondre est faite quand même.
`routes/lab_etude.rs` la mène, une à la fois et en fond ; les cartes se prennent sous `Genre::Creation` pour les seules étapes qui ouvrent le modèle. Ses fichiers sont dans un `Chantier` : finie, rien
n'en reste ; arrêtée, les gros partent et les petits (importance, essais, jugements) attendent la suivante, qui reprend là (`Etape::faite`). `llama-quantize` note ses jugements quand
on l'interrompt au clavier et n'entend rien d'autre : `Commande::s_interrompt` lui envoie Ctrl+C sous Windows, `SIGTERM` ailleurs. La sonde, coupée au milieu, recommence. Autant de tenseurs jugés à la
fois que la moitié de la mémoire libre en porte, copies et fichier ouvert « en place » compris (`moyens::cadence`) ; au-delà de ce que ses fils lisent ensemble, les pages du fichier sont rendues toutes les
deux secondes (`Commande::lit_en_place`, `Enfant::rendre_les_fichiers`, Windows). Ce que la lecture des textes prend aux cartes se demande une fois à `llama-fit-params` (`Atelier::travail`). Gardés dans `lab/<empreinte>/` : `notes.json` et `importance.imatrix`, que l'écriture de chaque version reprend ; `trouve.lignes`, ce que les cartes ont trouvé, qui ne se cherche qu'une fois ; et `lecons.npz`, ce que l'original a répondu. Ils partent avec l'original. Ce qu'entend chaque matrice pèse des gigaoctets et ne sert qu'à écrire : il reste
pour les versions suivantes de ce modèle, et part au premier manque de place (`Carnet::rendre_la_place`, sauf ce dont une version se sert : `Carnet::tenir`), quand l'utilisateur le reprend (`file.kept`, `POST /api/lab/release`), et au deuxième lancement où
personne n'en a voulu (`Carnet::vieillir`) ; une autre taille le fait alors relire, sans rien toucher d'autre à l'étude (`lab_etude::entendu`, `But::Relire`). Une étude coupée avec Axolithe, ou ratée, garde le sien jusqu'au lancement d'après, et repart de là.
**Les gros fichiers ne bougent pas** (`lab/chat/gros.rs`, `lab/chat/disques.rs`) : ils s'écrivent d'un coup là où il y a la place (les notes du modèle, un dossier `Axolithe-temporaire` à côté de lui, un autre disque fixe), leurs
chemins se notent avant, et c'est la note qui passe du chantier aux notes du modèle (`entendu.json`). Ce qui est sur un disque débranché attend son retour pour s'effacer (`absents.json` ; de même pour les conversions), et la fiche
d'une version aussi. La place d'une relecture se compte avec celle de la version, avant de commencer ; une étude reprise ne demande que le reste. La fabrique, elle, s'arrête avant de remplir un disque (`spared`).
**Qui écrit une version** est un `trait Ecrivain` (`llama/atelier.rs`) : la fabrique, quand les cartes peuvent ce modèle ; sinon l'outil du moteur, au processeur, carte cachée. La fabrique lit l'original,
dossier ou GGUF, et n'écrit que la version : aucun fichier en 16 bits ne passe. Elle prend les cartes comme une étude (`lab_etude/cartes.rs`), et la conversion dit ce qu'elle attend (`why`) et chaque
partie écrite (`parts`).
**L'outil du moteur ne prend jamais la suite d'un échec** (règle du 29/12/2026) : il y passerait des heures, à l'insu de l'utilisateur. Il étudie et écrit seulement ce que les cartes ne *peuvent* pas faire ici (`lab_etude::sans_les_cartes`), et la page dit
pourquoi (codes `LabOutil…` ; dans la prévision, `said` sans `name`) : pas de carte NVIDIA, une carte trop ancienne, la création d'images pas installée, un moteur que la fabrique ne connaît pas ou qui ne se sert pas de CUDA, un modèle qui
ne tient pas sur la carte même réduit, ou dont le moteur impose un type. Quand la place, la mémoire ou autre chose manque, l'étude et la version s'arrêtent, le disent en une phrase (`LabEtude…`, `LabEcriture…` ; la fabrique dit ce qui a
manqué, `short`), et la même demande reprend. Une étude déjà en cours s'attend.
La fabrique déclare le début des structures de llama.cpp qu'elle emploie (`runner/factory/engine.py`) et les vérifie avant de rien ouvrir, réglages par défaut et tenseurs : elles changent d'une version à l'autre (b13465 est la plus ancienne
essayée, le 29/12/2026, au même résultat que b13759). Un moteur refusé est noté (`Carnet::noter_le_refus`) et ne s'essaie plus, jusqu'à ce que lui ou Axolithe se mette à jour ; l'étude de l'outil reste bonne en attendant.
La version s'écrit la dernière, après ce qui lui fait voir les images : coupée, c'est toujours elle qui restait à finir. Axolithe fermé ou tué pendant qu'elle écrit : ce qui est écrit reste (`conversion::commencee`, `started` de la prévision), et la même demande finit le même fichier. Personne ne la refait : elle
s'efface au lancement d'après, ou dès qu'une autre commence. De même quand elle rate. Arrêtée par l'utilisateur, elle ne laisse rien, comme les autres. Entière, elle a son nom tout de suite : le moteur peut tomber pendant qu'elle
apprend ou qu'elle répond, elle reste, et ses tokens ne sont pas comptés.
**Toutes ses cartes ensemble** sont une taille de plus sur la glissière (`Grille::cards`, `prevision/ensemble.rs`) : les couches s'y répartissent par le calcul du lancement (`moe::cartes::repartir`), entières, chacune avec sa part de conversation. Ce qui
s'y dit « tient » s'ouvre entier sur elles, tête comprise (essayé sur de fausses cartes, deux ou trois, de toutes tailles).
Un fichier en 16 bits qui ne fait que passer s'écrit à côté de la version, ou sur un autre disque fixe quand la place manque (`disques::ou_ecrire`, Windows ; ailleurs, le système ne dit pas ses
disques : à côté, ou dans les données). La prévision le dit (`disk.elsewhere`). La tête qui devine les mots (MTP) tient en 4 bits : elle devine aussi bien qu'en 8, et le modèle garde les bits (`Tenseur::devine`) ; un devineur à part, à côté ou choisi, a sa place comptée.
**Ce que la page lit pour chaque taille** (368) est dans `grid[].sizes[]` : `types`, un signe par case de `layers` (son rang dans la liste `types`), `seconds`, `short`, et sa place parmi les mélanges
connus de l'outil (`known`, `rank` ; `CONNUS`, demandés à `llama-quantize --dry-run` et pesés avec notre étude : leur ordre est celui de ce modèle-ci). `bytes` est le poids du fichier, `card` ce que la carte en porte. Une couche qui n'est que la tête
qui devine les mots n'est pas une couche : ni `layers.count` ni ses lignes ne l'ont, ses poids sont dans `rest`. Le nom d'une version et sa bulle viennent d'une seule
règle (`lab/chat/nommer.rs`) : elle ne vaut un mélange que si l'écart prévu est plus petit que le sien d'un dixième. En direct, l'étude et la réduction parlent dix fois par seconde au plus (`axolithe_core::cadence`) : les parties retenues partent ensemble, une étape et la
fin tout de suite.
La page (`public/lab/`, 368, 29/12) montre un modèle comme une ville que l'on traverse : une tour par partie de chaque couche, un étage par bit, sa lumière pour ce que la réponse en dépend. `grid` lui dit
chaque taille à chaque contexte, jusqu'au type de chaque partie : glisser ne redemande rien. Elle ne connaît que ce que dit `modele/modele.mjs` ; une façon de réduire de plus est un fichier à côté de `chat.mjs` et de
`creation.mjs`. L'étude et la réduction se suivent sur le fil, par leurs parties neuves ; une page ouverte au milieu les demande toutes. La carte graphique n'est prise que quand la page se voit, et ne dessine que ce qui
bouge (`scene/`) ; sans elle, les mêmes bits à plat (`plat.mjs`). La visite se fait une fois : « déjà vue » est dans les préférences (`seen`), jamais avec la version. Le nom d'une version vient du serveur, tel quel.
Un morceau d'un modèle qu'Axolithe garde en dossier (TRELLIS) prend le nom et le genre de ce modèle, d'après la place du fichier.
**Un modèle est un ou plusieurs fichiers dont on réunit les en-têtes** (`axolithe_models::reunis`, 27/12) : `de(morceau)`, `dans(dossier)`, `avec(fichiers)`.
Ses fichiers sont ceux de son index, sinon d'une même série numérotée, sinon ceux dont les couches se suivent sans trou ni double. Un morceau absent, coupé,
illisible, un poids en double ou annoncé et absent : nommé, et rien ne se convertit. Deux copies se reconnaissent à leurs formes et à quelques valeurs, jamais à leurs
noms. Son nom ne dépend que de ses propres fichiers, jamais d'un voisin : le début de sa série quand il dit quelque chose, son dossier quand il dit « model ».
Personne d'autre ne réunit : le moteur Python reçoit la liste des morceaux dans l'ordre.
**Un original ne s'efface que devant une version qui vient de lui** (`axolithe_models::origine`, 27/12) : entière, et portant l'empreinte de ses poids
(`converted_print` d'un INT8, `axolithe.original` d'un GGUF, avec la taille et le contexte visés). Un INT8 d'avant est comparé poids par poids. Au moindre doute,
l'original reste, et la raison est dite. Un nom déjà pris par la version d'un autre original donne le suivant (« -2 »).
**Image et vidéo à 4, 6 et 8 bits par couche** (lot 374, 29/12) : `runner.convert --bits` ou `--sonde … --octets …` (`runner/widths.py`, `runner/split.py`), au format W4A8/W6A8
de comfy-kitchen, entrées en 8 bits. Sans sonde mesurée, aucun partage n'est deviné. Un fichier qui a une couche en 4 ou 6 bits n'efface jamais son original.
L'en-tête lu donne à ces couches leur vraie forme, en Python (`headers._spoken`) comme en Rust (`axolithe_models::etroits`).
**Un modèle de chat livré en dossier** (`lab/chat/dossier.rs`, 27/12) se convertit en deux temps : le convertisseur de llama.cpp, copié tel quel dans
`runner/llama_cpp` et lancé par `runner/to_gguf.py`, l'écrit en GGUF 16 bits, puis `llama-quantize` le réduit. Le premier fichier, `<version>.conversion.passage`, part
toujours : fini, raté, arrêté, ou au lancement suivant. Sa place est comptée avant de commencer. Pour prévoir, le convertisseur n'écrit que l'en-tête, suivi d'un trou à
la place des poids (quelques Mo) : le moteur en dit autant que du fichier entier. Ce qui lui fait voir les images s'écrit une fois à côté (`mmproj-<nom>-16bits.gguf`).
Aucun code livré avec un modèle ne s'exécute, sans réglage pour passer outre : les 14 endroits où le convertisseur le permettrait sont essayés avec un piège
(`runner/tests/test_to_gguf.py`). Un refus se dit avant tout calcul.
Un dossier sans la part de son vocabulaire que le convertisseur lit (`tokenizer-compat`) est refusé en la nommant.
Un modèle de langage en safetensors se reconnaît, tous ses morceaux en une ligne, à sa table des tokens (`lab/chat/poids.rs`), par le `vocab_size` du
`config.json` posé à côté, sinon par sa forme (autant de lignes que rien d'autre, larges comme ses couches, sans biais) ; vérifié sur 39 vrais fichiers le 27/12.

Un film du Chat (`film: true` dans `POST /api/tours`) est écrit par le serveur (`routes/film.rs`) : la réponse du passage
de l'arrangeur est lue au fil de l'eau (`arrangeur/au_fil.rs`), un plan écrit en entier est posé dans la bobine
(`axolithe-agent/src/film/plans.rs`) puis annoncé. Le serveur et la page écrivent dans la même bobine : `bobines::changer`
relit et écrit en une transaction, la page enregistre avec la `revision` lue (409 `bobine-changee-depuis`). Une bobine que la
page n'a pas pu garder reste à l'écran (24/12) ; changer de projet ne la quitte pas.

Ce que les transactions remplacent : les écritures en file (`pending`, `historySaves`), les fichiers réécrits en
entier, les copies `.prev`, les fichiers abîmés réparés à la lecture. Une conversation se lit et s'écrit en une
transaction ; la révision protège toujours contre l'onglet qui écrit sur une copie périmée (409 `stale`), et qui ne dit pas la
sienne peut ajouter des messages, jamais en retirer. Seuls ses messages changés s'écrivent (24/12) : une réponse l'enregistre à
chaque pas, et une longue se réécrivait en entier.

**La reprise de l'ancien dossier** : règles dans `axolithe-store/src/reprise/mod.rs` (jamais modifié, médias copiés et
non déplacés ni liés, AVANT la base et hors de sa transaction, place du disque vérifiée, nom temporaire puis
renommage ; puis les fiches en une transaction dans une base neuve ; messages au caractère près, rapport de ce qui est
écarté, numéros des prises gardés, clés vers le coffre). Chaque partie a `medias(ancien, cible, rapport)` et
`reprendre(transaction, ancien, cible, rapport)`. `axolithe reprendre <ancien> --data-dir <données>` la lance.
**Retrouvé après coup** (27/12, `reprise/retrouver.rs`, `/api/ancien`, Paramètres › Application) : qui a dit non à l'installation le reprend
quand il veut, dans la base vivante. Seulement ce qui n'est pas encore ici ; refait, il n'ajoute rien. Rien d'autre que les conversations, leurs créations, leurs références
et les bobines ne vient : ni réglage, ni clé, ni compte, ni Distribution ; la corbeille de l'ancien dossier y reste. « Conversations » devient un projet à part, pour que « la prise 5 » n'y soit jamais celle d'aujourd'hui ; un
projet qui a déjà donné ces numéros ici aussi. Un fichier d'ici n'est jamais remplacé : une ancienne création du même nom en prend un autre, son image d'objet 3D et la fiche du moteur avec elle, pour que l'effacement définitif les trouve ; rien d'autre qui porte son nom ne vient. Raté ou coupé, rien n'en reste (`tmp/ancien`, effacé au
lancement). La recherche et `recall` les trouvent aussitôt ; aucun souvenir ne s'en fabrique : il ne s'en cherche que dans un nouveau message.

**Corbeilles** : une conversation à la corbeille garde ses pièces jointes à leur place (`history/<id>/`) et ses prises ;
seule sa ligne change. Les pièces jointes d'une conversation jamais enregistrée sont effacées 30 jours après leur
dernier fichier. Une prise de la corbeille des prises garde sa ligne de sortie, marquée de son lot (`corbeille_lot`).
Une page qui enregistre encore une conversation à la corbeille l'en sort, comme rendue (`corbeille::enregistrer`), même si sa
copie est périmée et qu'elle doit la relire : ses sous-agents, son projet, sa révision qui continue. Ce qui a attendu 30 jours, bobines comprises, part une fois Axolithe ouvert et toutes les
six heures (`passer_les_corbeilles`), les conversations une à la fois, la base rendue entre deux. Ce qu'elle attendait de la file attend avec elle (`file_creations::toutes`).
Effacée, elle n'est plus nommée dans aucune table (`corbeille/essais.rs` les regarde toutes ; une neuve s'y ajoute).

**Ce qui s'efface pour de bon** (26/12, `effacement.rs`) ne laisse rien. Une transaction marque ce qui est à faire hors de la base
(`pour_de_bon`, `messages_partis`), `finir` le fait une fois écrite, et chaque passage des corbeilles reprend ce que Windows tenait :
- Dans les copies de la base aussi, tout de suite : chacune se déplie, le même code y efface la même chose, et elle se recompresse
  (`copies/effacer.rs`, ci-dessous).
- Une autre conversation qui l'avait retrouvée (`recherche/citations.rs`) garde sa réponse ; le résultat de `recall` ne garde que
  les passages dont le numéro est celui d'une autre, avec une mention en anglais, et son étape dit « conversation effacée ». Sa
  révision monte : une page qui la tient la relit.
- Ses souvenirs partent tous quand l'utilisateur l'efface, et avec eux ceux qui les ont changés depuis, ailleurs : ils redisent ses mots.
  Chacun revient à ce qu'il disait avant elle (`souvenirs/suivre.rs`, `faire_partir`) ; de même un message modifié. Après ses 30 jours,
  ceux qui valent ailleurs restent, sans elle.
- « Modifier » et « Régénérer » effacent de même ce que les messages partis avaient laissé (`conversations/partis.rs`), copies de la
  base exceptées : souvenirs du message, sous-agents, programmes, lectures, versions de maquettes, contenus gardés pour revenir en
  arrière, pièces jointes, résultats entiers, étapes des tours. Un souvenir qu'ils avaient remplacé revient. Restent les créations
  et les fichiers de l'utilisateur. Le journal n'en dit que le nombre.
- La preuve (`effacement/mot_rare.rs`) : un mot posé partout, cherché octet par octet dans tout le dossier des données. Une table ou
  une entrée neuve y porte le mot, ou dit pourquoi elle ne le portera jamais. Dans les copies, compressées dépliées, sur un autre disque et
  arrêté au milieu : `effacement/mot_rare/copies.rs`.

**Les copies de la base** (lot 394, 31/12, `axolithe-store/src/copies/`) : `sauvegardes/axolithe-<qui>-<jour>.sqlite.gz`, la base seule, jamais
une image ni une vidéo. Un seul endroit décide lesquelles restent, celles d'avant une mise à jour et d'avant un format comprises.
- **Une par jour où l'on a travaillé, au premier calme** (rien ne travaille, deux regards de suite ; `routes/copies_des_conversations.rs`), par une
  connexion à part qui tient un instant de la base sans bloquer ce qui écrit. Elle s'arrête dès que quelque chose commence et ne laisse
  rien. Contrôlée (`quick_check`), compressée, relue octet par octet, puis renommée. Ratée, les anciennes restent, et la page le dit.
- **Trois au plus** (`garde.rs`) : la dernière, la plus vieille de la semaine, la plus vieille du mois ; rien après 30 jours, le temps de la
  corbeille, sauf la dernière. Rien ne commence s'il ne reste pas trois fois la base de libre.
- **Un effacement se refait dans chaque copie** au lieu de les jeter : la corbeille s'y vide chaque jour, il n'en resterait jamais que la
  dernière. Un geste (`Geste`) n'est fait que d'identifiants. Tout effacement neuf (`pour_de_bon`) dit le sien, ou `Tout` : la copie part. De même
  quand elle ne s'ouvre pas ou que la place manque. Une copie qui ne porte pas l'identifiant n'est pas récrite. Ce qui reste à faire est dans
  `sauvegardes/copies.json`, copie par copie : un disque absent l'attend, un arrêt le reprend. Celle d'une version à l'essai attend sa confirmation.
- **Revenir** (`retour.rs`) : la copie se prépare serveur ouvert ; au lancement suivant, avant d'ouvrir la base, celle d'aujourd'hui devient une
  copie, puis l'autre prend sa place, deux renommages. Les réglages restent ceux d'aujourd'hui, la file des créations de ce jour-là ne repart pas,
  les pièces jointes des conversations écrites depuis restent avec leur copie.
- **Un autre dossier** (`ailleurs.rs`) : Axolithe n'y touche que ses fichiers. Débranché, la copie se fait ici, se dit une fois, et le rejoint.

## 5. La file de travail

`axolithe_core::file` : une seule pièce sait ce qui tourne et ce qui attend. Un travail (`Genre`) demande des lieux
(`Lieu` : `Carte(n)`, `Processeur`, `Encodage`, `ModeleChat`, `MoteurCreation`, `ChoixFichier`, `Application`), chacun en
partage ou seul. Deux travaux qui se gênent ne tournent pas ensemble ; ceux qui attendent sont servis par rang, puis dans
l'ordre d'arrivée (un travail qui attend n'est jamais doublé par un autre de son rang). `Politique::SiLibre` refuse aussitôt en nommant qui tient la place (les « en cours,
attendez » d'aujourd'hui, avec leur phrase d'origine choisie par la route) ; `Politique::Attendre` prend son tour.

**Le rang et les cases (24/12).** Une demande dit pour qui elle est (`Demande::de_rang`) : `Utilisateur`, ce qu'il attend (d'office) ;
`Agent`, un sous-agent, que la réponse qui l'a lancé dure encore ou non ; `Fond`, ce qui sait se refaire (un fichier lu, un titre, la question de la mémoire).
- Le modèle de chat a des cases numérotées, une par réponse qu'il écrit à la fois, et toute demande qui lui est faite en prend une
  (`tours::cases_du_chat`, `Acces::Parmi`). Celui de cet ordinateur en a `Moteur::places()` ; un modèle distant, autant que sa cadence.
  Dès qu'il y en a deux, une reste au rang `Utilisateur` : s'il n'en tient aucune, personne d'autre ne prend celle où il est passé en
  dernier (la 0 avant cela). Un message a toujours où se mettre, sa conversation ne se relit pas, et en ligne il ne fait pas payer deux
  fois le fichier qu'il aurait interrompu.
- Parmi les cases libres auxquelles son rang a droit, une demande prend celle qu'elle avait si personne n'y est passé (`Demande::de`),
  sinon une qui n'a servi à personne, sinon celle qui a servi il y a le plus longtemps. (Glimmer, 24/12 : sa place prise par une
  conversation neuve, une de 9 500 jetons attendait son premier mot 33,7 s.)
- Rien ne coupe une réponse commencée ; à une case comme à plusieurs, celle qui se libère va d'abord à ce que l'utilisateur attend.
- Le fond ne retient que le fond : dès qu'un autre veut sa place, il reçoit son signal d'arrêt et la rend, et l'autre l'attend même
  en `SiLibre`. Il n'en est pas rendu plus qu'il n'en est attendu.
- La question de la mémoire, chez le modèle de la maison, se tient « à l'écart » (`Demande::a_l_ecart`, 28/12) : elle ne travaille
  pas à côté de ce que l'utilisateur attend de ce modèle, qui l'arrête sans l'attendre, 30 s au plus par message (`veilleur.rs`).
- La suite proposée dans la saisie (`/api/chat/proposition`, lot 372) est un travail de fond à l'écart qui passe avant la mémoire
  (`Genre::Proposition`) : une demande à part, le dernier échange seul, jamais chez un modèle en ligne, ni pendant une réponse ou une
  création. Rien n'en est gardé. À une seule place, seulement si le moteur peut ranger la conversation (`--cache-ram`, deux fois son
  poids) : sans cela, le message suivant relit tout (mesuré, b13712 : 13 047 jetons au lieu de 151).
- `Seul` (une création, un changement de modèle) attend toutes les cases.
- La case va jusqu'au moteur de cet ordinateur (`id_slot`, à deux places et plus) : ce qu'une conversation a déjà lu y est (mesuré
  avec b13689). Rouvert, ses places sont vides : la file l'oublie (`File::vider`), sauf celle de la conversation rendue après une
  création, où l'utilisateur a parlé en dernier (`File::derniere_conversation`, `llama/reprise.rs`).
- **La réserve commune se compte avant chaque départ (26/12, `llama/reserve`).** Les places se partagent une réserve de jetons.
  Pleine, llama.cpp jette une conversation au repos, ou met la demande la plus récente en pause et retient toutes les autres : ce qu'il
  avait lu est relu (le 25/12, une conversation et trois sous-agents : 840 000 jetons relus pour 390 000 utiles). Une demande
  part donc quand ce qu'elle lira et écrira tient (`Moteur::preparer_la_place`, qui rend un `Depart` à garder jusqu'à la fin).
  - Sinon, la conversation au repos depuis le plus longtemps est rangée en mémoire vive, celle de l'utilisateur en dernier : une
    demande d'un jeton à sa place, et le moteur garde ce qui y était (`--cache-ram`). Elle revient seule, à n'importe quelle place.
  - La mémoire vive : ce qui en est libre à l'ouverture, moins 4 Gio ou un huitième, la moitié de toute au plus. Le moteur en a un peu
    plus, de quoi échanger deux conversations. Ce qu'il y garde est mesuré, pas calculé : ses points de reprise pèsent autant que la conversation (Glimmer, 80 000 jetons : 2 080 Mio, dont 944).
  - Elle manque : les agents travaillent moins à la fois. Un sous-agent qui commence attend, avant de prendre une case, qu'elle tienne une
    conversation de plus (`Modeles::accueillir`). N'est effacé que ce que personne ne reprendra : un sous-agent qui a rendu son travail
    (`Modeles::congedier`), une conversation délaissée depuis une heure. Deux exceptions : l'utilisateur n'attend pas, un agent au repos
    s'en va pour lui ; et si rien n'avance depuis dix secondes, la plus ancienne au repos s'en va.
  - Les agents laissent à l'utilisateur de quoi dire son prochain message. Le fond ne range que ce qui dort depuis deux minutes ; une
    petite question (un titre, un souvenir : 8 192 jetons au plus) range qui se repose, et n'efface personne.
  - Une conversation rangée qui revient ne reçoit pas le début commun (`debut.rs`) : le moteur ne la reconnaîtrait plus.
- Ce qui se prépare pour toutes les conversations (`Genre::Debut`, en fond) ne prend qu'une case qui n'a servi à personne, et la laisse
  telle (`Acces::Neuve`) ; qui y serait allé la prend aussitôt, avec ce que le modèle y a déjà lu.

Une place est rendue quand elle est lâchée, ou quand la demande qui attendait est abandonnée. Un travail annulable
reçoit son signal (`Annulation`) ; un travail qui attend quitte la file. Tout travail tient `Application` en
partage : l'arrêt et la mise à jour la prennent seuls. Chaque changement est dit sur le fil (`file`). Les étapes
ajoutent les lieux et les genres dont elles ont besoin.

Les verrous de server.mjs et ce qu'ils deviennent :

| Aujourd'hui | Ce qu'il protège | Demain |
|---|---|---|
| `runtime.active`, `gpuBlocked` | la carte pendant une création (et rendue après) | `Creation` : `Carte(c)` seul + `MoteurCreation` seul, annulable ; la place est gardée jusqu'à la carte rendue |
| `chat.busy`, `activeRequest`, `holdChat` | une réponse à la fois du modèle de chat (et la baguette, un plan, une bobine) | `ReponseChat`, `DemandeChat` : une case de `ModeleChat` (ci-dessus). La cadence d'un modèle distant (21/12, `axolithe_distants::cadence`) : 4 au départ, une de moins par refus 429, une de plus après 20 réponses, entre 1 et 8 ; un 429 redemande la même réponse, trois fois au plus. Pendant une création (21/12) : une création qui décharge le modèle de chat local prend aussi `ModeleChat` (après la réponse en cours, jamais coupée) jusqu'au modèle rendu ; les réponses attendent avant leur passage (`conduite/pause.rs`, étape « Attend · la fin de la création ») et reprennent seules ; un modèle distant ou à part répond |
| `engine.state` loading/stopping, `modelOperation` | un modèle de chat qui change | `ChargementModeleChat` : `ModeleChat` seul |
| `exporting` | un film assemblé par le moteur | `ExportBobine` : `Encodage` seul, annulable. FFmpeg écrit en fond, à la plus basse priorité ; les fichiers des bobines attendent la fin d'une création et s'arrêtent quand une commence (comme `ReelExports`). Au-delà de quatre plans, un film est fait par morceaux versés dans un seul encodeur (`ffmpeg/relais.rs`, 24/12) : la même image à l'octet près, environ 1 Go pour 200 plans au lieu de 4 avec FFmpeg 8.1 et de 19 avec 7.0. Son fichier dit ses couleurs, celles qu'un lecteur devine pour sa hauteur |
| `filmTurn` | un film de prise lu à la fois | `LectureFilm` : `Processeur` seul. **Décidé à l'étape 7 : une lecture n'attend jamais derrière un export.** Elle dure quelques secondes et la piste de la Bobine l'attend pour se dessiner ; un export peut durer des minutes. Aujourd'hui déjà, `filmTurn` et le Python des exports (`cpuEncoder`) tournaient ensemble. D'où deux lieux : `Processeur` (les lectures) et `Encodage` (les exports) |
| `dictation.busy`, `voice.busy` | une dictée, une voix ; la carte pendant une création | `Dictee`, `Voix` : `Lieu::Dictee` ou `Lieu::Voix` seul (une à la fois, en attendant son tour), et `Carte(c)` seul **le temps de se charger sur la carte seulement**, demandé en `SiLibre` (voir plus bas) |
| `pickingFile` | une fenêtre de choix à la fois | `ChoixFichier` : `ChoixFichier` seul |
| `llamaInstalling`, `resources.busy` | une installation, une référence importée, que la relance ne coupe pas | leur genre, `Application` en partage (l'arrêt les attend) |
| `savingSettings`, `saving`, `savingGeneration`, `savingPreferences` | un fichier de réglages écrit par une demande à la fois | transactions ; plus de 409. Reste : changer les réglages du modèle pendant qu'il charge → `ModeleChat` |
| `clearingHistory`, `disablingHistory`, `persistingGallery`, `binTurns`, `historySaves` | l'historique écrit à moitié | transactions (une suppression de projet, une purge : une transaction) ; plus de 409 |
| `applyingUpdate`, `closing`, `relaunching`, `leaving` | rien ne commence pendant un arrêt | `Arret`, `MiseAJour`, `Relance` : `Application` seul, puis `File::fermer` |

Ce que l'étape 4 en a fait (moteurs) : `ChargementModeleChat` est un *changement* de modèle (`/api/config`, la mise en
service d'un build) ; un démarrage (`/api/start`) ne prend pas la file, l'état du moteur refuse un second démarrage
comme avant, et un arrêt ou une création peut le couper. Une réponse en cours se lit dans la file, jamais dans le moteur
(le `busy` de `/api/status` ne vaut que pour un modèle distant). Une création (`Creation`, `Carte(c)` seul) appelle
`Moteurs::ceder_la_carte` (le modèle de chat, la dictée et la voix qui y tournent s'arrêtent, dans les cas d'avant)
puis `reprendre_la_carte` ; la voix refuse de parler tant qu'une création tient la carte.

La dictée et la voix (étape 5, `axolithe-engines::place`) : une dictée ou une réplique prend son tour (`Lieu::Dictee`,
`Lieu::Voix` seuls, en attendant) ; se charger sur la carte demande `Carte(c)` seul en `SiLibre`, jamais en attente :
prise, la dictée tourne au processeur et la voix refuse avec sa phrase. Une création qui arrive pendant un tel chargement
l'attend (seul cas où elle prend sa place en `Attendre`), puis la dictée lui rend sa carte.

**La dictée trouve sa place seule, sans réglage** (Léo, 23/12 ; `axolithe_machine::affectation::dictee`,
`dictee/automatique.rs`, `dictee/ecart.rs`, `routes/cartes/dictee.rs`) : au premier clic, la carte la plus libre si le
modèle y tient avec sa marge (un gibioctet, ou le dixième d'une grande carte), hors celle d'une création et celle où le
modèle de chat s'ouvre ; sinon le processeur, sans un mot. Elle est l'invitée de cette carte : elle en part pour une
création, pour le modèle de chat qui s'ouvre (avant que sa place soit comptée) et quand la marge manque (regardée toutes
les 20 s). **Rien ne la garde au processeur** : chaque premier clic redemande, même quand elle y est prête ; au second, elle
s'écrit là où elle est. Une carte qui l'a refusée est redemandée cinq minutes après, ou dès que sa place libre a changé ; une
carte moins rapide que le processeur (celle d'un petit portable), une heure après. Sans dictée, elle garde sa carte 30
minutes, le processeur 5. nvidia-smi dit la place ; sans lui (AMD, Intel, Mac), `llama-server --list-devices`, et la carte
choisie passe par `LLAMA_ARG_DEVICE` ; cette place-là ne se relit pas pendant qu'elle y est : 5 minutes aussi.

Les mots pendant qu'on parle (`axolithe-engines::dictee::direct`, `POST /api/dictation/live`) ne se montrent que quand la
dictée tourne sur la carte : au processeur, le texte final les attendait. Ils ne passent pas par la file :
un passage ne part que si le moteur est prêt et libre, et il est lâché dès que le texte final, une création ou l'arrêt
demande le moteur (`allure::Priorite`). La page renvoie le son de la fenêtre et la suite reçue : rien n'est gardé ici.
Le texte écrit dans la case reste celui de `/api/dictation/transcribe`, sur tout le son.

Plusieurs cartes (Paramètres › Application › Cartes graphiques ; un ordinateur d'une carte ou sans se comporte comme
avant, à l'octet ; seule la carte d'un modèle de chat dense est lue, pour sa marge) :
- **Chaque création choisit sa carte** (23/12, `axolithe_machine::affectation::creation`, `routes/cartes/creation.rs`) : celle
  choisie à la main ; sinon, pour une image ou un son, une carte que le modèle de chat ouvert n'utilise pas, si elle garde
  au moins un tiers du modèle à côté de la place du calcul ; sinon la plus grande. Le moteur Python n'en voit qu'une : il
  en change en redémarrant (`MoteurPython::prendre_sa_carte`, 1,3 s mesuré), jamais sous un travail. Entre deux
  créations il attend là où une image se ferait : il y va dès que le modèle de chat s'ouvre ou se ferme
  (`suivre_le_chat`), et avant que celui-ci ne revienne d'une vidéo (`laisser_la_place`). Une création que cette carte
  ne tient pas est refaite d'elle-même sur la plus grande (`passer_sur_la_plus_grande`). Le moteur lancé sur la petite
  connaît la plus grande (`AXOLITHE_LARGEST_CARD`) : ce qu'il dit pouvoir faire se compte sur elle.
- **Créer à côté du modèle de chat ouvert** (27/12, `routes/cartes/a_cote.rs`, `runner/beside.py`, `runner/placement.py`), sur
  une carte ou plusieurs : dans la place qu'il laisse sur la sienne, sur une autre, ou lui sorti puis rouvert. Le moteur
  calcule le temps de chaque façon avec ce que cet ordinateur a montré (`engine-speeds.json` : la liaison de chaque carte,
  la vitesse de chaque famille ; `DureesDuChat` : ce que ce modèle met à sortir et à revenir), et la plus courte est prise.
  Aucun seuil. Dès qu'une chose manque (jamais vu, famille qui ne dit pas ce qu'elle demande, moteur qui tarde), c'est
  comme toujours, et cette création-là apprend. Le moteur ne prend jamais plus que la place dite, et refait la comparaison en
  route : la place n'a pas suffi, ou finir serait plus long que tout refaire (`BESIDE_SHORT`) : la même création se refait,
  le modèle sorti. Le journal du serveur dit pourquoi une création se fait comme toujours.
  - Son propre doute (`runner/speeds.py`) : la première création d'un genre sur une carte apprend, la deuxième vérifie ; à côté du
    chat, pas avant. Un gain plus petit que l'erreur déjà faite sur ce genre ne compte pas. Une erreur s'oublie peu à peu, et une
    création abandonnée en route compte pour ce qu'elle a coûté. Celle pendant laquelle le modèle de chat a répondu, non : il l'a
    ralentie, et c'est pour cela qu'il reste ouvert.
- **Jamais la qualité pour la vitesse** (Léo, 27/12) : mêmes poids, même précision, mêmes étapes, mêmes recouvrements,
  quelle que soit la carte et la place. De petits détails peuvent changer d'une carte à l'autre ; un vrai défaut dans
  l'image, et l'idée part.
- **Le modèle de chat reste sur sa carte** pendant une création faite sur une autre (`chat_a_part`), quand il y est
  entier (`Pose::entier`), ou quand sa part en mémoire vive est à lui (`Pose::reserve`) et que ce qui en reste libre suffit
  à la création. Entier : par le compte d'Axolithe, ou, pour un modèle ordinaire seul sur une carte, quand ses fichiers
  (chaque morceau et le projecteur) tiennent dans la mémoire libre de sa carte lue à son lancement, et que son moteur
  le dit : « offloaded N/N layers to GPU » s'il l'écrit encore, sinon le compte fait par ce moteur avant l'ouverture
  (`llama/retenues.rs`). Le Studio qui s'ouvre le laisse alors (`/api/studio/release`), et son redémarrage ne vide
  pas la carte de la génération (`demarrer_le_chat`).
- **Les réponses pendant une création** (21/12) : `POST /api/tours` ne refuse plus (`boucle-generation-gpu` reste à
  `/api/chat`). `Modeles::creation_tient_le_chat` (`cartes::creation_tient_le_chat` : une création d'ici, pas une
  payante, un modèle local, pas à part) : vrai, la réponse attend sa fin au début et avant chaque passage, en le
  disant, puis attend le modèle rendu (`modele_rendu`, comme après sa propre création). La création, elle, prend `ModeleChat` avant de décharger
  le modèle (`place_du_chat`, `axolithe-create`) : la réponse qui s'écrit finit d'abord. Le résultat d'une création de la
  file finie pendant la réponse n'est écrit dans la conversation qu'à la fin de celle-ci ; dans la demande au modèle, il
  remplace déjà « elle attend son tour » (`Creations::resultats_arrives`, `routes/traces/arrives.rs`, 23/12). Un message écrit pendant
  la création de sa propre conversation a sa réponse tout de suite quand le modèle reste ouvert (`Modeles::repond_pendant_une_creation`) :
  son tour la laisse à la file en chemin (`PlaceEnFile::confier` avec son travail, une ligne `encours`), finit, et la `pompe` la suit
  jusqu'à sa fin. Sinon, ou si la file ne la prend pas, il attend dans la boîte ; toujours pour un personnage, un sous-agent et une
  création payante. Une seconde création
  demandée par `/api/tools/execute` reste refusée (`OperationGpuEnCours`) ; par la file ou le Chat, elle attend son tour.
- La mémoire qui manque est dite pour tout modèle (`moteur-memoire-carte`, « choisissez une autre carte » avec
  plusieurs) ; la relance avec plus de modèle sur le processeur reste pour les modèles qu'Axolithe compte.
- **La température, le top P et le top K d'un modèle local** (`Tirage`, `axolithe-models/src/reglages.rs`, 24 et 26/12) : « Automatique »,
  ceux que ses auteurs conseillent, sinon 0,7 / 0,95 / 20 ; ou ceux de l'utilisateur, chacun à part. Ils valent pour ce qu'il écrit dans
  une conversation (réponses, sous-agents, résumé) ; un titre, un prompt du Studio gardent le leur. Ils partent avec chaque demande :
  les changer ne rouvre pas le modèle, et se fait pendant qu'il tourne.
- **Ce qu'« Automatique » vaut** (`profils::automatique`, 26/12) se lit dans la requête même qui partirait. Le tirage des auteurs n'est
  suivi que par un modèle qui écoute sa force de réflexion : son moteur le dit à l'ouverture, et c'est retenu (`moteur-reponses.json`)
  pour le dire fermé ; avant, son gabarit le laisse deviner, sinon rien n'est dit (`null`).
- **Deviner les mots suivants (MTP), en Automatique** (`llama/devine.rs`) : essayé un lancement sur deux, sans lancement
  en plus et seulement quand le modèle reste entier sur ses cartes. Gardé si les réponses de cet ordinateur
  (`moteur-constats.json`) prouvent au moins 5 % de temps gagné, lecture comprise ; dès huit réponses quand il en fait gagner
  20 %. Retiré dès qu'il fait perdre du temps, que le moteur le refuse ou s'arrête. Rien n'en est dit.
- **Les devineurs livrés à part** (`gguf/dflash.rs`, 27/12) : un fichier DFLASH ou une tête MTP, posés à côté du modèle ou
  dans `mtp_dflash` (celui du dossier des modèles choisi et celui d'Axolithe ; ses fichiers, pas ses sous-dossiers ;
  l'installeur et la liste des LLM le font). Reconnus à leur en-tête, jamais à leur nom ; un DFLASH passe avant une tête.
- **Un fichier DFLASH posé à côté d'un modèle** (`gguf/dflash.rs`, 24/12) suit le même réglage, avant la tête MTP ; une tête à
  part suit les mêmes règles que lui. Il est là
  exprès : en Automatique, il sert dès le premier lancement de chaque réglage (25/12), et se retire s'il devine presque
  toujours à côté, ou si le modèle a déjà été plus rapide sans lui. Reconnu à son en-tête (même largeur, couches lues que le
  modèle a), son nom départage. Sa place compte dans le placement ; le modèle n'y perd jamais d'être entier sur la carte. Il
  fait tomber le moteur : ce llama.cpp ne l'essaie plus, à aucun réglage, même sur « Toujours » (c'est alors dit) ; en pleine
  réponse, le modèle se rouvre sans lui et la même réponse se refait (`Modeles::chute`, § 7).
  L'utilisateur peut en choisir un autre, vérifié (`dflash::convient`) ; perdu, celui d'à côté ne le remplace pas en silence. La page
  dit où il en est et ses vitesses avec et sans (`llama/vitesses.rs`) : le réglage du moment, sinon le plus récent, à partir de huit réponses.
  Son interrupteur est allumé sur « Toujours », ou quand « Automatique » s'en sert (`draft.auto`) ; l'éteindre écrit « Jamais »,
  l'allumer « Automatique » s'il s'en sert, « Toujours » sinon. La sortie maximale, les couches et « Toujours » ne s'y règlent plus :
  choisis avant, ils s'y voient et se rendent par « Rétablir ».
- **Supprimer un LLM avec ses fichiers** (`bibliotheque/fichiers.rs`, 26/12) : la page renvoie la liste qu'elle a montrée, et rien
  n'est effacé si elle a changé. Pour de bon, sans corbeille. Restent un fichier qui sert à un autre LLM, un lien et ce qu'il
  désigne (cache de Hugging Face), et tout dossier. Refusé modèle ouvert, sous une réponse ou une création.
- **Un réglage d'un LLM que la page n'envoie pas** garde sa valeur (`/api/settings`), sortie maximale et couches comprises.
- **Automatique suit les choix faits à la main** (`axolithe_machine::cartes::placement` et son jumeau
  `public/graphics-cards.mjs`) : le LLM se place par rapport à la génération en vigueur ; la génération passe d'abord (la plus grande carte qui peut générer).
- Un autre choix pour la génération pendant que son moteur démarre est appliqué une fois le démarrage fini.
- Le relevé des cartes réussi (ou nvidia-smi absent) est gardé pour la session ; raté (pas de réponse à temps), il
  est refait à la demande suivante, au plus une fois toutes les 30 s (`axolithe_machine::direct::Releve`).
- Un modèle d'un autre service (24/12) : `POST /api/remote/choice` avec son `id`, pris avec son service en une seule demande.
  Le service ne répond pas, ou ne le propose pas : le chat garde celui qu'il avait. De même un modèle de cet ordinateur pendant qu'un
  service répond : `POST /api/models/select` avec `chat: true`, les deux ou rien.
- Un modèle distant choisi : le modèle local ne démarre pas avec l'application, et une création ne le fait ni partir
  ni revenir (`ChatDuServeur::local`).

## 6. Le fil d'événements

`GET /api/events` (clé de la page, lu par `fetch` comme `/api/chat`) : un flux `text/event-stream`. D'abord
`event: bonjour` avec `{"lancement": "<uuid>", "dernier": <n>}`, puis chaque événement `id: <numéro>`,
`event: <genre>`, `data: <JSON>`. Les numéros se suivent depuis 1 à chaque lancement ; le fil garde les 1 024
derniers. La page qui revient donne le dernier vu (`Last-Event-ID` ou `?depuis=`) et reçoit ce qu'elle a manqué ;
trop ancien, d'un autre lancement (un `lancement` changé) ou perdu en route : `event: trou`, elle relit tout
(`/api/bootstrap`, les listes) puis suit. Un commentaire `: keepalive` toutes les 15 s. Le flux finit à l'arrêt.

Genres d'aujourd'hui : `etat` (ce que `/api/status` répond, au lancement puis à chaque changement). Chaque étape ajoute les siens (`conversation`, `prise`, `telechargement`, `tour`…), nommés en kebab-case.
`lecture` : une lecture (§ 7), telle que `GET /api/lectures` la dit, trois fois par seconde au plus.
`memoire` : ce qu'une réponse a retenu, quand cela change (`{conversation, rang, etapes}`, `rang` : celui du message de
l'utilisateur), ou la liste des souvenirs à relire (`{liste: true}`).
`programme` : un programme laissé en marche, tel que `GET /api/programmes` le dit, quand il part, change (une fois par
seconde au plus) et finit.
**`/api/status` reste, inchangé, jusqu'à l'étape 6** : la page continue de le demander ; l'étape 6 la fait passer au
fil, puis la route reste pour le lanceur et la fenêtre (étape 8).

## 7. La boucle de l'agent (dessin ; l'étape 6 la code)

Aujourd'hui `sendMessage` (public/chat/saisie/envoyer.mjs) conduit le tour : elle appelle `/api/chat`, lit les `local_tool_request`
(`proposal`, `output`, `outputs`, `resource`, `retry`, `invalid`, `remarks`, `choice`, `mark`, `film`,
`character`), lance les créations, enregistre la conversation. Demain le serveur conduit, la page envoie et montre.

- `POST /api/tours` (la demande : conversation, message, écran, `turnId`) crée un tour et répond aussitôt son id ;
  `POST /api/tours/{id}/arreter` ; `POST /api/tours/{id}/reponse` (« Générer », une réponse à une question, un
  choix) ; `GET /api/tours/{id}`. Tout le reste arrive par le fil (`tour`, `conversation`, `prise`).
- États : `recu` → `contexte` (le texte envoyé, construit comme `includeTools` et `chatPayload`) → `modele` (le flux
  du modèle, relayé) → `outil` (l'appel lu et vérifié) → `effet` (lecture, proposition, création) → `attente`
  (proposition ou question pour l'utilisateur) → … → `fini`, `interrompu` ou `echec`.
- **Enregistré avant chaque effet** : le message de l'assistant avec son appel est écrit (table `messages`) et le
  tour dit l'effet commencé (`tours.en_cours`) avant que l'effet ne parte ; son résultat est écrit avant l'étape
  suivante. Une proposition en attente est gardée dans le tour, avec son jeton d'accord.
- Après un arrêt ou un plantage : au lancement, chaque tour non fini passe `interrompu`. Un effet commencé est
  retrouvé s'il a laissé sa trace (une prise de ce `callId`, comme `#takenBy`) ; sinon son appel reçoit un résultat
  « interrompu ». Une proposition en attente reste proposée ; un accord ou « Continuer ? » en attente se remontre (§ 7,
  l'agent, « La demande après un arrêt »). Une ligne abîmée finit interrompue aussi. Fermer la page ne change rien : le tour continue.
- Une conversation n'a qu'un tour à la fois ; les tours prennent leur place dans la file (`ReponseChat`,
  `Creation`) comme tout travail.
- La boîte d'arrivée (21/12, `axolithe-store/src/arrivees.rs`, `axolithe-boucle/src/conduite/arrivees.rs`) : un message
  envoyé pendant qu'un tour tourne dans sa conversation n'est plus refusé (`boucle-tour-en-cours`, qui ne reste que
  pour « Régénérer ») ; `POST /api/tours` répond `{enAttente: {id, conversationId, message, deposeLe}}`, même pendant
  une création. Il part avant la prochaine réponse du modèle (`Conduite::livrer`, en tête de chaque passage, après
  « Continuer ? ») : écrit à la suite de la conversation, effacé de la boîte dans la même écriture, dit par le fil
  (`livres`). Un tour qui finit (`fini`) avec des messages en attente en lance un nouveau (`relancer`), le dernier
  comme son message ; arrêté, en échec ou après un redémarrage, rien n'est relancé : ils attendent et partent, avant
  lui, avec le message suivant. `GET /api/arrivees?conversation=`, `POST /api/arrivees/{id}/modifier`
  `{conversationId, message}` et `/retirer` `{conversationId}` ; parti : `arrivee-deja-partie` (409). Au lancement,
  un message pris mais jamais écrit redevient en attente ; une réponse qui ne commence pas, ou dont l'écriture échoue,
  l'y remet aussi. Un sous-agent a la sienne, pour vos messages. Celle d'une conversation reçoit aussi ce qu'Axolithe annonce au
  modèle sans le montrer, un avis (`origine` ; `est_un_avis`, `estUnAvis` dans la page) : la fin d'un programme, celle d'une lecture,
  le rapport d'un sous-agent en fond. Les avis passent devant vos messages, les rapports arrivés ensemble dans un seul message. Un avis
  qui rappelle le modèle (`rappelle`) ouvre un tour quand aucune réponse ne le lit : son message porte `suite: true`
  (`axolithe_store::suite`), et la page en fait une réponse à part (`ouvreUnTour`) qu'elle suit d'elle-même. Un message repris dans la
  saisie (« Modifier ») retient ce rappel : l'avis part avec lui.
  Après une création du tour, faite ou ratée (23/12), un message qui attend ouvre la réponse suivante : le tour finit sur
  sa prise (`silence`), et la question vient sous elle. Jamais dans le passage muet, dont les mots sont jetés.
  Ces mots-là ne partent pas à la page et n'entrent pas dans le tour (27/12, `RelaisDuFil::tus`) : il n'a pas vu ce qu'il a créé, et
  l'apprend dans le résultat (« ton texte ne serait pas affiché »). Ceux qui annoncent un appel viennent d'un coup, avec lui.
  Sauf si la demande veut encore des mots ou un fichier (« …puis raconte-moi une histoire », 27/12, `conduite/reste.rs`) : une question
  courte, posée à part de la conversation, le dit (`passages/reste.rs`) ; s'il en reste, il l'apprend une fois,
  et répond comme d'habitude. Rien, ou pas de réponse : muet. Lui demander de se taire ne suffit pas (9B : une à quatre fois sur dix).
  Ce qui devait suivre cette création (« une image, puis sa vidéo ») n'est pas perdu (23/12, `conduite/suite.rs`) : le tour
  coupé note `suiteDue` ; la création finie et le message répondu, un tour sans message demande au modèle si la suite tient
  encore, et la fait. Caché tant qu'il n'appelle rien : il n'en reste rien s'il n'y a pas de suite, ou si l'utilisateur y a
  renoncé. Une réponse arrêtée ou une création ratée l'annule. Un message le devance sans l'attendre (`ceder`) : il quitte
  les tours vivants, et la suite reste due. Conversation écrite ailleurs ou déplacée pendant lui : il recommence,
  cinq essais au plus, puis elle attend la réponse suivante ; effacée, rien ne la fait revenir.
  « Que se passe-t-il si j'envoie, et pourquoi est-ce grisé ? » (24/12) : `public/chat/envoi.mjs` seul le dit, au bouton, à sa bulle,
  à Entrée et à la dictée.
  La page (`public/chat/attente.mjs`, maquette du 22/12) : écrit pendant que le serveur répond dans la conversation
  montrée (texte seul, rien n'y étant proposé), le message part aussitôt et attend au bout du fil, en bulle estompée :
  Modifier le ramène dans la saisie, Retirer l'efface. `livres` : il rejoint la conversation, sous ce 
  qu'Axolithe avait montré et au-dessus de ce qu'il fait ensuite, dans un bloc neuf, comme elle sera relue (23/12,
  `blocsDuTour`, public/tours.mjs). Le bloc d'avant garde son bilan (`suite` : la réponse continue plus bas), dit avec
  `livres` ; le dernier garde le sien (`bloc` du tour), et le `bilan` du tour reste celui du tour entier. Rien n'est
  livré entre une proposition annoncée et les mots qui l'annoncent. Une réponse finie avec des messages en attente : la page suit celle qu'ils lancent
  (`suivreLaSuite`, `followServerTurn`) ; finie avant d'être trouvée, la conversation est redessinée. Une création qui s'y fait
  garde alors ses cadres, qui passent dans la nouvelle réponse (`rejoindre`, public/chat/creations). Contrôle d'interface : `messageEnAttente` (réponse imitée).
- Repartir du dernier message (24/12, `conduite/repartir.rs`) : le serveur seul décide de ce qui reste (`couper` : les notes de remise et
  les avis, le reste part), arrête les agents et les lectures partis, écrit et répond ; la page montre la `conversation` reçue.
  « Régénérer » est un tour (`regenerer`). La réponse d'avant ne quitte la conversation qu'au premier mot, ou au premier outil, de la
  nouvelle (28/12, `conduite/ancienne.rs`, retenue dans la ligne du tour) : jusque-là rien ne s'écrit, les pages la voient coupée
  (`cacher_l_ancienne`), et un échec, un arrêt ou une coupure la laissent telle quelle (`fin.ancienne`, sa révision monte). Une
  réflexion seule n'est pas un mot. Les sous-agents et les lectures de fichiers qu'elle avait lancés
  continuent jusque-là, et s'arrêtent avec elle.
  « Modifier » : `POST /api/tours/modifier` `{conversationId, message, revision, messages}`. Un autre `message` que celui de la page, ou une
  autre révision : rien ne change (`perime`), la page relit. Elle garde ce qui se demande avant (prises, fichiers changés).
- Les sous-agents (21/12, sous-agents-plan.md, option A ; `axolithe-outils/src/sous_agent.rs`,
  `axolithe-boucle/src/conduite/sous_agents.rs`, base au format 5) : l'Agent allumé, la conversation principale reçoit
  l'outil `task` (texte de l'ancien `task` d'OpenCode, genres `explore` et `general`). Un appel lance un tour dans une
  conversation neuve, rattachée (`parent`, `appel`), cachée des listes ; Axolithe attend sa fin (la réponse
  principale reste ouverte, « Arrêter » l'arrête aussi), puis rend `<task id=… state=…><task_result>…` comme résultat.
  `task_id` reprend un sous-agent fini de la même conversation. Le sous-agent : les outils de son genre seulement
  (`explore` : lire, chercher, et une commande seulement si elle ne fait que lire, tout le reste refusé sans rien
  demander), jamais la création ni `task` (une profondeur), le même modèle, la même réflexion, les mêmes accords
  retenus ; le compte des réponses du message est partagé (« Continuer ? »). Un rapport de `task` n'est jamais effacé
  par l'allègement (le relire voudrait tout relancer). Les `task` d'une même réponse sont tous lancés avant que ses
  appels ne se suivent (ils travaillent ensemble, autant que les cases du modèle le permettent ; ce qui reste attendu quand la
  réponse s'arrête en route s'arrête avec elle, `ArretALaFin`). Attendu, les demandes d'accord d'un sous-agent passent par le
  canal de la réponse principale (`DemandeDAccord`) : posées dans sa zone, une à la fois, avec son nom (`qui`),
  répondues comme les autres ; `explore` refuse avant. « Continuer ? » passe par le même canal
  (`DemandeALaConduite`). Un sous-agent arrêté pendant sa question : elle s'efface, la suivante vient. Clé de cache :
  aucune n'est envoyée (Claude : `cache_control`
  sans clé ; les autres, rien), chaque sous-agent a son propre début de conversation. Après un redémarrage, rien
  n'est relancé : sous-agents et réponse principale finissent interrompus, comme tout tour ; l'appel d'un sous-agent
  rend alors son rapport s'il avait fini, sinon « interrompu », à reprendre par `task_id` (`rendre_les_coupes`). L'un
  d'eux attendait votre accord : la réponse principale demande « Continuer ? » avec son nom. Un
  sous-agent écrit en
  route à la conversation principale par `send_message` (texte d'Axolithe) : dit aussitôt sur le fil du tour principal
  (`message-du-sous-agent` : `qui`, `conversation`, `texte`) et rendu avec son rapport (`<task_messages>`). Vous
  écrivez à un sous-agent qui travaille : son message attend dans sa boîte et part avant sa réponse suivante ; à un
  sous-agent fini : refusé (`sous-agent-fini`), la conversation principale le reprend par `task_id`. Écrit pendant ses
  derniers mots, le message lui fait faire une réponse de plus (`Conduite::clore`) : ses rapports sont rendus
  ensemble. Chaque sous-agent
  qui démarre est annoncé sur le fil du tour principal (`sous-agent` : `appel`, `conversation`, `nom`, `genre`) : la
  page dessine son bloc et suit son tour par sa conversation ; `GET /api/sous-agents?conversation=` rend
  `{sousAgents: [{conversationId, appel, tour}]}` pour une page rechargée. La réponse principale arrêtée, l'appel
  de chaque sous-agent lancé reçoit son résultat : son rapport s'il avait fini, sinon « arrêté » (jamais rien).
  La page (maquette du 22/12) : `public/chat/sous-agents.mjs` (une ligne par appel `task` : son signe, son nom, ce
  qu'il fait, suivi par le tour de sa conversation ; dans le fil tant que la réponse avance, puis dans la trace ;
  redessinée à la relecture depuis les résultats et `/api/sous-agents`) et `public/chat/vue-sous-agent.mjs` (sa
  conversation à la place de la principale, sous une barre « le titre / son nom » ; sa saisie dépose dans sa boîte ;
  Échap revient à l'endroit quitté). Essais : `tests/sous-agents.mjs`.
- Parler pendant que des sous-agents travaillent (24/12, `conduite/sous_agents/fond.rs`, la règle à ce seul endroit). Vous écrivez :
  ceux que la réponse attendait passent en fond et n'en reviennent pas. Chaque `task` pas fini rend `state="running"`
  (`sous_agent::en_fond`), votre message part, et ni la fin de cette réponse ni « Interrompre » ne les arrêtent plus. Vous n'écrivez
  rien : rien ne change. `Donnees::fond` le dit dans la ligne du tour et dans sa vue (`fond: {principale, appel, reponse, nom, genre}`).
  - Le rapport est déposé dans l'écriture même de la fin du tour (`Conduite::ecrire`) : une fois, Axolithe coupé à cet instant ou non. Fini
    juste quand vous écrivez, il va à l'appel ou à la boîte, jamais aux deux. Le dernier fini rappelle le modèle une fois pour tous ;
    écrivez avant, et votre réponse lit ceux déjà finis.
  - Un accord et « Continuer ? », il les pose dans son propre tour, à son nom : la page les montre dans la conversation principale,
    même sans réponse en cours, et ils se retrouvent après un arrêt. Celui que la réponse posait pour lui garde son identifiant. Ce que
    vous écrivez alors est pour Axolithe et n'y répond pas.
  - Arrêté par vous (`POST /api/tours/{id}/arreter`), son rapport le dit ; tous arrêtés, le modèle n'est pas rappelé. Axolithe fermé :
    interrompus, dits au message suivant, et rien ne repart seul.
  - Son appel quitte la conversation (Régénérer, Modifier, une autre page) : il s'arrête, sans rapport. À la corbeille, ou son projet
    supprimé : il s'arrête d'abord, et ne retient pas la suppression (`Boucle::repond`) ; une autre conversation au modèle la retient,
    comme avant. « Redémarrer » les arrête une fois la question acceptée ; une mise à jour attend leur fin.
  - Ils ne retiennent ni une création, ni une lecture, ni un message.
  - La page : `public/chat/bande.mjs`, au-dessus de la saisie, une seule sorte de ligne pour deux sources, les agents en fond
    (`sous-agents.mjs`) et les programmes (`programmes.mjs`). `GET /api/tours` dit ceux de toutes les conversations : la page
    rechargée les y retrouve, et la question avant de fermer les nomme. Essais : `axolithe-boucle/tests/agent/fond.rs`,
    `axolithe-server/tests/agents_en_fond.rs`, `tests/agents-en-fond.mjs` ; contrôle d'interface : `agentsEnFond` (vrais tours, faux modèle).
- Les formules d'une réponse (24/12, `public/formules.mjs`, `public/composants/formule.mjs`, `public/chat/texte.mjs`) : `$…$`, `$$…$$`, `\(…\)`
  et `\[…\]` sont retirées du texte avant toute mise en forme, puis dessinées par KaTeX (`public/vendor/katex`, chargé à la première), par
  son arbre et non par `katex.render`, qui pose des attributs « style » que la page refuse. Jamais dans du code ni dans un message de
  l'utilisateur. Une réponse qui s'écrit ne refait que le bloc où elle en est, et ne relit pas ce qui le précède (`markdownAuFil`) ;
  page cachée, elle ne se dessine qu'une fois par seconde.
- Les programmes laissés en marche (24/12, `axolithe_outils::programmes`, `axolithe_store::programmes`, `routes/programmes.rs`).
  `shell` reçoit `background` (la commande part, Axolithe la regarde cinq secondes au plus,
  puis rend son numéro, ses premières lignes et le fichier de sa sortie, que `read` lit) ; une commande qui atteint son délai
  continue au lieu d'être arrêtée, et celle qui annonce un site ouvert ici puis se tait dix secondes n'attend pas ce délai (un petit
  modèle oublie parfois `background`) ; `stop_program` en arrête un par son numéro.
  - Un programme est fini quand sa commande l'est : ce qu'elle avait lancé s'arrête avec elle, comme pour toute commande. Il
    n'est offert que là où le serveur reconnaît ses demandes (`processus::agent::RECONNUES` : Windows ; Linux une fois
    essayé ; pas Mac, où une commande prend encore la clé).
  - Huit à la fois (`PLACES`). Sa sortie : `history/<conversation>/programmes/<numéro>.log`, du texte sans couleurs, 8 Mo au
    plus (les 2 premiers restent, le milieu part, une ligne le dit) ; elle part avec la conversation. Elle est lue à 20 Mo/s
    au plus, et le disque n'en reçoit que quelques Mo par seconde, dix fois moins une fois passé 100 Mo.
  - Sa fin est un avis dans la boîte d'arrivée (`Origine::Programme`), écrit avec sa ligne : le modèle le lit avant sa réponse
    suivante ; la page ne le voit pas, et il ne lance aucune réponse. Rappeler le modèle pour la dire est écrit et éteint
    (`Modeles::repond_a_la_fin_d_un_programme`, `conduite/programmes.rs`). Pas d'avis quand l'appel la dit déjà.
  - Il ne retient ni une fermeture, ni une relance, ni une mise à jour, ni un serveur que sa fenêtre a perdu : il s'arrête
    avec Axolithe. `GET /api/programmes` dit ce qui tourne, à demander avant. Encore `en-cours` dans la base au lancement, il
    était à un Axolithe qui a planté : dit arrêté avant la première demande. Sa conversation à la corbeille l'arrête aussi.
  - La croix, Alt+F4 et la barre des tâches posent la même question, une fois, si un programme tourne ou si un agent travaille en
    fond : la fenêtre demande à la
    page où elle en est (`fenetre/fermeture.rs`, `window.axolitheFermeture`). Au moindre doute ou si l'on insiste, elle se ferme.
    Pareil pour une bobine que le serveur a refusée (disque plein) : la page seule le sait (`window.axolitheAGarder`).
  - Arrêté (par vous, par le modèle, sa conversation supprimée), il a trois secondes pour finir ce qu'il écrit, avec tout ce qu'il a
    lancé : un film arrêté se lit. Puis il est coupé. Windows n'a pas de `SIGTERM` : `axolithe prier <pid>` (`processus::messager`), un
    petit processus dans le Job du programme, entre dans sa console invisible, vérifie que personne d'autre n'y est, et lui
    envoie Ctrl+Pause ; il échoue ou se bloque, l'arrêt est net. Axolithe se ferme : deux secondes, tous ensemble, trois en tout au
    plus. Une commande ordinaire arrêtée l'est toujours net : arrêter une réponse ne doit pas attendre.
  - Un sous-agent n'en a pas (`Boite::sans_programmes`). « Arrêter » une réponse n'arrête pas ceux qu'elle a laissés.
  - Dans la trace, `stop_program` est une étape `arrete` : la commande arrêtée, jamais son numéro. `POST /api/essai/programme`
    (mise au point seulement) lance un vrai programme sans modèle, pour essayer la page.
- La même question à chaque fichier (24/12, `axolithe_outils::chaque_fichier`, `axolithe_agent::chaque_fichier`, `axolithe_store::lectures`,
  `routes/lectures.rs`) : l'outil `ask_each_file`. Une ligne des consignes le dit aussi : sans elle, « search first » l'emporte, et le modèle
  fouille par mots des dizaines de fichiers (choisi 4 fois sur 8 quand il le faut, 15 sur 16 avec elle). Il liste et compte les fichiers (règles de `glob` et de
  `read`), écarte et nomme ce qui ne se lira pas, puis rend la main. Une demande au modèle par fichier, sans outil ni réflexion ni
  conversation. Rien n'y connaît un genre de fichier : tout ce qui est propre à une demande est dans la question du modèle.
  - Une réponse est écrite dans la base dès qu'elle est là ; la vue et le tableau (`history/<conversation>/lectures/<numéro>.csv`) s'en
    refont. Arrêt, plantage ou pause : seuls les fichiers en cours se relisent. Au lancement, tout est en pause : un clic reprend.
  - L'appel qui l'a lancée quitte la conversation (« Régénérer », « Modifier ») : elle s'arrête dans la même écriture, sans avis.
    La réponse refaite recommence une lecture entière.
  - Le tableau que l'utilisateur ouvre est un autre fichier (`<numéro>-tableur.csv`), en français (une `Raison` ne se fait que
    dans ses deux langues) et écrit pour le tableur de son ordinateur : le
    séparateur de liste et la décimale de Windows (`axolithe_machine::tableur`), la marque de l'UTF-8. Celui du modèle ne change jamais.
  - Un fichier trop long pour la fenêtre du modèle : son début seul est lu, et c'est dit (tableau, avis de fin).
  - Elle est de fond (§ 5) et lit autant de fichiers à la fois que la file lui donne de cases. Si le modèle de cet ordinateur n'en a
    qu'une, elle n'avance pas tant qu'une réponse avance (elle prendrait la place entre deux passages, et le moteur relirait la
    conversation).
  - Elle n'ouvre jamais le modèle d'elle-même. Une exception : il tombe sous elle à plusieurs places, ou en devinant les mots suivants
    (`Chute::Allegee`). Il se rouvre sans, comme pour une réponse, et aucun fichier n'est dit refusé. Tombé en n'en lisant qu'un,
    c'est ce fichier, et elle attend.
  - Trois refus de suite (elle se met en pause) se comptent dans l'ordre des fichiers, pas dans celui où ils finissent. Son temps est
    celui où un fichier au moins est lu. Un service qui en reçoit trop (429) a une minute pour se reprendre, moins de fichiers à la fois.
  - Chaque valeur est cherchée dans son fichier (`est_ecrite` : ses chiffres, son jour et son année, ses lettres) ; introuvable, elle est
    marquée, jamais corrigée.
  - Le programme compte (`chaque_fichier/comptes.rs`) : la somme de chaque colonne de nombres, combien de fichiers pour chaque mot des autres,
    et la somme pour chacun. Un modèle additionne mal cinquante montants, et relit tout pour vérifier.
  - Sa fin est un avis qui rappelle le modèle (`Arrivee::rappelle`), même après une autre réponse arrêtée ; arrêtée par l'utilisateur, il
    attend le message suivant. L'historique éteint, elle ne commence pas : rien ne s'écrirait.
  - Un modèle en ligne : une seule demande, qui dit combien de fichiers partent (`Genre::Envoi`), jamais retenue. Un autre service choisi
    en route ne reçoit rien : la lecture attend. Un sous-agent n'a pas cet outil. Essais : `axolithe-server/tests/lectures.rs`.
  - La page (`chat/lectures.mjs`) : un bloc au bout de la réponse, un carré par fichier ; au-delà de huit rangées, un carré en vaut
    plusieurs et montre le plus préoccupant. La réponse à la fin d'une lecture est la sienne (`transcript.mjs`, `ouvreUnTour`).
- Lire un document (24/12, `axolithe-outils/src/document/`) : `read` rend en texte `.docx`, `.xlsx`, `.pptx`, `.odt`, `.ods`
  et `.odp`, reconnus à leur contenu ; `edit` et `write` les refusent, et `write` n'en fait pas un neuf avec du texte (son nom le dit). Aucune macro ni entité n'est ouverte, aucun lien
  suivi. Bornes d'une lecture : 256 Mo décompressés, 64 Mo gardés en plus du texte, 10 Mo de texte, une minute ; ce qu'un
  document fait répéter ou garder se compte (`Lecteur::garder`). D'un Word, les en-têtes et les pieds de page que Word montre
  (`word/bords.rs`) : une ligne `[Header] …` ou `[Footer] …` autour du texte de leur section, un même texte une seule fois
  (`bords.rs`). De LibreOffice de même (`libre/pages.rs`) : ceux des styles de page d'un texte et de chaque feuille d'un
  classeur, ceux que les diapositives d'une présentation affichent. Essais : `axolithe-outils/tests/documents.rs`.
- Lire un PDF (24/12, `axolithe-outils/src/document/pdf.rs`) : reconnu à `%PDF-`, son texte est tiré par `pdf-inspector` dans
  un programme à part, Axolithe relancé (`axolithe lire-pdf <fichier>`, caché), qui répond sur sa sortie : cette bibliothèque
  peut planter ou épuiser la mémoire sur un fichier piégé. Bornes : un quart de la mémoire vive, entre 384 Mio et 1 Gio
  (`processus::borner_ma_memoire`), 60 s, 256 Mio de fichier, 10 Mo de texte, un fil, deux lectures à la fois. Les derniers
  textes (24 Mio) restent en mémoire tant que leur fichier ne change pas ; rien sur le disque. Son Markdown n'est pas pris :
  il mélangeait les lignes d'une facture. La mise en page est la nôtre (`pdf/disposition`), à partir de la place de chaque
  mot : des colonnes alignées par des espaces, et deux colonnes d'article lues l'une après l'autre. Une page numérisée se
  dit, sans être lue. Essais : `axolithe-outils/tests/pdf.rs`.
- Lire une page du web (21/12, recherche-web-plan.md, étape 1) : l'outil `webfetch` (`axolithe-outils/src/web/`, texte
  d'OpenCode) passe par `axolithe_net::toile`, le seul client qui joint un site choisi par le modèle : http(s) sans
  identifiants, jamais cet ordinateur ni la maison (l'adresse écrite, puis les adresses du nom résolu, dans le
  résolveur donné à reqwest, à chaque redirection suivie à la main), sans proxy, 5 Mio, 30 s. La page devient du
  markdown par `dom_query` (déjà dans le programme), sur un fil à elle : le délai et l'arrêt valent aussi pour sa lecture. L'accord (genre `Web`) : « Dans le Workspace » lit seule une
  adresse déjà dans la conversation (`axolithe-boucle/src/vues.rs` : écrite par vous, trouvée sur le web ou dans un de vos
  fichiers) et demande une adresse écrite par le modèle, même répétée ensuite par un outil, confiée à un sous-agent ou
  recomposée de morceaux (une commande, un fichier qu'il a écrit) ;
  un site retenu avant le 27/12 (`accords`, genre `site`, format 7) se lit seul. L'étape « Lit » garde la page lue
  (`axolithe-store/src/web.rs` : adresse, site, titre, début du texte, erreur) ; l'icône du site est gardée par l'outil
  (`tmp/icones`, dit une fois : `routes::web::dossier_des_icones`) et rendue par `GET /api/web/icone/{site}`, jamais demandée au site par la page. La page :
  `public/chat/trace/web.mjs` (les sites d'une recherche et le texte d'une page, dans le puits de leur ligne). Essais :
  `axolithe-net/tests/toile.rs`, `axolithe-outils/tests/web.rs`, `tests/trace-contenu.mjs`, l'étape « pages du web » du
  contrôle d'interface.
- La réflexion d'Axolithe (maquette du 26/12, `public/chat/trace/`) : une seule ligne, toujours la dernière de sa réponse
  (`reflexion.mjs` : son logo vivant et ce qu'il fait ; finie, son temps et `frise.mjs` ; ses tokens par seconde, celle qui se
  fait allumée). `trace.mjs` décide ce qu'elle dit, et pose ses étapes en un seul bloc sous elle quand on l'ouvre, dans l'ordre
  où elles se sont passées : la réponse, au-dessus, ne bouge pas (27/12 ; `etapes.mjs` : ce que chacune dit ; `ligne.mjs` : son
  dessin ; ce qu'elles ouvrent : `contenu.mjs`, `puits.mjs`, `appels.mjs`, `web.mjs`).
  `chat/fil/descente.mjs` : un morceau arrive, elle glisse ; ce qu'elle ouvre dépasse du fil, il défile juste de ce qu'il faut, sans
  qu'elle sorte par le haut. Dès qu'un outil de l'agent s'écrit, son étape se montre et la réflexion finit (`conduite/appel_ecrit.rs`) ; elle
  n'est jamais gardée : seule l'est celle de l'appel qui se fait. Essais : `tests/trace.mjs`, `tests/trace-etapes.mjs`, `tests/trace-contenu.mjs`,
  `tests/descente.mjs`.
  « Essayé », « dernier essai raté », « changé depuis l’essai » (30/12, `trace/essai.mjs`) : d’après les seules étapes, jamais les
  mots du modèle ; une commande y porte `essai` (elle ne fait pas que lire : `true` finie, `"fond"` encore en marche). Une
  maquette essayée (`try`) le porte aussi (`apercu::actions`, `Suite::joue`) : `true` quand chaque geste a changé quelque chose sans
  erreur de script, `"rate"` après une erreur ou une boucle, `"doute"` pour un geste sans effet, introuvable ou pas joué ; la bulle
  dit les gestes (`apercu.gestes`). Dans le doute (sous-agent depuis, maquette montrée sans geste, ancienne conversation), aucune marque.

Ce que l'étape 6 a décidé en le codant (`axolithe-boucle`, `routes/tours.rs`) :
- L'arbre de `conduite/` (24/12) : `registre.rs` (les tours vivants, ce que les routes en demandent), `debut.rs` (ce qui commence un
  tour), `passages.rs` (ce qui le mène), `demandes.rs` (ce que chaque appel du modèle fait faire), `ecriture.rs` et `fin.rs` ;
  `au_lancement.rs` décide une fois ce qu'un tour coupé reprend, un module par cas. « Une réponse est en cours » se demande à
  `vivant::une_reponse_en_cours` ; dans la page, à `answering`.
- `POST /api/tours` reçoit `{conversationId, project, message, copies, screen, lookedBefore, inStudio, thinking,
  instructions, revision, regenerer}` (`regenerer` : « Repartir du dernier message », plus haut) ; `message` est celui que la page faisait (`userContent`), ses images avec leur
  fichier ; `copies` : les copies réduites des images jointes de la conversation, par nom de fichier, faites par la
  page comme avant (`fillCopies`, son canevas) : le modèle lit les mêmes octets qu'avant. `GET /api/tours?conversation=`
  rend le tour qui tourne dans une conversation (une page qui l'ouvre le suit). `POST /api/tours/{id}/reponse`
  `{said}` : la réponse d'un bloc « Compris ».
- Historique éteint (22/12), une conversation n'est écrite nulle part : la page donne ses `messages` avec chaque
  demande, et le dernier tour tient la sienne en mémoire (`Vivant::gardee`), que lisent `GET /api/history/{id}` et un
  message qui attendait dans la boîte.
- Le fil dit `tour` (`{id, conversationId, quoi, …}` : `etat` avec la vue du tour, `morceau` (chaque morceau du modèle,
  tel que `/api/chat` le relayait), `attend-modele`, `texte`, `note`, `suite` (un nouveau bloc de la réponse),
  `redemande`, `fin-de-reponse`, `silence`, `appel`, `film`, `references-retirees`, `etape` (le modèle écrit l'appel d'un outil : la vue
  du tour, sans toucher à ses mots)), `conversation` (`{id, revision,
  title}` après chaque écriture ; `projet` en plus quand elle est renommée, déplacée ou rendue : les autres fenêtres la suivent) et `prise` (un avis posé).
- La conversation est écrite par le serveur seul pendant un tour : la page qui le suit ne l'enregistre pas
  (`serverTurns`). Écrite quand même ailleurs entre-temps (un autre onglet), le tour la récrit à sa révision du moment ;
  effacée pendant ce temps, elle ne revient pas. Un tour finit toujours : sa fin
  impossible à écrire, il finit en échec, sa raison dite sur le fil et dans sa ligne.
- Une page garde la révision qu'elle a lue (22/12), jamais celle d'un événement dont elle n'a pas pris les messages : ce
  qu'une autre fenêtre a écrit est relu à la fin de sa réponse, et ne s'écrase pas.
- `/api/chat` reste : un passage seul (une demande au modèle et ce que son appel demande), pour le juge et l'ancienne
  page ; la page de ce serveur ne s'en sert plus.
- Historique désactivé : le tour garde la conversation en mémoire le temps du tour ; rien n'est écrit, rien n'est
  repris après un arrêt (comme avant : rien n'était gardé).
- `/api/bootstrap` dit `tours: true` : la page prend le chemin des tours (`public/tours.mjs`).

La capacité Agent dans la boucle (20/12/2026 ; réglage `agent` : allumée sauf `{"allume": false}`, écrit quand
l'utilisateur l'éteint, allumée par défaut depuis le 21/12 ; le Workspace est celui du projet, `projets.workspace`, choisi par `POST /api/agent/workspace`) :
- Éteinte, rien ne change : `Modeles::agent` ne donne aucune boîte, ce qui part au modèle est le même au caractère près.
- Allumée (`axolithe-boucle/src/agent.rs`, `conduite/agent.rs`, `axolithe-server/src/routes/tours/outils_d_agent.rs`) : les
  outils d'`axolithe-outils` partent avec ceux de la création, leurs consignes (dossier, système, shell) à la suite du
  message système, `parallel_tool_calls` permis. Des appels d'agent en tête d'une réponse sont faits dans l'ordre (32
  au plus, `messages::APPELS_MAX`) ; ceux de trop, un autre outil après eux et la suite ne sont pas faits : le modèle le
  lit dans une note interne (`agent::pas_faits`). Une création reste seule.
- En ligne aussi (22/12, `axolithe-distants`) : `parallel_tool_calls: true` dans la demande fait demander plusieurs appels
  à chaque service et les fait tous passer, chacun à son rang (`compatible::EtatDesAppels`, `EtatClaude`,
  `EtatResponses`) ; sans lui (la création seule), un seul est demandé et passé. Avant, les autres étaient jetés sans un
  mot : deux `task` d'une réponse ne faisaient partir qu'un sous-agent. Un service peut mettre tous ses appels au même
  indice, ou les donner sans indice ni identifiant. Les résultats d'une réponse repartent à la suite, avant toute image
  lue : Claude l'exige. Essais : `axolithe-boucle/tests/services.rs` (les trois services, par un faux service HTTP).
- Les anciennes conversations (25/12, `anciennes.rs`) : l'outil `recall`, dernier de la liste, dans toute conversation de
  l'utilisateur, l'Agent allumé ou non, quand la mémoire est allumée ; jamais à un sous-agent. La toute première conversation l'a
  aussi (27/12) : venu avec la deuxième, il changeait la liste des outils, et la première relisait tout à son message suivant.
  L'indice, une ligne à la fin du message qui reprend les mots rares d'une ancienne conversation (`recherche/rarete.rs`), cherché
  une fois au départ du message, gardé dans `indices`, posé dans la demande seulement : chaque demande commence par la précédente, à
  l'octet près. En ligne au niveau « Toujours demander », `recall` se demande une fois par réponse et l'indice ne part pas.
  Une conversation ouverte qui ne tient pas dans un résultat se montre autour du passage demandé, avec le nombre de messages qui
  manquent avant et après (`anciennes/ouverte.rs`).
- Les lectures qui se suivent dans une réponse (`read`, `glob`, `grep`, `webfetch`, `websearch`) partent ensemble, 8 à
  la fois (22/12, `conduite/agent.rs`, `lire_ensemble`), comme les sous-agents ; chacune est attendue à son tour, donc
  étapes et résultats restent dans l'ordre des appels. Une écriture, une commande ou le plan attend ce qui le précède et
  se fait seul. Un accord que la règle donne l'est aussitôt ; celui qui vous est demandé l'est au tour de son appel, une
  question à la fois. Arrêtée au milieu, une lecture finie garde son résultat.
- Chaque appel est noté comme l'effet en cours (`Effet::Agent`), la conversation écrite, avant de partir : après un
  arrêt du serveur il n'est jamais refait (sauf s'il attendait encore votre accord : il n'avait rien fait), son appel reçoit « resté sans suite » ; pour une commande ou une écriture, le
  modèle lit que le résultat est inconnu et qu'il vérifie avant de refaire (`transcription::sans_suite`). Son résultat est rendu tel que
  l'outil le donne, erreur exacte comprise ; une image lue part ensuite dans un message à part (`imageLue`), jamais
  gardé, comme une prise lue.
- La taille des résultats suit la fenêtre du modèle choisi (un distant : 32 768). Sans Workspace : tout l'ordinateur,
  depuis le dossier de l'utilisateur ; un Workspace qui n'existe plus n'est jamais remplacé en silence : le message attend (27/12,
  `Conduite::attendre_le_dossier`, `Attente::Accord` de `kind` `dossier`), avant que le modèle ne se charge puis avant chacune de ses
  réponses, jusqu'à un autre dossier, « Réessayer » ou « Répondre sans fichiers » (ce message seulement). Écrire dans un Workspace disparu rend
  l'erreur du système (`Workspace::la`) : il ne se refait pas à côté de celui qu'on a renommé. Un sous-agent ne demande rien. Sous Linux et
  Mac, un disque débranché laisse parfois son point de montage, vide : choisi lui-même, il passe pour un dossier vide, rien ne l'en
  distingue sûrement ; un dossier de ce disque, lui, est introuvable.
- Un fichier changé depuis que la conversation l'a lu ou écrit ne s'écrase pas (`axolithe_outils::empreintes`) : `write` et
  `edit` le refusent, le modèle relit puis refait. Le contenu est comparé, jamais la date, sans les fins de ligne ; chaque
  conversation et chaque sous-agent a ses lectures, en mémoire seulement : Axolithe relancé, rien n'est refusé.
- Les skills (27/12, `axolithe_outils::skills`) : des consignes gardées pour un genre de travail, au format ouvert (agentskills.io : un
  dossier, un `SKILL.md`). Ceux de l'utilisateur dans `<données>/skills`, ceux d'un projet dans `.agents/skills` puis `.claude/skills`
  de son dossier ; du même nom, celui du projet l'emporte. Relus à chaque message.
  - Le modèle en lit les noms et les descriptions, tenus dans 2 % de sa fenêtre, une fois avec un message (`dites`), puis seulement
    quand la liste change ; l'outil `skill` rend le reste. Son résultat ne s'allège jamais. Sans skill, la demande ne change pas d'un
    octet. Un sous-agent `general` les a, dans ses consignes ; `explore`, non.
  - Un skill est une consigne, jamais une permission (`allowed-tools` n'est pas lu). La première fois, la question montre son texte
    entier ; ce qui est accepté est l'empreinte de tout son dossier (`axolithe_store::skills`, réglage `skills`), pas un nom ni un
    projet : un fichier changé se redemande, même pendant la question. À « Tout autoriser », rien ne se demande, et rien n'est retenu.
  - Écrire dans `<données>/skills` se demande comme pour ce qu'Axolithe garde. L'en-tête est lu sans bibliothèque YAML
    (`skills/entete.rs`) : seules `name`, `description` et `disable-model-invocation` servent.
- Les extensions (27/12, `axolithe_outils::extensions`, le client au § 10) : un seul outil, `use_extension`, pour tous les leurs, et la
  liste de leurs noms, dite et tenue comme celle des skills. Donner les vrais outils ferait tout relire à chaque changement.
  - Lire ce que fait une extension se répond d'ici, sans la lancer ni rien demander. Un appel est vérifié d'après le vrai schéma, puis
    demandé aux deux premiers niveaux, avec tous ses arguments, jamais coupés ni repliés à l'écran ; rien n'en est retenu. Ceux d'une même
    réponse qui se suivent font une seule question (`Demande::avec`), et un oui vaut pour ceux-là (`Repondus`), tels qu'ils étaient : le
    premier appel ouvre l'extension, et un outil qu'il trouve changé se remontre. Permis par le niveau, chacun est jugé à son tour.
    « Tout autoriser » ne demande rien, l'envoi et la suppression compris (Léo, 27/12) ; revenu à un autre niveau, ce qui reste se demande.
  - Au deuxième niveau, une lecture acceptée continue jusqu'à la fin de la réponse (Léo, 27/12), tant qu'elle n'apprend rien de neuf à
    l'extension (`vues::extension`). Elle écrit son schéma : une liste, un nombre de plus de trois chiffres, un choix parmi plus de
    cinquante sont du texte. Reste, si elle ment sur « lecture seule » : le choix d'un de ses propres textes, un appel à la fois.
  - Deux extensions n'ont pas un nom qui se confond (`plat`) : ce que l'une rend passerait pour rendu par l'autre.
  - Un résultat de plus de 2 Kio est rangé dans `resultats/` et le dit en tête. Plus court, l'allègement ne l'efface pas : « rappelle
    l'outil » ferait partir un mail deux fois. Coupé en route, son résultat est dit inconnu (`sans_suite`).
  - Le réglage `extensions` (`axolithe_store::extensions`) garde ce qui se lance, ce que l'utilisateur en a accepté (son empreinte) et
    les derniers outils connus : rien ne démarre pour écrire une demande. Ses clés sont au coffre. Elle ne sert qu'allumée et telle
    qu'acceptée, regardé deux fois : en la donnant au modèle, et en l'appelant (`routes::extensions`).
  - À l'écran (`/api/extensions`, `/api/skills`, Paramètres › Axolithe, `public/extensions/`) : l'utilisateur colle le JSON de
    l'extension, lit ce qu'elle lance, l'autorise. « Autoriser » envoie l'empreinte de ce qui est montré : changée ailleurs entre-temps,
    elle reste à relire. Aucune clé ne ressort. Ces routes sont refusées à une commande de l'agent, et dans le doute (`client.rs`).
- Les consignes d'un projet (`axolithe_outils::projet`, 23/12) : l'`AGENTS.md` à la racine de son Workspace (`CLAUDE.md` sans lui,
  32 Kio au plus) suit celles de l'agent, sous-agents compris ; ceux des sous-dossiers sont nommés. Relu à chaque message, en
  consignes système : inchangé, le modèle ne relit rien. Jamais dans le projet par défaut ; aucun accord n'en dépend.
- Le projet par défaut sans Workspace (`axolithe_outils::dossiers`, 22/12) : l'agent part de `<données>/travaux`, un dossier
  par travail, chacun avec un `AGENTS.md`. Ses consignes finissent par la liste de ces dossiers, faite par Axolithe : le modèle
  voit ce qui existe sans chercher. Un dossier laissé sans fiche en reçoit une à la fin du tour (`Boite::finir_le_tour`) ; un
  fichier écrit hors de tout dossier est posé dans le sien, sans rien remplacer (`dossiers::Rangement`). La
  liste lue par une conversation ne change plus : le modèle relirait tout. Un dossier venu ou parti sans elle se dit avec le message
  suivant (`DuTour::depuis`) ; ce qu'elle a fait, renommé ou retiré elle-même, ses messages le disent déjà, sauf après
  « Régénérer » ou « Modifier » : tout ce qui diffère de la liste se redit (`Memoire::repartir`). Pour écrire,
  `travaux` leur tient lieu de dossier (`Workspace::par_travail`, Léo, 28/12) : un chemin qui y tombe, liens suivis, est
  `Lieu::Dedans` ; ailleurs, chaque fichier se demande. Y lire suit la règle d'un projet sans Workspace. Un autre projet, ou un
  Workspace choisi : pas un mot de cela n'est envoyé.
  `GET /api/agent/travaux`, `POST /api/agent/travaux/projet` (en faire un projet : le dossier devient son Workspace, sur place, et les
  conversations sans projet qui y ont écrit le rejoignent, d'après leur journal de changements : `changements::travaux` ; refusé tant que l'une répond).
- Axolithe reste ouvert des jours (25/12) : le résultat d'outil trop long pour le modèle est gardé entier dans
  `history/<conversation>/resultats/`, parti avec elle ; ceux d'avant (`tmp/agent`) partent 30 jours après leur écriture, au passage des corbeilles. Les copies réduites des prises que le
  modèle regarde tiennent en mémoire dans 32 Mo ; au-delà, les plus anciennes se refont d'après leur fichier.
- Revenir en arrière (24/12, `axolithe_outils::changements` et `remettre`, `axolithe_store::changements`, `axolithe_boucle::changements`,
  `conduite/remise.rs`) : ce que `write`, `edit` et `move` changent est annoncé AVANT, avec l'ancien contenu, puis confirmé ; une
  annonce sans suite se lit sur le disque, jamais supposée. Au retour d'une coupure, rien de ce qui est peut-être le seul exemplaire ne s'efface (28/12) :
  une écriture coupée se remet (`Arrivee::coupe`), ce qu'elle avait laissé gardé à son tour ; une copie vers un autre disque dont l'original est parti prend sa place. Toute écriture passe par `octets::ecrire`, donc par là. Gardé dans
  `history/<conversation>/changements/` (`journal.jsonl`, `objets/<sha256>`), parti avec elle : 10 Mo par contenu, 256 Mo en tout,
  les plus anciens d'abord. Ce qui ne se garde pas n'arrête pas le travail : le fichier « ne pourra pas revenir ». Une réponse est
  un tour ; ce qu'écrit un sous-agent compte pour celle qui l'a lancé. Une commande n'est pas suivie,
  seulement notée ; à sa fin, Axolithe regarde ce qu'elle a laissé de ce que la même réponse avait déjà changé (taille et date
  d'abord). Ce qui avait changé avant qu'elle parte n'est pas d'elle ; le reste est noté tel quel, et se remet. Personne ne sait
  pourtant qui écrit pendant qu'elle tourne : un fichier que la réponse a écrit, et où elle laisse d'autres mots que ceux de la
  réponse, est dit `recrit` (28/12). Si remettre fait partir ce texte, la prévision le donne dans `recrits`, et la question le
  nomme avant le clic, même quand le fichier ne revient qu'en partie (`enPartie`, dans `laisses`) ; ce qu'il y a aujourd'hui est
  gardé, « Rétablir » le rend. Les mots : les suites d'octets qui ne sont ni espaces ni ponctuation ASCII, comptées, sans leur ordre
  (`changements/mots.rs`), pour qu'une mise en forme ne dise rien ; avec un octet nul, tout le contenu. Ni un effacement, ni un
  retour au contenu d'avant la réponse, ni un journal d'avant, ni un fichier seulement déplacé ne sont dits récrits.
  Dit récrit, il le reste si la réponse l’écrit encore : elle a pu reprendre les vôtres.
- Remettre défait les changements d'une réponse, le dernier d'abord : un fichier seulement s'il a encore le contenu qu'Axolithe, ou
  une commande d'après, y a laissé, une place seulement si elle est libre, et rien de ce qui en dépend sinon. Ce qui disparaît du disque est gardé d'abord,
  faute de quoi rien n'est fait. Une remise est un changement comme un autre : « Rétablir » la défait. Refusé pendant qu'une réponse
  de la conversation travaille ou attend ; un message envoyé pendant une remise part après elle. Le modèle l'apprend par une note
  interne au bout de la conversation (`changements/note.rs`), gardée quand on régénère.
  Régénérer et Modifier emportent la réponse, et avec elle l'icône qui remettrait ses fichiers : la page demande d'abord qu'en faire
  (`avantDePartir`, public/chat/remettre.mjs). Annulés, ils sont remis avant que rien ne parte ; une ligne du fil le dit, à la place de
  la note.
  `GET …/{reponse}?sens=` prévoit la même remise sans rien toucher : le même code, sur un disque imaginé (`axolithe_outils::couche`).
- `move` (24/12, `axolithe_outils::deplacer`) : une liste de déplacements, un seul accord, jamais d'écrasement (le système le garantit).
  L'accord doit valoir pour chaque endroit de la liste (`Demande::deplacements`) ; c'est le nom qui bouge, donc son dossier qui
  compte, pas ce qu'un lien désigne. La liste est jouée d'abord sur un disque imaginé : la demande dit ce qui ne bougera pas,
  et chaque endroit s'y juge tel que la liste le trouvera (un lien qu'elle vient de déplacer mène ailleurs). « Arrêter » agit pendant la copie d'un disque à
  l'autre (`axolithe_machine::renommer::copier`) : l'original n'a pas bougé.
- Les feuilles de calcul (27/12, lot 311 ; `axolithe_calcul`, `axolithe_outils::feuille`, `axolithe_store::feuilles`, `routes/feuilles.rs`) :
  l'outil `worksheet` n'a qu'un argument, des lignes de texte (`nom [unité] = nombre ou formule | libellé | aide`). Appelé sans lui, il rend
  la façon d'écrire (`modele::GUIDE`) et la feuille du moment : sa description reste courte dans chaque conversation. Rien ne se montre à
  moitié : une ligne fausse rend toutes les fautes d'un coup, les autres attendent. Cinq refus de suite : le modèle répond sans feuille.
  Montrée, elle rend au modèle sa réponse et ses tableaux tels que vous les lisez : sans eux, il en inventait d'autres (31/12, mesuré avec
  Qwen 4 et Ornith). Une réponse qui dit une autre unité que celle de son nombre (`{E} kW`, E en J) est refusée.
- Sa réponse suit vos nombres : `answer if reste < 0: …` ne se dit que quand c'est vrai (la première vraie gagne, puis `answer if broken`,
  puis `answer`), deux `answer:` d'un même envoi font deux phrases, et une colonne s'y cite par une de ses lignes (`{T.a[6]}`, `{B.x[Loyer]}`),
  jamais entière : prise à sa fin d'office, elle faisait dire « à 1500 tr/min » le nombre de 3000. Une feuille où rien n'est calculé ne se
  montre pas.
- Ce que le moteur contrôle sans croire le modèle : chaque résultat est compté deux fois, par deux évaluateurs écrits à part (fractions
  exactes, puis intervalles) ; chaque unité doit tomber juste (un tour n'est pas un radian, `angles`) ; `check` doit prendre un autre chemin que
  la formule, sinon il ne compte pas ; un nombre que la conversation ne contient pas est dit « Non vérifié » (`origine`). Il pardonne la
  forme, jamais le sens (`noms`, `tournures`, `sens/souplesse`, `sens/retouche`) : `h/100` à côté d'un pourcentage s'en va si, et seulement si, les deux
  façons de compter disent toujours la même chose ; de l'argent ou des nombres écrits (`12*48`) prennent l'unité de leur ligne, qui n'est
  alors pas contrôlée. Une grandeur physique sans unité est refusée : elle tomberait mille fois à côté sans rien dire.
- Une courbe suit une fonction (`f(x)`), la colonne d'un tableau, ou un résultat quand une de ses données varie (`curve C(p), p = 1..3`) :
  `sens/variation` déplie alors les formules de la feuille, déjà contrôlées, jusqu'à cette donnée. Ce qui passe par un tableau ou une
  fonction ne se déplie pas, et se refuse : la courbe resterait plate sans prévenir.
- La page ne calcule rien : elle envoie un geste (`POST /api/feuilles/{conversation}/{numero}/changer`, un texte ou des crans) et montre les
  textes rendus. Une version (`history/<conversation>/feuilles/N.json`) garde ses lignes et ses textes : une vieille feuille ne change jamais,
  même si le moteur change. Vos changements d'affilée font une seule version, ouverte jusqu'au message suivant ; ce que vous avez
  changé pendant que le modèle écrit gagne. Le modèle l'apprend avec votre message, une fois (`feuilles::changees`, `corps::FEUILLES`). Les
  numéros et la partie commune avec les maquettes : `axolithe_store::versions`.
- À l'écran : une carte par feuille et par réponse (`public/chat/feuille/carte.mjs`), la feuille ouverte dans la vue des prises
  (`public/prises/feuille*.mjs`), sur une seule grille que `scripts/feuilles-de-calcul.mjs` mesure au pixel. Aucun mot quand tout va bien.
- Les maquettes (23/12, `axolithe_store::apercus`, `routes/apercus.rs`) : une maquette est un fichier HTML. Chaque version montrée est
  gardée dans le dossier de sa conversation (`apercus/`), et part avec elle ; une version gardée ne change jamais et se rend à
  l'octet près. Une version ne garde souvent que ce qui la distingue d'une copie entière du même fichier (`apercus/copies.rs`,
  `N.ecart`) : retirer une version seule passerait par le magasin, d'autres peuvent en partir.
  Une fois montrée, son fichier est suivi : après un outil qui a pu écrire, une commande ou une remise, ce qu'il est devenu est une
  version de plus (`axolithe_boucle::maquettes`, origine `ecrite`), et l'événement `maquettes` du fil dit aux pages de relire. `GET /apercu/{conversation}/{numero}?key=` en ouvre une, dans un cadre seulement, sous sa propre politique
  (`sandbox allow-scripts`, rien du réseau ; `Connection-Allowlist: ()` arrête ce qu'elle laissait passer, 25/12) ; toute autre réponse garde celle d'Axolithe. La copie servie, pas le fichier gardé, porte
  la ligne de chaque balise et le script `sonde.js`.
  Les fichiers qu'elle nomme à côté d'elle (24/12, `apercu::voisins`) sont gardés avec sa version, une fois par contenu, et mis dans la
  page même à l'ouverture (`apercu::integrer`) : la politique ne change pas. Rien n'est lu hors de son dossier, liens suivis ; hors du
  Workspace, seulement ce que la conversation connaît, ou après l'accord de lire ce dossier. Une autre de ses pages s'ouvre par
  `&page=`, à la demande de la page d'Axolithe ; revenir remet aussi les voisins.
  `POST /api/apercus/{conversation}/{numero}/revenir` remet le fichier
  d'origine comme cette version ; ce qui y était, changé hors d'Axolithe, devient d'abord une version. Le
  modèle l'apprend par une note, comme après une remise, et peut retoucher sans relire (`Empreintes::redevenu`). La maquette ouverte
  devant l'utilisateur est dite avec son message (`screen.maquette`, `formulation::maquette_a_l_ecran`), avec sa version.
- Maquette ou photo (27/12) : à côté des outils de création, les consignes disent qu'une maquette est une page HTML du travail d'agent
  (`consignes::systeme`), et MOSS Image ne se dit plus fait pour une « mise en page » : un petit modèle y voyait celle d'un site.
- L'outil `preview` (`axolithe_outils::apercu`, ajouté par le serveur, offert avec les autres outils d'agent) garde une version, puis rend ce qui n'y va pas, avec la ligne du fichier. Le serveur n'a pas de navigateur : il le demande
  par le fil (`Genre::Apercu`), une page ouverte prend la demande une seule fois, ouvre la maquette dans un cadre invisible
  (`public/chat/apercu/dessin.mjs`) et rend le relevé et l'image (`apercus/dessins.rs`, 15 s au plus, 35 avec des gestes). Sans page, elle est montrée
  sans être vérifiée, et le modèle le lit. Il n'en reçoit l'image qu'avec `look`. Le relevé vient d'une page où tourne le script de la
  maquette : seuls les champs attendus sont lus, chaque texte tenu sur une ligne et coupé ; rien n'y accorde quoi que ce soit.
- La page écrite et pas montrée (27/12, `conduite::montrer`) : un petit modèle s'arrête souvent là (14 fois sur 24 avec un 9B). À la fin
  de la réponse, Axolithe montre la dernière page qu'elle a changée, une seule, par le même chemin que `preview` ; l'étape n'a pas
  d'appel, et le modèle n'en lit rien. Seulement si elle s'ouvre telle quelle (`apercu::seule`) : rien ne la construit (un manifeste
  à côté ou au-dessus), rien ne la sert (un script ou une feuille de style absents, ou à la racine d'un site ; un autre fichier de la
  réponse qu'elle ne nomme pas), elle ne mène à aucune autre page et aucune ne mène à elle.
- Le modèle essaie sa maquette avec `try` (26/12, `apercu::actions`) : dix gestes en mots simples, joués dans ce même cadre invisible, jamais
  dans la maquette regardée. `apercus/actions/` n'est ajouté à `sonde.js` que là (`&actions=1`) : il imite les événements d'une personne sans
  prendre le curseur, et tient le temps de la page, dont les minuteries se taisent pendant un geste (une horloge n'est pas une réponse).
- Retoucher à la main (30/12, `apercu::a_la_main`, `routes/apercus/retoucher.rs`, `public/prises/maquette-retouche.mjs`) : la maquette se
  rouvre avec `&retouche=1`, chaque balise et chaque règle de style y portant sa place dans son fichier, et `apercus/retouche/` ajouté à
  `sonde.js` : elle ne réagit plus, un texte s'écrit sur place, une couleur va à la règle qui la donne (constaté en la changeant). La page
  envoie la liste entière des retouches de la séance, comptée depuis la version ouverte ; le serveur l'applique aux fichiers de cette version
  (un texte de script, s'il n'est qu'une fois et entre guillemets), refuse pendant une réponse ou si le disque n'est ni comme elle ni comme la
  séance, et garde une version `retouchee`, une seule par séance, qui ne part pas avec une réponse. Close, une note le dit à l'agent ; son
  `edit` relit le fichier, qu'on ne lui note pas comme connu. La maquette n'a jamais le port par lequel la page la commande.
- Des notes sur une maquette (30/12, `apercus/notes.rs`, `routes/apercus/annoter.rs`, `public/prises/maquette-notes.mjs`) : un module à
  part de la retouche, qui n'en sait rien ; le même port (`routes/apercus/port.js`) sert aux deux, et `apercus/notes/notes.js` ne fait
  que dire où sont les éléments (`&notes=1` à la copie d'une version annotée). Une note vit avec la version (`N.notes`), jamais dans le
  fichier : l'endroit est le rang de sa balise, qu'une retouche ne change pas, et ses notes suivent la version qu'une retouche laisse.
  La retouche close, elles attendent dans la saisie (`public/chat/saisie/notes.mjs`) ; parties avec un message (champ `notes`,
  `axolithe_store::annotations`), le modèle les lit après les mots de l'utilisateur, à chaque demande, jamais comme une consigne.
- À l'écran, le fil n'a que l'image fixe de la dernière version, un bloc par fichier et par réponse (`public/chat/apercu/bloc.mjs`). La
  maquette vivante s'ouvre dans la vue des prises (`public/prises/maquette.mjs`), une seule à la fois : ce n'est pas une prise, elle
  n'entre ni dans les Archives ni dans ce que le modèle sait de la vue, et se ferme avec sa conversation. Une nouvelle version arrive, ou
  le fichier en redevient une autre : la vue suit si l'on regardait la plus récente, ou celle du fichier ; sinon elle reste où elle est
  (`public/prises/maquette-suite.mjs`). La taille choisie, la place, ce qui est écrit (jamais un mot de passe) et le code ouvert passent
  d'une version à l'autre (`maquette-reprise.mjs`) ; la maquette dit sa place, et la relit dans le nom de son cadre, sans que la page
  d'Axolithe la lise. `GET …/{numero}/code` rend le
  fichier gardé, `POST …/{numero}/dossier` ouvre le dossier que la version a noté, jamais un chemin donné par la page.
- Un formulaire de maquette (24/12) : l'enfermement n'a pas `allow-forms`, et le navigateur arrête l'envoi sans prévenir la page.
  `sonde.js` fait le reste : champ réclamé, événement `submit`, fenêtre `method="dialog"` fermée. Rien ne sort. Avec `allow-forms`, une
  maquette qui boucle après un clic sur « Envoyer » tournait encore neuf secondes après sa fermeture (mesuré, Brave et Edge 159).
- Une maquette qui tourne sans fin (`public/chat/apercu/cadre.mjs`) : le navigateur fait tourner toutes les maquettes ensemble, à part
  de la page. Muette cinq secondes, elle est fermée et notée : elle ne se rouvre pas seule. Un cadre vide (`/apercu/vide`) ouvert puis
  fermé fait lâcher au navigateur celle qui boucle ; attendre sans lui ne suffit pas (mesuré avec Chromium 159). Il ne la lâche pas,
  dix secondes et plus, si une maquette a ajouté une page à l'historique (un lien `#ancre`, `pushState`) : `sonde.js` les remplace.
- Ce que les outils demandent (`axolithe_outils::accord`) : une lecture (`read`, `glob`, `grep`) hors du Workspace ou
  sans Workspace (`Genre::Lecture`) ; toute écriture, dans le Workspace compris ; toute commande. L'outil ne décide
  jamais : la conduite applique la règle. Lire dans le Workspace ne se demande jamais. Un serveur du réseau
  (`Lieu::Reseau`, `\\serveur\partage`) n'est pas joint avant l'accord : le suivre enverrait déjà son nom, écrit par le modèle.
  `edit` sur un fichier du dehors que la conversation n'a pas lu se demande avant de l'ouvrir : dire si un texte s'y trouve, c'est
  déjà le lire.
- Où mène un chemin et ce que cela demande : une seule pièce (`axolithe_outils::workspace`, `situer`), que chaque outil emploie par
  `Contexte::obtenir_a`. Accordé, le chemin est regardé de nouveau juste avant le geste : un dossier devenu un lien pendant que la
  question était à l'écran se redemande, là où il mène. Dans une liste de `move`, ce déplacement-là seul ne se fait pas.
- Un projet dont une conversation attend l'utilisateur ne se supprime pas (`Boucle::pas_fini_dans`), comme elle ne se déplace pas :
  la commande acceptée ensuite partirait dans le dossier du projet d'avant.
- Écrire là où un autre programme lance de lui-même ce qu'il trouve (`axolithe_outils::lances`, `Lieu::SeLance` : `.git`,
  `.husky`, `.vscode`, `.idea`, les fichiers de démarrage du terminal et de la session, les dossiers de ses commandes), ou dans le
  programme d'Axolithe et ses moteurs (`Dossiers::lances`), ou dans ce qu'il garde (`Dossiers::gardees` : tout `ENTREES_DES_DONNEES`,
  vos conversations et les copies de la base comprises, sauf vos créations et vos workflows ; `travaux` reste libre), se demande, dans le Workspace compris,
  quel que soit le dossier déjà accordé. La liste ne tient que ce qu'un
  travail ordinaire ne touche presque jamais ; les commandes git gardent la règle des commandes.
- Une commande qui ne fait que lire (`commande::ne_fait_que_lire`, 22/12) : la ligne est lue comme l'interprète la
  lira (`lecture/jetons`), chaque mot remplacé par tout ce qu'il peut devenir (`mots`, `boucles`), puis jugé (`options`) ; le
  dossier compte aussi : un fichier nommé comme une option, un dépôt git dont la configuration lance un programme
  (`dossiers`, `depot`). Au moindre doute, elle se demande. Lancée ailleurs que dans le dossier du projet, la demande
  dit ce dossier.
- Ce qu'une telle commande lit (`lecture/dehors`, 28/12) : elle reste « dedans » tant qu'aucun de ses mots ni de ses
  `cd` ne mène, liens et motifs de noms suivis, à quelque chose qui existe ailleurs que dans le Workspace et ce qui est
  à la conversation, et que tout se devine. Le texte cherché par `grep` et le texte écrit par `echo` ne sont pas des
  chemins ; sous Git Bash, `/x` compte quand sa racine ou celle du disque a un `x`. Un dépôt git se lit entier, même
  quand le Workspace n'en est qu'une partie : c'est le même projet. Sans Workspace, le dossier de départ (les travaux)
  n'est pas à la conversation : une commande qui le parcourt sans le nommer (`ls`, `grep -r`, `git`) se demande.
  Pas suivi : un parcours qui suit lui-même les liens qu'il rencontre (`grep -R`, `find -L`).
- Ce qui est à la conversation (`Workspace::a_soi`, `workspace/siens`) se relit sans rien demander, à tous les niveaux,
  et ne s'écrit pas pour autant : la sortie entière d'une commande coupée, les journaux de ses programmes, les tableaux
  de ses lectures, et, sans Workspace, ce qu'elle a créé dans les travaux, où qu'elle l'ait rangé depuis : son journal
  des changements rejoué dans l'ordre (`changements/siens`). Modifier un fichier déjà là ne le lui donne pas.
- L'accord suit une règle pure (`axolithe-boucle/src/accords.rs`) : le niveau du fournisseur qui répond, puis ce qui
  est retenu pour le projet (`axolithe_store::accords`). Le fournisseur (`accords::Fournisseur`, dans `VueDuModele`) est
  le compte par lequel la demande part : `local` (vos LLM locaux), `chatgpt`, `claude`, `openrouter` (même quand il
  sert le modèle d'un autre), ou `service:hôte[:port]` pour un autre service (`Connexion::autorisation`) ; « proche »
  sur cette machine ou la maison. Son niveau (`niveaux` du réglage `agent`, écrit seulement quand l'utilisateur le
  règle, gardé quand le compte se déconnecte) : « Toujours demander » (lire dans le Workspace seul est libre),
  « Dans le Workspace » (lire, écrire et une commande qui ne fait que lire y sont libres ; lire ailleurs, sur cet
  ordinateur ou un serveur que vous avez nommé, ne l'est que pour un modèle proche : en ligne, cela se demande une fois
  par projet, pour les outils comme pour ces commandes, sans rien ouvrir d'autre),
  « Tout autoriser » (rien ne se demande) ; par défaut, Dans le Workspace si proche, sinon Toujours demander. Un
  sous-agent prend le niveau du fournisseur de la conversation principale, où sa demande est décidée. Chaque question
  dit sa raison (`dehors`, `sans-workspace`, `commande`, `niveau`, `adresse`, `se-lance`, `d-axolithe`). Trois réponses, jamais plus (Léo, 27/12) :
  Autoriser, Refuser, « Ne plus rien demander », qui dit d'abord ce qui change puis met ce fournisseur (`fournisseur` de la demande) à
  « Tout autoriser » ; « Redemander », dans le fil et dans la puce, lui rend le niveau d'avant (`niveauxAvant` du réglage `agent`).
  « Toujours autoriser » ne se propose plus : ce qui a été retenu ainsi (`accords`) vaut encore et se retire dans le panneau de la puce.
  Sans Workspace, lire ou écrire se demande une fois par projet, et « Autoriser » le retient ; sauf écrire dans les conversations
  sans projet : hors de `travaux`, chaque fichier se demande, et « tout l’ordinateur » ne leur est pas proposé. Rien de ce
  que le modèle écrit ou qu'un outil lit ne peut accorder : seule la réponse de l'utilisateur
  retient un accord. Le format 6 de la base (`migrations/0006.sql`) a repris l'ancien réglage général une fois :
  « tout » à tous les fournisseurs connus en « Tout autoriser », « rien » en « Toujours demander ».
- La demande en direct (`conduite/agent.rs`) : l'outil demande par `Contexte::obtenir`, la conduite reçoit la demande
  pendant que l'appel attend (un canal, l'appel et la demande dans un même `select!`), applique la règle, puis met le
  tour en `Attente::Accord` (`kind: accord`, un identifiant par demande ; l'effet `Agent` toujours noté) et lit
  `Reponse::Accord` sur `reponses` (`POST /api/tours/{id}/reponse`, `{accord: {id, choix: allow | deny | retry}}`).
  Le dossier du projet ou un niveau changé pendant qu'il travaille (27/12, `conduite/dossier.rs`, `Boucle::revoir`) vaut dès son geste
  suivant, sous-agents compris : ses outils et ses consignes sont repris, tels qu'un message neuf les recevrait (le modèle relit la
  conversation une fois, là plutôt qu'au message suivant). Une question à l'écran est jugée de nouveau, sans que la page le demande :
  dans un autre dossier, son appel se refait depuis le début ; à « Tout autoriser », elle s'en va.
  Une réponse à une autre demande est refusée (409). L'étape en cours devient « attend » (la commande, ou le
  fichier), puis reprend. Arrêté : rien n'est lancé.
- La demande après un arrêt (24/12, `conduite/reprise.rs`) : au lancement, la même question se remontre, sans limite de
  durée ; rien n'est écrit, lancé ni demandé au modèle avant le clic. La ligne du tour garde pour cela la réponse en cours
  (`EnCours`, dans `Attente::Accord` ; jamais dite à la page ni au modèle). Au clic, l'appel se refait depuis le début et
  sa demande est jugée de nouveau : l'accord ne vaut que si elle est exactement celle qui était montrée (chemin réel,
  Workspace, projet, texte à écrire) ; sinon elle est reposée, même si les réglages la permettent, sauf à « Tout
  autoriser ». Refuser n'appelle pas l'outil. Un fichier lu puis changé entre-temps n'est pas écrasé (les empreintes sont rendues). Ce qui était parti (un
  sous-agent, une page) n'est jamais refait ; les autres appels de la réponse suivent, dans l'ordre. Au moindre manque
  (une version d'avant, une ligne abîmée, l'historique éteint), le tour finit interrompu.
- Les deux capacités (réglage `agent` : `allume`, `creation`, au moins une à vrai ; `POST /api/agent/settings`) :
  toujours actives par défaut, sans interrupteur ; l'option cachée de Léo (un clic droit sur la carte Création ou
  Agent des Autorisations) en désactive une, sa carte grisée. La Création éteinte, aucun outil de création n'est offert
  au chat (`catalogue_du_chat`, `offertes`) ; le Studio reste.
- Les Autorisations dans Paramètres › Axolithe (`public/autorisations.mjs`, maquette du 21/12) : deux cartes-onglets
  (Création, Agent) et une pastille par fournisseur connecté, dans l'ordre de l'onglet Cloud, puis les serveurs de cet
  ordinateur ; la clé de chaque fournisseur vient du serveur (`fournisseur`, `proche` de chaque connexion dans
  `GET /api/remote`), jamais recalculée par la page. Le bloc suit les comptes en direct (`remote-llm-ui.mjs`,
  `cloud-settings.mjs`). Ses vidéos (CSS) ne tournent que l'onglet Axolithe montré, celle de la carte choisie
  seulement, aucune quand moins d'animations est demandé. Trop de fournisseurs pour la fenêtre : la zone des pastilles
  défile dans son bloc, par lignes entières, « Vos LLM » déjà à son minimum ; la page jamais.
  Ses coins suivent `--autorisations-arrondi` (0 : le rayon de toute la page), une exception à « un seul rayon ».
- Les créations qu'Axolithe lance (les Autorisations, onglet Création) : un niveau par fournisseur,
  `niveauxCreation.local` de la génération, `demander` (le défaut) ou `tout-autoriser`. Le serveur décide
  (`demande_de_creation`, `part_seule`). « Tout autoriser » : image, vidéo, son, objet 3D partent seuls. L'ancien choix ne
  valait pas pour une vidéo nouvelle ni un son : il devient « demander » (`axolithe_create::reglages::verifier`), et
  `autoAllow`, `autoAllowVideos` n'en sont plus que la copie, pour la page. Réglé par `POST /api/auto-launch`
  (`{fournisseur, niveau}`), « Toujours autoriser » d'une proposition, « Lancer directement » du bloc Compris ; `POST /api/settings`
  ne l'envoie plus et garde ce qui est gardé. La fenêtre « Autoriser la génération ? » ne lance seule une vidéo après
  30 s qu'en « Tout autoriser ». Une création cloud demande toujours, avec son prix.
- La page (`public/chat/demandes/`, `public/workspace.mjs`, `tours.mjs`) : une seule file (`file.mjs`), une demande à la fois. Ce 
  qu'Axolithe veut faire (une autorisation, une création) s'ouvre au bout du fil ; ce qu'il vous demande (« Continuer ? », vos prises,
  remettre les fichiers, les questions du modèle) prend la place de la saisie, qui garde ce que vous écriviez (`question.mjs`, `saisie.mjs`). Celle d'un
  tour suit son attente (`etat`, `attente.kind === 'accord'`) ; la puce Workspace n'est montrée qu'Agent allumé, jamais
  grisée ; Agent seul, le petit chat du Studio le dit (`body[data-agent-only]`).
- Un modèle distant (`remote.leaves`) : avant le premier message pour un dossier et un service, la page dit que ce que
  l'agent lit part chez ce service, et une copie réduite des créations s'il voit les images (`annonceDistante`), puis le
  retient (`POST /api/agent/averti`, `avertis` du réglage `agent`, 200 au plus) ; une petite marque reste sur la puce,
  l'annonce dans sa bulle. Tant que les copies n'ont pas été dites pour ce service, le serveur ne lui en joint aucune
  (`reglage_agent::copies_dites`) : il n'a que les mots. S'il refuse les images de la conversation et que le dernier
  message n'en a pas, la requête repart une fois sans elles (`passage.rs`).
- Les questions du modèle (27/12, `axolithe-outils/src/questions.rs`, `conduite/questions.rs`, `demandes/questions.mjs`) : l'outil `ask_user`,
  une à quatre questions, deux à huit réponses chacune. Même chemin qu'un accord
  (`Accord::interroger`, `Attente::Accord` avec `kind: questions`) : un sous-agent passe par la conversation principale, et après un arrêt la
  même question se remontre. Ce que vous répondez (`POST /api/tours/{id}/reponse`, `{questions: {id, reponses: [{choix, ecrit}]}}`,
  refusé s'il en manque une) est le résultat de l'appel, et votre bulle dans le fil se redessine de lui. Rien de ce que le modèle a
  écrit après sa question, dans la même réponse, ne se fait : il ne connaissait pas la vôtre.
- Les étapes d'un appel d'agent : `lit`, `cherche`, `ecrit`, `commande` (`axolithe-store/src/etapes.rs`).
- L'historique garde jusqu'à 8 appels par message et les noms des outils d'agent (`messages::OUTILS_D_AGENT`).

Les refus (20/12/2026, création comprise ; remplace « deux refus, plus d'outil ») :
- Un appel refusé rend son erreur exacte au modèle (pour un outil d'Axolithe : `{status: error, message, note}`, la note
  d'avant) ; ses outils ne lui sont plus retirés.
- Un outil qui n'est pas offert dans la demande (un nom inventé, une création retirée après un échec ; 21/12) n'est
  pas fait et ne finit plus le tour en échec : le modèle lit l'erreur exacte, avec ses outils, dans une note interne
  (`Demande::Inconnu`, `passage::inconnu`), et la réponse continue. L'appel n'est pas gardé comme un appel :
  l'historique ne nomme que ses outils (`axolithe_store::messages`). La frise n'a pas d'étape pour lui
  (`agent::genre`). Sans aucun outil offert, un appel finit encore le tour (`agent-outil-indisponible`).
- Avant tout refus, les arguments d'un outil d'Axolithe sont réparés comme ceux de l'agent (`axolithe_outils::arguments`)
  quand le schéma ne laisse aucun doute ; sinon il part tel quel.
- Le troisième appel identique de suite (même outil, mêmes arguments, clés dans n'importe quel ordre ; un autre appel
  entre deux remet le compte à un) n'est pas fait, sous-agents compris ; le modèle lit le texte d'Agentix, mot pour mot
  (`axolithe-boucle/src/repete.rs`).
- Le garde-fou (21/12) : après chaque bloc de 400 réponses du modèle dans un message (`PASSAGES_MAX`,
  `Modeles::passages_max`), le tour demande « Continuer ? » (`kind: continuer`, une question à la place de la saisie, répondue comme
  un accord : `Attente::Accord` sans appel, même réponse `{accord: {id, choix}}`) : Continuer ouvre un nouveau bloc,
  Arrêter finit le tour comme « Arrêter », sans erreur. Le compte (`conduite/reponses.rs`) est fait pour être partagé
  par toute la famille d'un tour (les sous-agents) : un seul membre fait poser la question, toujours dans la
  conversation principale, les autres attendent sa réponse. Après un redémarrage, la question se remontre ; le compte
  repart de zéro.
- Un tour qui n'avance plus (28/12, `conduite/sur_place.rs`), par ce qui part et ce qui revient, à l'octet près : huit réponses de suite
  dont les appels et leurs résultats sont déjà dans le tour posent « Continuer ? » (`surPlace: true`) sans attendre la fin du bloc ; la
  même demande ne part pas plus de cinq fois de suite au modèle (`boucle-meme-demande`). Une nouvelle façon de redemander une réponse n'a
  pas besoin de son propre garde-fou. Une réponse dont un appel fait cite la sortie d'un programme encore en marche n'en est pas : la voir
  inchangée apprend quelque chose, et le compte repart (quel que soit l'outil ; le programme fini, elle compte).
- Restent retirés, exprès : le temps d'un passage qui ne doit qu'écrire (les mots au-dessus d'une vidéo, le regard
  sur une création), après une création ratée ou arrêtée (sa consigne dit au modèle qu'il n'a plus d'outil, et la
  relancer seule pourrait coûter), à la limite des créations du message, et les lectures d'images après une lecture
  ratée (`Compteurs::lectures_coupees`). Sinon (21/12), le modèle va chercher autant d'images de prises et de
  références que la place sous le seuil de l'allègement en laisse (`Budget::images_en_place`, une image à 1 500 jetons
  corrigés par le compte du modèle) : la boucle met ce plafond dans la demande (`resourcesMax`), au plus 8 par appel.
  Au plafond, l'outil reste offert et l'appel est refusé (25/12) : retiré du début de la demande, il faisait relire toute la
  conversation, et la payer chez un service.
  Fenêtre inconnue : 8 par message, comme avant. Les images jointes par l'utilisateur ne comptent pas (64 par message,
  limite d'envoi). L'Agent allumé, après une création ratée ou arrêtée et à la limite des
  créations, seuls les outils de création partent (`Compteurs::creations`, `agentTools` dans la demande) : ceux de
  l'agent restent. Le résultat d'une création qui n'a rien produit le dit au modèle : `echec` (« Aucun outil n'est
  disponible… ») l'Agent éteint, `echec_agent` (les outils de création partis, les autres restent) l'Agent allumé ;
  les deux deviennent `echec_passe` après un nouveau message. `echec_agent` n'est pas passé par le banc : Léo
  l'essaie lui-même.
- Une conversation résumée (25/12, `axolithe_agent::compaction`) : le résumé n'est lu que par le modèle ; ce que l'application comprend
  des mots de l'utilisateur se lit dans la conversation entière (`corps::conversation`). Rien n'est allégé avant lui. Le cadre a une
  taille bornée, quelle que soit la conversation : le dernier message de l'utilisateur y est toujours entier, les plus vieux y sont
  comptés (« 2-57. […] »), les plus vieilles images ne sont que nommées quand leur place manque. Arrêté pendant qu'il s'écrit, il
  n'est pas posé. Ce que le modèle a lu et pensé depuis sa dernière réponse finie ne part qu'une fois recopié dans un résumé (retiré sans
  l'être, il était relu, et le reste partait à son tour) ; sans résumé, il part comme le reste.
  On allège quand une demande, pesée juste avant de partir, ne laisserait plus sa place au résumé, jamais plus tôt (25/12 : le seuil
  reculait aussi du plus gros ajout déjà vu, jusque sous la cible ; une seule grosse lecture faisait alléger à moitié plein).
  Essai : `axolithe-boucle/tests/agent/longue.rs`, des conversations au hasard et les règles que tient chaque demande.
- Où il en est de sa fenêtre se dit avec chaque message (`corps::place`), sauf le premier qu'il lit, ou relit après un allègement : « Context: 34k of 65k tokens used. », le compte qui
  sert à alléger. Une fois, qu'il n'a pas à se presser : Axolithe allège la conversation quand elle est pleine. Une ligne à la fin, pas un
  outil (il faudrait qu'il pense à l'appeler) ; un allègement emporte les vieux comptes. Pas à partir de la moitié seulement :
  un modèle répondait alors faux à « il te reste combien de place ? » dans une conversation courte.
- Ce qui a été dit reste, on ne dit que la différence (26/12, `axolithe_agent::dites`) : ce qu'Axolithe ajoute à côté des mots de
  l'utilisateur (prises, maquette à l'écran, dossiers, copies de ce qui vient d'être créé) est gardé tel quel avec le message où le
  modèle l'a lu ; au suivant, seule une ligne qui a changé se dit, et rien si rien n'a changé. La liste des prises dit alors qu'elle
  remplace celle d'avant (une prise supprimée y était encore, et comptée), et revient près d'un message qui nomme une prise
  (mesuré le 27/12 avec trois modèles : 41 réponses justes sur 54 avant, 46 après). Chaque demande commence donc
  exactement par la précédente, pour le cache du moteur comme pour celui d'un service en ligne. En mémoire vive, à côté du suivi de
  l'allègement ; un allègement, un autre modèle ou une fermeture font tout redire une fois. Quand la place manque, ces ajouts
  partent les premiers. Les outils qui partent d'une prise sont là dès le départ tant qu'ils prennent un vingtième de la fenêtre au
  plus et que le modèle peut créer (27/12, `corps::PART_AVANT_LA_PREMIERE`) : un appel qui nomme une prise absente est refusé, et le
  dit. Dans une plus petite, ils attendent la première prise du projet, et tout est alors relu une fois. Le moteur des créations
  préparé mais arrêté, qu'on vérifie ou qui démarre, compte comme prêt (27 et 28/12, `catalogue::prevues`) : la création le démarre, et la
  liste des modèles dite au chat ne change pas quand il est là. Chaque ouverture le vérifie, et il se dit alors « installing » : le
  journal dit ce qu'a pris chaque étape du démarrage (`python::chrono`). Mesuré dans un projet vide,
  pour 5 000 jetons de plus : Qwen 4 et Qwen3.5 9B, 59 réponses justes sur 60 avant comme après ; Glimmer, 18 puis 20 sur 20. À la
  première image, Qwen 4 relit 395 jetons au lieu de 18 266. Font encore relire, exprès : une création ratée, le
  résultat d'une création laissée à la file quand il arrive. Essais : `axolithe-boucle/tests/agent/dites.rs`, qui nomment la partie
  fautive.
- La plus longue réponse (23/12, `axolithe_models::sortie`, `maxOutputTokens`) : `null`, « Automatique », est le défaut ; un nombre est
  celui de l'utilisateur, et ne change jamais. Automatique demande au modèle local toute sa fenêtre, 32 000 jetons au plus (le plafond
  d'OpenCode 1.x) : le moteur s'arrête seul quand elle est pleine. La conversation est allégée quand il en reste moins de 15 %
  (`gardee`, 4 096 au moins), et la réflexion entière ne prend que la moitié de la place (`reflexion::borner_l_entiere`). Un service
  en ligne ne reçoit aucune limite : la sienne vaut. Coupée quand même, la réponse dit par quoi (`conduite/coupee.rs`) ; un appel
  d'outil coupé n'est jamais lancé, et quand c'est le contexte qui manquait, la conversation est allégée et l'appel redemandé une
  fois. Avant l'erreur, le modèle local apprend où ça s'est coupé et quoi faire, deux fois par tour au plus. L'ancien défaut, 4 096, ne se distingue d'un choix que pour un LLM jamais réglé (`bibliotheque::origine`, au lancement).
- Un appel d'outil écrit en texte, ou que le moteur n'a pas su relire (24/12, `axolithe_agent::appel_en_texte`, le seul endroit qui
  connaît ces formes) : lisible, il se fait comme les autres ; tous ceux de la réponse, ou aucun. Illisible (`passage::Manque`), la
  réponse est jetée et redemandée au modèle local, trois fois de suite au plus (`conduite/manque.rs`). Ce qu'il lit alors n'est ni
  montré ni gardé, et sert une fois. Pas pour un service en ligne (une réponse se paie), un exemple dans du code, un texte coupé, ni
  un passage dont aucun appel n'est attendu (annonce, résumé, suite muette d'une création).
- « C’est fait » sans essai (30/12, `conduite/controle.rs`) : un modèle de cet ordinateur répond après avoir changé un fichier
  sans rien lancer depuis. Sa réponse est gardée, il lit une fois quoi contrôler. Tant qu’il n’a rien lancé ni changé, ses mots
  sont tus ; fini ainsi, arrêté ou interrompu par un message, rien de ce qui suit sa réponse n’est gardé (ni note, ni appels, ni
  étapes), la page ne bouge pas. Les sortes de fichiers s’apprennent (`controle/sortes.rs`, réglage `sortes-de-fichiers`) : après
  trois contrôles de suite sans rien à lancer, une extension n’est plus contrôlée, jusqu’à ce qu’une commande suive un tel
  fichier changé. Jamais un nom de fichier n’y entre. Jamais de contrôle après une commande refusée, à un sous-agent, à un service
  en ligne, ni sans outil de commande.
- Fichiers du même nom (30/12, `axolithe-outils/src/homonymes.rs`) : un fichier inconnu de la conversation, lu ou écrit, son
  résultat nomme ceux du projet qui portent son nom (cinq au plus, 10 000 entrées parcourues au plus, sinon rien).
- Une réflexion qui tourne en rond (23/12, `conduite/en_rond.rs`) : le modèle local réécrit le même passage, mot pour mot, trois fois de
  suite et sur 4 000 octets au moins. Le passage est arrêté et la réponse redemandée sans réflexion, comme après une réflexion trop
  longue ; la trace garde le temps qu'elle a pris. Seule l'identité compte. La réponse, elle, peut avoir raison de se répéter (un
  tableau, une page) : elle n'est arrêtée, et gardée, que si ses 4 000 derniers octets ne sont qu'un motif de 16 au plus (24/12,
  « //// » d'un calcul qui déraille), d'où que vienne le modèle ; après 1 000 jetons déjà quand ce n'est qu'une même lettre, sauf un
  chiffre (28/12, `en_rond/lettre.rs` : la mesure et sa marge) ; de même dans les paramètres d'un appel d'outil, qui ne part alors pas.
- Le moteur de cet ordinateur déraille (28/12, `conduite/deraillement/`) : `signes.rs` reconnaît (un motif sans fin, un arrêt tout
  seul), `remede.rs` répare. Une panne de plus : un `Signe` et son remède. La réponse se refait une fois, tant qu'aucune n'est venue ;
  encore, l'erreur dit ce qui s'est passé. Rouvert allégé (sans plusieurs places, puis sans devineur), autant de fois qu'il lui reste à
  retirer. Après un motif, la place est vidée et la conversation relue en entier (`Moteur::vider_la_place`) : vidée seulement, le moteur
  reprendrait la copie qu'il en garde en mémoire vive. Le journal garde le motif, jamais les mots d'avant : ils seraient à effacer.
- La mémoire (25/12, `axolithe_store::souvenirs`) : ce que l'utilisateur dit de lui ou de son projet sert dans les conversations
  suivantes.
  - Retenir : la fin d'une réponse inscrit, dans la même écriture (`conduite/ecriture.rs`), les messages qu'il a écrits dans ce tour ;
    jamais ceux d'un sous-agent, d'un « Régénérer », d'une conversation hors de l'historique. Un seul veilleur
    (`routes/memoire/veilleur.rs`), au rang `Fond`, pose au modèle de petites questions (`axolithe_agent::passages::memoire`), en flux
    à celui de cet ordinateur, qui la lâche aussitôt arrêtée. Une seule chose à la fois : ce qui est neuf ; puis, s'il y a des
    souvenirs, quelle ligne est touchée, si elle est dite changée, si elle tient encore, s'il y a autre chose à sa place, ce qu'elle
    devient. Demander autre chose cette fois, ou pour quelqu'un d'autre, ne change aucun souvenir. Leurs textes sont mesurés : ils ne
    changent pas sans une mesure avant et après.
  - Un message n'est lu que par un modèle de la maison, ou par le service en ligne qui y a déjà répondu (`a_retenir.dehors`) : en
    choisir un autre ne lui envoie rien de ce qui attendait.
  - Une question ratée deux fois ne se repose plus. D'un service qui refuse ou ne se joint pas, rien n'est perdu : le message se relit
    plus tard, de moins en moins souvent ; seuls comptent une réponse illisible, et un refus alors que le service a répondu pour un
    autre message depuis la fois d'avant.
  - Le modèle propose, le programme décide (`passages/memoire/verifier.rs`) : les mots viennent du message, collages et citations
    cachés ; un secret ne passe pas ; un souvenir ne tombe que si plusieurs réponses le disent, et un changement qui ne se tient pas
    ne remplace rien. Ni une page ni un résultat d'outil n'écrit un souvenir.
  - Un souvenir porte la date de son message (`a_retenir.le`). Lu en retard, un message ne défait pas ce qui a été dit depuis : ce
    qu'il disait de la même chose est écarté (`verifier::ecarter`).
  - Rappeler (`conduite/memoire.rs`, `axolithe_agent::rappels`) : à la fin du premier message, les souvenirs les plus récents, 2 % de la
    fenêtre au plus, les phrases qui les entourent en plus (la page « Mémoire » dit quand tout ne tient pas, `partiel`) ; ensuite, à la
    fin de chaque nouveau message, ce qui a changé ailleurs. Donné une fois, au même endroit et avec les mêmes mots à
    chaque passage : le moteur n'a rien à relire. Jamais dans les consignes : un modèle qui les lit avant ses outils (Glimmer) relisait
    tout à la conversation suivante, à chaque souvenir de plus. Un résumé du début redit tout avec lui. Tout ce qui refait la demande d'une
    conversation (`/api/context`, la demande d'un résumé) passe par ces fonctions. Un sous-agent n'en reçoit rien.
  - Un souvenir n'est jamais une permission : aucun accord n'en lit.
  - Les étapes `rappelle` et `retient` sont posées quand la page lit une conversation ou un tour, jamais écrites dans un message.
    Essais : `axolithe-server/tests/memoire.rs`, `axolithe-boucle/tests/{boucle,agent}/memoire.rs`.

## 8. Erreurs, journal, arrêt, instance

- **Erreurs** : `axolithe_core::Probleme` = un `Code` (liste fermée, `erreur.rs`), un statut, des valeurs. La phrase est
  dans `axolithe-core/textes/fr.toml`, recopiée de l'ancien serveur ; un essai vérifie que chaque code a sa phrase.
  Une erreur imprévue dit « Erreur locale inattendue… » et sa cause va au journal, jamais à la page.
- **Journal** (`tracing`) : à l'écran et dans `journaux/axolithe.<date>.log` du dossier des données, un fichier par
  jour, les 14 derniers, écrit aussitôt (sans fil à part : la ligne d'un plantage y est avant que le processus parte) ;
  `RUST_LOG` en règle le détail. La fenêtre y écrit aussi : ses échecs, pourquoi elle se ferme, l'écran de panne, et
  ses plantages (le serveur et la fenêtre ont chacun leur crochet de panique). Une erreur dite à la page est notée en
  `info` par son code, son statut et sa route (`reponse::noter_l_erreur_dite`), une fois par minute et par route, sauf
  l'accès refusé (401), ce que la page redemande d'elle-même (`busy`) et le contrôle déjà tenu ; à partir de 500, en
  `error`. Jamais le contenu d'une conversation ni d'un prompt, ni une clé, ni la question d'une adresse. L'écran de
  panne montre la fin du journal du jour le plus récent (sinon celle de `serveur.log`).
- **Arrêt propre** (Ctrl+C, SIGTERM/SIGHUP, `POST /api/shutdown`, la fenêtre) : plus d'écoute ; signal d'arrêt à ce
  qui peut s'arrêter, les programmes de l'agent d'abord (aucun ne tourne encore quand le serveur suivant, qui ne le
  reconnaîtrait pas, prend la place) ; attente du reste (30 s au plus) en prenant `Application` seul ; la file fermée ; puis la
  fermeture de chaque partie (moteurs, base : `wal_checkpoint`), les connexions (10 s), `axolithe.instance` retiré. Dès le
  signal, aucune réponse ne part toute seule (`Modeles::se_ferme`) : un avis ou un message qui attendait l'aurait lancée ; il attend encore.
- **Une seule instance par dossier de données** : `axolithe.verrou` tenu (verrou du système, rendu même si le serveur
  plante) ; une seconde instance s'arrête sur `instance-deja-ouverte`, aussitôt si le serveur d'`axolithe.instance`
  répond, sinon après l'avoir attendu 10 s (un serveur qui s'arrête ferme son port d'abord et rend le verrou en dernier :
  Axolithe fermé puis rouvert aussitôt le trouvait encore là). `axolithe.instance` dit `{pid, port, version, controle}`
  à la fenêtre et au lanceur.
- **Le port et une seule fenêtre** (`lanceur::port`, seul à en décider) : `--port`, sinon celui du serveur qui tient ce
  dossier (`axolithe.verrou` dit qu'il vit, `axolithe.instance` où il écoute), puis `AXOLITHE_PORT` : un port donné ne change
  jamais, pris, il est dit. Sinon le premier libre de `PORTS` (8787, puis cinq autres), sans rien demander à ce qui tient
  les autres : un autre programme, une plage réservée par Windows ou un Axolithe d'un autre dossier n'empêchent plus
  d'ouvrir. Toujours le même ordre, 8787 dès qu'il est libre : la page garde son stockage par port. Pris entre le choix et
  l'écoute, `axolithe serve` sort avec `PORT_PRIS` et est relancé sur un autre (`lancer_et_attendre`) ; une relance et une
  mise à jour gardent le port. Une seule fenêtre par dossier de données : elle tient le port du serveur moins un
  (`lanceur::une_fenetre`), libre lui aussi pour que la paire soit choisie ; relancée, elle remet la première devant et
  s'arrête, celle d'un autre dossier (la demande dit l'empreinte du sien) s'ouvre à côté.

## 9. Les données

- **Le programme** : là où l'installeur le met (Windows `%LOCALAPPDATA%\Programs\Axolithe`, Mac `/Applications`,
  Linux `~/.local/opt/axolithe`). Dedans (Mac : `Axolithe.app/Contents/Resources`) : `versions/<version>/` (le programme
  `axolithe`, sa page `public/`, `runner/`, `outils/`, `manifeste.json`), `actuelle.json` (la version lancée et la
  précédente : la réécrire d'un renommage est la bascule d'une mise à jour), le lanceur (`Axolithe.exe`, `axolithe`,
  `Contents/MacOS/Axolithe`, ce que visent les raccourcis), l'installeur (réparer, désinstaller) et `installation.json`
  (données, modèles, ce que l'installeur a créé et posé dans le système). `AXOLITHE_CONFIGURATION` remplace le dossier
  de configuration (une installation d'essai : le lanceur la donne). `--public-dir` la donne ; sinon le premier `public/`
  avec `index.html` à côté du programme ou au-dessus (le programme de travail trouve celle du dépôt).
- **Une mise à jour coupée** (le courant) ne laisse jamais une version qui n'a pas répondu : au double clic suivant, le lanceur la finit,
  ou remet la version d'avant et sa base (`mise_a_jour::finir_la_coupee`, d'après `update-status.json`). La base revient d'un
  renommage : un disque plein ne l'empêche pas. Un Axolithe qui s'ouvre dit la fin (`dire_la_fin`) : une version qui a servi n'est
  plus défaite, et l'installeur rouvert ne défait pas non plus celle qui est déjà en place. Celle que l'installeur pose par-dessus une
  autre s'essaie de même au premier lancement (`a_confirmer`, 24/12).
- **Après un clic, l'écran dit toujours ce qui se passe, et propose une sortie** (Léo, 29/12) : jamais plus de cinq secondes sans
  rien de vrai à lire, jamais une version refusée pour toujours. GitHub muet quinze secondes, ou qui refuse : la demande est
  refaite, de plus en plus tard, deux minutes durant (`axolithe-setup/src/insistance.rs`). Entre deux serveurs, qui a la main tient
  le port et répond à la même question (`en_attendant.rs`) : l'ancien qui se ferme, le lanceur, le nouveau qui prépare ses données ;
  « Annuler » y arrive aussi. Une version neuve est lancée cinq fois avant d'être défaite (`mise_a_jour/relance.rs` : un antivirus),
  et a le temps qu'il lui faut tant qu'elle avance ; défaite, elle se redemande (`/api/updates/again`). Les mots :
  `public/fenetre/mise-a-jour-mots.mjs`, et `axolithe-app/dist/attente.js` pour l'écran de démarrage.
- **Une copie se met à jour avec son propre code** : rien d'ici ne corrige celles d'avant. Seuls les aident le relais
  (`bin/relais.rs`, qui insiste) et le nouveau serveur, qui se dit prêt à leur lanceur au bout de quarante secondes
  (`LANCEURS_D_AVANT`).
- **Un Axolithe qui ne se ferme pas** pour sa mise à jour : muet depuis vingt secondes (il dit ce qu'il ferme ; celui d'avant le
  29/12, passé cinq minutes : un serveur sain met deux au plus), le lanceur l'arrête de force, lui seul (le numéro d'`axolithe.instance`, un programme de `versions/` de cette installation,
  `processus::arreter_de_force`), puis continue. Personne d'autre n'est arrêté : il est attendu. Aucun serveur n'est lancé
  tant qu'`axolithe.verrou` est tenu. La fenêtre, passée en panne entre-temps, reprend d'elle-même le serveur revenu
  (`lanceur::revenu`).
- **Les données** : `--data-dir`, sinon `AXOLITHE_DONNEES`, sinon le choix de l'installeur pour CETTE installation
  (`donnees` d'`installation.json`, à la racine au-dessus de `versions/<version>/axolithe`), sinon `dossiers.json` du
  dossier de configuration (`%APPDATA%\Axolithe`, `~/Library/Application Support/Axolithe`, `$XDG_CONFIG_HOME/axolithe`) :
  commun à la machine et réécrit par chaque installation, il ne sert plus qu'aux installations d'avant et à l'installeur,
  et une désinstallation ne le retire que s'il désigne la sienne ; sinon `%LOCALAPPDATA%\Axolithe`, `~/Library/Application Support/Axolithe/donnees`, `$XDG_DATA_HOME/axolithe`.
  Dedans : `axolithe.sqlite`, `history/` (pièces jointes, versions des maquettes, changements de l'agent), `output/` (créations, et `output/bobines/` : les fichiers que les
  bobines gardent d'elles-mêmes, comme avant), `output-manifests/` (les fiches du moteur), `thumbnails/` (vignettes,
  films des prises), `montages/sons/` (les sons apportés pour les bobines ; ceux que chaque projet avait à lui y sont renommés au lancement),
  `engines/ffmpeg/<version>/` (FFmpeg téléchargé, étape 7), `tmp/` (ce qui passe le temps d'un travail), `workflow/`, `journaux/`,
  `media-secret`, `axolithe.verrou`, `axolithe.instance`, `demarrage.json` (les temps des derniers lancements, pour la
  scène du démarrage), `fenetre/` (le profil des vues de la fenêtre : WebView2 et WebKitGTK ; un par dossier de
  données, deux dossiers ouverts à la fois ne se gênent pas ; Mac : celui du système, WKWebView n'en prend pas).
- **Désinstaller** (`axolithe-setup/src/entretien/desinstaller.rs`) emporte toujours le programme et ce qui se refait des
  données (`chemins::SE_REFONT`) ; les conversations, les créations et les clés du coffre, puis les modèles, seulement cochés.
  Une règle : on n'efface que ce qui est à Axolithe, on dit ce qui reste, on peut toujours recommencer. Ce qui était dans le
  dossier des données avant lui, et les autres Axolithe de l'ordinateur, sont notés à l'installation (`avant::Avant`) : ces
  entrées restent, et les clés communes restent tant qu'un autre Axolithe est là. Un lien n'est jamais suivi. Tant qu'un
  fichier reste, l'installation se connaît encore ; le registre et `dossiers.json` partent après l'installeur. Un disque coché
  qui ne répond pas : rien ne part. Une première installation annulée ne retire du coffre que ce qu'elle y a posé
  (`trousseau::Trousseau`).
- **Le moteur Python** (`runner/`) est à côté de la page (`public/`), dans le dossier du programme ; son environnement
  dans `runtime/` des données. Celui d'une ancienne version reprise (`<ancien dossier>/data/runtime`) sert tel quel, à
  sa place, s'il a été vérifié pour les mêmes bibliothèques (même empreinte) : jamais déplacé, lié ni recopié. Une carte
  NVIDIA d'avant les RTX 20, ou un pilote d'avant CUDA 13, est refusée d'avance, avec quoi faire (`python/materiel.rs`).
- **Les modèles** : `--models-dir`, sinon `modeles` du même fichier (`installation.json`, sinon `dossiers.json`), sinon `models/` des données ; le dossier choisi
  dans les réglages de la génération (`modelsDir`) passe avant, comme aujourd'hui.
- Un dossier choisi par l'utilisateur est pris tel quel : jamais déplacé, jamais vidé par Axolithe.
- **Un dossier choisi qui manque** (disque débranché) : rien n'y est téléchargé, et l'état le dit
  (`modelsFolderMissing`, `routes/dossier_modeles.rs` : vérifié à part, jamais par `statut`, rien au repos).
- **Le moteur Python** (`runner/` : familles, workflows livrés, `downloads.json`, lus et jamais écrits) : à côté de la
  page, `<dossier parent de public/>/runner`, comme dans le dépôt ; l'installeur (étape 9) les pose ensemble.

## 10. Les services distants

- **Les demandes** passent par `axolithe_net::service::appeler` : aucune redirection suivie d'elle-même (chez le même
  service, la même demande ; ailleurs, seulement une lecture sans clé ni corps vers une adresse publique en https),
  le délai de la demande entière, l'arrêt par une `Annulation`, un fichier écrit à mesure (512 Mio au plus). Une
  erreur qui n'est pas une réponse du service, une fois la demande partie, dit qu'elle « a pu partir » : seule une
  connexion jamais établie dit le contraire. La clé ne va jamais au journal (en-tête marqué sensible).
- **Un service choisi dans les Paramètres** lit d'abord ses modèles (dix secondes au plus) : s'il refuse sa clé, il le dit là et le
  chat garde son modèle. Éteint ou sans liste, il est choisi quand même (`utiliser_si_sa_cle_vaut`).
- **La session ChatGPT** se renouvelle dans sa propre tâche : son jeton ne sert qu'une fois, et une demande arrêtée ne doit
  pas perdre le nouveau. Renouveler, se connecter et se déconnecter se passent un à la fois.
- **Une connexion inactive** ne ressert pas après quatre secondes, dans tous les clients d'`axolithe-net`
  (`CONNEXION_GARDEE`) : des serveurs ferment la leur à cinq secondes (Node, par défaut), et une demande partie au même
  instant se perd sans pouvoir être renvoyée d'elle-même (elle a pu être faite). La suite d'une création s'y perdait, sans
  rien dire.
- **Les extensions** (27/12, `axolithe-extensions`, un client MCP) : les outils seulement. Il parle les deux époques du protocole, sans
  poignée de main (2026-07-28) et avec (2025-11-25 et avant), reconnues comme la spécification le dit ; le transport de 2024
  (HTTP+SSE) et la reprise d'un flux coupé sont laissés de côté.
  - Un programme est lancé comme une commande de l'agent (`de_l_agent`) : le serveur ne lui répond pas (§ 3). De l'environnement, il ne
    reçoit que ce qu'il faut pour tourner (`Commande::environnement_reduit`), jamais une clé d'un autre service. `npx` se cherche dans
    le `PATH` puis aux endroits d'habitude (`axolithe_machine::programme`), sous Windows, Linux et Mac. Sur Mac, rien ne reconnaît
    ses demandes au serveur : l'utilisateur l'a installée, elle est offerte quand même.
  - Elle s'ouvre au premier appel, sert à toutes les conversations, se referme après quinze minutes sans appel ou avec Axolithe : son
    entrée fermée, deux secondes, puis tout son arbre. Tombée, l'appel suivant la rouvre ; ratée, on ne réessaie pas avant une minute.
  - Un appel qui a pu agir (coupé, trop long, trop gros, HTTP 500 et plus, une erreur à elle) n'est jamais refait :
    `Erreur::a_pu_agir`, et le modèle le lit. Un outil qui n'est plus celui qui a été montré n'est pas appelé.
  - Ce qui peut être secret (les valeurs de `env` et de `headers`, ce qui suit le `?` d'une adresse) est séparé dès la lecture
    (`Secrets`), et masqué dans toute erreur, l'échec que dit un outil compris ; pas dans un résultat, où un dossier donné en variable a
    sa place. Une clé écrite dans la commande ou l'adresse n'est pas reconnue : la page le dit.
  - Ce qu'elle met dans une erreur est coupé à mille caractères, et rien d'invisible n'arrive au modèle, d'un résultat non plus.
  - Le faux serveur des essais (`axolithe_essais::faux_mcp`) est écrit d'après la spécification, pas d'après le client : il refuse
    et nomme ce qu'elle interdit.
- **Le faux fournisseur** : `AXOLITHE_FOURNISSEURS=http://127.0.0.1:<port>`, lu seulement par une compilation de mise
  au point (`axolithe_net::service::faux_fournisseur`, qu'`axolithe_distants::adresses` lit aussi),
  rien d'autre que cette forme. Chaque service sous son chemin : `/anthropic`, `/chatgpt`, `/openrouter` (le site, et
  l'API sous `/openrouter/api/v1`, chat et créations), `/runware` (`/runware/v1`, le catalogue sous
  `/runware/docs/models`). Le juge et les essais visent ainsi leurs faux services ; un programme livré ne parle qu'aux
  vrais.
- **La reprise à chaud, pour le contrôle d'interface** : `POST /api/essai/reprendre` `{dossier}` (`routes/essai.rs`,
  compilée seulement sous `debug_assertions`, derrière la même protection que toute route). Les étapes de
  `scripts/check-ui.mjs` posent des prises, un registre des dépenses, des clés en écrivant les fichiers de l'ancien
  serveur ; sous `AXOLITHE_CHECK_SERVEUR`, elles les écrivent dans un ancien dossier à part, et cette route les prend
  dans la base vivante (`axolithe_store::reprise::ajout::reprendre_en_ajout`, elle aussi de la mise au point seulement) : la reprise elle-même
  dans une base neuve à part, puis ajoutée **sans jamais remplacer une fiche** (une conversation, une création, une
  bobine, une Distribution déjà là gardent leurs lignes ; un compteur n'est que remonté ; un média ou une clé déjà là
  restent). Les réglages du départ (`config.json`) passent, eux, par `axolithe reprendre` avant `serve`, comme ceux d'un
  utilisateur. Les clés du contrôle vont dans `cles.json` de son dossier (`AXOLITHE_COFFRE=fichier`), jamais dans le
  coffre du système. `axolithe-livrer` refuse un programme qui contient `/api/essai` ou `AXOLITHE_FOURNISSEURS`.
  Les étapes du chat imitent la réponse du modèle : sous `AXOLITHE_CHECK_SERVEUR`, le contrôle répond lui-même à
  `POST /api/tours` et à ses réponses (`/reponse` vérifiée dans la forme que la route prend), et fait dire au fil ce que
  le vrai tour dirait par `POST /api/essai/fil` `{tour, conversationId, evenement}` (même fichier, mêmes conditions),
  lu dans `axolithe_boucle::evenement::EvenementTour`, le type que la boucle publie : un événement qu'elle ne sait pas
  dire est refusé (400). Ces étapes vérifient ce que la page montre ; le vrai tour, les essais d'`axolithe-boucle`.
  Quand une étape cesse d'imiter un modèle prêt, `POST /api/essai/statut` fait redire au serveur son propre état sur le
  fil : la page servie par Rust ne relit pas `/api/status` d'elle-même.
- **Une création cloud** (`axolithe_create::distant`) : l'accord de cette demande à ce prix, à chaque fois ; la ligne du
  registre écrite AVANT l'envoi, son issue après ; une coupure entre les deux laisse la ligne « sent » (comptée), dite
  perdue de vue au lancement suivant quand son travail est connu, et « Retrouver » la relit d'une seule demande de suivi :
  jamais un second envoi automatique. Arrêtée pendant son envoi (ou Axolithe fermé), une création attend encore 15 s
  la réponse du service : une image ou un son, qui n'y est qu'une fois, est rangé quand même. Une tâche de Runware a son identifiant dans sa
  ligne dès avant l'envoi. Un fichier payé que le disque refuse reste en mémoire ; écrit sans sa prise, sa ligne dit où : « Retrouver » le
  range sans rien redemander au service. Sans rien à relire, il dit ce qui est perdu. Un service qui répond ne pas la connaître (404, 410) ne la rend pas ratée : comptée, à retrouver (24/12). Une création à la fois, cloud compris : `Genre::Creation`, `MoteurCreation` seul.

## 11. Vérifier

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
  `cargo deny check` (dans `rust/`).
- Linux : `rust/outils/linux.sh` (Docker, image `rust` officielle) : `axolithe` sans la fenêtre compilé sans aucune
  bibliothèque graphique, puis, avec `libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev`, fmt, clippy et
  les essais de tout le workspace.
- Le programme livré : `cargo run -p axolithe-livrer --release` (`rust/outils/livrer`) : aucun chemin de ce poste
  dedans, sa taille, la liste de ses bibliothèques et licences (`BIBLIOTHEQUES.txt`, celle de Windows gardée dans
  `crates/axolithe/`), aucune GPL seule. Elle est installée avec la licence d'Axolithe et `THIRD_PARTY_NOTICES.md` : une bibliothèque de
  plus, dans le programme ou dans la page, y est nommée dans le même enregistrement (24/12). La fenêtre sous Mac n'a pas pu être vérifiée depuis Windows
  (objc2-exception-helper se compile en C).
- Mac, sans Mac : `cargo clippy --target aarch64-apple-darwin --all-targets -p <crate>` vérifie les crates sans code C
  (toutes sauf `axolithe-store`, `axolithe-net` et ce qui en dépend : SQLite et ring se compilent en C et demandent le
  SDK d'Apple ; de Windows vers Linux, `rust/outils/linux.sh`). Rien n'est
  lancé ni essayé sur Mac tant qu'aucun Mac (ou machine d'intégration Mac) n'est disponible.
- L'installeur : `rust/outils/linux-installeur.sh` (Docker, sans fenêtre : fabriquer, installer, ouvrir,
  désinstaller) ; sous Windows, `installer-axolithe --racine-essai <dossier>` redirige tout, registre compris.
  `rust/outils/essai-installeur.mjs` conduit le vrai, voilé : chaque écran, la souris et le clavier, un parcours entier, le temps d'ouverture.
  `rust/outils/essai-publication.mjs` : de la clé (jetable) à la copie installée qui se met à jour.
- **La porte** (`rust/outils/porte.mjs`, Léo, 29/12) : `publier.mjs signer` fait prendre la version à de vieilles copies publiées, sur
  cet ordinateur, avant de l'envoyer : la dernière de chaque nom du programme, trois ratés compris (GitHub, un antivirus, le
  courant). Une seule qui casse : rien n'est envoyé.
- Ce que l'installeur sait d'une fois sur l'autre : `installation-en-cours.json` (le programme, coupé), puis
  `installation-suite.json` (ce qui reste à télécharger) dans l'installation ; `en-cours.json` (où une première
  installation a commencé) et `gardes.json` (où sont les créations laissées par une désinstallation) dans la configuration.
- Le juge (`rust/juge/`) pose les mêmes demandes à l'ancien et au nouveau serveur et compare les réponses.
- La page servie par Rust : `axolithe serve --port 0 --data-dir <vide> --public-dir public`, puis le contrôle
  d'interface (`AXOLITHE_CHECK_SERVEUR`, voir `scripts/check-ui.mjs`).
- Les icônes de la page (`<symbol>` d'index.html) : une famille, `k-`, dessinée pour 18 points ; la règle du dessin est au-dessus de la
  planche. Deux tailles à l'écran, 18 et 14 (`--petite: 1`), plus 36 seule. `icones/planche.mjs` recale chaque dessin sur les points de l'écran
  pour les deux, et de nouveau à 125, 150 ou 175 % (`tests/icones.mjs` nomme un trait qui tomberait à côté, et une icône que rien ne demande).
  Une icône demandée par un nom écrit doit y exister (même essai) : une nouvelle fonction qui en reçoit un s'ajoute à sa liste `APPELS`.

## 11. La création (étape 5, `axolithe-create`)

Aujourd'hui `ToolRuntime` (lib/tool-runtime.mjs) est une seule classe à états implicites : `pending`, `ran`, `series`,
`turns`, `job`, `active`, `gpuBlocked`, `kept`, `owed`, posés et lus partout. Demain, des types ; le comportement, les
routes et les phrases ne changent pas.

- **`Proposition`** (`proposition.rs`) : ce qu'un appel demande (du modèle ou de la main de l'utilisateur), résolu une
  fois : le workflow lu et son empreinte, les arguments et ceux de l'accord, le travail préparé pour le moteur, les
  entrées résolues (`Entree` : sa place, son rôle, son nom, d'où elle vient), celles tenues et grisées, les notes, ce que
  l'utilisateur a choisi (LoRA, caméra, distribution, maquette, caméra d'un clip refilmé), son départ (`Depart` : seule
  si les réglages le disent, attend « Générer », suit sa série) et sa place dans une série. Elle vit dans
  `Propositions` ; ses états sont fermés (`Vie` : proposée, dans la file, attend un téléchargement) et elle en sort de
  quatre façons, chacune sous le verrou : **acceptée** (retirée, elle devient un travail : deux acceptations n'en lancent
  qu'une), **refusée** (`cancel`), **remplacée** (une révision rend une nouvelle proposition, nouvel identifiant et nouveau
  jeton) ou **écartée** (32 au plus : la plus ancienne qui n'attend ni la file ni un téléchargement). Le temps n'en fait
  partir aucune, d'ici ou payante (24/12) : ce qui a pu changer est relu à l'accord (workflow, références, fichiers ;
  compte, plafond, prix et ce que le modèle fait).
- **`Travail`** (`travail.rs`) : une création acceptée, ses états fermés (`EtatTravail` : vérification, libération,
  génération, rendu, relance, faite, échouée, arrêtée ; écrits `checking`… comme avant). Il prend sa place dans la file
  (`Genre::Creation` : `Carte(c)` seul et `MoteurCreation` seul, annulable) à l'accord et la garde jusqu'à la carte
  rendue : c'est `active`. La carte pas rendue (libération ratée), la place reste tenue jusqu'à « Reprendre »
  (`recover`) : c'est `gpuBlocked`. Le moteur génère sous cette place (`MoteurPython::generer`), il n'en reprend pas
  une seconde. Le dernier travail reste lisible (`/api/tools/job`) jusqu'au suivant. Arrêté, il retient où il en était à cet
  instant (`part`, 23/12) : ceux qui le suivent (le tour, la file, la trace, la page) ne le regardent que de temps en temps.
- **La durée dite avant de créer** (30/12, `durees.rs`, lue par `choix/carte.rs` ; `expected` de la proposition) : le temps des
  créations finies ici avec le même workflow à la même étape, en proportion du travail (largeur × hauteur × images × pas, ou la
  longueur d’un son), gardé dans `generation-timing` (`done`, 20 par groupe). Une seule suffit ; sans elle, ou pour un modèle
  qui transforme sa source, rien. La page l’arrondit (`durees.mjs`, `tempsDeCreation`).
- **La veille attend** (`axolithe-machine::eveil`) : de son accord à sa fin, une création (d'ici ou payante) retient la veille de
  l'ordinateur, pas celle de l'écran ; la file la retient aussi tant qu'elle partira seule. Rendue 60 s après la dernière
  garde (la création suivante), jamais tenue pour « Générer », un téléchargement, « Reprendre » ni une file en pause.
  Windows : `PowerCreateRequest` ; Linux : `systemd-inhibit` et `gnome-session-inhibit` quand ils sont là ; Mac :
  `caffeinate` (pas essayé). Chacun tient tant que vit un `cat` qui lit un tuyau d'Axolithe : fermé, ou Axolithe mort,
  la veille revient. Absent ou refusé : une ligne au journal.
- **Un autre programme a besoin de la carte** (`axolithe-machine::besoin`, `routes/moteurs/au_jeu.rs`) : il a l'écran pour lui, dessine lui-même
  et plus que tous les autres, ne lit pas de vidéo, et tient plus de la carte qu'il n'y reste de libre. Aucun nom, aucun seuil. Quand cela dure
  autant que l'ouverture du modèle a pris, nos moteurs qui y tiennent plus que ce qui reste libre la rendent (`moteurs/rendre.rs`, la même façon
  que « Libérer la mémoire » : la conversation attend sur le disque). Une fois par partie ; écrire rouvre le modèle, le programme fermé
  non. **Rien de ce qui travaille ne s'arrête** : l'application est prise en entier dans la file, comme pour l'arrêt, donc tout travail la retient,
  le plus nouveau aussi ; ce qui ne tient pas de place entre deux de ses travaux se dit dans `servent_bientot`. Un agent qui attend
  l'utilisateur ne retient rien. Ce qui ne se lit pas (programme protégé, Mac, Linux sans GameMode ou sans carte NVIDIA) : la carte
  se garde.
- **Une prise n'est jamais perdue** (à la base, `axolithe_store::en_cours` : avec ou sans le Studio) : avant que le moteur ne reçoive le travail, une ligne `creations_en_cours` de la
  base garde la fiche de la prise à venir (sans ses sorties), le nom du fichier que le moteur écrira (`outputName`) et
  son `callId`. La prise rangée (`prises::mettre`), la ligne part dans la même transaction. Au lancement, chaque ligne
  restante est reprise : le fichier du moteur trouvé sous son nom, la prise est rangée (même identifiant : rangée deux
  fois, c'est la même) ; sinon les fichiers à moitié écrits et la fiche du moteur sont effacés et la ligne retirée. Sa conversation
  effacée pour de bon avant cela : la ligne part avec elle, et ce que le moteur en avait écrit (30/12). De même quand le moteur
  répond une erreur, ou que « Arrêter » arrive, après avoir écrit le fichier ENTIER et sa fiche : la prise est rangée
  (`reponse_ecrite` : chaque fichier à sa place et non vide) ; sinon rien. La base la refuse (un disque plein) : montrée dans
  cette session, sa ligne reste, et le lancement suivant la range ; payante, sa ligne du registre reste à retrouver (24/12). La page fermée ou la
  conversation supprimée n'y changent rien : le serveur range, pas la page.
- **Un fichier de modèle est jugé pareil par le serveur et par le moteur** (27/12) : la fiche de sa famille dit les noms qu'elle
  accepte (`naming`), lue par `axolithe-models::rangement` et par `runner/models/naming.py`. Un `.pth` est examiné sans rien en
  exécuter (`pickle`). Les en-têtes de `runner/tests/fixtures/modeles` et leurs verdicts sont vérifiés par les deux suites.
  Le rangement de torchao (Unsloth) est ramené une fois à celui du moteur, des deux côtés (`torchao.rs`, `runner/models/torchao.py`) :
  un type, un réglage ou une rotation qu'il ne connaît pas est refusé, jamais deviné. Les tailles d'un modèle se lisent dans son
  fichier ; là où elles ne disent pas tout du calcul (les échelles de RIFE), seules les versions connues sont prises.
  **Une recette en deux fichiers ne se prend qu'entière** (27/12) : quand le second est requis (`required`), il doit porter le même nom que le premier à
  un mot près, format à part (`versions::du_meme_modele`), dans les dossiers des modèles ou à côté de lui. Sinon le modèle est refusé et le second nommé ;
  aucun fichier trouvé seul ne tient lieu d'une moitié (`fichiers::va_par_deux`). Le Lab convertit quand même un fichier seul, sans le dire prêt à servir.
  **Une variante de plus se prouve avant de servir** (27/12) : une image connue passe par le VAE, un bruit connu s'y ajoute, et le modèle doit
  retrouver le chemin de l'une à l'autre (`runner/models/trial.py`), une fois par fichier. Wan 2.2 Texte (`wan22_text`) est la première.
  Un modèle de création en plusieurs fichiers sert tel quel : `reunis::pour` les réunit pour un composant (un morceau rangé à part est dit par `apart`, dans
  la signature de la famille, et cherché dans son dossier seulement), le registre les garde (`inspection.pieces`), le travail les donne au moteur
  (`pieces`), qui lit le premier comme s'il les tenait tous (`runner/models/pieces.py`). De deux morceaux possibles, aucun n'est pris.
  Krea 2 se lit aussi aux noms de diffusers, modèle et LoRA, par la table de diffusers (`naming.through`), jamais par une liste à nous.
- **Les LoRA de l'utilisateur s'ouvrent par le seul bloc `loras` d'une fiche** (30/12), quel que soit leur type : `max`, `strength`, `says` (comment leur en-tête nomme ce modèle : un autre nom
  se dit en bulle, sans rien empêcher) et, pour une famille à plusieurs modèles, `parts` et `ignore` (comment un fichier nomme le sien). Ses moitiés font une ligne et une force
  (`axolithe-models/src/loras.rs`) ; le moteur donne chacune au sien par la même règle (`runner/models/adapters/shared.py`). Aucun type ni aucun nom de LoRA n'est connu du serveur : le moteur
  juge chaque fichier par son en-tête (`loras`, `runner/models/adapters/library.py`), comme il le fera avant la création, et le Studio grise ce que le modèle choisi ne prend pas
  (`GET /api/studio/loras`, gardé tant que les fichiers ne changent pas). Le moteur au travail ou pas prêt : rien n'est grisé, la page redemande plus tard.
- **Les agrandisseurs autres que Real-ESRGAN** (27/12) : par la bibliothèque spandrel, reconnus des deux côtés à la même liste de noms
  (`runner/networks.json`, `reseaux.rs`). Le fichier est lu par notre lecteur, jamais par le sien. Avant de servir, le modèle agrandit
  une petite image connue : si elle ne revient pas, il est refusé.
- **Les séries** (`Series`) : les prompts qui restent, le contexte de l'appel, 16 au plus (une commencée part la dernière). Le modèle
  de chat local laissé hors de la carte entre deux images (« dû ») : un minuteur de la série, pas un verrou. La série
  reste du modèle de sa dernière image, même si le modèle par défaut change pendant qu'elle avance.
- **Avec quoi une création se fait** (`axolithe-agent`, `regle.rs`, 30/12) : une seule règle, pour le chat, le Studio, la Bobine et
  « Qui fait quoi ? », sans un nom de modèle. Dans l'ordre : nommé ; là, ou libre (un absent à conditions, après tous) ; une suite
  au modèle qui a fait la vidéo ; qui prend toute la demande ; qui est déjà là ; le meilleur rang.
  Ce qui départage est dans la fiche : `usages` (`{"with_text": {"rang": 20, "source": "…", "date": "…"}}`, le plus grand rang devant,
  jamais montré ; une comparaison ne se dit qu'avec sa source et sa date) et `model.license` (`open`, `open_except_arms` ou `conditions`, son nom, son lien : ce que dit la
  licence du modèle, à part de `restricted` de `downloads.json`, qui montre un texte avant un téléchargement). Une fiche muette sert ce
  que ses entrées permettent, après les autres. Les usages sont dans `textes/usages.json` ; l'un peut en préciser un autre (`in` : une
  affiche est une image), et le choix fait pour le large vaut pour le précis. Un film ne compte pas ses sujets : il garde un modèle.
- **Un autre angle, demandé au chat** (31/12) : un seul outil, `change_angle`, pour une vidéo (`refilm_video`) et une image
  (`create_image`, `turn:`), donné quand un modèle présent sait le faire (`catalogue/angle.rs`). Le modèle dit des mots, jamais des
  degrés ; leur table est `public/camera/places.mjs`, lue aussi par le Rust (`places.rs`). Un mot couvre une étendue : la caméra prend la
  place la plus proche que la fiche permet dans ces mots, sinon la plus proche de toutes, et la carte le dit (`passages/angle.rs`).
  L'appel reste tel quel ; `Proposition::verbe` dit le verbe qui la fait. Ouvert depuis la carte, le Studio règle et lui répond.
- **Le modèle de chat**, vu de la création : le trait `ModeleDeChat` (local ou non, prêt, arrêter, démarrer, ce qu'il
  pèse). Sans modèle local, après une création, les modèles restent sur la carte cinq minutes.
- **Le catalogue des outils** (le workflow d'un appel, ses notes, le Studio, les modèles d'une carte) : des fonctions
  pures d'`axolithe-agent::catalogue`, sur la liste des workflows que la création lui donne.
- **`Createur`** (`createur.rs`) est ce que les routes et la boucle de l'agent (étape 6) appellent : `proposer`,
  `reviser`, `accepter`, `refuser`, `arreter`, `etat` (suivre), `relancer`, `refaire`, `suivante`, `finir_serie`. Il ne dépend que de ses traits (`Monde` : la base, les fichiers, le moteur, la liste des
  workflows), que le serveur implémente et que les essais remplacent.
- **La boucle sans la création** (30/12) : ce qui crée passe par le trait `Creations` (vide : `SansCreations`) ; les prises
  et les images jointes qu'elle lit, par `PrisesLues`, que le serveur sert toujours (`routes/prises_lues.rs`).
  La base vit seule dans `tests/base_seule.rs`.

### Les blocs (31/12/2026)

Le Studio s'ajoute et se retire, sans redémarrer. Son code reste dans le programme ; il dort tant que le bloc n'est pas là.

- **Une fiche par bloc**, `axolithe-core/blocs/<nom>.json`, prise à la compilation (`build.rs`) dans le programme et l'installeur : son nom,
  ses mots, ses scènes, ce qu'il apporte (`creation`), les pièces qu'il demande (`python`). En poser une suffit pour le suivant.
- **Une seule réponse à « est-il là ? »** : le réglage `blocs` de la base (`axolithe_store::blocs`). Une base neuve n'en a aucun ; une base
  d'avant, ou un ancien dossier repris, reçoit à sa première ouverture ceux que leur fiche dit `davant`. En marche, `etat.blocs`
  (`server/src/blocs.rs`) : `apporte(CREATION)`, `exiger`, `attendre`. `generation.enabled` n'existe plus ; `agent.creation` reste la
  permission de l'utilisateur (les deux ensemble : `core::blocs::Creation`).
- **Une pièce commune** (`blocs/pieces.rs`) : Python et ses bibliothèques, au Studio et au Lab. Préparée à la première demande, une seule
  fois ; qui la demande pendant ce temps attend la même, et plus personne ne l'attendant, elle s'arrête. L'installeur ne la prépare que
  pour un bloc choisi. Le Lab refuse avec `lab-a-preparer` au moment d'étudier ou de réduire, et reprend seul ; `without` : un modèle de
  chat passe par l'outil de llama.cpp.
- **Les routes** : `GET /api/blocs`, `ajouter`, `arreter`, `retirer`, `pieces/preparer`, `pieces/arreter` ; l'événement `blocs` dit la même vue.
  Celles qui créent (`routes_qui_creent`) refusent sans le bloc (`bloc-absent`). Retirer se refuse pendant une création (`occupee`).
- **Le chat** : sans le bloc, le modèle ne lit rien de la création. L'outil `add_to_axolithe` (`axolithe-outils/bloc.rs`, ses mots viennent des
  fiches) montre une carte et attend, comme `ask_user` (`posees.rs`) ; le bloc arrivé, d'où que ce soit, l'appel rend la main et ses outils
  se relisent. Axolithe fermé pendant l'attente, l'appel se refait au lancement et montre de nouveau la carte.
- **La page** : `public/blocs/`. Un élément marqué `data-avec="creation"` n'est à l'écran qu'avec un bloc qui l'apporte (une feuille de style
  posée par `etat.mjs`), même dessiné plus tard.

## 12. Compiler et essayer

Il faut un Rust stable récent (1.89 au moins) et, sous Windows, les outils C++ de Visual Studio. Node 22 sert aux essais
et à la fabrication de l'installeur ; le programme s'en passe. Après un clone : `git config core.hooksPath .githooks`,
sans quoi les contrôles d'avant enregistrement ne tournent pas.

```
cd rust
cargo run -p axolithe -- serve --port 8797 --data-dir <dossier d'essai> --public-dir ../public   # le serveur seul
cargo run -p axolithe                                                                          # avec sa fenêtre
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check                                                                             # licences et failles
cd ..
node --test tests/*.mjs                              # la page
AXOLITHE_CHECK_NO_GPU=1 node scripts/check-ui.mjs      # le navigateur invisible, données à part
node scripts/check-ui.mjs --part=2                   # une seule de ses parts, pour travailler (scripts/check-ui-parts.mjs)
```

- Dans les essais, jamais le vrai coffre de clés : `AXOLITHE_COFFRE=memoire`.
- L'installeur : `node rust/outils/fabriquer.mjs`, résultat dans `rust/target/paquet/` (avec `CARGO_TARGET_DIR`,
  dans son `paquet/`). La version avance d'un cran par enregistrement : enregistrer avant de fabriquer. Son dessin est
  dans `rust/crates/axolithe-setup/interface/`, à part de la logique ; il reprend les valeurs, les polices et les
  composants de `public/`, servis par `src/fenetre/page.rs` (une pièce de plus y est à ajouter, un essai le rappelle).
  Ce qu'on télécharge : Windows, le `.exe` ; Linux, une archive (le droit d'exécution gardé) avec un script qui dit s'il manque
  WebKitGTK ; Mac (jamais essayé), un `.dmg` dont l'application porte le paquet dans `Resources`, signée localement.
- Les programmes livrés tiennent Visual C++ en eux (`+crt-static`) : un Windows neuf ne l'a pas, et ne les ouvrirait pas ;
  `fabriquer.mjs` refuse d'emballer un programme qui le demande. llama.cpp et PyTorch en ont besoin quand même : il est
  posé quand il manque (`axolithe-models/src/visual_cpp.rs` : le fichier officiel de Microsoft, sa signature vérifiée avant de
  le lancer), par l'installeur (sa ligne) et par le programme au moment où un moteur en a besoin. Présent mais plus ancien que
  l'éditeur de liens écrit dans les programmes du moteur (`visual_cpp/entete.rs`, llama.cpp et PyTorch), il est posé comme
  s'il manquait ; un moteur fait entièrement avec LLVM ne dit rien, et n'est pas vérifié. Rien sous Linux ni Mac.
- Son dessin (29/12/2026) : fond uni, le logo d’Axolithe (`public/vivant/forme.js`, le seul endroit où le changer), qui s’allume avec
  l’avancée, une barre fine. À la fin, il devient la mascotte (`public/vivant/mascotte.mjs`). Ni couronne, ni lueur, ni dégradé de couleur.
- Essayer l'installeur sans rien écrire chez soi : `--racine-essai <dossier>`.
- Essayer la fenêtre sans la montrer : compiler avec `--features pilotage`, `AXOLITHE_FENETRE_VOILEE=1` (l'installeur :
  compilation de mise au point et `AXOLITHE_INSTALLEUR_VOILE=1`), et lancer sans console (`CreateNoWindow`).
- **L'ouverture** (`axolithe-app/dist/film.js`, ce qu'elle montre ; `scene.js`, comment elle est posée ; 31/12) : le logo devient l'accueil. Ses trois
  branchies sont les trois étapes du démarrage (le serveur, la page, l'accueil) : chacune bat pendant la sienne, puis reste allumée. Prêt, il s'ouvre
  en 0,9 s : sa tête devient la case où l'on écrit, ses branchies les récentes, à leurs places mesurées dans la page. Posée dans l'écran de démarrage
  et dans la page, elle doit y être identique au même instant : tout ne dépend que de l'horloge du lancement (`tests/ouverture.mjs`). La forme est celle
  de la page (`public/vivant/forme.js`), donnée aux deux par la fenêtre (`mod.rs`, `LOGO`) : jamais de copie dans `dist/`. 30 images par seconde
  pendant l'attente. Une touche ou un clic passe tout de suite à la page, et la touche s'écrit dans la saisie.
- **Les images fixes du logo** (icônes de Windows et de Linux, près de l'horloge, onglet, watermark) : `node rust/outils/icones.mjs`, jamais à la main.
  Le lanceur porte deux icônes : la seconde, pour le raccourci du bureau, écarte le logo de la flèche de Windows.
- Coupures du chat avec de faux moteurs : compiler `axolithe` et `axolithe-juge-relais` en mise au point, puis
  `node rust/juge/coupures.mjs` depuis la racine.
- Un essai asynchrone prend son dossier avec `axolithe_essais::dossier()`, pas `tempfile::tempdir()` : ce qui tourne
  encore à la fin tient la base, et Windows garderait le dossier sans rien dire.
- Un essai attend l'état qu'il vérifie (`axolithe_essais::attendre_que`, une minute et demie au plus), jamais une durée :
  Axolithe est fabriqué sur quatre cœurs. Ses ports viennent de `port_libre` et `PortMuet`. Rien n'y dépend de l'ordinateur :
  chez GitHub, le dossier temporaire a un nom raccourci (`RUNNER~1`) et il n'y a pas de FFmpeg.
- La branche `main`, la page d'accueil chez GitHub, ne bouge que par `rust/outils/publier.mjs signer` : elle suit chaque
  version signée. Les anciennes installations Node y lisent `package.json`, qui n'a pas de `version` : elles ne s'y mettent
  pas à jour, et il ne doit pas en reprendre une.

### Le modèle de chat sur la carte

- Un modèle trop gros pour la carte s'ouvre (`axolithe-engines/src/llama/`) : ceux qu'Axolithe compte sont placés d'après
  leurs tenseurs, les autres laissés à `--fit` avec la marge d'Axolithe ; à un manque de mémoire, un cran plus bas, deux
  fois au plus (des couches choisies à la main sont suivies telles quelles). Ce qu'un moteur sait faire lui est demandé
  (`sonde.rs`), jamais déduit de sa version. La dictée et la voix comptent au contraire sur le refus de la carte.
- Le contexte de tout modèle ouvert par llama.cpp est en 8 bits, sur la carte ou en mémoire vive (`llama/arguments.rs`, 26/12) : avec Glimmer INT4 et 80 000 jetons, autant de réponses
  justes qu'en 16 bits, une lecture aussi rapide, l'écriture 5 % plus lente, et deux fois plus de conversations dans la même place.
  Aucun réglage ne le change. La dictée aussi : 314 mots faux au lieu de 318, sur 6 590 ; la voix garde ses 16 bits, ce qu'elle dit en 8 n'a pas été
  mesuré (`Lancement::seize`). Celui de la tête MTP suit son modèle (29/12) : 0,6 Go de moins à 512 K pour Qwen 4, autant de mots devinés justes. Celui d'un DFLASH
  reste en 16 bits : 0,17 Go à gagner, sans écrire plus vite. Si llama.cpp le refuse pour un modèle (des têtes qui ne se rangent pas par blocs de 32 valeurs, pas
  d'attention rapide : `profils::refuse_les_8_bits`), il se rouvre sans l'option, et c'est retenu pour les deux (`llama/retenues.rs`),
  sous les `LLAMA_ARG_*` de l'ordinateur : l'une d'elles changée ou retirée, les 8 bits se réessaient.
- **La place d'un modèle se compte une seule fois** (`axolithe-models/src/placement/carte.rs`, 29/12), pour la prévision du Lab comme pour l'ouverture : ce que la carte a de libre, moins la marge
  d'Axolithe, le moteur, ses calculs, la vision et ce qui devine les mots. Ce que les autres programmes en tiendront est la plus haute des dix-neuf dernières ouvertures et de maintenant, sans un jeu
  qui se fermera (`llama/bureau.rs`, `moteur-bureau.json`) ; d'une carte que personne ne sait lire, un Gio (`profils::AUTRES`). L'ouverture relit toujours la carte et n'en prend jamais plus : si elle a
  moins que prévu, ce qui devine les mots cède d'abord, puis des experts.
- **À plusieurs cartes**, llama.cpp enchaîne les calculs d'un modèle entier, en quatre exemplaires, et ce qui devine ses mots ne se sert plus de ses tampons. Quand il devine, un modèle qu'Axolithe place
  les fait donc en un seul (`arguments::UN_EXEMPLAIRE`, compté ainsi par son moteur) ; Qwen 4 à 512 K écrit alors 20 % plus vite et lit 11 % moins vite (29/12), et la règle de la MTP garde sur chaque
  ordinateur la plus rapide des deux façons, d'après le temps entier de ses réponses.
  Laissé à `--fit`, qui refuse tout déplacement donné, il reste enchaîné et la place de ces tampons est comptée (`profils::tete_dense`).
- Le contexte réglé n'est jamais changé au lancement. Quand la place manque sur la carte, dans l'ordre (`moe/conversation.rs`) :
  les experts en mémoire vive, le projecteur au processeur, la conversation en mémoire vive (`--no-kv-offload`, et c'est dit), le
  processeur seul.
- Un contexte réglé qui ralentit nettement le modèle est dit avec le plus grand qui lèverait ce frein (`propose.rs`). La
  page le propose d'un bouton sous « Le modèle se charge » ; seul ce clic change le réglage (`/api/llm/context`).
- llama.cpp réserve ses poids sur les cartes, les lit, puis demande la conversation, ses tampons, le cache d'experts et le
  projecteur. Pendant la lecture, la place est relue chaque seconde ; partie, l'ouverture est arrêtée et recommence avec
  celle qui reste (`llama/veille.rs`), deux fois au plus. Au moindre doute, elle va au bout.
- Une création qui prend la carte du modèle de chat : ce qu'il a lu est gardé dans `conversation-gardee`, puis repris à
  son retour (`llama/reprise.rs`, `/slots` de llama-server), quand cela va plus vite que de relire. Une seule à la fois,
  effacée dès la reprise, avec toute conversation supprimée, à la fermeture et au lancement ; rien sans historique.
  C'est celle qui demande la création (27/12, `File::conversation`). Poussée de sa place par un autre (un modèle n'en a souvent
  qu'une), elle y revient d'abord de la mémoire vive du moteur, si c'est plus court que la relire (`Reprise::ramener`). Le journal
  dit à chaque création ce qui est gardé, ou pourquoi rien ne l'est. Le disque doit ensuite garder libre dix fois ce fichier, 2 Gio au
  moins, et jamais plus de 5 % de sa taille ; pareil pour le début commun (`a_la_place`).
- Du moment où une réponse demande une création qui prendra la carte jusqu'à la fin de son tour, un titre et un souvenir attendent
  (`File::retenir_les_questions`) : ils pousseraient la conversation, et retarderaient l'image. Une lecture de fichiers continue.
- **Le début commun** (`llama/debut.rs`, 24/12) : les outils que toute conversation lit avant son premier mot (les consignes avec, quand
  le gabarit les écrit devant : Glimmer, Mistral) sont lus une seule fois. llama.cpp ne les partage qu'avec une place qui répond, et
  les oublie en se fermant ; Axolithe les garde donc dans le même dossier et les rend à chaque place vide avant qu'elle serve, et à la
  première dès l'ouverture. Absents, le modèle les lit quand personne ne lui demande rien, et lâche dès que quelqu'un arrive. Les trois
  derniers servis restent, et le dernier de chaque modèle, huit au plus : passer d'un modèle à l'autre ne fait rien relire ; leur somme est vérifiée pendant l'ouverture (llama.cpp accepte un fichier abîmé et n'écrit
  plus que des « G »). Coupés à un multiple de 512 jetons, là où le moteur coupe ses calculs : la réponse ne change pas d'un mot. Ceux
  qui tiennent des consignes ne sont pas gardés sans historique, et partent avec toute conversation supprimée.
- Dès qu'une part d'un modèle de chat va sur une carte, il est ouvert sans copie en mémoire vive (`--load-mode none`,
  `leger.rs`) : 19 Go rendus avec Qwen 4. Pas quand le moteur ne sait pas le faire, que `LLAMA_ARG_LOAD_MODE` est donnée,
  que la mémoire vive ne tient pas ce qui y reste avec 4 Go de plus, ou après deux manques de mémoire.
- Son fichier est alors lu par le cache du système, ou directement du disque (`dio`) : après deux ouvertures, l'autre façon est
  essayée une fois et la plus rapide reste, par modèle et par moteur (`llama/lecture.rs`). Un disque lent garde donc le cache.
- Les experts laissés au processeur sont alors dans une mémoire réservée, et la carte garde aussi les plus demandés
  (`moe/cache.rs`), à une ou plusieurs cartes ; jamais sans elle à plusieurs : la vitesse serait divisée par deux.
- Un modèle est ouvert depuis son fichier, jamais depuis une copie. Refusé pendant sa lecture, il est relancé une fois
  avec les valeurs gênantes de son en-tête remplacées (`--override-kv`). Ce qu'est un GGUF se lit dans son en-tête
  (`gguf/nature.rs`), pas dans son nom.
- Sous Windows, une carte NVIDIA qui déborde ne le dit pas : elle ralentit. Une fois le modèle prêt, sa carte est relue ;
  presque pleine, c'est dit, et le lancement suivant lui laisse une marge (`llama/constats.rs`).
- Ralenti par un autre programme qui tient une carte, le modèle le dit (`llama/occupee.rs`) : seulement s'il serait mieux
  placé sur cette carte vide, et jamais de ce qu'Axolithe y tient lui-même. La page garde l'avis une fois le modèle ouvert.
- Une erreur de la carte pendant l'ouverture (« CUDA error ») vaut un seul nouvel essai, un cran plus bas ; puis l'erreur
  telle que le moteur la dit.
- **Les LoRA d'un LLM** (lot 390 ; `axolithe-models/src/lora.rs`, `llama/lora.rs`) : réglages `loras` (chemin, force de 0 à 2,
  interrupteur), reconnus à leur en-tête et vérifiés tenseur par tenseur comme `llama-adapter.cpp` ; un qui ne va pas est
  écarté et dit. Donnés par `--lora` (liste CSV ; `--lora-scaled` coupe sur « : » et refuse `C:\…`), leurs forces par `POST
  /lora-adapters` avant d'être prêt puis à chaque réglage, sans rouvrir ; un fichier pas chargé rouvre. llama.cpp calcule
  alpha / rang lui-même. Leur poids va au tenseur corrigé (placement) et à ce que compte `llama-fit-params`, qui ne les
  charge pas, au choix des cartes aussi. Un aLoRA est refusé : il ne s'applique qu'après ses mots d'appel, deux ensemble
  font échouer chaque demande, et avec un LoRA ordinaire llama.cpp l'appliquerait partout. La page (`public/composants/
  loras.mjs`, `parametres/llm/loras.mjs` ; `GET /api/models/loras`) propose ceux des dossiers, ceux qui ne vont pas grisés.
  Un réglage des LoRA seul s'enregistre même pendant une réponse : le modèle les prend après le passage en cours. Leur empreinte (fichiers et forces) entre dans la conversation gardée et le début commun ; un fichier de place
  n'en disant rien, chaque place fait un jeton après la pose, sinon llama.cpp efface à la demande suivante ce qu'on y a repris.
  La tête MTP et un DFLASH devinent sans eux ; les réponses restent celles du modèle avec eux. Sur un mélange d'experts, un
  LoRA actif fait renoncer le cache d'experts à calculer en partie au processeur : vitesse à mesurer.
- **Un LoRA de LLM publié en safetensors** (lot 403 ; `axolithe-models/src/loras_llm/` : `livre`, `chantier`, `description` ;
  `routes/modeles/preparer.rs`, `runner/lora_to_gguf.py`) se prépare une fois en GGUF par le convertisseur de llama.cpp, sans une ligne changée,
  réseau fermé, à côté de l'original (`loras-llm` des données si son dossier ne s'écrit pas). Le GGUF porte l'empreinte de l'original et où sont
  ses poids : l'original changé, il se refait à la même place (au lancement pour le LLM du chat, à l'ouverture de sa page pour les autres) ; l'ancien sert d'ici là. Il
  s'écrit sous un nom de passage, noté avant (`en-cours.json`), et ne prend le sien qu'accepté par le modèle choisi (`Base::accepte`).
  Les réglages ne gardent que le chemin du GGUF : le moteur ne sait rien de l'original. Ce que llama.cpp n'applique pas se lit dans
  `adapter_config.json` et les noms des tenseurs, et se refuse. Sa force : llama.cpp fait alpha / rang avec un seul alpha par fichier ; rsLoRA
  (alpha / √rang) et les alphas par couche passent par l'alpha du fichier, puis par les poids B. Le `config.json` du modèle de départ se cherche à côté du
  LoRA, à côté du modèle, puis dans les dossiers de modèles : le convertisseur dit lequel a la même architecture et les mêmes tailles. Il ne se
  télécharge que sur un clic. La préparation prend `Lieu::Processeur`, seule. `POST /api/models/loras/prepare` (et `/cancel`) ; le fil `loras`
  dit où elle en est. Le Python est celui des créations : là où il ne s'installe pas (Mac, sans carte NVIDIA), la ligne le dit.
- **Plusieurs réponses à la fois** (`llama/places.rs`, 24/12) : une à onze places (`Moteur::places`), qui ne prennent que ce qui reste
  sur les cartes. Le modèle entier est placé de nouveau avec une réserve de plus (par place, un huitième du contexte choisi, au moins
  8 192 jetons ; rien à partir de 196 608, qu'une conversation n'emplit pas d'ordinaire) ; si autre chose que le partage des couches entre
  les cartes en change, ou si la dictée ou la voix installées y perdaient la leur (`llama/invites.rs`), une de moins est essayée. `contexte()` reste
  celui qui est choisi, le plafond de chaque réponse (`--kv-unified-per-slot`). Sur une carte, il lit par 512 jetons. Une seule, et la
  ligne de lancement de toujours : moteur sans `--kv-unified-preempt`, part au processeur, carte pas mesurée ou qui a débordé, dictée, voix.
  Un échec les retire les premières, avant le DFLASH et les couches (`constats.rs`), une carte pleine dès la première fois. Les vitesses ne s'apprennent que d'une réponse
  écrite seule, d'après le journal du moteur.
- Un modèle de chat arrêté l'écrit dans `journaux/moteur.log` avec sa raison (`llama/arret.rs`) : sans cela, une ouverture
  arrêtée s'y lit comme une ouverture bloquée.
- La mémoire d'un modèle est comptée par son moteur (`llama-fit-params`, `besoin.rs`) ; nos formules ne servent que
  s'il se tait. Ce qu'un moteur a déjà dit est retenu (`llama/retenues.rs`). À plusieurs places, ses tampons de calcul sont ceux
  d'une seule, au même contexte (`llama/comptes.rs`). Les cartes sont lues au calme : relues tant qu'elles rendent de la place, une
  seconde au plus (`llama/carte.rs`).
- En Automatique : le plus petit groupe de cartes qui suffit, une carte seule plutôt que deux, celle des créations en dernier.
  À un réglage neuf (contexte, llama.cpp, modèle), sa place n'est encore qu'estimée d'après son fichier, parfois de loin (une
  fenêtre glissante n'y compte pas : Glimmer) : une fois comptée par son moteur, pendant l'ouverture, ses cartes sont choisies
  de nouveau, d'après elle, avant le lancement (`preparation.rs`, 25/12). Jusqu'à 25 % des experts hors d'une carte seule,
  elle reste plus rapide que deux : c'est la règle de départ. Entre 12 et 50 %, chaque ordinateur mesure la sienne pendant
  l'usage ordinaire (`llama/part.rs`, `moteur-cartes.json`) : l'autre façon est essayée une fois, et la plus rapide reste. Une
  carte qu'un autre programme remplit à l'ouverture n'en est plus (`a_l_ouverture`, `profils::suffisent`) ; la réponse vaut
  jusqu'à la suivante.
- Sur les cartes qu'il reçoit, un modèle est compté avec toutes, puis sans la moins libre, jusqu'à la meilleure seule ; le
  meilleur compte est gardé (`moe/cartes.rs`), le processeur seul en dernier. Un modèle dense laisse une carte qui n'en
  tiendrait pas une couche. Une carte laissée ne reçoit rien (`CUDA_VISIBLE_DEVICES`), et n'est plus la sienne pour les
  créations (`Pose::cartes`).

### Les pièges déjà payés

- Les textes envoyés aux modèles se recopient au caractère près : une description d'outil « améliorée » a déjà fait
  baisser les bonnes réponses. Mesurer avec `rust/juge/banc/`, au moins huit tirages par cas.
- Le début d'une demande ne change pas d'un passage à l'autre, sinon le moteur relit toute la conversation. Le gabarit de
  Qwen4 y écrit la réflexion : un passage muet d'un tour qui réfléchit garde `enable_thinking` et envoie un budget nul
  (`conduite/muet.rs`), jamais `enable_thinking: false`.
  Un gabarit qui ne lit que `reasoning_effort` (Muse Glimmer, NemoChonk) refuse un mot qui n'est pas à lui : ses mots sont
  demandés au moteur à l'ouverture (`/apply-template`, `llama/ecoute.rs`, `axolithe_models::effort`), sans table par modèle. Chaque
  passage d'un tour dit celui de son niveau, le plus proche accepté (le plus faible entre deux) ; se taire est un budget nul,
  ou `none`/`off` s'il les a. Ces modèles seuls prennent le tirage de leur fichier, et ce qu'il n'en dit pas d'une fiche
  connue (`profils::tirage_conseille` : NemoChonk). Les autres reçoivent la requête d'avant.
- Une demande lâchée par la page va au bout : sans la couche du § 3, fermer la page au mauvais moment laissait la carte
  « occupée » pour toujours.
- Écrire avant d'annoncer : un tour qui se dit fini avant d'être écrit peut perdre une réponse.
- Le JSON venu de l'extérieur se lit par `axolithe_core::json::lire` : la moitié d'un emoji coupé faisait refuser tout un
  fichier.
- Un essai qui échoue une fois sur dix a montré deux fois un vrai défaut : le comprendre avant de le dire fragile.
- Ne pas juger une vitesse sur deux passages, surtout pendant une compilation.
- Une création payante se note avant l'envoi et n'est jamais renvoyée toute seule.
- Windows refuse parfois un renommage un court instant (antivirus) : les écritures réessaient.
