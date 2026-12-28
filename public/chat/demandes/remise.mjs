/**
 * Remettre les fichiers comme avant une réponse d'Axolithe, ou les rétablir : les mots de l'icône et de la question, et la
 * question elle-même, à la place de la saisie ; celle, aussi, que pose une réponse qui va partir. Le serveur dit ce qui peut revenir
 * et ce qui ne bouge pas (`/api/changements`).
 */
import { listeDesFichiers } from './fichiers.mjs';
import { compte, visible } from './mots.mjs';
import { blocDeQuestion } from './question.mjs';

const SENS = {
  remettre: {
    icone: 'annule',
    nom: 'Remettre les fichiers comme avant cette réponse',
    oui: 'Remettre',
    fait: 'Fichiers remis',
    un: 'redevient comme avant.',
    plusieurs: 'redeviennent comme avant.',
  },
  retablir: {
    icone: 'retabl',
    nom: 'Rétablir les fichiers de cette réponse',
    oui: 'Rétablir',
    fait: 'Fichiers rétablis',
    un: 'redevient comme après cette réponse.',
    plusieurs: 'redeviennent comme après cette réponse.',
  },
};
/** Les mots d'un sens : `icone`, `nom` (sa bulle), `oui` (sa réponse), `fait`. */
export const motsDe = sens => SENS[sens];

/** Ce que fait un fichier qui ne revient pas, et ce que font plusieurs ; de même, revenus seulement à une version d'entre-temps. */
const NE_BOUGE_PAS = ['ne bouge pas', 'ne bougent pas'],
  EN_PARTIE = ['ne revient qu’en partie', 'ne reviennent qu’en partie'];
/** Pourquoi, après le nom d'un fichier ; après le nombre de plusieurs. */
const RAISONS = {
  change: [reste => `a changé depuis : il ${reste}.`, restent => `ont changé depuis : ils ${restent}.`],
  'reponse-suivante': [reste => `${reste} : changé par une réponse suivante, à remettre d’abord.`, restent => `${restent} : changés par une réponse suivante, à remettre d’abord.`],
  absent: [() => 'n’est plus là.', () => 'ne sont plus là.'],
  'place-prise': [reste => `${reste} : un autre fichier est à sa place.`, restent => `${restent} : un autre fichier est à leur place.`],
  'trop-gros': [reste => `${reste} : plus de 10 Mo, pas gardé.`, restent => `${restent} : plus de 10 Mo, pas gardés.`],
  'trop-ancien': [reste => `${reste} : trop ancien, plus gardé.`, restent => `${restent} : trop anciens, plus gardés.`],
  'pas-garde': [reste => `n’a pas pu être gardé : il ${reste}.`, restent => `n’ont pas pu être gardés : ils ${restent}.`],
  interrompu: [reste => `${reste} : Axolithe a été coupé pendant ce changement.`, restent => `${restent} : Axolithe a été coupé pendant ces changements.`],
  'disque-absent': [reste => `${reste} : son disque n’est pas branché.`, restent => `${restent} : leur disque n’est pas branché.`],
  refuse: [reste => `${reste} : refusé par le système.`, restent => `${restent} : refusés par le système.`],
};
/** Une raison que cette page ne connaît pas. */
const AUTRE = [() => 'ne peut pas bouger.', () => 'ne peuvent pas bouger.'];

/** Ce qui ne revient pas entièrement, une raison à la fois, dans l'ordre où elles se rencontrent : `{siens, dit}`, `dit` se met après leur nombre. */
function parRaison(laisses) {
  const groupes = new Map();
  for (const laisse of laisses) {
    const cle = `${laisse.raison} ${Boolean(laisse.enPartie)}`;
    groupes.set(cle, [...(groupes.get(cle) ?? []), laisse]);
  }
  return [...groupes.values()].map(siens => {
    const [{ raison, enPartie }] = siens,
      plusieurs = siens.length > 1 ? 1 : 0;
    return { siens, dit: (Object.hasOwn(RAISONS, raison) ? RAISONS[raison] : AUTRE)[plusieurs]((enPartie ? EN_PARTIE : NE_BOUGE_PAS)[plusieurs]) };
  });
}
/** Les mêmes en une phrase par raison ; seul, un fichier est nommé. `laisses` : `{chemin, nom, raison, enPartie}`. */
export const laissesDits = laisses =>
  parRaison(laisses)
    .map(({ siens, dit }) => `${siens.length === 1 ? visible(siens[0].nom) : compte(siens.length, 'fichier')} ${dit}`)
    .join(' ');

/** « 212 fichiers reviennent à leur place. » quand tous ont seulement changé de place ; '' : aucun ne revient. */
function revientDit(sens, combien, deplaces) {
  if (!combien) return '';
  const fichiers = compte(combien, 'fichier');
  if (sens === 'remettre' && deplaces === combien) return `${fichiers} ${combien > 1 ? 'reviennent à leur place.' : 'revient à sa place.'}`;
  return `${fichiers} ${SENS[sens][combien > 1 ? 'plusieurs' : 'un']}`;
}

