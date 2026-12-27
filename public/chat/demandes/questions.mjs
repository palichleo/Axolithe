/**
 * Les questions du modèle, une à la fois, à la place de la saisie (question.mjs) : « 1 sur 3 » et un trait par question, qui y ramène.
 * Un choix simple passe seul à la suivante ; à plusieurs choix, ou avec vos mots, c'est le bouton au bout de la case. Tout part
 * ensemble, une fois que chacune a sa réponse.
 */
import { noeud } from '../../composants/noeud.mjs';
import { reponseDite } from '../../transcript.mjs';
import { visible } from './mots.mjs';
import { blocDeQuestion } from './question.mjs';

/** Le temps de voir la coche se poser. */
const COCHE = 260;

/**
 * `demande` : `{questions: [{phrase, choix: [{mot, precision}], plusieurs}], qui}`, du serveur ; `texte` : la case où l'on écrit ;
 * `partir(rendues, lues)` : toutes les réponses, `{choix: [rangs], ecrit}` pour chacune, et `{question, reponse}` telles qu'elles se
 * lisent (faux : rien n'est parti) ; `quandChange()` : la question, une coche ou le bouton ont changé.
 */
export function blocDesQuestions(demande, { texte, partir, quandChange = () => {} }) {
  const { questions } = demande,
    qui = typeof demande.qui === 'string' ? visible(demande.qui.trim()) : '',
    dites = questions.map(() => ({ choix: new Set(), ecrit: '' }));
  let rang = 0,
    occupe = false,
    passe = false,
    bouger = faire => faire(),
    courant = null;

  const repondue = un => dites[un].choix.size > 0 || dites[un].ecrit !== '',
    mots = () => texte.value.trim(),
    prete = () => Boolean(mots()) || repondue(rang),
    /** Celles qui attendent encore, à part celle-ci. */
    restent = () => questions.map((_, un) => un).filter(un => un !== rang && !repondue(un)),
    enMots = un => reponseDite({ chosen: [...dites[un].choix].sort((a, b) => a - b).map(choix => questions[un].choix[choix].mot), written: dites[un].ecrit });
  courant = dessiner({ duClic: false });

  function dessiner({ duClic }) {
    const { phrase, choix, plusieurs } = questions[rang];
    return blocDeQuestion({
      nom: phrase,
      phrase: [phrase],
      precision: [plusieurs && 'Plusieurs choix possibles', qui && `Demandé par « ${qui} »`].filter(Boolean).join(' · '),
      pas:
        questions.length > 1
          ? questions.map((une, un) => ({ dit: `${un + 1} sur ${questions.length} : ${repondue(un) ? enMots(un) : une.phrase}`, ici: un === rang, faite: repondue(un), action: () => aller(un) }))
          : null,
      reponses: choix.map(({ mot, precision }, un) => ({ mot, suite: precision, coche: plusieurs ? 'plusieurs' : 'une', mise: dites[rang].choix.has(un), action: () => choisir(un) })),
      enMots: () => {},
      valider: () => envoyer(),
      duClic,
    });
  }

  /** Vos mots déjà donnés à cette question quittent la case avec elle. */
  function rendreLaCase() {
    if (dites[rang].ecrit && mots() === dites[rang].ecrit) texte.value = '';
  }
  /** … et y reviennent avec elle. */
  function reprendreLaCase() {
    if (!mots()) texte.value = dites[rang].ecrit;
  }
  function choisir(un) {
    if (passe || occupe) return;
    const { choix } = dites[rang];
    if (questions[rang].plusieurs) {
      const oui = !choix.has(un);
      if (oui) choix.add(un);
      else choix.delete(un);
      courant.cocher(un, oui);
      return quandChange();
    }
    rendreLaCase();
    for (const avant of choix) courant.cocher(avant, false);
    dites[rang] = { choix: new Set([un]), ecrit: '' };
    courant.cocher(un, true);
    passe = true;
    quandChange();
    setTimeout(() => {
      passe = false;
      avancer();
    }, COCHE);
  }
  /** La première sans réponse après celle-ci, sinon la première tout court ; plus aucune : tout part. */
  function avancer() {
    const reste = restent(),
      suivante = reste.find(un => un > rang) ?? reste[0];
    if (suivante === undefined) void envoyerTout();
    else aller(suivante);
  }
  function aller(vers) {
    if (passe || occupe || vers === rang) return;
    const ici = courant.element.isConnected,
      ecrivait = document.activeElement === texte;
    rendreLaCase();
    rang = vers;
    reprendreLaCase();
    const avant = courant;
    courant = dessiner({ duClic: true });
    if (!ici) return;
    bouger(() => {
      avant.element.replaceWith(courant.element);
      courant.arrive(bouger);
    });
    // (Une lettre tapée va dans la case ; qui y écrivait y reste.)
    if (!ecrivait) courant.element.focus({ preventScroll: true });
    quandChange();
  }
  /** Le bouton au bout de la case, ou Entrée : vos mots et ce qui est coché répondent à cette question. */
  function envoyer() {
    if (passe || occupe || !prete()) return;
    const ecrit = mots();
    // (Une seule réponse va : vos mots prennent la place du choix.)
    if (ecrit && !questions[rang].plusieurs) dites[rang].choix.clear();
    dites[rang].ecrit = ecrit;
    texte.value = '';
    avancer();
  }
  async function envoyerTout() {
    occuper(true);
    const rendues = dites.map(({ choix, ecrit }) => ({ choix: [...choix], ecrit })),
      lues = questions.map(({ phrase }, un) => ({ question: phrase, reponse: enMots(un) }));
    if ((await partir(rendues, lues)) !== false) return;
    occuper(false);
    reprendreLaCase();
    quandChange();
  }
  function occuper(oui) {
    occupe = oui;
    courant.occuper(oui);
  }

  return {
    get element() {
      return courant.element;
    },
    get nom() {
      return courant.nom;
    },
    saisie: { mots: true, arret: true, duClic: false },
    arrive(faireBouger) {
      bouger = faireBouger;
      courant.arrive(faireBouger);
    },
    entend: () => courant.entend(),
    touche: (...args) => courant.touche(...args),
    mesurer: () => courant.mesurer(),
    ecrit: () => courant.ecrit(),
    // (« 1 sur 3 » est déjà le sien.)
    compter: (...args) => questions.length < 2 && courant.compter(...args),
    occuper,
    envoyer,
    /** Ce que fait le bouton au bout de la case : la question suivante (un cercle), ou tout envoyer. */
    bouton() {
      const suivante = restent().length > 0,
        grise = occupe || !prete();
      return {
        suivante,
        grise,
        nom: suivante ? 'Question suivante' : 'Envoyer la réponse',
        bulle: !grise ? (suivante ? 'Question suivante' : 'Envoyer (Entrée)') : questions[rang].plusieurs ? 'Cochez au moins une réponse' : 'Choisissez une réponse, ou écrivez la vôtre',
      };
    },
  };
}

/** Vos réponses dans le fil, à droite : la question en petit, ce que vous avez répondu dessous (`reponsesDe`, transcript.mjs). */
export const bulleDeReponses = reponses =>
  noeud(
    'div',
    { classe: 'vos-reponses', role: 'group', 'aria-label': 'Vos réponses' },
    ...reponses.map(({ question, reponse }) => noeud('div', {}, noeud('p', { classe: 'vos-reponses-question', texte: question }), noeud('p', { texte: reponse }))),
  );
