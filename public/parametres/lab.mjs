/**
 * Paramètres › Lab (maquette du 27/12) : un modèle d'origine, une taille (et un contexte, pour un modèle de chat), ce que sa conversion
 * donnera, puis la conversion.
 *
 * La page ne compte rien : `POST /api/lab/preview` lui dit d'un coup chaque valeur des glissières, et les couches du fichier.
 * Ses blocs sont posés une fois ; `peindre` n'y change que des mots et des barres, aucun ne bouge.
 */
import { bouton } from '../composants/bouton.mjs';
import { glissiere } from '../composants/glissiere.mjs';
import { ouvrirMenu } from '../composants/menu.mjs';
import { eteindre, eteint, icone, noeud } from '../composants/noeud.mjs';
import { courbeDeQualite, lesCouches } from './lab-dessin.mjs';

const GO = 2 ** 30,
  INSECABLE = '\u00a0',
  nombre = v => v.toLocaleString('fr-FR', { maximumFractionDigits: 1 }),
  /** « 19,6 Go », « 3 min » : une unité ne quitte jamais son nombre. */
  avec = (v, unite) => (typeof v === 'number' ? nombre(v) : v) + INSECABLE + unite,
  go = octets => avec(octets / GO, 'Go'),
  duree = secondes => (secondes < 60 ? avec(Math.max(5, 5 * Math.ceil(secondes / 5)), 's') : avec(Math.ceil(secondes / 60), 'min')),
  /** « 128 K », « 1 M ». */
  contexteDit = tokens => (tokens < 2 ** 20 ? [nombre(tokens / 1024), 'K'] : [nombre(tokens / 2 ** 20), 'M']),
  GENRES = { llm: ['Chat', 'bulle'], image: ['Image', 'cree'], video: ['Vidéo', 'film'], audio: ['Son', 'son'], object: ['3D', 'objet'] },
  NOUVEAU = ['Nouveau pour Axolithe', 'objet'],
  /** Les tailles des cartes courantes, en Go : ce que la liste propose, et ce qui est écrit sous la glissière. */
  COURANTES = [8, 12, 16, 24, 32, 48],
  /** La note d'une taille, de 0 à 3 (le serveur) : dans le résultat, et dans la liste. */
  QUALITES = ['Trop loin de l’original', 'La différence se voit', 'Très proche de l’original', 'Comme l’original'],
  EN_BREF = ['trop petit', 'ça se voit', 'très proche', 'comme l’original'],
  EN_COURS = 'La conversion est en cours.',
  PARTEZ = 'Vous pouvez quitter la page.',
  /** Le moteur de chat manque : ce n'est pas la faute du fichier. */
  SANS_MOTEUR = ['lab-chat-sans-moteur'],
  SANS_CARTE = 'Axolithe n’a pas trouvé la mémoire de votre carte graphique.';

/**
 * `api(route, demande)` : le serveur. `choisir()` : le chemin d'un fichier choisi par la fenêtre du système, '' si l'on renonce.
 * `change(genre)` : un modèle de ce genre a pris sa nouvelle version.
 */
