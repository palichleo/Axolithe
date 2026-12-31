/**
 * Ce que le Lab demande au serveur, et ce que le serveur lui apprend (rust/crates/axolithe-server/src/routes/lab.rs). Chaque réponse
 * change l'état ; aucune ne se dessine d'ici.
 */
import { enRoute } from './etat.mjs';
import { lire } from './modele/modele.mjs';

/** Une ouverture plus courte ne se dit pas. */
const LONGUE = 400,
  /** Le moteur manque, ou il est trop vieux : c'est là qu'il s'installe. */
  SANS_MOTEUR = ['lab-chat-sans-moteur', 'lab-chat-illisible', 'lab-etude-sans-moteur'],
  /** Il ne lui manque que Python (blocs/etat.mjs, `piece`). */
  A_PREPARER = 'lab-a-preparer',
  AILLEURS = 'Déposez-en un autre.',
  sansPoint = phrase => phrase.replace(/\.$/, '');

/**
 * Une étude, ou une réduction, relue pendant que le fil continuait. `ici` : ce que la page en sait maintenant, `avant` : au moment de demander,
 * `lu` : la réponse. Rien n'a bougé : la réponse. Une autre a commencé : elle est plus neuve. La même a avancé : ses parties se complètent.
 */
function reunir(ici, avant, lu) {
  const parts = lu.parts ?? [];
  if (ici === avant) return { ...lu, parts };
  if (ici?.path !== lu.path) return ici;
  const cle = une => [une.layer, une.part, une.changed, une.type].join(' '),
    lues = new Set(parts.map(cle));
  return { ...ici, parts: [...parts, ...ici.parts.filter(une => !lues.has(cle(une)))] };
}

/**
 * `api(route, demande)` : le serveur. `choisir()` : le chemin d'un fichier choisi par la fenêtre du système, '' si l'on renonce.
 * `change(genre)` : un modèle de ce genre a pris une nouvelle version.
 */
