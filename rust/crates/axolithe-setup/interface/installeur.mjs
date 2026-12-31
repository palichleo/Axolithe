/**
 * La page de l'installateur : elle montre, la fenêtre (src/fenetre.rs) fait. Ce qu'elle sait lui vient par
 * `installeur.recevoir(message)` ; ce que l'utilisateur fait part par `envoyer`. Un écran est une fonction d'ecrans.mjs,
 * d'entretien.mjs ou de modele.mjs ; scene.mjs le montre. Une avancée ne touche que ce qui bouge.
 */
import { boutonIcone } from '/composants/bouton.mjs';
import { poserBulles } from './bulles.mjs';
import { poserLeDeplacement } from './deplacer.mjs';
import { ECRANS, avancee } from './ecrans.mjs';
import { ECRANS_D_ENTRETIEN, desinstalle, resteARetirer } from './entretien.mjs';
import { ECRANS_DU_MODELE, preremplir } from './modele.mjs';
import { oui } from './pieces.mjs';
import { montrer, suivre } from './scene.mjs';
import { T } from './textes.mjs';

const $ = id => document.getElementById(id);
export const envoyer = message => globalThis.ipc?.postMessage(JSON.stringify(message));

/** Ce que la page sait. */
export const etat = {
  ecran: '',
  depart: null, // ce que la fenêtre a dit en ouvrant
  lieux: null, // les dossiers, la place
  creation: null, // { oui, detail }
  carte: null,
  conseils: [],
  ancien: null, // l'ancienne version (en Node) à reprendre : { dossier, conversations, prises, … }
  bureau: true,
  dictee: true,
  blocs: [], // les blocs d'Axolithe à ajouter tout de suite, par leur nom
  parcours: null, // l'installation en cours
  plancher: 0, // où en était, de 0 à 1, ce qu'on reprend
  moteurRefuse: '', // le llama-server localisé ne convient pas
  modele: '', // le nom du modèle de chat choisi
  local: { fichier: null, projecteur: null, pick: '' },
  service: 'chatgpt',
  distants: null,
  claude: { cle: '', refusee: false, attend: false, texte: '' },
  autre: { preset: 'mistral', modele: '', adresse: '', cle: '', vision: false, texte: '', attend: false },
  soin: '', // « maj », « reparer » ou « desinstaller » pendant qu'il se fait
  axolithe: '', // « se-ferme », « occupe », « muet » : ce que le soin attend
  fraction: null, // où en est le soin, une fois qu'il écrit
  retirer: { donnees: false, modeles: false },
  resultat: null,
  echec: null,
};
const TOUS = { ...ECRANS, ...ECRANS_D_ENTRETIEN, ...ECRANS_DU_MODELE };

/** Montre un écran ; le même, il prend ce qui a changé. */
export function aller(nom) {
  const neuf = etat.ecran !== nom;
  etat.ecran = nom;
  montrer(TOUS[nom](), neuf);
}
/** Le même écran, avec ce qui vient de changer. */
export function redessiner(...noms) {
  if (!noms.length || noms.includes(etat.ecran)) aller(etat.ecran);
}
// ---------------------------------------------------------------- où en était ce qui a été coupé
/** Gardé par la vue web, à côté de ses fichiers : l'installateur rouvert remet la barre où elle en était. */
const CLE = 'avancee';
let ecrite = '';
function garderLAvancee(quoi, fraction) {
  const dite = fraction === null ? '' : `${quoi}:${fraction.toFixed(2)}`;
  if (dite === ecrite) return;
  ecrite = dite;
  try {
    if (dite) localStorage.setItem(CLE, dite);
    else localStorage.removeItem(CLE);
  } catch {
    // Sans mémoire, pas de barre à la reprise.
  }
}
/** Pour un écran : la barre là où `quoi` s'est arrêté, sans nombre ; rien si on ne le sait pas. */
export function avanceeGardee(quoi) {
  let lue = '';
  try {
    lue = localStorage.getItem(CLE) ?? '';
  } catch {
    // Comme si rien n'était gardé.
  }
  const [de, fraction] = lue.split(':');
  return de === quoi && Number(fraction) >= 0 ? { avance: () => Number(fraction), garde: true } : {};
}

// ---------------------------------------------------------------- ce que la fenêtre dit
const depuisLeDepart = d =>
  d.webkit && !d.webkit.presente ? 'webkit' : d.mode === 'desinstaller' ? 'desinstaller' : d.mode === 'entretien' ? 'deja' : 'accueil';