/** Rien ne reviendrait, d'après la prévision du serveur. */
export const rienNeRevient = prevu => !prevu.reviennent && !prevu.retires?.length;

/** Les fichiers dont parle la question : « 213 fichiers » ; « fichier », quand il est seul. */
function fichiersDits({ reviennent, retires = [], laisses = [] }) {
  const total = reviennent + retires.length + laisses.length;
  return { seul: total === 1, mot: total === 1 ? 'fichier' : compte(total, 'fichier') };
}
const saufDit = combien => (combien ? `, sauf ${combien.toLocaleString('fr-FR')}` : '');
/** Ce que la réponse entraîne : « Vos fichiers redeviennent comme avant, sauf 2 ». */
export function suiteDite(prevu) {
  const { sens, reviennent, laisses = [] } = prevu,
    sauf = saufDit(laisses.length),
    { seul } = fichiersDits(prevu);
  // Il n'y avait rien avant : ce qui a été créé s'en va, et cela se dit.
  if (!reviennent) return seul ? 'Il sera supprimé : Axolithe l’a créé' : `Ils seront supprimés${sauf} : Axolithe les a créés`;
  return `${seul ? 'Votre fichier redevient' : 'Vos fichiers redeviennent'} comme ${sens === 'remettre' ? 'avant' : 'après cette réponse'}${sauf}`;
}
/**
 * Les textes récrits pendant une commande, peut-être par vous, qui s'en iraient : la suite de la même phrase. `part` : la réponse part,
 * « Rétablir » avec elle.
 */
function recritsDits(prevu, part = false) {
  const { recrits = [] } = prevu;
  if (!recrits.length) return '';
  const qui = fichiersDits(prevu).seul ? 'Il' : `« ${visible(recrits[0].nom)} »`,
    [dit, perdu] = recrits.length > 1 ? [`${recrits.length.toLocaleString('fr-FR')} ont été récrits`, 'ces textes seront perdus'] : [`${qui} a été récrit`, 'ce texte sera perdu'];
  return `. ${dit} pendant une commande${part ? ` : ${perdu}` : ''}`;
}

const RENDU = ' : « Rétablir » rend ce qu’il y a aujourd’hui';
const sansPoint = phrase => phrase.replace(/\.$/, '');
/**
 * Ce que montre « 213 fichiers », d'après la prévision et ce que le serveur dit des fichiers de la réponse : d'abord ce qui ne
 * reviendra pas et pourquoi, puis ce qui sera supprimé, puis ce qui revient. `[{titre, rangs}]` (fichiers.mjs). `part` : comme
 * `recritsDits`.
 */
export function groupesDe({ sens, laisses = [], recrits = [], commande = false }, fichiers, part = false) {
  const remettre = sens === 'remettre',
    rendu = part ? '' : RENDU,
    restent = new Set(laisses.map(laisse => laisse.chemin)),
    // (Déjà dans ce sens-là, il n'est pas concerné.)
    bougent = fichiers.filter(({ etat, chemin }) => etat !== (remettre ? 'remis' : 'fait') && !restent.has(chemin)),
    place = ({ quoi, chemin, de }) => (quoi !== 'deplace' ? { ici: chemin } : remettre ? { ici: chemin, apres: de } : { ici: de, apres: chemin }),
    groupe = (siens, un, plusieurs) => (siens.length ? [{ titre: `${siens.length.toLocaleString('fr-FR')} ${sansPoint(siens.length > 1 ? plusieurs : un)}`, rangs: siens.map(place) }] : []),
    // (Un fichier qu'elle créait, coupé aussi, reste dit « sera supprimé » : c'est ce qui compte.)
    coupes = remettre ? bougent.filter(({ coupe, quoi }) => coupe && quoi !== 'cree') : [],
    de = quoi => bougent.filter(fichier => fichier.quoi === quoi && !coupes.includes(fichier));
  return [
    ...parRaison(laisses).map(({ siens, dit }) => ({ titre: `${compte(siens.length, 'fichier')} ${sansPoint(dit)}`, rangs: siens.map(({ chemin }) => ({ ici: chemin })) })),
    ...(commande && remettre ? [{ titre: 'Ce que ses commandes ont changé d’autre ne revient pas', rangs: [] }] : []),
    ...(remettre
      ? [
          // Ce qu'il y a là n'est ni l'ancien, ni ce qu'Axolithe écrivait : gardé, au cas où. (Un récrit est aussi dit plus bas, ou
          // plus haut : là, c'est ce qu'il devient.)
          ...groupe(recrits, `a été récrit pendant une commande${rendu}`, `ont été récrits pendant une commande${rendu}`),
          ...groupe(coupes, `avait été coupé en s’écrivant${rendu}`, `avaient été coupés en s’écrivant${rendu}`),
          ...groupe(de('cree'), 'sera supprimé : créé par Axolithe', 'seront supprimés : créés par Axolithe'),
          ...groupe(de('deplace'), 'revient à sa place', 'reviennent à leur place'),
          ...groupe(de('modifie'), SENS.remettre.un, SENS.remettre.plusieurs),
        ]
      : groupe(bougent, SENS.retablir.un, SENS.retablir.plusieurs)),
  ];
}