export function leServeur(etat, { api, choisir, change }) {
  const demander = async (route, demande) => (await api(route, demande)).json();
  let demandes = 0,
    lectures = 0,
    /** L'arrêt d'une étude, tant que le serveur ne l'a pas finie : la promesse, et ce qui la tient. */
    arret = null,
    finie = null,
    /** La liste des modèles, tant qu'elle se lit. */
    liste = null;

  /** Un geste de l'utilisateur ; ce qui n'a pas marché se lit à la place du résultat. */
  async function tenter(faire) {
    etat.changer({ echec: '' });
    try {
      await faire();
    } catch (erreur) {
      if (etat.modele) etat.changer({ echec: erreur.message });
      else etat.changer({ refus: { title: sansPoint(erreur.message), said: AILLEURS } });
    }
  }

  // ------------------------------------------------------------------------------------------------ choisir un modèle
  const refuser = refus => ({ modele: null, choix: null, refus, aPreparer: null });
  /** Ce que la réponse du serveur dit de ce fichier : un modèle, plusieurs, ou pourquoi il ne se réduit pas. */
  function comprendre(lu) {
    if (lu.choices) return { ...refuser(null), choix: lu.choices };
    const modele = lire(lu, etat.memoire);
    if (modele) return { ...refuser(null), modele };
    return refuser(lu.file.why ?? { title: sansPoint(lu.contexts?.find(un => un.why)?.why ?? ''), said: AILLEURS });
  }
  /**
   * Prend ce modèle. `etudier` : un modèle de chat jamais étudié l'est aussitôt, ou l'étude que l'on vient d'arrêter reprend ; celle d'un
   * autre s'arrête d'abord, et reprendra où elle en était. Rien ne se prend pendant une réduction.
   */
  async function prendre(chemin, { etudier = true, devine = true } = {}) {
    if (etat.reduit && etat.travail.path !== chemin) return;
    const numero = ++demandes,
      nom = etat.fichiers.find(un => un.path === chemin)?.name ?? chemin.split(/[\\/]/).at(-1),
      longue = setTimeout(() => etat.changer({ ...refuser(null), lecture: nom }), LONGUE);
    let compris;
    try {
      compris = comprendre(await demander('lab/preview', { path: chemin, guess: devine }));
    } catch (erreur) {
      if (erreur.code === A_PREPARER) compris = { ...refuser(null), aPreparer: { chemin } };
      else compris = refuser({ title: sansPoint(erreur.message), said: SANS_MOTEUR.includes(erreur.code) ? 'Paramètres › Application, à la ligne llama.cpp.' : AILLEURS });
    } finally {
      clearTimeout(longue);
    }
    if (numero !== demandes) return;
    const { modele } = compris,
      { analysis } = modele?.file ?? {},
      aEtudier = etudier && !etat.reduit && (analysis === 'none' || (analysis === 'running' && Boolean(arret))),
      avant = etat.etude;
    // Il se montre à l'étude tout de suite : la ville se dresse sans attendre que le serveur ait commencé.
    etat.changer({
      ...compris,
      ...modele?.depart,
      devine,
      ...(aEtudier && { arrive: true, arretee: false, etude: { state: 'running', path: modele.file.path, step: null, done: 0, parts: [] } }),
      lecture: '',
      echec: '',
      choisie: -1,
      visee: -1,
      libre: false,
      visite: -1,
    });
    if (aEtudier) await etudierLeModele(modele.file.path, avant);
  }
  /** Python est là, ou l'utilisateur s'en passe : le modèle qui l'attendait est repris. */
  async function reprendre({ sansPython = false } = {}) {
    const voulu = etat.aPreparer;
    if (!voulu) return;
    etat.changer({ aPreparer: null, sansPython });
    await prendre(voulu.chemin);
    if (voulu.reduire && etat.chemin === voulu.chemin && etat.phase === 'pret') await reduire();
  }
  /** Ce que l'on demande au serveur, avec ou sans Python. */
  const avecOuSans = demande => (etat.sansPython ? { ...demande, without: true } : demande);
  async function unAutreFichier() {
    await tenter(async () => {
      const chemin = await choisir();
      if (chemin) await prendre(chemin);
    });
  }

  // ------------------------------------------------------------------------------------------------ l'étude
  /** Le fil dit la suite. `avant` : celle que le serveur menait. */
  const etudierLeModele = (chemin, avant) =>
    tenter(async () => {
      if (enRoute(avant)) await arreterCelleDuServeur();
      if (etat.chemin !== chemin || etat.arretee) return;
      try {
        await demander('lab/analysis', avecOuSans({ path: chemin }));
      } catch (erreur) {
        if (erreur.code === A_PREPARER) return void (etat.chemin === chemin && etat.changer({ ...refuser(null), etude: null, arrive: false, aPreparer: { chemin } }));
        if (etat.chemin === chemin) etat.changer({ etude: null, arrive: false });
        throw erreur;
      }
    });
  /** Une seule à la fois : la suivante attend que le serveur ait fini celle-ci. */
  const arreterCelleDuServeur = () =>
    (arret ??= new Promise((suite, rate) => {
      finie = suite;
      demander('lab/analysis/cancel', {}).then(etude => enRoute(etude) || suite(), rate);
    }).finally(() => (arret = finie = null)));
  /** Le modèle s'en va avec elle ; le choisir de nouveau la reprend où elle en était. */
  const arreterLEtude = () => {
    etat.changer({ ...refuser(null), arretee: true, arrive: false });
    return tenter(async () => {
      await arreterCelleDuServeur();
      // (Reprise entre-temps, elle est de nouveau en route.)
      if (etat.arretee) etat.changer({ etude: null });
    });
  };
  /** Le fil ne dit que les parties neuves : la page garde les autres. À la fin, le modèle se relit d'abord, puis se montre. */
  async function suivreLEtude(etude) {
    // Celle que l'on arrête n'a plus qu'une chose à dire : qu'elle est finie.
    if (finie) return void (enRoute(etude) || finie());
    if (etude.path !== etat.etude?.path) {
      // Celle d'un autre modèle, commencée ailleurs.
      if (!etat.etudie) etat.changer({ etude });
      return;
    }
    if (enRoute(etude)) return etat.changer({ etude: { ...etude, parts: [...etat.etude.parts, ...etude.parts] } });
    const suivie = etat.etude,
      montree = etat.etudie && etude.path === etat.chemin;
    if (montree) await relire().catch(() => {});
    // (Un autre modèle a pu être choisi pendant que celui-ci se relisait : son étude n'est pas finie.)
    if (etat.etude !== suivie) return;
    etat.changer({ etude, echec: montree && etude.state === 'error' ? etude.error : etat.echec });
  }

  // ------------------------------------------------------------------------------------------------ la réduction, puis sa version
  const reduire = () =>
      tenter(async () => {
        const { modele, taille, contexte, devine } = etat,
          voulu = { path: etat.chemin, ...(modele.chat && { go: taille, context: contexte, guess: devine }) };
        let travail;
        try {
          travail = await demander('lab/convert', avecOuSans(voulu));
        } catch (erreur) {
          if (erreur.code !== A_PREPARER) throw erreur;
          return void etat.changer({ ...refuser(null), aPreparer: { chemin: voulu.path, reduire: true } });
        }
        etat.changer({ ...(!etat.reduit && { travail: { ...travail, parts: travail.parts ?? [] } }), choisie: -1, libre: false });
      }),
    arreterLaReduction = () => tenter(() => demander('generation/conversion/cancel', {})),
    /** La version cessera d'apprendre à ce pas, en gardant ce qu'elle a appris ; null : quand elle n'aura presque plus rien à gagner. */
    apprendreJusqua = pas =>
      tenter(async () => {
        const { path, learning } = await demander('generation/conversion/learning', { until: pas });
        if (learning && etat.travail.path === path) etat.changer({ travail: { ...etat.travail, learning } });
      }),
    arreterDApprendre = () => apprendreJusqua(0),
    /** La version de cette taille, déjà faite, apprend de l'original : rien ne s'étudie ni ne s'écrit de nouveau. */
    faireApprendre = () =>
      tenter(async () => {
        const travail = await demander('lab/learn', { path: etat.chemin, target: etat.place.faite });
        if (!etat.reduit) etat.changer({ travail: { ...travail, parts: travail.parts ?? [] }, choisie: -1, libre: false });
      }),
    /** Ce que l'analyse gardait pour les prochaines versions s'en va ; ce qu'elle a appris reste. */
    rendreLaPlace = () =>
      tenter(async () => {
        await demander('lab/release', { path: etat.chemin });
        await relire();
        etat.changer({});
      }),
    ouvrirLeDossier = () => tenter(() => demander('lab/folder', { path: etat.place.faite })),
    utiliser = () =>
      tenter(async () => {
        const { modele, place } = etat;
        // (Un modèle de chat a une version par taille et par contexte : elle se nomme, à côté de son original.)
        await demander('lab/use', modele.chat ? { path: etat.chemin, target: place.faite } : { path: place.faite });
        await relireLaListe();
        etat.changer({});
        change(modele.file.kind);
      });
  async function suivre(travail) {
    const travaillait = etat.reduit,
      suite = travaillait && etat.travail.path === travail.path,
      parts = [...(suite ? (etat.travail.parts ?? []) : []), ...(travail.parts ?? [])];
    if (enRoute(travail)) return etat.changer({ travail: { ...travail, parts } });
    // Finie, arrêtée ou ratée : ce qui est sur le disque se relit avant de se montrer.
    if (suite) await relire().catch(() => {});
    etat.changer({ travail, echec: suite && travail.state === 'error' ? travail.error : etat.echec });
    if (suite && travail.state === 'done') change(etat.modele?.file.kind);
  }

  // ------------------------------------------------------------------------------------------------ relire
  /** (La première lecture cherche dans tous les dossiers : elle peut répondre après la suivante, qui en sait plus.) */
  function relireLaListe() {
    const numero = ++lectures,
      lue = demander('lab').then(({ files, card }) => {
        if (numero === lectures) Object.assign(etat, { fichiers: files, memoire: card ?? 0 });
      });
    liste = lue.catch(() => {});
    return lue;
  }
  /** La liste, et le modèle montré, la taille et le contexte restant ceux que l'on a choisis. */
  async function relire() {
    const [chemin, numero] = [etat.chemin, demandes];
    await relireLaListe();
    if (!chemin) return;
    const { modele } = comprendre(await demander('lab/preview', { path: chemin, guess: etat.devine }));
    if (!modele || numero !== demandes) return;
    etat.modele = modele;
    if (!etat.place) Object.assign(etat, modele.depart);
  }
  /** Le devineur a sa place sur la carte, ou la rend aux poids : toutes les tailles changent, celles que l'on a choisies restent. */
  const deviner = oui =>
    tenter(async () => {
      const numero = demandes,
        { modele } = comprendre(await demander('lab/preview', { path: etat.chemin, guess: oui }));
      if (modele && numero === demandes) etat.changer({ modele, devine: oui });
    });
  /** La page se montre : la liste, et le modèle que le serveur étudie ou réduit, avec tout ce qui en est déjà fait. */
  async function montrer() {
    const avant = { etude: etat.etude, travail: etat.travail };
    try {
      const [travail, etude] = await Promise.all([demander('generation/conversion'), demander('lab/analysis'), relire()]);
      // (Sa fin a pu se perdre avec le fil.)
      if (!enRoute(etude)) finie?.();
      etat.changer({ travail: reunir(etat.travail, avant.travail, travail), etude: reunir(etat.etude, avant.etude, etude) });
      const ici = etat.reduit ? etat.travail.path : !etat.modele && etat.etudie ? etat.etude.path : '';
      // (Une version s'écrit telle qu'elle a été demandée, avec ou sans la place du devineur.)
      const devine = etat.travail.guess ?? etat.devine;
      if (ici && (ici !== etat.chemin || (etat.reduit && devine !== etat.devine))) await prendre(ici, { etudier: false, devine });
      // La taille et le contexte de ce qui s'écrit.
      if (etat.phase === 'cours' && etat.travail.go) etat.changer({ taille: etat.travail.go, contexte: etat.travail.context });
    } catch (erreur) {
      etat.changer(etat.modele ? { echec: erreur.message } : { refus: { title: sansPoint(erreur.message), said: '' } });
    }
  }

  return {
    listeLue: () => liste,
    prendre,
    reprendre,
    deviner,
    unAutreFichier,
    arreterLEtude,
    reduire,
    arreterLaReduction,
    apprendreJusqua,
    arreterDApprendre,
    faireApprendre,
    rendreLaPlace,
    ouvrirLeDossier,
    utiliser,
    montrer,
    suivre,
    suivreLEtude,
  };
}