/** Ce qui change l'écran d'une installation ; le reste avance sans le refaire. */
const signature = v => (v ? [v.fini, v.programme, ...v.elements.filter(l => l.etat === 'echec').map(l => l.element + l.raison)].join('|') : '');
/** Axolithe s'en va : les nouvelles de l'installation ne comptent plus. */
const partant = () => ['retrait', 'arret'].includes(etat.ecran);

const RECU = {
  depart(m) {
    etat.depart = m;
    $('version').textContent = m.porte ?? '';
    aller(depuisLeDepart(m));
  },
  tailles(m) {
    Object.assign((etat.depart.desinstaller ??= {}), m);
    redessiner('desinstaller');
  },
  machine(m) {
    Object.assign(etat, { creation: m.creation, carte: m.carte, conseils: m.conseils ?? [] });
    redessiner('accueil', 'dossiers', 'local');
  },
  emplacements(m) {
    etat.lieux = m;
    redessiner('accueil', 'dossiers');
  },
  apercu(m) {
    etat.ancien = m.annule ? null : m;
    redessiner('accueil', 'dossiers');
  },
  parcours(m) {
    if (m.vue.annulee || partant()) return;
    // Reprise, elle ne redescend pas : ce qui était fait est vite retrouvé.
    m.vue.pourcent = Math.max(m.vue.pourcent, etat.plancher * 100);
    const change = signature(etat.parcours) !== signature(m.vue),
      finie = m.vue.fini && m.vue.programme;
    etat.parcours = m.vue;
    garderLAvancee('installation', m.vue.fini ? null : avancee());
    if (finie) {
      if (!change) return;
      if (etat.ecran === 'fin') return redessiner();
      if (['installation', 'quitter'].includes(etat.ecran)) aller('fin');
      return redessiner('local', 'enligne');
    }
    // Un raté de plus, ou un raté qu'on refait : l'écran change. Sinon, seulement ce qui avance.
    if (etat.ecran === 'fin' || (etat.ecran === 'quitter' && m.vue.fini)) aller('installation');
    else if (change && etat.ecran === 'installation') redessiner();
    else suivre();
  },
  annulee(m) {
    garderLAvancee('', null);
    // Ce qui n'a pas pu partir se dit ; « Réessayer » refait le même retrait.
    if (m.restes.length) {
      etat.resultat = resteARetirer(m.restes, () => envoyer({ type: 'annuler' }));
      return aller('resultat');
    }
    Object.assign(etat, { parcours: null, modele: '', moteurRefuse: '' });
    // (« Modifier le dossier » attend déjà sur ses dossiers.)
    if (etat.ecran !== 'dossiers') aller('accueil');
  },
  /** La croix pendant une installation : la question ; pressée encore, l'installation continue. */
  quitter() {
    if (!partant()) aller(etat.ecran === 'quitter' ? 'installation' : 'quitter');
  },
  fichier(m) {
    if (m.quoi === 'modele') Object.assign(etat.local, { fichier: m, pick: '' });
    else etat.local.projecteur = m;
    redessiner('local');
  },
  connexion() {},
  'en-ligne'(m) {
    etat.distants = m;
    if (etat.service === 'autre') preremplir();
    redessiner('enligne');
  },
  'cle-claude'(m) {
    Object.assign(etat.claude, { attend: false, refusee: !m.ok && Boolean(etat.claude.cle), texte: m.ok || m.refusee ? '' : m.texte });
    redessiner('enligne');
  },
  autre(m) {
    etat.autre.attend = false;
    if (m.ok) return actions.prendre({ genre: 'en-ligne' }, etat.autre.modele.trim() || T.modeleEnLigne);
    etat.autre.texte = m.texte;
    redessiner('enligne');
  },
  // ---------- un Axolithe déjà installé
  axolithe(m) {
    etat.axolithe = m.etat;
    redessiner('soin');
  },
  avancee(m) {
    const commence = etat.fraction === null;
    Object.assign(etat, { axolithe: '', fraction: Math.max(m.fraction, etat.plancher) });
    if (etat.soin === 'maj') garderLAvancee('maj', etat.fraction);
    if (commence) redessiner('soin');
    else suivre();
  },
  renonce() {
    finDuSoin();
    aller(etat.depart.mode === 'desinstaller' ? 'desinstaller' : 'deja');
  },
  'mis-a-jour'(m) {
    garderLAvancee('', null);
    if (m.suite) return actions.finirLeReste();
    // Rien à demander : Axolithe revient tout seul, avec ce qui était ouvert.
    terminer({ place: 'basse', titre: T.aJour(m.version), phrase: T.seRouvre }, () => setTimeout(() => envoyer({ type: 'ouvrir' }), 1600));
  },
  repare(m) {
    if (m.suite) return actions.finirLeReste();
    terminer({
      place: 'grande',
      titre: T.repare,
      phrase: m.remis ? T.repareRemis(m.remis) : T.repareRien,
      gestes: [oui(T.ouvrir, () => envoyer({ type: 'ouvrir' }))],
    });
  },
  desinstalle(m) {
    if (m.restes.length) {
      finDuSoin();
      etat.resultat = resteARetirer(m.restes);
      return aller('resultat');
    }
    finDuSoin();
    etat.resultat = desinstalle(m);
    aller('resultat');
  },
  'rien-ne-reste': () => envoyer({ type: 'ouvrir' }),
  webkit(m) {
    etat.depart.webkit = m;
    if (m.presente) aller(depuisLeDepart(etat.depart));
  },
  erreur(m) {
    if (m.pendant === 'en-ligne') {
      etat.distants = { ...etat.distants, [etat.service]: { ...(etat.distants?.[etat.service] ?? {}), pending: false, error: m.texte } };
      return redessiner('enligne');
    }
    // Le fichier localisé ne convient pas : dit sur la ligne du moteur, l'installation continue.
    if (m.pendant === 'moteur') {
      etat.moteurRefuse = m.texte;
      return redessiner('installation', 'fin');
    }
    finDuSoin();
    garderLAvancee('', null);
    etat.echec = m;
    aller('echec');
  },
};
function finDuSoin() {
  Object.assign(etat, { soin: '', axolithe: '', fraction: null });
}
/** Un soin fini : ce qu'il a donné. */
function terminer(resultat, puis = () => {}) {
  etat.resultat = resultat;
  finDuSoin();
  aller('resultat');
  puis();
}