/** Ce qui s'est passé autrement qu'annoncé ; '' : tout s'est fait comme dit. `prevu` : la prévision, `fait` : le résultat. */
export function ecartDit(prevu, fait) {
  const cle = ({ chemin, raison }) => `${raison} ${chemin}`,
    annonces = new Set((prevu.laisses ?? []).map(cle)),
    imprevus = (fait.laisses ?? []).filter(laisse => !annonces.has(cle(laisse))),
    retires = prevu.retires?.length ?? 0,
    autant = fait.revenus === prevu.reviennent + retires;
  if (autant && !imprevus.length) return '';
  const deplaces = !retires && prevu.deplaces === prevu.reviennent ? fait.revenus : 0;
  return [autant ? '' : revientDit(prevu.sens, fait.revenus, deplaces), laissesDits(imprevus)].filter(Boolean).join(' ');
}

/**
 * L'icône sous une réponse, d'après ce que le serveur en dit : `{sens, icone, nom, empeche}` ; null : elle n'a changé aucun
 * fichier. `epuisee` : plus rien d'elle ne peut être remis, d'après le disque.
 */
export function iconeDite({ fichiers = [], aRemettre = 0, aRetablir = 0 }, epuisee = false) {
  if (!fichiers.length) return null;
  const sens = aRetablir && (!aRemettre || epuisee) ? 'retablir' : 'remettre',
    empeche = aRemettre || aRetablir ? '' : laissesDits(fichiers.filter(fichier => fichier.raison));
  return { sens, icone: SENS[sens].icone, nom: SENS[sens].nom, empeche };
}

/** Une question sur ces fichiers : `debut` et `fin` entourent leur nombre, qui ouvre leur liste. */
function blocDesFichiers({ debut, fin, reponses, part }, prevu, fichiers) {
  const phrase = [debut, { mot: fichiersDits(prevu).mot, ouvre: () => listeDesFichiers(groupesDe(prevu, fichiers, part)) }, fin];
  return blocDeQuestion({ nom: phrase.map(morceau => morceau.mot ?? morceau).join(''), phrase, reponses, duClic: true });
}
/** La question, d'après la prévision (`dite`) et les `fichiers` de la réponse : `remettre()` et `laisser()`, ses deux réponses. */
export function blocDeRemise(dite, fichiers, { remettre, laisser }) {
  // Rien n'en reviendrait entièrement : sa réponse est grisée, et rien ne bougera, même en partie.
  const prevu = rienNeRevient(dite) ? { ...dite, recrits: [], laisses: (dite.laisses ?? []).map(laisse => ({ ...laisse, enPartie: false })) } : dite,
    { oui } = SENS[prevu.sens],
    { seul } = fichiersDits(prevu),
    coupe = seul && prevu.sens === 'remettre' && prevu.reviennent && fichiers.some(fichier => fichier.coupe) ? ', Axolithe avait été coupé en l’écrivant' : '',
    reponses = [
      { mot: oui, suite: suiteDite(prevu) + coupe + recritsDits(prevu), eteint: rienNeRevient(prevu) ? sansPoint(laissesDits(prevu.laisses ?? [])) : '', action: remettre },
      { mot: 'Ne rien changer', sortie: true, action: laisser },
    ];
  return blocDesFichiers({ debut: `${oui} ${seul ? 'le' : 'les'} `, fin: prevu.sens === 'remettre' ? ' comme avant cette réponse ?' : ' de cette réponse ?', reponses }, prevu, fichiers);
}

/** Les deux gestes qui font partir une réponse, par leur icône (chat/saisie/repartir.mjs, `takeBack`). */
const PARTIR = { refaire: 'régénérer', ecrit: 'modifier' };
/**
 * La réponse va partir, et avec elle ce qui remettrait ses fichiers : `annuler()`, `garder()` et `renoncer()`. `geste` : `refaire` ou
 * `ecrit`.
 */
export function blocDuDepart(geste, prevu, fichiers, { annuler, garder, renoncer }) {
  const { seul } = fichiersDits(prevu),
    reponses = [
      { mot: 'Annuler les changements', suite: suiteDite(prevu) + recritsDits(prevu, true), action: annuler },
      { mot: 'Garder les changements', suite: 'Vous ne pourrez plus les annuler', action: garder },
      { mot: `Ne pas ${PARTIR[geste]}`, sortie: true, action: renoncer },
    ];
  return blocDesFichiers({ debut: `Avant de ${PARTIR[geste]}, que faire ${seul ? 'du' : 'des'} `, fin: ` changé${seul ? '' : 's'} par cette réponse ?`, reponses, part: true }, prevu, fichiers);
}

/** Des réponses parties, leurs fichiers remis : `fichiers`, ce que le serveur en dit ; « Vos fichiers sont comme avant, sauf 2. » */
export function remisDits(fichiers) {
  const restent = fichiers.filter(({ etat }) => etat !== 'remis').length;
  return `${fichiers.length === 1 ? 'Votre fichier est' : 'Vos fichiers sont'} comme avant${saufDit(restent)}.`;
}