export function setupLab({ page, avance, api, choisir, change = () => {} }) {
  /**
   * Ce que la page sait. `lu` : le modèle choisi, tel que le serveur le prévoit. `refus` : un fichier qui ne se convertit pas, ses
   * deux phrases. `choix` : les modèles du dossier choisi, quand il en tient plusieurs. `lecture` : le nom de celui que le serveur étudie. `auto` : la taille suit la première carte. `original` : '', demande (« pour de bon ? ») ou parti. `echec` : ce qui
   * n'a pas marché, dit à la place du résultat jusqu'au geste suivant.
   */
  const S = { lu: null, refus: null, choix: null, lecture: '', auto: true, taille: 12, carte: 0, memoire: 0, contexte: 0, fichiers: [], travail: null, original: '', rendu: 0, echec: '' };
  let demandes = 0,
    bientot = 0;
  const lire = async (route, demande) => (await api(route, demande)).json(),
    enCours = () => S.travail?.state === 'running',
    chemin = () => S.lu?.file.path ?? '',
    phase = () => {
      if (!S.lu) return S.lecture ? 'lecture' : S.refus ? 'refus' : 'vide';
      if (enCours() && S.travail.path === chemin()) return 'cours';
      return place()?.made && place().fits !== false ? 'fini' : 'pret';
    },
    /** Un modèle de chat : il a un contexte, et une version par taille et par contexte. */
    chat = () => S.lu?.file.method === 'gguf',
    /** Chaque taille de la glissière, à ce contexte. */
    tailles = (contexte = S.contexte) => (chat() ? (S.lu.grid.find(bloc => bloc.context === contexte)?.sizes ?? []) : S.lu.forecast.sizes),
    /** Le détail du choix (le disque, la durée, chaque partie) : d'un modèle de chat, le serveur ne l'a dit que d'une taille et d'un contexte. */
    detail = () => {
      const dit = S.lu.forecast;
      return !chat() || (dit?.go === S.taille && dit.context === S.contexte) ? dit : null;
    },
    /** Ce que donne le choix. */
    place = () => (S.auto && !chat() ? S.lu.forecast : ((chat() && detail()) || tailles().find(une => une.go === S.taille))),
    /** Le fichier converti, tel que la liste du serveur le connaît. */
    converti = () => S.fichiers.find(un => un.path === place()?.made);

  // ---------------------------------------------------------------------------------------------- choisir un modèle
  /** Les originaux de cet ordinateur, ou les modèles du dossier choisi, puis un autre fichier. */
  function choisirUnModele(ancre, aligne) {
    const originaux = S.choix ?? S.fichiers.filter(un => un.method);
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
  /** Prend ce fichier : sa prévision, ou pourquoi il ne se convertit pas. Un modèle de chat se fait étudier la première fois. */
  async function prendre(chemin) {
    const numero = ++demandes,
      nom = S.fichiers.find(un => un.path === chemin)?.name ?? chemin.split(/[\\/]/).at(-1),
      longue = setTimeout(() => {
        Object.assign(S, { lu: null, refus: null, choix: null, lecture: nom });
        peindre();
      }, 400);
    try {
      const lu = await lire('lab/preview', { path: chemin });
      if (numero !== demandes) return;
      const pris = lu.choices ? { lu: null, refus: null } : convertible(lu) ? { lu, refus: null } : { lu: null, refus: lu.file.why ?? incomptable(lu) };
      Object.assign(S, pris, { choix: lu.choices ?? null, original: '', echec: '' });
      if (S.lu) caler();
    } catch (erreur) {
      if (numero !== demandes) return;
      Object.assign(S, { lu: null, choix: null, refus: { title: erreur.message.replace(/\.$/, ''), said: SANS_MOTEUR.includes(erreur.code) ? 'Paramètres › Application, à la ligne llama.cpp.' : 'Déposez-en un autre.' } });
    } finally {
      clearTimeout(longue);
      if (numero === demandes) S.lecture = '';
    }
    peindre();
    detailler();
    // Plusieurs modèles dans ce dossier : la liste s'ouvre d'elle-même.
    if (S.choix) choisirUnModele(prendreUn, 'center');
  }
  const convertible = lu => Boolean(lu.file.method === 'gguf' ? lu.grid.length : lu.forecast),
    /** Le moteur de chat n'a su compter aucun contexte : sa raison. */
    incomptable = lu => ({ title: (lu.contexts.find(un => un.why)?.why ?? '').replace(/\.$/, ''), said: 'Déposez-en un autre.' });
  /** « Automatique » dit la taille de la carte ; sans carte connue, la taille reste à choisir. Le contexte : 128 K, ou le plus proche. */
  function caler() {
    const dit = S.lu.forecast;
    S.carte = chat() ? (dit?.go ?? Math.ceil(S.memoire / GO)) : dit.card ? Math.round(dit.card / GO) : 0;
    if (!S.carte) S.auto = false;
    if (S.auto) S.taille = S.carte;
    if (chat()) S.contexte = dit?.context ?? permis(S.lu.contexts.findLastIndex(un => un.tokens <= 2 ** 17));
  }
  /** Le contexte de ce rang, ou le plus long permis avant lui. */
  function permis(rang) {
    const { contexts } = S.lu;
    return (contexts.findLast((un, i) => un.available && i <= rang) ?? contexts.find(un => un.available)).tokens;
  }
  /** Ce que la page demande de ce modèle : son choix, quand il en dépend. */
  const demande = () => ({ path: chemin(), ...(chat() ? { context: S.contexte, ...(S.auto ? {} : { go: S.taille }) } : {}) });
  /** Un autre choix pour un modèle de chat : son détail se demande une fois la glissière posée. */
  function detailler() {
    clearTimeout(bientot);
    if (!S.lu || !chat() || detail() || S.original === 'parti') return;
    bientot = setTimeout(async () => {
      const voulu = demande();
      try {
        const lu = await lire('lab/preview', voulu);
        if (S.lu && JSON.stringify(voulu) === JSON.stringify(demande())) S.lu = lu;
      } catch (erreur) {
        S.echec = erreur.message;
      }
      peindre();
    }, 200);
  }
  function echouer(erreur) {
    S.echec = erreur.message;
    if (!S.lu) S.refus = { title: erreur.message.replace(/\.$/, ''), said: 'Déposez-en un autre.' };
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
    detailler();
  };

  /**
   * Un fichier ou un dossier déposé : la page ne connaît que son nom et son poids. Un modèle de ses dossiers se reconnaît ; un autre
   * se choisit par la fenêtre du système, par n'importe lequel de ses morceaux.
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
      const [fichier] = evenement.dataTransfer?.files ?? [],
        entier = evenement.dataTransfer?.items?.[0]?.webkitGetAsEntry?.()?.isDirectory;
      if (!fichier || enCours()) return;
      if (!entier && !/\.(safetensors|gguf)$/i.test(fichier.name)) {
        Object.assign(S, { lu: null, choix: null, refus: { title: `${fichier.name} n’est pas un modèle`, said: 'Axolithe lit les fichiers .safetensors et .gguf.' } });
        return void peindre();
      }
      const connu = S.fichiers.find(un => (entier ? un.pieces && un.name === fichier.name : un.file === fichier.name && un.size === fichier.size));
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
    depotTitre.textContent = S.lecture ? `Axolithe étudie ${S.lecture}` : S.choix ? `Ce dossier contient ${S.choix.length} modèles` : (S.refus?.title ?? 'Déposez un modèle');
    depotDit.textContent = S.lecture ? 'La première fois prend quelques secondes.' : S.choix ? 'Choisissez celui à convertir.' : (S.refus?.said ?? 'Axolithe en fera la meilleure version pour votre carte.');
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
    // (« texte seul » : ses versions ne verront pas les images.)
    dit.textContent = [genre, go(un.bytes), un.precision, un.vision === false && 'texte seul'].filter(Boolean).join(' · ');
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

  // ---------------------------------------------------------------------------------------------- les réglages
  /** Un réglage : sa glissière sous la courbe de la qualité, et son nombre, qui ouvre sa liste. `sous` : ce qui se lit dessous. */
  function unReglage({ nom, bouge, ouvrir, sous }) {
    const courbe = courbeDeQualite(),
      tirer = glissiere({ nom, dit: null, large: true, bouge }),
      regle = noeud('div', { classe: 'lab-regle' }, courbe.element, tirer),
      combien = noeud('b'),
      nombreDit = noeud('button', { classe: 'lab-nombre', type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false', onclick: () => !enCours() && ouvrir(nombreDit) }, combien, noeud('span', {}, nom, icone('chev', 'petite'))),
      element = noeud('div', { classe: 'lab-reglage' }, regle, noeud('div', { classe: 'lab-valeur' }, nombreDit, sous));
    let marques = [];
    return {
      element,
      regle,
      /** `points`, `part`, `p`, `mesuree` : la courbe. `rang`, `bornes` : la glissière. `mots` : [nombre, unité]. `choix` : ce qui s'écrit dessous. */
      montrer({ points, part, p, mesuree, rang, bornes: [min, max], mots, choix, fige }) {
        const ou = courbe.montrer({ points, part, p, mesuree }),
          dit = mots.join(INSECABLE);
        Object.assign(tirer.saisie, { min, max, disabled: fige });
        tirer.mettre(rang);
        tirer.saisie.setAttribute('aria-valuetext', dit);
        combien.replaceChildren(mots[0], noeud('small', { texte: INSECABLE + mots[1] }));
        nombreDit.setAttribute('aria-label', `${nom} : ${dit}`);
        if (marques.length !== choix.length) {
          for (const une of marques) une.remove();
          marques = choix.map(() => noeud('button', { classe: 'lab-marque', type: 'button', tabindex: -1 }));
          regle.append(...marques);
        }
        choix.forEach((un, i) => {
          const marque = marques[i];
          marque.textContent = un.mot;
          marque.style.left = ou(un.part, un.mot) + 'px';
          marque.classList.toggle('ici', un.ici);
          marque.onclick = () => !eteint(marque) && un.prendre();
          eteindre(marque, un.eteint ?? '');
        });
      },
    };
  }
  const automatique = noeud(
      'button',
      { classe: 'lab-auto', type: 'button', onclick: () => !eteint(automatique) && regler({ auto: true, taille: S.carte }) },
      noeud('i'),
      'Automatique',
    ),
    laTaille = unReglage({ nom: 'Taille', bouge: taille => regler({ auto: false, taille }), ouvrir: choisirLaTaille, sous: automatique }),
    prend = noeud('span', { classe: 'lab-prend' }),
    leContexte = unReglage({ nom: 'Contexte', bouge: rang => regler({ contexte: permis(rang) }), ouvrir: choisirLeContexte, sous: prend }),
    plus = noeud('span', { classe: 'lab-plus', 'aria-hidden': 'true', texte: '+' }),
    blocReglages = noeud('div', { classe: 'lab-carte lab-reglages' }, laTaille.element, plus, leContexte.element),
    /** Les tailles courantes que la glissière atteint. */
    courantes = () => tailles().filter(une => COURANTES.includes(une.go)),
    /** Ce qu'une taille donne, en deux mots. */
    enBref = une => (une.same ? `${une.same} sur 100` : !chat() ? EN_BREF[une.quality] : une.fits ? go(une.bytes) : EN_BREF[0]);
  function choisirLaTaille(ancre) {
    ouvrirMenu(
      ancre,
      courantes().map(une => ({ mot: avec(une.go, 'Go'), note: enBref(une), choisi: une.go === S.taille, action: () => regler({ auto: false, taille: une.go }) })),
      { nom: 'Taille', aligne: 'center' },
    );
  }
  function choisirLeContexte(ancre) {
    ouvrirMenu(
      ancre,
      S.lu.contexts.map(un => ({
        mot: contexteDit(un.tokens).join(INSECABLE),
        note: un.bytes === null ? '' : go(un.bytes),
        choisi: un.tokens === S.contexte,
        eteint: un.why ?? '',
        action: () => regler({ contexte: un.tokens }),
      })),
      { nom: 'Contexte', aligne: 'center' },
    );
  }
  function peindreLesReglages(ici) {
    const sizes = tailles(),
      [premiere, derniere] = [sizes[0].go, sizes.at(-1).go],
      taille = Math.min(derniere, Math.max(premiere, S.taille)),
      part = go => (go - premiere) / (derniere - premiere),
      fige = ici === 'cours',
      mesuree = place()?.basis === 'measured';
    laTaille.montrer({
      points: sizes.map(une => ({ part: part(une.go), p: une })),
      part: part(taille),
      p: place(),
      mesuree,
      rang: taille,
      bornes: [premiere, derniere],
      mots: [String(S.taille), 'Go'],
      choix: courantes().map(({ go: une }) => ({ part: part(une), mot: String(une), ici: une === S.taille, prendre: () => regler({ auto: false, taille: une }) })),
      fige,
    });
    automatique.setAttribute('aria-pressed', String(S.auto));
    eteindre(automatique, S.carte ? '' : SANS_CARTE);
    if (S.carte) automatique.dataset.tip = `La mémoire de votre première carte graphique, ${avec(S.carte, 'Go')}.`;
    leContexte.element.hidden = plus.hidden = !chat();
    if (chat()) {
      const { contexts } = S.lu,
        rang = contexts.findIndex(un => un.tokens === S.contexte),
        bout = Math.max(1, contexts.length - 1);
      leContexte.montrer({
        points: contexts.map((un, i) => ({ part: i / bout, p: un.available ? tailles(un.tokens).find(une => une.go === taille) : null })),
        part: rang / bout,
        p: place(),
        mesuree,
        rang,
        bornes: [0, contexts.length - 1],
        mots: contexteDit(S.contexte),
        // (« 128 » : son unité est dite au-dessus. Un million la garde.)
        choix: contexts.map((un, i) => {
          const [combien, unite] = contexteDit(un.tokens);
          return { part: i / bout, mot: unite === 'K' ? combien : combien + INSECABLE + unite, ici: i === rang, eteint: un.why, prendre: () => regler({ contexte: un.tokens }) };
        }),
        fige,
      });
      prend.textContent = `prend ${go(contexts[rang].bytes)}`;
    }
    blocReglages.classList.toggle('fige', fige);
    if (fige) blocReglages.dataset.tip = EN_COURS;
    else delete blocReglages.dataset.tip;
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
    const { file } = S.lu,
      p = place(),
      dit = detail(),
      pese = p?.bytes ?? dit.bytes,
      carte = S.auto ? 'votre carte' : `une carte de ${avec(S.taille, 'Go')}`,
      convertir = (raison = '') => ({ mot: 'Convertir', sorte: raison ? 'creux' : 'clair', eteint: raison, action: lancer }),
      // Mesurée, la qualité d'un modèle de chat est un nombre. Sinon c'est une estimation : sans mot pour un chat, dont personne n'a encore
      // comparé les réponses.
      dessous = [
        `${go(converti()?.bytes ?? pese)} au lieu de ${nombre(file.bytes / GO)}`,
        !chat() && { fort: QUALITES[p?.quality ?? 3] },
        p?.same ? `au moins ${p.same} tokens sur 100 identiques` : { mot: 'estimation', bulle: estime(file) },
      ];
    if (ici === 'cours') {
      const { written, total, remaining } = S.travail,
        fins = ecrits(),
        faites = fins?.filter(fin => fin <= written).length;
      return {
        titre: remaining ? `Conversion en cours, encore ${duree(remaining)}` : 'Conversion en cours',
        // (Un modèle livré en dossier se réécrit d'abord en entier : aucune couche n'est encore faite.)
        dessous: [fins && (faites || !chat()) ? `Couche ${Math.min(fins.length, 1 + faites)} sur ${fins.length}. ${PARTEZ}` : PARTEZ],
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
    const plein = dit?.disk && !dit.disk.enough ? 'Pas assez de place sur le disque.' : '';
    if (p?.fits === false) {
      const mieux = remede(dit);
      return {
        titre: mieux?.contexte ? `Trop de contexte pour ${carte}` : S.auto ? 'Votre carte est trop petite pour ce modèle' : `${avec(S.taille, 'Go')}, c’est trop petit pour ce modèle`,
        dessous: [`Même au plus petit, il ferait ${go(pese)}`],
        gestes: [
          mieux && { mot: mieux.contexte ? `Contexte à ${contexteDit(mieux.contexte).join(INSECABLE)}` : `Prendre ${avec(mieux.taille, 'Go')}`, action: () => regler(mieux.contexte ? mieux : { auto: false, ...mieux }) },
          { ...convertir(plein), sorte: 'creux' },
        ],
      };
    }
    if (plein) {
      const disque = file.path.match(/^[A-Za-z]:/)?.[0].toUpperCase();
      return { titre: `Il manque ${go(dit.disk.needed - dit.disk.free)} sur le disque${disque ? ' ' + disque : ''}`, dessous, gestes: [convertir(plein)] };
    }
    // Rien ne dit s'il tournera (Axolithe ne sait pas le faire, ou sa famille ne dit pas la mémoire qu'elle prend) : son poids seul.
    if (!p?.fits) dessous[0] = `au lieu de ${go(file.bytes)}`;
    return {
      titre: !p?.fits ? `Il pèsera ${go(pese)}` : p.already ? `Il tient déjà sur ${carte}` : p.ram ? `Il tournera sur ${carte}, avec l’aide de la mémoire vive` : `Il tiendra sur ${carte}`,
      dessous,
      temps: dit?.seconds ? duree(dit.seconds) : '',
      gestes: [convertir()],
    };
  }
  const estime = file => (chat() ? 'D’après ses poids, arrondis pareil dans toutes les couches.' : file.runs ? 'D’après ses poids.' : `D’après ses poids. ${file.missing || (file.kind ? 'Axolithe ne se sert pas encore de ce modèle en 8 bits.' : 'Axolithe ne sait pas encore faire tourner ce modèle.')}`);
  /** Ce qui le ferait tenir : `{ taille }` ou `{ contexte }` ; rien quand rien n'y suffit. */
  function remede(dit) {
    if (chat()) return !dit?.advised ? null : dit.advised.context ? { contexte: dit.advised.context } : { taille: dit.advised.go };
    const sizes = tailles(),
      taille = Math.max(sizes[0].go, sizes.find(une => une.fits)?.go ?? dit.advised ?? 0);
    return taille <= sizes.at(-1).go ? { taille } : null;
  }
  /** Les octets écrits quand chaque couche l'est en entier ; rien quand le serveur ne le dit pas. */
  const ecrits = () => (chat() ? detail()?.written : S.lu.layers?.written);
  /** Ce que garde chaque couche, tel que `lesCouches` le dessine. */
  function lesSiennes(ici) {
    const { layers } = S.lu,
      p = place(),
      fins = ecrits();
    if (!layers || (chat() && !p)) return null;
    const surLaCarte = new Set(chat() ? [] : layers.order.slice(0, p?.layers ?? layers.count)),
      cases = chat() ? detail()?.cells : null;
    return {
      bits: chat() ? p.bits : layers.bits,
      parties: layers.parts.length,
      partie: chat() ? cases && ((couche, rang) => cases[couche][rang]) : (couche, rang) => (layers.cells[couche][rang] ? layers.parts[rang].bits : 0),
      faite: couche => ici !== 'cours' || Boolean(fins && fins[couche] <= S.travail.written),
      attend: couche => !chat() && !surLaCarte.has(couche),
      // (Un modèle de chat tient en entier, ou pas du tout.)
      ram: chat() ? 0 : p?.ram,
      petit: p?.fits === false,
    };
  }
  function peindreResultat(ici) {
    const dit = resultat(ici);
    titre.textContent = dit.titre;
    suite.replaceChildren(
      ...(S.echec ? [S.echec] : dit.dessous.filter(Boolean)).map(un => (typeof un === 'string' ? noeud('span', { texte: un }) : un.fort ? noeud('b', { texte: un.fort }) : noeud('span', { texte: un.mot, data: { tip: un.bulle } }))),
    );
    temps.textContent = dit.temps ?? '';
    temps.classList.toggle('fort', ici === 'cours');
    const siens = dit.gestes.filter(Boolean);
    poser(gestes, JSON.stringify([chemin(), S.taille, S.contexte, place()?.made, siens]), () => siens.map(bouton));
    couches.montrer(lesSiennes(ici));
  }
  const pourcent = (fait, tout) => avec(tout ? Math.min(99, Math.floor((100 * fait) / tout)) : 0, '%'),
    lancer = () => demander('lab/convert', { path: chemin(), ...(chat() ? { go: S.taille, context: S.contexte } : {}) }, suivre),
    utiliser = () =>
      // (Un modèle de chat a une version par taille et par contexte : elle se nomme, à côté de son original.)
      demander('lab/use', chat() ? { path: chemin(), target: place().made } : { path: place().made }, async () => {
        await relire();
        change(S.lu.file.kind);
      });

  // ---------------------------------------------------------------------------------------------- la page
  const section = (mot, bloc) => noeud('section', { classe: 'settings-block' }, noeud('h3', { texte: mot }), bloc),
    sections = [section('Modèle', blocModele), section('Réglages', blocReglages), section('Résultat', blocResultat)];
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
    peindreLesReglages(ici);
    peindreResultat(ici);
  }
  // Caché, un bloc n'a pas de largeur : ce qui se dessine se redessine quand il se montre, et quand la fenêtre change.
  if (globalThis.ResizeObserver) new ResizeObserver(() => S.lu && peindre()).observe(laTaille.regle);

  // ---------------------------------------------------------------------------------------------- le serveur
  async function relireLaListe() {
    const { files, card } = await lire('lab');
    Object.assign(S, { fichiers: files, memoire: card ?? 0 });
  }
  /** La liste, et la prévision du modèle montré (son original parti, elle reste telle qu'elle était). */
  async function relire() {
    const [ici, numero] = [chemin(), demandes];
    await relireLaListe();
    if (!ici || S.original === 'parti') return;
    const lu = await lire('lab/preview', demande());
    if (numero === demandes && convertible(lu)) S.lu = lu;
  }
  /** Où en est la conversion, dit par le fil ; à sa fin, la version faite se montre. */
  async function suivre(etat) {
    const travaillait = enCours();
    S.travail = etat;
    if (travaillait && !enCours()) {
      await relire().catch(() => {});
      if (etat.state === 'error') S.echec = etat.error;
      if (etat.state === 'done') change(S.lu?.file.kind);
    }
    peindre();
  }
  /** Une version d'un modèle de chat porte la taille et le contexte pour lesquels elle s'écrit (« …-8Go-128K.gguf ») : la page les reprend. */
  function reprendre(version) {
    const [, taille, contexte, unite] = version?.match(/-(\d+)Go-(\d+)([KM])(?:-\w+)?\.gguf$/) ?? [];
    if (!S.lu || !chat() || !taille) return;
    Object.assign(S, { auto: Number(taille) === S.carte, taille: Number(taille), contexte: contexte * (unite === 'K' ? 1024 : 2 ** 20) });
    detailler();
  }
  /** La page se montre : la liste, la conversion en cours, et son modèle. */
  async function montrer() {
    try {
      const [etat] = await Promise.all([lire('generation/conversion'), relire()]);
      S.travail = etat;
      if (enCours() && etat.path !== chemin()) {
        await prendre(etat.path);
        reprendre(etat.target);
      }
    } catch (erreur) {
      S.echec = erreur.message;
    }
    peindre();
  }
  peindre();
  return { montrer, suivre, prendre };
}