// ---------------------------------------------------------------- ce que plusieurs écrans font
export const actions = {
  ecran: nom => TOUS[nom](),
  installer() {
    etat.plancher = etat.depart?.interrompue ? (avanceeGardee('installation').avance?.() ?? 0) : 0;
    etat.parcours = { elements: [], journal: [], pourcent: etat.plancher * 100, programme: false, fini: false };
    envoyer({ type: 'installer', bureau: Boolean(etat.depart?.bureau) && etat.bureau, dictee: etat.dictee, blocs: etat.blocs });
    aller('installation');
  },
  /** Ce qui restait d'une installation coupée. */
  finirLeReste() {
    finDuSoin();
    etat.plancher = 0;
    etat.parcours = { elements: [], journal: [], pourcent: 0, programme: true, fini: false };
    aller('installation');
    envoyer({ type: 'terminer' });
  },
  soigner(soin, message) {
    finDuSoin();
    etat.plancher = soin === 'maj' && etat.depart?.aFinir ? (avanceeGardee('maj').avance?.() ?? 0) : 0;
    etat.soin = soin;
    aller('soin');
    envoyer(message);
  },
  suspendre() {
    aller('arret');
    envoyer({ type: 'suspendre' });
  },
  toutRetirer() {
    aller('retrait');
    envoyer({ type: 'annuler' });
  },
  /** Le modèle choisi part avec l'installation ; on y revient. */
  prendre(modele, nom) {
    envoyer({ type: 'modele', modele });
    etat.modele = nom;
    actions.retourALInstallation();
  },
  retourALInstallation: () => aller(etat.parcours?.fini && etat.parcours.programme ? 'fin' : 'installation'),
};

// ---------------------------------------------------------------- la fenêtre
const fermer = boutonIcone({ icone: 'x', nom: T.fermer, action: () => envoyer({ type: 'fermer' }) });
fermer.id = 'fermer';
$('barre-boutons').append(boutonIcone({ icone: 'min', nom: T.reduire, action: () => envoyer({ type: 'reduire' }) }), fermer);
// (Le nombre de la barre se refait avec son écran.)
$('colonne').addEventListener('click', evenement => evenement.target.closest('#nombre:enabled') && actions.retourALInstallation());
poserBulles($('fenetre'));
poserLeDeplacement(envoyer);
// Échap : « Retour », ou « Continuer » devant la question.
document.addEventListener('keydown', evenement => {
  if (evenement.key === 'Escape' && !evenement.defaultPrevented) document.querySelector('#fenetre > :not(.part) .echap')?.click();
});
// Rien du navigateur : ni son menu, ni ses raccourcis.
document.addEventListener('contextmenu', evenement => evenement.target.closest?.('input, .journal') || evenement.preventDefault());

globalThis.installeur = { recevoir: message => RECU[message.type]?.(message), etat, aller };
envoyer({ type: 'pret' });
