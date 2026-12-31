<p align="center"><a href="README.md">Read in English</a></p>

<p align="center"><img src="public/favicon.svg" width="72" alt="Logo d'Axolithe"></p>

<h1 align="center">Axolithe</h1>

<p align="center"><strong>Images, vidéos, sons, objets 3D, LLM et agents : un studio d'IA local, dans une seule application Windows.</strong><br>
Programme en Rust, moteur de création en Python, chat avec llama.cpp. Vos modèles, votre carte graphique, aucun abonnement.</p>

<p align="center"><a href="../../releases/latest"><strong>Télécharger pour Windows</strong></a> · <a href="#les-nombres">Les nombres</a> · <a href="#devenir-testeur">Devenir testeur</a> · <a href="#ce-qui-ne-marche-pas-encore-ou-na-pas-été-essayé">Ce qui ne marche pas encore</a></p>

<p align="center"><a href="docs/videos/peintre.mp4"><img src="docs/images/peintre.webp" width="720" alt="Une peintre dans une prairie en fleurs. Un papillon bleu quitte ses doigts tachés de peinture, traverse le champ et se pose sur sa toile."></a></p>

<p align="center"><em>Un seul plan de 8 secondes, en 1920 × 1088 avec le son, créé dans Axolithe 0.7.371 sur une RTX 3090 en 4 min 50 s, chargement du modèle compris. En 1344 × 768, modèle déjà chargé, la même demande prend 1 min 41 s. LTX 2.5 INT8, images de départ et d'arrivée par Krea 2. <a href="docs/videos/peintre.mp4">La voir avec le son</a>.</em></p>

<p align="center"><img src="docs/images/accueil.webp" width="900" alt="L'accueil d'Axolithe : une seule zone de saisie, où s'écrit un exemple de demande de vidéo"></p>

| 17 s | 72 s | Plus de 100 jetons/s | 1,2 s |
| :---: | :---: | :---: | :---: |
| la première image Krea 2, en 1024 × 1024, sur une RTX 3090 ; les suivantes, 9 à 11 s | une vidéo LTX 2.5 de 6 secondes avec le son, en 1344 × 768, sur une RTX 3090 | un LLM de 30 milliards sur une seule carte de 24 Go, avec le décodage spéculatif ; 39 sans | entre votre message dans une conversation neuve et le premier mot, avec un MoE de 35 milliards, après avoir fermé et rouvert l'application |

