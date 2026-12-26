/**
 * Ce qu'Axolithe fait pendant une réponse, et ce qu'il a fait : sa réflexion, une seule ligne sous ses mots (reflexion.mjs), et
 * la trace que cette ligne ouvre, une ligne par étape (ligne.mjs). Chaque étape y revient à sa place entre les morceaux de la
 * réponse, là où elle s'est passée (`place`, etapes.mjs) : la trace est faite de plusieurs blocs, un par endroit.
 *
 * Les étapes viennent du serveur. Entre deux états du tour, la page ouvre elle-même une pensée quand la réflexion du
 * modèle commence, et la ferme quand ses mots commencent ; l'état suivant dit ce qu'il en est vraiment.
 */
import { noeud } from '../../composants/noeud.mjs';
import { lieuDit, perdue } from '../../memoire/mots.mjs';
import { avecLeursAppels } from './appels.mjs';
import { aSaLigne, avecDelegations, avecLeursTextes, avecSonChemin, ditParSonCadre, estUnGeste, etapeLue, ligneDite, regroupees, vousAttend } from './etapes.mjs';
import { ligneDEtape, seLit, seMontre } from './ligne.mjs';
import { ligneDeReflexion, vitessesLues } from './reflexion.mjs';

/** Ce qu'une commande écrit est suivi par sa fin : au-delà, son début s'en va. */
const SORTIE_MAX = 64_000;
/** Rien ne s'y voit : deux étapes de part et d'autre se suivent. */
const estVide = element => element.hidden || !element.childNodes.length;
/** Où va une étape ; un souvenir retenu l'est une fois la réponse écrite. */
const saPlace = etape => (etape.genre === 'retient' ? Infinity : (etape.place ?? 0));

/**
 * `outils` : `dossier()` (celui où Axolithe travaille), `lire(appel)` (le contenu d'un appel gardé au serveur),
 * `iconeDuSite(site)`, `ouvrirExa()`, `dire(erreur)`, `sousAgent(appel)` (ce qu'elle montre d'un sous-agent : sa ligne, ses
 * messages), `maquettes(etapes, vivante)` (celles que la réponse montre, dans ses blocs), `surPlace(ligne, changer)` (ce qui
 * s'ouvre au-dessus de la ligne ne la déplace pas à l'écran), `auTravail(ligne, oui)` et `quandChange()`. Pour la
 * mémoire : `ici()` (le projet de la conversation), `projets()`, `memoire` (les gestes d'un souvenir) et
 * `ouvrirConversation(id)`. `now` et `every` : l'horloge ; `anime` : ce qui fait vivre le logo (vivant/vif.mjs).
 */
