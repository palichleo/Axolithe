/**
 * Paramètres › Lab (maquette du 27/12) : un modèle d'origine, une taille, ce que sa conversion donnera, puis la conversion.
 *
 * La page ne compte rien : `POST /api/lab/preview` lui dit d'un coup chaque taille de la glissière, et les couches du fichier.
 * Ses blocs sont posés une fois ; `peindre` n'y change que des mots et des barres, aucun ne bouge.
 */
import { bouton } from '../composants/bouton.mjs';
import { glissiere } from '../composants/glissiere.mjs';
import { ouvrirMenu } from '../composants/menu.mjs';
import { eteindre, eteint, icone, noeud } from '../composants/noeud.mjs';
import { courbeDesTailles, lesCouches } from './lab-dessin.mjs';

const GO = 2 ** 30,
  INSECABLE = '\u00a0',
  nombre = v => v.toLocaleString('fr-FR', { maximumFractionDigits: 1 }),
  /** « 19,6 Go », « 3 min » : une unité ne quitte jamais son nombre. */
  avec = (v, unite) => (typeof v === 'number' ? nombre(v) : v) + INSECABLE + unite,
  go = octets => avec(octets / GO, 'Go'),
  duree = secondes => (secondes < 60 ? avec(Math.max(5, 5 * Math.ceil(secondes / 5)), 's') : avec(Math.ceil(secondes / 60), 'min')),
  GENRES = { image: ['Image', 'cree'], video: ['Vidéo', 'film'], audio: ['Son', 'son'], object: ['3D', 'objet'] },
  NOUVEAU = ['Nouveau pour Axolithe', 'objet'],
  /** Les tailles des cartes courantes, en Go : ce que la liste propose, et ce qui est écrit sous la glissière. */
  COURANTES = [8, 12, 16, 24, 32, 48],
  /** La note d'une taille, de 0 à 3 (le serveur) : dans le résultat, et dans la liste. */
  QUALITES = ['Trop loin de l’original', 'La différence se voit', 'Très proche de l’original', 'Comme l’original'],
  EN_BREF = ['trop petit', 'ça se voit', 'très proche', 'comme l’original'],
  EN_COURS = 'La conversion est en cours.',
  PARTEZ = 'Vous pouvez quitter la page.',
  SANS_CARTE = 'Axolithe n’a pas trouvé la mémoire de votre carte graphique.';

/**
 * `api(route, demande)` : le serveur. `choisir()` : le chemin d'un fichier choisi par la fenêtre du système, '' si l'on renonce.
 * `change()` : un modèle a pris sa nouvelle version.
 */