Les conditions de chaque mesure sont [plus bas](#les-nombres).

<p align="center"><img src="docs/images/conversation.webp" width="900" alt="Une conversation : la demande d'une photo de port de pêche avant l'aube, et l'image créée dessous"></p>

<table align="center">
<tr>
<td align="center"><img src="docs/images/port.webp" width="280" alt="Un port de pêche avant l'aube"><br>15 s</td>
<td align="center"><img src="docs/images/chien.webp" width="280" alt="Un border collie mouillé sur une falaise"><br>18 s</td>
<td align="center"><img src="docs/images/potiere.webp" width="280" alt="Une potière à son tour"><br>17 s</td>
</tr>
<tr>
<td align="center"><img src="docs/images/rue.webp" width="280" alt="Une vieille rue, la nuit, sous la pluie"><br>14 s</td>
<td align="center"><img src="docs/images/mains.webp" width="280" alt="Des mains usées réparent un filet"><br>15 s</td>
<td align="center"><img src="docs/images/figues.webp" width="280" alt="Trois figues mûres sur une ardoise mouillée"><br>16 s</td>
</tr>
</table>

<p align="center"><em>Six images Krea 2, avec le temps affiché par Axolithe : 8 étapes, environ un million de pixels, RTX 3090, modèle déjà chargé, aucun modèle de chat ouvert (0.7.371). Les deux dernières sont recadrées ici. Personne n'est réel sur ces images. Toutes les images et les vidéos de cette page sont créées par Axolithe ; les conversations montrées sont des exemples.</em></p>

## Une nouvelle conversation démarre vite

Avant de répondre, le modèle doit lire environ 11 500 jetons de consignes et d'outils. Axolithe les lui fait lire une fois, garde son état sur le disque (environ 340 Mo) et le lui rend en moins de 0,4 s. C'est comme un marque-page : vous fermez l'application, vous la rouvrez, et le modèle reprend juste après les consignes.

| Premier mot d'une conversation neuve | Qwen 4 35B | Muse Glimmer 30B |
| --- | --- | --- |
| La toute première fois | 4,1 s | 9,1 s |
| Après avoir fermé et rouvert Axolithe | **1,2 s** | **1,7 s** |

<sub>0.7.371, le 27 décembre 2026, une mesure de chaque, cartes réservées. Compté une fois le modèle chargé, ce qui prend environ 20 s. Qwen 4 est sur les deux cartes, Glimmer sur la RTX 3090.</sub>

## Les nombres

Mesurés le 27 décembre 2026, sauf mention, sur une **RTX 3090** (24 Go, limitée à 280 W) et une **RTX 4070 SUPER** (12 Go, en PCIe 4.0 ×4), sous Windows 11. « Avant » veut toujours dire une version précédente d'Axolithe : aucun autre logiciel n'a été mesuré.

### Créer

| Création | Carte | Résultat | Version |
| --- | --- | --- | --- |
| Krea 2 Turbo INT8, 1024 × 1024, 8 étapes | RTX 3090 | **17 s** la première image, puis 9 à 11 s | 0.7.362 |
| La même | RTX 4070 SUPER | **19 s** la première image, puis 11 à 13 s | 0.7.362 |
| LTX 2.5 INT8, 1344 × 768, 6 secondes et le son | RTX 3090 | **72 s** | 0.7.362 |
| Agrandir de 768 à 3 072 pixels de côté, UltraSharp V2 | RTX 4070 SUPER | 4,8 Gio de mémoire graphique au plus ; 0,35 Gio avec sa version légère | 0.7.369 |
| Convertir LTX 2.5 du BF16 à l'INT8, dans le Lab | | **de 39 à 20 Gio en 2 min 12 s** | 0.7.370 |
| Réduire Qwen 4 35B A3B pour 24 Go et 128 K, depuis le dossier publié | RTX 3090 | **dix minutes**, étude comprise ; un écart à l'original 36 % plus petit que celui d'un Q4_K_M | 0.7.376 |

<details><summary>Conditions</summary>

- **C'est le temps du moteur seul** : déjà démarré, modèle pas encore chargé, chat fermé. Le temps affiché par l'application compte aussi la préparation : il est plus long.
- **Krea 2** : la première image charge le modèle ; les suivantes ont un nouveau texte (11 et 13 s) ou le même (9 et 11 s). Sans enrichir le prompt, comme Axolithe le fait pour un prompt déjà détaillé.
- **LTX 2.5** : modèle distillé, 145 images à partir d'une image de début, 8 étapes puis un affinage en pleine taille. Une mesure.
- **Qwen 4** : l'écart est la divergence de Kullback et Leibler avec l'original en 16 bits, sur 138 morceaux de 512 tokens, 23 sortes de textes que l'étude n'a pas lus. Face à un Q4_K_M fait par llama.cpp avec les mêmes notes. La version prend 20,3 Go sur la carte contre 22,0, et 42,1 sur le disque contre 36,1 ; elle écrit 11 % moins vite (128 tokens par seconde contre 144). Une version écrite apprend en plus de l'original (depuis la 0.7.379), ou plus tard, quand vous le demandez (depuis la 0.7.380) : ce temps n'est pas compté ici.
- Les temps de la 0.7.362 ont été pris cartes réservées, sans vérifier que le reste de l'ordinateur était au repos. Celui de la conversion (0.7.370) a été pris au calme.

</details>

<p align="center"><img src="docs/images/studio.webp" width="900" alt="Le Studio : la demande à gauche, la vidéo au milieu, les prises à droite, la bobine en bas"></p>

### Discuter, et faire travailler des agents

| LLM | Cartes | Écriture | Contexte ouvert |
| --- | --- | --- | --- |
| Muse Glimmer 1.5 30B, INT4, avec son modèle DFLASH (décodage spéculatif) | RTX 3090 seule | **102 à 123 jetons/s** ; 134 à 210 en recopiant un texte | 262 144 |
| Le même, sans DFLASH | RTX 3090 seule | 39 jetons/s ; 36 à 37 en recopiant | 262 144 |
| Qwen 4 35B-A3B (MoE), Q4_K_M | RTX 3090 et RTX 4070 SUPER | **90 à 98 jetons/s** ; 95 à 106 en recopiant ; lit à environ 3 000 jetons/s | **524 288** |

| À plusieurs, et dans la durée | Résultat | Version |
| --- | --- | --- |
| Dix conversations neuves, lancées à la même seconde | dix réponses en **17 s** avec Qwen 4 (deux cartes), en **27 s** avec Glimmer | 0.7.349, le 26/12 |
| Reprendre une longue conversation après une deuxième image | **450 jetons relus sur 20 922** | 0.7.370, et 450 sur 20 095 en 0.7.371 |
| Interface au repos, écran à 240 Hz | **33 images dessinées par seconde**, 238 avant : la carte reste à vos modèles | 0.7.362 |

<details><summary>Conditions</summary>

- llama.cpp b13712 avec CUDA, modèles au format GGUF (pour Qwen 4, une variante du modèle), contexte gardé en 8 bits, ordinateur au calme.
- **Écriture** : un texte libre d'environ 200 mots, puis un même passage recopié trois fois. Recopier est le cas le plus favorable au décodage spéculatif : le premier nombre ressemble plus à une vraie réponse.
- **Glimmer** : les nombres vont de la version 0.7.362 à la 0.7.371, mesurées le même soir. Sans DFLASH : une version de développement qui ne le chargeait pas, deux passages recopiés, le même soir.
- **Qwen 4** : les nombres vont de la version 0.7.362 à la 0.7.371, le même soir. Un passage recopié sur douze est tombé à 49 jetons/s, sans que nous sachions pourquoi.
- **Contexte** : c'est la place ouverte. La vitesse est mesurée après la lecture d'environ 14 000 à 18 000 jetons, pas avec un contexte plein.
- **Dix conversations** : avec un modèle qui a déjà servi une fois. À sa toute première ouverture, Glimmer a mis 93 s.
- **Après une création** : dans un essai sur deux, la première image a fait tout relire (19 039 jetons). Corrigé depuis.

</details>

<p align="center"><img src="docs/images/tableau.webp" width="900" alt="Une réponse du Chat : un tableau qui compare BF16, INT8 et Q4_K_M, avec sa vitesse d'écriture dessous"></p>

### Avant chaque version

**2 957 essais** du programme Rust, **2 103** de la page, **918** du moteur de création (dont 50 sautés sur notre machine) et **609 étapes** d'interface rejouées dans un navigateur (0.7.371).

À graine égale, 14 créations ont été refaites avec deux versions (la 0.7.362 et une version de développement) : les images et les vidéos sont identiques au pixel. Seul le son de LTX 2.5 varie un peu, d'une fois à l'autre.

## Ce qu'il sait faire

- **Créer en parlant.** Demandez en français : Axolithe propose le modèle, le format et la durée, vous changez ce que vous voulez, puis vous lancez. Une création refusée ou ratée garde ses réglages.
- **Créer à la main, dans le Studio.** Vidéo, image, son ou objet 3D, avec vos images de départ et une file d'attente. Une prise se modifie, s'anime, s'agrandit ; une vidéo devient plus fluide.
- **Faire un film, plan par plan.** Un plan raté se refait seul. La bobine se lit et s'exporte.
- **Bouger la caméra** autour du sujet, à la souris ou au clavier, avec les modèles qui le permettent.
- **Confier un travail à un agent.** Il lit, cherche, écrit et modifie des fichiers, lance des commandes, cherche sur le web et partage le travail entre des sous-agents pendant que vous lui parlez. Il lit Word, Excel, PowerPoint et PDF, et suit `AGENTS.md` ou `CLAUDE.md`. Chaque étape se relit ; un clic remet vos fichiers comme avant.
- **Le brancher à vos outils.** Extensions **MCP** et **skills** (`SKILL.md`, le format ouvert).
- **Dessiner une page ou un écran** : du vrai HTML, vivant, dans la conversation. Chaque version est gardée.
- **Réduire un modèle, dans le Lab.** Un modèle de chat en 16 bits (un GGUF, ou le dossier publié), ou en Q8 quand on ne le trouve qu'ainsi, devient une version faite pour votre carte. Axolithe l'étudie, garde plus de bits là où la réponse en dépend, et place sa version parmi celles que l'on trouve en ligne. Un modèle d'image ou de vidéo devient une version INT8. La page dit avant si elle tiendra.
- **Se souvenir.** Axolithe retient ce que vous dites de durable. Vous voyez, corrigez, oubliez, ou coupez le tout.
- **Dicter.** Le modèle (2,6 Go) s'installe d'un clic et le son reste sur votre ordinateur.
- **Tout retrouver** dans les Archives, par prompt, modèle, conversation ou bobine.

<p align="center"><img src="docs/images/lab.webp" width="900" alt="Le Lab : Qwen 4 en trois dimensions, une tour par partie, un étage par bit, et sa version réduite à côté de celles que l'on trouve en ligne"></p>

## Installer

**Windows**

1. Téléchargez `Installer-Axolithe-<version>-windows-x86_64.exe` sur la [page de la dernière version](../../releases/latest). Il pèse environ 57 Mo.
2. Lancez-le. Il propose un dossier, installe, et télécharge les moteurs utiles à votre ordinateur. Coupé, il reprend où il en était. Le Studio (images, vidéos, sons, 3D : 2,1 Go de plus) s'ajoute ici, ou plus tard dans Axolithe avec le « + », en haut à droite.
3. Windows peut afficher « Windows a protégé votre ordinateur », car le programme n'est pas signé par un certificat Windows. Cliquez sur « Informations complémentaires », puis « Exécuter quand même ».

**Linux** (x86_64, WebKitGTK 4.1) : téléchargez `Installer-Axolithe-<version>-linux-x86_64.tar.gz`, extrayez-le, puis lancez `Installer Axolithe.sh` (clic droit, « Exécuter comme un programme », ou dans un terminal). S’il manque WebKitGTK, il dit quoi installer.

**Mac** (puce Apple) : **version d’essai, jamais ouverte sur un vrai Mac par nous.** Ouvrez `Installer-Axolithe-<version>-macos-aarch64.dmg` et lancez l’application une fois ; macOS la bloque, faute de certificat Apple. Ouvrez alors Réglages Système, Confidentialité et sécurité, descendez, cliquez sur « Ouvrir quand même », puis sur « Ouvrir ». La création d’images et de vidéos ne marche pas encore sur Mac.

Pour vérifier le fichier Windows avant de le lancer, dans PowerShell :

```powershell
Get-FileHash .\Installer-Axolithe-<version>-windows-x86_64.exe -Algorithm SHA256
```

Comparez le résultat (sans tenir compte des majuscules) avec l'empreinte donnée sur la page de la version, sous « Vérifier le fichier ».

### La machine qu'il faut

| | |
| --- | --- |
| **Système** | Windows 64 bits. La fenêtre utilise WebView2, le composant de Microsoft Edge. |
| **Créer sur l'ordinateur** | Une carte NVIDIA, RTX 20 ou plus récente, avec un pilote à jour. Aucun minimum de mémoire n'est établi : il dépend du modèle et de la taille demandée. |
| **Sans carte NVIDIA** | Le chat tourne sur le processeur. Images, vidéos et sons peuvent se créer en ligne, avec un compte payant. |
| **Disque** | Plusieurs Go pour les bibliothèques de création, puis les modèles, souvent de 5 à 60 Go chacun. |

### Mettre à jour

« Mettre à jour », en bas à gauche des Paramètres. Axolithe attend la fin d'une création, redémarre et revient où vous étiez. Il n'accepte qu'une version signée. Une version qui ne sait pas encore se mettre à jour seule le dit sur sa page : la suivante s'installe avec son installeur, par-dessus, sans rien perdre.

## Devenir testeur

Axolithe n'a été mesuré que sur deux cartes. **La vôtre nous apprendra quelque chose**, surtout si c'est :

- une vraie carte de **8 Go**, ou une autre RTX 20, 30, 40 ou 50 ;
- une carte **AMD ou Intel**, pour le chat ;
- un ordinateur où vous branchez une vraie extension **MCP** ou vos propres **skills**.

Installez-le, créez une image Krea 2 en 1024 × 1024, puis [ouvrez un ticket](../../issues/new) avec votre carte et sa mémoire, la version d'Axolithe, le modèle, la taille, et le temps affiché avec l'image. Un échec nous sert autant qu'un record. Un ticket est public : relisez ce que vous y joignez, un journal peut contenir des noms de fichiers ou de dossiers.

### Ce qui ne marche pas encore, ou n'a pas été essayé

- **Cartes de 8 Go** : jamais essayé sur une vraie. Sur une RTX 4070 SUPER réduite à 7 Gio, une image a marché. Plusieurs à la suite, ce n'est pas encore prouvé.
- **L'interface est en français seulement.**
- **Linux** : la création n’a pas été essayée sur une vraie carte. **Mac : version d’essai, jamais ouverte sur un vrai Mac par nous**, sans création d’images ni de vidéos.
- **AMD et Intel** : pas de création sur l'ordinateur. Le chat avec ces cartes n'a pas été essayé.
- **MCP et skills** : nouveau. Essayés avec des modèles locaux de 9B et de 30B : aucune extension n'est lancée ni appelée sans votre accord. Aucune extension d'un autre éditeur n'a encore été essayée. Un petit modèle ne pense pas toujours seul à un skill : nommez-le.
- **Le Lab** : pour les modèles de chat, trois familles essayées de bout en bout (Qwen 3.5, Qwen 4, SmolLM3). Sa recette, TRESSE, demande une carte NVIDIA RTX 20 ou plus récente ; sans elle, l'outil de llama.cpp prend la suite, plus lentement et moins près de l'original. Les modèles d'image et de vidéo restent en 8 bits.
- **La création en ligne** n'a été essayée que contre de faux services.
- **LTX 2.5 en qualité finale** échoue avec une durée de 9 images.

## Les modèles

Aucun modèle n'est fourni. À l'installation, Axolithe propose un modèle de chat adapté à votre carte. Pour un modèle de création qu'il connaît, il propose de télécharger les fichiers manquants chez leur éditeur. Rien ne part sans votre clic, et une licence qui pose des conditions est montrée avant.

| Sorte | Modèles pris en charge |
| --- | --- |
| Images | Krea 2, MOSS Image, Qwen-Image-Edit |
| Vidéos | LTX 2.5, MiniMax H3, pi H3, Wan 2.2, Wan 2.2 Caméra, Wan 2.1 SCAIL-2 (remplacer un personnage) |
| Sons | ACE-Step 1.5 (musique), MOSS-SoundEffect v2 (bruitages) |
| Objets 3D | TRELLIS, TRELLIS.2 |
| Agrandir, fluidifier | SeedVR2, Real-ESRGAN, UltraSharp V2, DAT, HAT, SPAN, Compact ; RIFE |
| Chat | vos modèles au format GGUF, avec llama.cpp. L'assistant a besoin d'un modèle qui sait appeler des outils. |

Chaque modèle garde sa licence. Certaines limitent l'usage commercial ou les pays. MiniMax H3 n'est pas licencié dans l'Union européenne, au Royaume-Uni, en Corée du Sud ni aux États-Unis. Lisez le [tableau des licences](THIRD_PARTY_NOTICES.md#models).

Vous êtes responsable des modèles que vous utilisez, convertissez ou publiez avec Axolithe, et du respect de leur licence.

## Vos données

**Sur l'ordinateur :** les créations, les conversations, les souvenirs et les réglages. Avec un modèle de chat local et des créations locales, vos demandes sont traitées sur place. Le serveur d'Axolithe n'écoute que sur `127.0.0.1`.

**Ce qu'Axolithe va chercher en ligne :** ses mises à jour, les moteurs et bibliothèques à installer, et les modèles que vous demandez à télécharger.

**Ce qui peut partir, selon vos choix :**

- Un modèle en ligne (ChatGPT, Claude, OpenRouter ou un autre service compatible) reçoit vos messages, les images jointes ou montrées au modèle, une copie réduite de vos créations s'il voit les images, les consignes du projet (`AGENTS.md`), ce que l'agent lit dans vos fichiers, les souvenirs utiles et ce qu'il retrouve dans vos anciennes conversations.
- La création en ligne (OpenRouter, Runware) reçoit la demande. Elle est payante.
- La recherche web de l'agent passe par le service Exa. Une clé Exa est facultative.
- Une extension reçoit ce que votre modèle lui envoie.
- Les pages que l'agent lit et les commandes qu'il lance peuvent aussi accéder au réseau.

Les clés et les comptes sont gardés dans le coffre du système.

**Ce qui demande votre accord.** Vous choisissez un niveau pour chaque fournisseur de chat :

- « Toujours demander » : seule la lecture dans le dossier du projet est libre. C'est le réglage de départ d'un modèle en ligne.
- « Dans le dossier » : lire est libre partout sur l'ordinateur, écrire l'est dans le dossier du projet, une commande qui modifie demande. C'est le réglage de départ d'un modèle local.
- « Tout autoriser » : l'agent ne demande plus rien, extensions comprises. À choisir en connaissance de cause.

Pour les créations locales, rien ne part sans votre clic (« Créer », « Autoriser »), sauf si vous choisissez « Tout autoriser ». Une création en ligne demande toujours, avec son prix.

## Venir de l'ancienne version

L'ancienne version, écrite en Node, ne passe pas toute seule à celle-ci. Lancez l'installeur. Il cherche l'ancien dossier par son raccourci et montre ce qu'il contient. S'il ne le trouve pas : « Modifier », puis « Localiser » à la ligne « Ancienne version ».

Un dossier mis à jour par `git pull` n'a plus l'ancien programme. Vos conversations, créations et modèles y sont toujours : l'installeur les reprend. Pour garder l'ancien, dans ce dossier : `git fetch --tags`, puis `git checkout v0.6.947`.

Il reprend les conversations, les prises, les références, les bobines, les réglages, les corbeilles et les clés. L'ancien dossier n'est pas modifié. Les créations et les pièces jointes sont copiées : prévoyez la place. Vos modèles peuvent rester dans l'ancien dossier.

## Compiler soi-même

Il faut Rust stable (1.89 au moins), Node.js 22 et les outils de compilation C++ de Visual Studio. Depuis la racine du dépôt :

```sh
cargo run --manifest-path rust/Cargo.toml -p axolithe
cargo test --manifest-path rust/Cargo.toml --workspace
node --test tests/*.mjs
node rust/outils/fabriquer.mjs
```

La dernière commande fabrique l'installeur dans `rust/target/paquet/`. Les choix techniques sont dans [rust/ARCHITECTURE.md](rust/ARCHITECTURE.md).

## Licence et crédits

**Code ouvert à la lecture, libre pour un usage non commercial.** Axolithe est publié sous [PolyForm Noncommercial 1.0.0](LICENSE) : usage, modification et partage libres pour tout usage non commercial. Un usage commercial demande une autorisation. Ce n'est pas une licence « open source » au sens de l'OSI.

Les [conditions d'utilisation](TERMS.fr.md) tiennent en une page : Axolithe est un outil, vous choisissez ce que vous en faites, et vous en êtes responsable. Un modèle fait avec TRESSE, la recette du Lab, se publie librement, à condition de citer Axolithe.

Les moteurs, bibliothèques, polices et modèles gardent leurs licences : voir [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Le chat local utilise [llama.cpp](https://github.com/ggml-org/llama.cpp). TRESSE, la recette du Lab, tresse des méthodes publiées : [GPTQ](https://arxiv.org/abs/2210.17323), [Schur Replay](https://arxiv.org/abs/2609.36654), [QuantEase](https://arxiv.org/abs/2309.01885) et, une fois la version écrite, l'apprentissage des seules échelles de ses blocs sur les réponses de l'original ([EfficientQAT](https://arxiv.org/abs/2407.11062), [distillation](https://arxiv.org/abs/1503.02531)).