export function traceDeReponse({
  outils,
  now = () => globalThis.performance?.now?.() ?? Date.now(),
  every = (faire, ms) => {
    const minuterie = globalThis.setInterval?.(faire, ms);
    minuterie?.unref?.();
    return () => globalThis.clearInterval?.(minuterie);
  },
  anime,
}) {
  // Un geste sur un souvenir : sa ligne le dit aussitôt.
  const desLignes = { ...outils, souvenirChange: souvenir => changer(souvenir) };
  const ligne = ligneDeReflexion({ ouvrir: () => basculer(), anime }),
    // Les morceaux de la réponse, dans l'ordre : les vues de assistantMessage (`body`, `cited`).
    morceaux = [];

  let finies = [], // ce que le serveur a dit fini
    locales = [], // les pensées que la page a fermées depuis
    textes = [], // le texte entier des pensées finies
    pensee = '', // celui de la pensée qui s'écrit
    appels = [], // les appels gardés du tour, quand la page les a
    delegations = [], // ses sous-agents : `{appel, apres}`
    enCours = null, // l'étape qui se fait, `depuis` quand
    vivant = false,
    suivi = false, // le serveur a dit les étapes de ce tour
    ouverte = false,
    // Le temps de la réponse, sans celui où elle vous attend : `base` déjà passé (null : pas connu), `depuis` qu'il court.
    base = null,
    depuis = 0,
    dites = null, // les dernières vitesses connues
    directes = {}, // celles que les morceaux du moteur ont dites ici
    sens = '', // ce que fait le modèle : `lit`, `ecrit`, ou rien
    lecture = null, // où il en est de sa lecture, de 0 à 1, quand son moteur le dit
    ecrit = false, // il écrit depuis son dernier geste ; avant ses premiers mots, il lit
    charge = null, // son modèle se charge : `{nom, part, aide}`
    creationSeCharge = false, // celui de sa création aussi
    occupation = null, // ce qu'il fait et qu'aucune étape ne dit : `[verbe, objet]`
    rate = false, // la réponse a échoué
    sortieDite = -Infinity, // quand la sortie d'une commande a été dessinée
    arreter = null,
    // Les souvenirs de la réponse tels que le fil les a dits depuis : ils remplacent ceux que la conversation tenait.
    retenus = null,
    arrive = false, // un souvenir vient d'arriver : le signet descend à sa place
    rang = null; // la place, dans la conversation, du message auquel elle répond
  // Les souvenirs oubliés depuis : « Rappelé » ne les montre plus, comme à la réouverture.
  const sortis = new Set();
  const sansEux = etapes =>
    etapes.flatMap(etape => {
      if (etape.genre !== 'rappelle' || !sortis.size) return [etape];
      const souvenirs = etape.souvenirs.filter(un => !sortis.has(un.id));
      return souvenirs.length ? [{ ...etape, souvenirs }] : [];
    });
  // Les lignes de la trace, par genre et rang : une étape finie garde la ligne qu'elle avait en se faisant.
  const lignes = new Map();
  // Les blocs de la trace ouverte, par la place de leur première étape.
  let blocs = new Map();

  /** Il vous attend, ou le cadre d'une création dit déjà ce qu'elle attend : pas de ligne en plus. */
  const seTait = () => vivant && Boolean(enCours) && (vousAttend(enCours) || ditParSonCadre(enCours));
  // (Le serveur ne compte aucune attente, ni la vôtre ni « son tour » : compté ici, le temps reculerait à l'état suivant.)
  const temps = () => (base === null ? null : base + (vivant && enCours?.genre !== 'attend' ? now() - depuis : 0));
  /** Le temps passé jusqu'ici est compté ; il repart de maintenant. */
  const compter = () => {
    base = temps();
    depuis = now();
  };
  const courante = () =>
    enCours && { ...enCours, ms: Math.max(0, now() - enCours.depuis), vivante: true, ...(enCours.genre === 'pense' ? { texte: pensee } : {}) };
  // (Ceux que l'étape en cours dit déjà n'y sont pas deux fois.)
  const deleguees = () => delegations.filter(({ appel }) => !enCours?.appels?.includes(appel));
  const sesRetenus = () => retenus ?? finies.filter(etape => etape?.genre === 'retient');
  const avecSesRetenus = etapes => (retenus === null ? etapes : [...etapes.filter(etape => etape?.genre !== 'retient'), ...retenus]);
  const faites = () => avecLeursAppels(avecLeursTextes([...avecSesRetenus(avecDelegations(finies, deleguees())), ...locales], textes), appels);
  /** Où sert un souvenir se dit d'après le projet de cette conversation. */
  const avecSonLieu = etape => {
    if (etape.genre !== 'retient') return etape;
    const ici = outils.ici?.() ?? '';
    return { ...etape, ici, lieu: lieuDit(etape.souvenir, { ici, projets: outils.projets?.() }) };
  };
  function changer(souvenir) {
    retenus = sesRetenus().map(etape => (etape.souvenir?.id === souvenir.id ? { ...etape, souvenir } : etape));
    dessiner();
  }

  /** Les étapes, chacune entre les morceaux où elle s'est passée ; ce que rien ne sépare à l'écran est dans le même bloc. */
  function dessinerLaTrace(etapes) {
    const article = ligne.element.parentElement;
    if (!article) return;
    const rangs = {},
      suite = [];
    for (const etape of etapes) {
      const place = saPlace(etape);
      if (etape.genre === 'delegue') {
        for (const appel of etape.appels ?? []) for (const element of outils.sousAgent?.(appel) ?? []) suite.push({ place, element });
      } else if (aSaLigne(etape)) {
        // Un souvenir garde sa ligne, ouverte ou non, quand un autre part avant lui.
        const nom = etape.genre === 'retient' ? `retient ${etape.souvenir.id}` : etape.genre,
          cle = `${nom} ${(rangs[nom] = (rangs[nom] ?? 0) + 1)}`;
        if (!lignes.has(cle)) lignes.set(cle, ligneDEtape({ outils: desLignes }));
        suite.push({ place, element: lignes.get(cle).element, ligne: lignes.get(cle), etape });
      }
    }
    // La dernière qui montre ce qu'elle fait reste ouverte jusqu'à ce que la suivante ait de quoi montrer, ou jusqu'à la fin.
    const montree = vivant ? suite.findLast(({ etape }) => etape && seMontre(etape) && seLit(etape)) : null;
    const autour = [...article.children].filter(element => !element.classList.contains('trace')),
      /** Devant quel élément va cette place. */
      ou = place => {
        const vue = morceaux[Math.floor(place / 2)];
        if (!vue) return autour.indexOf(ligne.element);
        return place % 2 ? autour.indexOf(vue.cited ?? vue.body) + 1 : autour.indexOf(vue.body);
      },
      groupes = [];
    for (const part of suite.sort((une, autre) => une.place - autre.place || 0)) {
      const rang = ou(part.place),
        avant = groupes.at(-1);
      if (avant && autour.slice(avant.rang, rang).every(estVide)) avant.parts.push(part);
      else groupes.push({ rang, place: part.place, parts: [part] });
    }
    const gardes = new Map();
    for (const { rang, place, parts } of groupes) {
      const bloc = blocs.get(place) ?? noeud('div', { classe: 'trace' });
      gardes.set(place, bloc);
      parts.forEach((part, i) => {
        if (bloc.children[i] !== part.element) bloc.insertBefore(part.element, bloc.children[i] ?? null);
        part.ligne?.dire({ ...part.etape, montree: part === montree });
      });
      while (bloc.children.length > parts.length) bloc.lastElementChild.remove();
      if (autour[rang].previousElementSibling !== bloc) autour[rang].before(bloc);
    }
    ranger(gardes);
  }
  /** Ne restent que les blocs `gardes`. */
  function ranger(gardes = new Map()) {
    for (const [place, bloc] of blocs) if (gardes.get(place) !== bloc) bloc.remove();
    blocs = gardes;
  }

  /** Rien n'est venu de lui depuis son dernier geste : il lit. (Un modèle en ligne ne dit jamais où il en est.) */
  const ilLit = () => sens === 'lit' || !(enCours || ecrit);
  /** Ce qu'il fait en ce moment, en deux mots : l'étape qui se fait, sinon ce qu'aucune ne dit. */
  function enCeMoment(fait) {
    if (charge) return { verbe: 'Charge', objet: [charge.nom || 'le modèle', charge.part !== null && `${Math.round(charge.part * 100)}\u00a0%`].filter(Boolean).join(' · '), aide: charge.aide };
    if (fait?.genre === 'delegue') return { verbe: 'Suit', objet: 'ses sous-agents' };
    if (fait?.genre === 'genere' && creationSeCharge) return { verbe: 'Charge', objet: fait.resume };
    if (fait?.genre === 'genere' && enCours.quoi) return { verbe: 'Crée', objet: enCours.quoi };
    if (fait && aSaLigne(fait)) return ligneDite(fait);
    if (occupation || !ilLit()) {
      const [verbe, objet] = occupation ?? ['Écrit', 'sa réponse'];
      return { verbe, objet };
    }
    // Votre message d'abord ; ensuite, ce que ses gestes ont rendu.
    return { verbe: 'Lit', objet: faites().some(estUnGeste) ? 'la suite' : 'votre message' };
  }
  /** Le logo dit ce que fait le modèle : il lit à la vitesse et à l'avancée que le moteur donne, il écrit à la sienne. */
  function direLeLogo() {
    if (!vivant) return ligne.logo(rate ? 'perdu' : 'parti');
    if (charge) return ligne.logo('charge', { part: charge.part });
    if (enCours?.genre === 'attend') return ligne.logo('repos');
    if (enCours?.genre === 'allege') return ligne.logo('travaille');
    if (!ilLit()) return ligne.logo('ecrit', { vitesse: dites?.ecrits });
    ligne.logo('lit', sens === 'lit' ? { vitesse: dites?.lus, part: lecture } : { part: null });
  }

  function dessiner() {
    const dossier = outils.dossier?.() ?? '',
      fait = avecSonChemin(courante(), dossier),
      toutes = [...faites().map(etape => avecSonChemin(etape, dossier)), ...(fait ? [fait] : [])],
      etapes = sansEux(regroupees(toutes)).map(avecSonLieu),
      ouvrable = etapes.some(etape => aSaLigne(etape) || etape.genre === 'delegue');
    // (Fermée et au travail, la ligne dit ce qu'il fait à la place de la frise. Le rappel n'est pas un travail : pas de trait.)
    if (!vivant || ouverte) ligne.frise.dire(etapes.filter(etape => etape.genre !== 'rappelle' && (etape.genre !== 'delegue' || etape.ms !== null)), vivant);
    ligne.dire({ travaille: vivant, ouvrable, ouverte, ms: temps(), fait: enCeMoment(fait) });
    direLeLogo();
    const gardes = vivant || ouverte ? [] : etapes.filter(etape => etape.genre === 'retient' && !perdue(etape));
    ligne.signet(gardes.map(etape => etape.souvenir.texte), arrive);
    arrive = false;
    // (Une conversation d'avant peut n'avoir rien gardé de cette réponse : rien à dire, rien à ouvrir.)
    ligne.element.hidden = seTait() || (!vivant && !ouvrable && base === null && !dites);
    if (ouverte && ouvrable) dessinerLaTrace(etapes);
    else ranger();
    outils.maquettes?.(toutes.filter(etape => etape.genre === 'montre'), vivant);
    if (vivant === Boolean(arreter)) return;
    outils.auTravail?.(ligne.element, vivant);
    arreter = vivant ? every(dessiner, 1000) : void arreter();
  }
  function basculer() {
    const changer = () => {
      ouverte = !ouverte;
      dessiner();
    };
    if (outils.surPlace) outils.surPlace(ligne.element, changer);
    else changer();
    outils.quandChange?.();
  }
  /** Le bilan que le serveur fait d'un tour : son temps et ses vitesses moyennes, chacun quand il est connu. */
  function prendreLeBilan(bilan) {
    const connu = valeur => (Number.isFinite(valeur) && valeur > 0 ? valeur : null);
    if (Number.isFinite(bilan?.ms) && bilan.ms >= 0) base = bilan.ms;
    if (!connu(bilan?.lus) && !connu(bilan?.ecrits)) return;
    // (Une moyenne que le serveur ne connaît pas laisse la dernière vitesse dite.)
    dites = { lus: connu(bilan.lus) ?? dites?.lus ?? null, ecrits: connu(bilan.ecrits) ?? dites?.ecrits ?? null };
    direLesVitesses('');
  }
  /** Les moyennes du tour en cours, que le serveur dit avec son état : là où aucun morceau n'a rien dit ici. */
  function prendreLesMoyennes(moyennes) {
    const dite = cle => (!directes[cle] && moyennes?.[cle] > 0 ? moyennes[cle] : (dites?.[cle] ?? null)),
      neuves = { lus: dite('lus'), ecrits: dite('ecrits') };
    if (neuves.lus === null && neuves.ecrits === null) return;
    dites = neuves;
    direLesVitesses(sens);
  }
  /** Les vitesses telles qu'on les connaît ; `fait` : ce que fait le modèle maintenant (`lit`, `ecrit`), ou rien. */
  const direLesVitesses = fait => {
    sens = fait;
    if (dites) ligne.vitesses({ ...dites, sens, enDirect: vivant });
  };
  /** Ses mots arrivent : il écrit, même quand son moteur ne dit pas ses vitesses à chaque morceau (un modèle en ligne). */
  const ilEcrit = () => vivant && sens !== 'ecrit' && direLesVitesses('ecrit');
  /** La pensée que la page suit elle-même est finie. */
  const fermerLaPensee = () => {
    locales.push({ genre: 'pense', ms: Math.max(0, now() - enCours.depuis), resume: '', texte: pensee, place: enCours.place });
    enCours = null;
  };
  /** La place de ce qu'il fait dans le morceau en cours : au-dessus de ses mots (0), ou juste dessous (1). */
  const ici = apres => 2 * Math.max(0, morceaux.length - 1) + apres;

  return {
    /** Sa ligne : la page la pose, toujours la dernière de la réponse. */
    ligne: ligne.element,
    /** Un morceau de plus dans la réponse : sa vue (`body`, puis `cited` quand ses mots nomment des prises). */
    morceau(vue) {
      morceaux.push(vue);
      if (ouverte) dessiner();
    },
    /** La réponse commence ici, maintenant. */
    commencer() {
      vivant = true;
      rate = ecrit = false;
      base = 0;
      depuis = now();
      dessiner();
    },
    /**
     * Ce que le serveur dit du tour : ses étapes finies, celle qui se fait ou rien, son temps (`ms`) et ses vitesses
     * moyennes (`{lus, ecrits}`) quand il les dit.
     */
    montrer(etapes, etape, ms, moyennes) {
      if (!Array.isArray(etapes)) return;
      if (vivant) compter();
      suivi = vivant = true;
      finies = etapes;
      locales = [];
      // Un appel relu sans résultat est en route : c'est ici que se dira ce qu'il devient.
      appels = appels.filter(appel => appel.resultat !== null);
      const lue = etapeLue(etape);
      enCours = lue && {
        ...lue,
        accord: etape.accord === true,
        reponse: etape.reponse === true,
        quoi: typeof etape.quoi === 'string' ? etape.quoi : '',
        depuis: now() - (lue.ms ?? 0),
        sortie: typeof etape.sortie === 'string' ? etape.sortie : lue.appel && enCours?.appel === lue.appel ? enCours.sortie : '',
      };
      if (Number.isFinite(ms)) base = ms;
      depuis = now();
      prendreLesMoyennes(moyennes);
      if (enCours?.genre !== 'genere') creationSeCharge = false;
      if (enCours && enCours.genre !== 'pense') {
        ecrit = false;
        direLesVitesses('');
      }
      dessiner();
    },
    /** La réflexion du modèle commence : une pensée se fait, jusqu'à ses mots ou jusqu'à l'état suivant. */
    pense() {
      ilEcrit();
      if (!suivi || !vivant || enCours) return;
      enCours = { genre: 'pense', resume: '', depuis: now(), place: ici(0) };
      dessiner();
    },
    /** Ses mots commencent : la pensée est finie. */
    reponse() {
      ilEcrit();
      const deja = ecrit;
      ecrit = true;
      if (enCours?.genre === 'pense') fermerLaPensee();
      else if (deja) return;
      dessiner();
    },
    /** Le texte de la pensée qui s'écrit, jusqu'ici. */
    pensee(texte) {
      if (texte === pensee) return;
      pensee = texte;
      if (enCours?.genre === 'pense') dessiner();
    },
    /** Une pensée a fini de s'écrire : son texte entier, pour sa ligne. */
    penseeFinie(texte) {
      textes = [...textes, texte];
    },
    /** Ce qu'une commande vient d'écrire. */
    sortie(appel, texte) {
      if (!enCours || enCours.appel !== appel) return;
      enCours.sortie = ((enCours.sortie ?? '') + texte).slice(-SORTIE_MAX);
      enCours.recus = (enCours.recus ?? 0) + texte.length;
      // Une commande bavarde : la trace la suit sans se redessiner à chaque mot (elle l'est aussi chaque seconde).
      if (!ouverte || now() - sortieDite < 55) return;
      sortieDite = now();
      dessiner();
    },
    /** Un sous-agent part maintenant. */
    delegue(appel) {
      if (delegations.some(deja => deja.appel === appel)) return;
      delegations = [...delegations, { appel, apres: finies.length, place: ici(1) }];
      dessiner();
    },
    /** Ce que dit un morceau du moteur : ses vitesses (`timings`), et où il en est de sa lecture (`prompt_progress`). */
    vitesses(timings, avancee) {
      if (!vivant) return;
      const lit = avancee && avancee.processed < avancee.total,
        lues = lit
          ? { lus: (1000 * (avancee.processed - (avancee.cache ?? 0))) / avancee.time_ms, ecrits: null }
          : vitessesLues(timings);
      if (!lues) return;
      const lisait = ilLit();
      // Une vitesse que ce morceau ne dit pas garde la dernière dite.
      directes = { lus: directes.lus || lues.lus > 0, ecrits: directes.ecrits || lues.ecrits !== null };
      dites = { lus: lues.lus > 0 && Number.isFinite(lues.lus) ? lues.lus : (dites?.lus ?? null), ecrits: lues.ecrits ?? dites?.ecrits ?? null };
      lecture = lit ? avancee.processed / avancee.total : null;
      ecrit = !lit;
      direLesVitesses(lit ? 'lit' : 'ecrit');
      if (ilLit() === lisait) direLeLogo();
      else dessiner();
    },
    /** Son modèle se charge : `nom`, `part` (de 0 à 1, null : pas dite), `aide` (la bulle de la ligne) ; null : il est là. */
    charge(dit) {
      charge = dit;
      dessiner();
    },
    /** Le modèle de la création qu'il fait se charge encore. */
    creationSeCharge(oui) {
      if (oui === creationSeCharge) return;
      creationSeCharge = oui;
      dessiner();
    },
    /** Ce qu'il fait et qu'aucune étape du serveur ne dit : `[verbe, objet]` ; null : plus rien. */
    occupe(mots) {
      occupation = mots;
      dessiner();
    },
    /** La place du message auquel elle répond, parmi ceux que la conversation garde. */
    situer(place) {
      rang = place;
    },
    rang: () => rang,
    /** Ses souvenirs, redits par le serveur après une question ou un geste : rien d'autre ne bouge ni ne se rouvre. */
    memoire(etapes) {
      retenus = etapes;
      arrive = true;
      dessiner();
    },
    /** Oubliés, `ids` (rien : tous) quittent ses « Rappelé ». */
    oublier(ids) {
      const avant = sortis.size;
      for (const etape of [...faites(), courante()])
        if (etape?.genre === 'rappelle') for (const { id } of etape.souvenirs) if (ids?.includes(id) ?? true) sortis.add(id);
      if (sortis.size > avant) dessiner();
    },
    /** Un tour relu dans sa conversation : tout ce qu'elle en garde. */
    relire(garde) {
      retenus = null;
      finies = garde.etapes ?? [];
      textes = garde.pensees ?? [];
      appels = garde.appels ?? [];
      delegations = garde.delegations ?? [];
      prendreLeBilan(garde.bilan);
      dessiner();
    },
    /** La réponse est finie, ou arrêtée : `etapes`, celles qu'elle a gardées quand le serveur les dit ; `rate` : elle a échoué. */
    finir(etapes, { rate: ratee = false } = {}) {
      if (vivant) {
        compter();
        rate = ratee;
      }
      arrive = vivant;
      vivant = false;
      charge = occupation = null;
      if (Array.isArray(etapes)) {
        finies = etapes;
        locales = [];
      } else if (enCours?.genre === 'pense') fermerLaPensee();
      enCours = null;
      direLesVitesses('');
      dessiner();
    },
    /** Son bilan, à sa fin. */
    bilan(bilan) {
      prendreLeBilan(bilan);
      dessiner();
    },
    /** Les appels d'outil de cette réponse, ceux qui ont lancé un sous-agent compris. */
    appels: () => new Set([...finies.flatMap(etape => [etape?.appel, ...(etape?.appels ?? [])]), ...appels.map(({ id }) => id), ...delegations.map(({ appel }) => appel)].filter(Boolean)),
    /** Les blocs de la trace ouverte, dans l'ordre où ils se lisent (les essais). */
    blocs: () => [...blocs.values()],
  };
}