export function setupLab({ page, avance, api, choisir, change = () => {} }) {
  /**
   * Ce que la page sait. `lu` : le modèle choisi, tel que le serveur le prévoit. `refus` : un fichier qui ne se convertit pas, ses
   * deux phrases. `auto` : la taille suit la première carte. `original` : '', demande (« pour de bon ? ») ou parti. `echec` : ce qui
   * n'a pas marché, dit à la place du résultat jusqu'au geste suivant.
   */
  const S = { lu: null, refus: null, auto: true, taille: 12, carte: 0, fichiers: [], travail: null, original: '', rendu: 0, echec: '' };
  let demandes = 0;
  const lire = async (route, demande) => (await api(route, demande)).json(),
    enCours = () => S.travail?.state === 'running',
    chemin = () => S.lu?.file.path ?? '',
    phase = () => {
      if (!S.lu) return S.refus ? 'refus' : 'vide';
      if (enCours() && S.travail.path === chemin()) return 'cours';
      return place()?.made && place().fits !== false ? 'fini' : 'pret';
    },
    /** Ce que donne la taille choisie. */
    place = () => (S.auto ? S.lu.forecast : S.lu.forecast.sizes.find(une => une.go === S.taille)),
    /** Le fichier converti, tel que la liste du serveur le connaît. */
    converti = () => S.fichiers.find(un => un.path === place()?.made);

  // ---------------------------------------------------------------------------------------------- choisir un modèle
  /** Les originaux de cet ordinateur, puis un autre fichier. */
  function choisirUnModele(ancre, aligne) {
    const originaux = S.fichiers.filter(un => un.method);
    if (!originaux.length) return void unAutreFichier();
    ouvrirMenu(
      ancre,
      [
        ...originaux.map(un => ({
          mot: nomDans(originaux, un),
          icone: (GENRES[un.kind] ?? NOUVEAU)[1],
          note: go(un.bytes),
          bulle: un.file,
          choisi: un.path === chemin(),
          action: () => void prendre(un.path),
        })),
        null,
        { mot: 'Un autre fichier', icone: 'dossier', action: () => void unAutreFichier() },
      ],
      { nom: 'Vos modèles d’origine', aligne },
    );
  }
  /** Son nom, avec sa version quand deux portent le même. */
  const nomDans = (liste, un) => (liste.filter(autre => autre.name === un.name).length > 1 && un.version ? `${un.name} · ${un.version}` : un.name);
  async function unAutreFichier() {
    try {
      const choisi = await choisir();
      if (choisi) await prendre(choisi);
    } catch (erreur) {
      echouer(erreur);
    }
  }
  /** Prend ce fichier : sa prévision, ou pourquoi il ne se convertit pas. */
  async function prendre(chemin) {
    const numero = ++demandes;
    try {
      const lu = await lire('lab/preview', { path: chemin });
      if (numero !== demandes) return;
      Object.assign(S, lu.forecast ? { lu, refus: null } : { lu: null, refus: lu.file.why }, { original: '', echec: '' });
      if (S.lu) calerLaTaille();
    } catch (erreur) {
      if (numero !== demandes) return;
      S.lu = null;
      S.refus = { title: erreur.message, said: 'Déposez-en un autre.' };
    }
    peindre();
  }
  /** « Automatique » dit la taille de la carte ; sans carte connue, la taille reste à choisir. */
  function calerLaTaille() {
    S.carte = S.lu.forecast.card ? Math.round(S.lu.forecast.card / GO) : 0;
    if (!S.carte) S.auto = false;
    if (S.auto) S.taille = S.carte;
  }
  function echouer(erreur) {
    S.echec = erreur.message;
    if (!S.lu) S.refus = { title: erreur.message, said: 'Déposez-en un autre.' };
    peindre();
  }
  /** Une demande au serveur ; ce qui n'a pas marché se lit à la place du résultat. */
  const demander = async (route, demande, suite) => {
    S.echec = '';
    try {
      await suite(await lire(route, demande));
    } catch (erreur) {
      S.echec = erreur.message;
    }
    peindre();
  };
  const regler = neufs => {
    if (enCours()) return;
    Object.assign(S, { echec: '', original: S.original === 'demande' ? '' : S.original }, neufs);
    peindre();
  };

  /**
   * Un fichier déposé : la page ne connaît que son nom et son poids. Celui de ses dossiers se reconnaît ; un autre se choisit par la
   * fenêtre du système.
   */
  function recevoir(zone) {
    let dedans = 0;
    const allumer = oui => zone.classList.toggle('dessus', oui && !enCours());
    zone.addEventListener('dragenter', evenement => {
      evenement.preventDefault();
      dedans++;
      allumer(true);
    });
    zone.addEventListener('dragover', evenement => evenement.preventDefault());
    zone.addEventListener('dragleave', () => {
      dedans = Math.max(0, dedans - 1);
      if (!dedans) allumer(false);
    });
    zone.addEventListener('drop', evenement => {
      evenement.preventDefault();
      evenement.stopPropagation();
      dedans = 0;
      allumer(false);
      const [fichier] = evenement.dataTransfer?.files ?? [];
      if (!fichier || enCours()) return;
      if (!/\.(safetensors|gguf)$/i.test(fichier.name)) {
        Object.assign(S, { lu: null, refus: { title: `${fichier.name} n’est pas un modèle`, said: 'Axolithe lit les fichiers .safetensors et .gguf.' } });
        return void peindre();
      }
      const connu = S.fichiers.find(un => un.file === fichier.name && un.size === fichier.size);
      void (connu ? prendre(connu.path) : unAutreFichier());
    });
    return zone;
  }

  // ---------------------------------------------------------------------------------------------- sans modèle : la zone de dépôt
  const depotTitre = noeud('p', { classe: 'lab-depot-titre' }),
    depotDit = noeud('p', { classe: 'lab-depot-dit' }),
    prendreUn = bouton({ mot: 'Choisir un modèle', action: () => choisirUnModele(prendreUn, 'center') }),
    // Un bloc de quinze carrés, ceux du logo : il en manque un, juste sous celui qui arrive. Refusé, le bloc est déjà plein.
    boite = noeud(
      'span',
      { classe: 'lab-boite', 'aria-hidden': 'true' },
      noeud('i', { classe: 'lab-tombe' }),
      ...Array.from({ length: 15 }, (_, i) => noeud('i', { classe: i === 2 ? 'lab-trou' : '' })),
    ),
    depot = recevoir(noeud('div', { classe: 'lab-carte lab-depot' }, boite, depotTitre, depotDit, prendreUn));
  function peindreDepot() {
    depot.dataset.phase = phase();
    depotTitre.textContent = S.refus?.title ?? 'Déposez un modèle';
    depotDit.textContent = S.refus?.said ?? 'Axolithe en fera la meilleure version pour votre carte.';
  }

  // ---------------------------------------------------------------------------------------------- le modèle
  const signe = noeud('span', { classe: 'lab-signe' }),
    nom = noeud('p', { classe: 'lab-titre' }),
    dit = noeud('p', { classe: 'lab-dit petit' }),
    gestesModele = noeud('div', { classe: 'lab-gestes' }),
    changer = bouton({ mot: 'Changer', action: () => choisirUnModele(changer) }),
    blocModele = recevoir(noeud('div', { classe: 'lab-carte lab-modele' }, signe, noeud('div', { classe: 'lab-qui' }, nom, dit), gestesModele));
  function peindreModele(ici) {
    const un = S.lu.file,
      [genre, dessin] = GENRES[un.kind] ?? NOUVEAU,
      fini = ici === 'fini';
    if (signe.dataset.icone !== dessin) {
      signe.dataset.icone = dessin;
      signe.replaceChildren(icone(dessin, 'grande'));
    }
    nom.textContent = un.name;
    nom.dataset.tip = un.path;
    dit.textContent = [genre, go(un.bytes), un.precision].filter(Boolean).join(' · ');
    eteindre(changer, ici === 'cours' ? EN_COURS : '');
    poser(gestesModele, [ici, S.original, S.rendu, un.path, un.used, ici === 'cours'].join('|'), () => {
      if (!fini) return [changer];
      if (S.original === 'demande')
        return [
          noeud('span', { classe: 'lab-demande', texte: 'Supprimer l’original pour de bon ?' }),
          bouton({ mot: 'Annuler', sorte: 'doux', action: () => regler({ original: '' }) }),
          bouton({ mot: `Supprimer ${go(un.bytes)}`, action: supprimer }),
        ];
      if (S.original === 'parti') return [noeud('span', { classe: 'lab-demande', texte: `Original supprimé, ${go(S.rendu)} libérés` }), changer];
      return [
        bouton({
          mot: `Supprimer l’original et libérer ${go(un.bytes)}`,
          sorte: 'doux',
          action: () => regler({ original: 'demande' }),
          eteint: un.used ? 'Axolithe s’en sert encore : choisissez d’abord « L’utiliser ».' : '',
        }),
        changer,
      ];
    });
  }
  const supprimer = () =>
    demander('lab/original', { path: chemin() }, async ({ freed }) => {
      Object.assign(S, { original: 'parti', rendu: freed });
      await relireLaListe();
    });

  // ---------------------------------------------------------------------------------------------- la taille
  const courbe = courbeDesTailles(),
    tirer = glissiere({ nom: 'Taille, en Go', dit: null, large: true, bouge: taille => regler({ auto: false, taille }) }),
    marques = COURANTES.map(taille => noeud('button', { classe: 'lab-marque', type: 'button', tabindex: -1, texte: taille, onclick: () => regler({ auto: false, taille }) })),
    regle = noeud('div', { classe: 'lab-regle' }, courbe.element, tirer, ...marques),
    combien = noeud('b'),
    nombreDit = noeud(
      'button',
      { classe: 'lab-nombre', type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false', onclick: choisirLaTaille },
      combien,
      noeud('span', {}, 'Taille', icone('chev', 'petite')),
    ),
    automatique = noeud(
      'button',
      { classe: 'lab-auto', type: 'button', onclick: () => !eteint(automatique) && regler({ auto: true, taille: S.carte }) },
      noeud('i'),
      'Automatique',
    ),
    blocTaille = noeud(
      'div',
      { classe: 'lab-carte lab-taille' },
      noeud('div', { classe: 'lab-reglage' }, regle, noeud('div', { classe: 'lab-valeur' }, nombreDit, automatique)),
    );
  /** Les tailles courantes que la glissière atteint. */
  const courantes = () => S.lu.forecast.sizes.filter(une => COURANTES.includes(une.go));
  function choisirLaTaille() {
    if (enCours()) return;
    ouvrirMenu(
      nombreDit,
      courantes().map(une => ({ mot: avec(une.go, 'Go'), note: EN_BREF[une.quality], choisi: une.go === S.taille, action: () => regler({ auto: false, taille: une.go }) })),
      { nom: 'Taille', aligne: 'center' },
    );
  }
  function peindreTaille(ici) {
    const { sizes } = S.lu.forecast,
      [premiere, derniere] = [sizes[0].go, sizes.at(-1).go],
      taille = Math.min(derniere, Math.max(premiere, S.taille)),
      fige = ici === 'cours',
      ou = courbe.montrer(sizes, taille, place());
    Object.assign(tirer.saisie, { min: premiere, max: derniere, disabled: fige });
    tirer.mettre(taille);
    tirer.saisie.setAttribute('aria-valuetext', avec(S.taille, 'Go'));
    marques.forEach((marque, i) => {
      marque.hidden = COURANTES[i] > derniere;
      marque.style.left = ou(COURANTES[i]) + 'px';
      marque.classList.toggle('ici', COURANTES[i] === S.taille);
    });
    combien.replaceChildren(String(S.taille), noeud('small', { texte: INSECABLE + 'Go' }));
    nombreDit.setAttribute('aria-label', `Taille : ${avec(S.taille, 'Go')}`);
    automatique.setAttribute('aria-pressed', String(S.auto));
    eteindre(automatique, S.carte ? '' : SANS_CARTE);
    if (S.carte) automatique.dataset.tip = `La mémoire de votre première carte graphique, ${avec(S.carte, 'Go')}.`;
    blocTaille.classList.toggle('fige', fige);
    if (fige) blocTaille.dataset.tip = EN_COURS;
    else delete blocTaille.dataset.tip;
  }

  // ---------------------------------------------------------------------------------------------- le résultat
  const titre = noeud('p', { classe: 'lab-titre' }),
    suite = noeud('p', { classe: 'lab-dit' }),
    temps = noeud('span', { classe: 'lab-temps' }),
    gestes = noeud('div', { classe: 'lab-gestes' }),
    couches = lesCouches({ dire: go }),
    blocResultat = noeud('div', { classe: 'lab-carte' }, noeud('div', { classe: 'lab-phrase' }, noeud('div', { classe: 'lab-qui' }, titre, suite), temps, gestes), couches.element);
  /** Ce qui se dit et se fait dans cet état : `{ titre, dessous, temps, gestes }`, chaque geste décrit comme un `bouton`. */
  function resultat(ici) {
    const { file, forecast, layers } = S.lu,
      p = place(),
      carte = S.auto ? 'votre carte' : `une carte de ${avec(S.taille, 'Go')}`,
      convertir = (raison = '') => ({ mot: 'Convertir', sorte: raison ? 'creux' : 'clair', eteint: raison, action: lancer }),
      // Un modèle qu'Axolithe ne sait pas faire tourner : ses poids seulement, jamais où il tiendra.
      dessous = [`${go(converti()?.bytes ?? forecast.bytes)} au lieu de ${nombre(file.bytes / GO)}`, { fort: QUALITES[p?.quality ?? 3] }, { mot: 'estimation', bulle: file.runs ? 'D’après ses poids.' : 'D’après ses poids. Axolithe ne sait pas encore faire tourner ce modèle.' }];
    if (ici === 'cours') {
      const { written, total, remaining } = S.travail;
      return {
        titre: remaining ? `Conversion en cours, encore ${duree(remaining)}` : 'Conversion en cours',
        dessous: [layers ? `Couche ${Math.min(layers.count, 1 + couches.ecrites(layers, written))} sur ${layers.count}. ${PARTEZ}` : PARTEZ],
        temps: pourcent(written, total),
        gestes: [{ mot: 'Arrêter', action: () => demander('generation/conversion/cancel', {}, etat => suivre(etat)) }],
      };
    }
    if (ici === 'fini')
      return {
        titre: file.runs ? `${file.name} pour ${avec(S.taille, 'Go')} est prêt` : `${file.name} est prêt`,
        dessous,
        gestes: [
          { mot: 'Ouvrir le dossier', sorte: file.runs ? 'creux' : 'clair', action: () => demander('lab/folder', { path: p.made }, () => {}) },
          file.runs && { mot: 'L’utiliser', sorte: converti()?.used ? 'creux' : 'clair', eteint: converti()?.used ? 'Axolithe s’en sert déjà.' : '', action: utiliser },
        ],
      };
    // Convertir reste permis partout (Léo, 27/12 : « on laisse la liberté à l'utilisateur ») : seul un disque plein l'éteint.
    const plein = forecast.disk && !forecast.disk.enough ? 'Pas assez de place sur le disque.' : '';
    if (p?.fits === false) {
      const mieux = Math.max(forecast.sizes[0].go, forecast.sizes.find(une => une.fits)?.go ?? forecast.advised ?? 0);
      return {
        titre: S.auto ? 'Votre carte est trop petite pour ce modèle' : `${avec(S.taille, 'Go')}, c’est trop petit pour ce modèle`,
        dessous: [`Même au plus petit, il ferait ${go(forecast.bytes)}`],
        gestes: [mieux <= forecast.sizes.at(-1).go && { mot: `Prendre ${avec(mieux, 'Go')}`, action: () => regler({ auto: false, taille: mieux }) }, { ...convertir(plein), sorte: 'creux' }],
      };
    }
    if (plein) {
      const disque = file.path.match(/^[A-Za-z]:/)?.[0].toUpperCase();
      return { titre: `Il manque ${go(forecast.disk.needed - forecast.disk.free)} sur le disque${disque ? ' ' + disque : ''}`, dessous, gestes: [convertir(plein)] };
    }
    // Rien ne dit s'il tournera (Axolithe ne sait pas le faire, ou sa famille ne dit pas la mémoire qu'elle prend) : son poids seul.
    if (!p?.fits) dessous[0] = `au lieu de ${go(file.bytes)}`;
    return {
      titre: !p?.fits ? `Il pèsera ${go(forecast.bytes)}` : p.already ? `Il tient déjà sur ${carte}` : p.ram ? `Il tournera sur ${carte}, avec l’aide de la mémoire vive` : `Il tiendra sur ${carte}`,
      dessous,
      temps: forecast.seconds ? duree(forecast.seconds) : '',
      gestes: [convertir()],
    };
  }
  function peindreResultat(ici) {
    const dit = resultat(ici);
    titre.textContent = dit.titre;
    suite.replaceChildren(
      ...(S.echec ? [S.echec] : dit.dessous).map(un => (typeof un === 'string' ? noeud('span', { texte: un }) : un.fort ? noeud('b', { texte: un.fort }) : noeud('span', { texte: un.mot, data: { tip: un.bulle } }))),
    );
    temps.textContent = dit.temps ?? '';
    temps.classList.toggle('fort', ici === 'cours');
    const siens = dit.gestes.filter(Boolean);
    poser(gestes, JSON.stringify([chemin(), S.taille, place()?.made, siens]), () => siens.map(bouton));
    couches.montrer(S.lu, place(), ici === 'cours' ? S.travail.written : null);
  }
  const pourcent = (fait, tout) => avec(tout ? Math.min(99, Math.floor((100 * fait) / tout)) : 0, '%'),
    lancer = () => demander('lab/convert', { path: chemin() }, suivre),
    utiliser = () =>
      demander('lab/use', { path: place().made }, async () => {
        await relire();
        change();
      });

  // ---------------------------------------------------------------------------------------------- la page
  const section = (mot, bloc) => noeud('section', { classe: 'settings-block' }, noeud('h3', { texte: mot }), bloc),
    sections = [section('Modèle', blocModele), section('Réglages', blocTaille), section('Résultat', blocResultat)];
  page.append(depot, ...sections);
  /** Refait ces enfants seulement quand ce qu'ils disent a changé : un bouton garde le clavier. */
  function poser(boite, cle, faire) {
    if (boite.dite === cle) return;
    boite.dite = cle;
    boite.replaceChildren(...faire());
  }
  function peindre() {
    const ici = phase();
    avance.textContent = enCours() ? pourcent(S.travail.written, S.travail.total) : '';
    depot.hidden = Boolean(S.lu);
    for (const une of sections) une.hidden = !S.lu;
    if (!S.lu) return void peindreDepot();
    page.dataset.phase = ici;
    peindreModele(ici);
    peindreTaille(ici);
    peindreResultat(ici);
  }
  // Caché, un bloc n'a pas de largeur : ce qui se dessine se redessine quand il se montre, et quand la fenêtre change.
  if (globalThis.ResizeObserver) new ResizeObserver(() => S.lu && peindre()).observe(regle);

  // ---------------------------------------------------------------------------------------------- le serveur
  async function relireLaListe() {
    S.fichiers = (await lire('lab')).files;
  }
  /** La liste, et la prévision du modèle montré (son original parti, elle reste telle qu'elle était). */
  async function relire() {
    const [ici, numero] = [chemin(), demandes];
    await relireLaListe();
    if (!ici || S.original === 'parti') return;
    const lu = await lire('lab/preview', { path: ici });
    if (numero === demandes && lu.forecast) S.lu = lu;
  }
  /** Où en est la conversion, dit par le fil ; à sa fin, la version faite se montre. */
  async function suivre(etat) {
    const travaillait = enCours();
    S.travail = etat;
    if (travaillait && !enCours()) {
      await relire().catch(() => {});
      if (etat.state === 'error') S.echec = etat.error;
      if (etat.state === 'done') change();
    }
    peindre();
  }
  /** La page se montre : la liste, la conversion en cours, et son modèle. */
  async function montrer() {
    try {
      const [etat] = await Promise.all([lire('generation/conversion'), relire()]);
      S.travail = etat;
      if (enCours() && etat.path !== chemin()) await prendre(etat.path);
    } catch (erreur) {
      S.echec = erreur.message;
    }
    peindre();
  }
  peindre();
  return { montrer, suivre, prendre };
}
