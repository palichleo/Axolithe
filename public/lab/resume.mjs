/**
 * Ce que le haut de la page dit et propose dans chaque état : des mots et des gestes, rien qui se dessine.
 *
 *   resumer(etat) → { dit: [{ mot, fort, bulle, aussi }], temps, avance, reduit, gestes: [{ mot, sorte, geste, avec, eteint, bulle }] }
 *
 * `temps` : ce qui reste à attendre avant de commencer ; `avance` : la part faite, en grand. `reduit` : la flèche vers le poids réduit
 * s'allume. `aussi` : ce morceau en une phrase, pour la bulle où il passe quand la ligne est trop longue (`replier`). `geste` : son nom dans
 * tete.mjs, `avec` : ce qu'il règle.
 */
import { contexteDit, duree, enGo, gagnee, INSECABLE, avec, minuscule, pourcent } from './mots.mjs';

const QUALITES = ['Trop loin de l’original', 'La différence se voit', 'Très proche de l’original', 'Comme l’original'],
  /** L'étape de l'étude (routes/lab_etude/vue.rs), en mots ; les autres regardent ses poids. */
  ETAPES = { whole: 'Je prépare la lecture', light: 'Je prépare la lecture', texts: 'Il lit nos textes', parts: 'J’essaie chaque partie', sizes: 'Je compare des versions entières' },
  PREMIERE = 'Je regarde ses poids',
  /** Un gain plus petit s'écrirait « 0 % ». */
  VISIBLE = 0.005,
  SUR = 'Un token est sûr quand l’original lui donnait plus de 90 %.',
  INUTILE = 'Elle répond déjà comme l’original : apprendre de lui n’y changerait presque rien.',
  sansPoint = phrase => phrase.replace(/\.$/, '');

/** Ce qu'il reste de l'original : ses tokens sûrs, comptés ou prévus, jamais plus précis que ce que le serveur sait. */
function fidelite({ juste, qualite, appris }) {
  if (!juste)
    return qualite === null
      ? { mot: 'Estimation', bulle: 'Personne n’a encore comparé ses réponses.' }
      : { mot: `${QUALITES[qualite]}, estimation`, bulle: 'Personne ne l’a encore comparé à l’original.' };
  const { about, over, under, counted } = juste,
    combien = over ? `Plus de ${over}` : under ? `Moins de ${under}` : counted ? String(about) : `Environ ${about}`;
  return {
    mot: `${combien} tokens sûrs sur 1${INSECABLE}000 identiques à l’original`,
    bulle: `${counted ? 'Compté sur de vrais textes, une fois la version faite.' : 'Prévu d’après l’analyse.'} ${SUR}${appris >= VISIBLE ? ` Apprendre l’a rapprochée de l’original de ${gagnee(appris)}.` : ''}`,
  };
}

/** Ce qu'il faut savoir de plus de cette version, une seule chose, la plus grave d'abord ; rien, d'ordinaire. */
function deplus({ modele: { file }, place }) {
  // (La moitié d'une paire tournerait avec l'autre : le serveur dit ce qui manque.)
  if (file.missing) return { mot: 'il lui manque son second fichier', bulle: file.missing, aussi: file.missing };
  if (!file.runs) return { mot: 'Axolithe ne sait pas encore le faire tourner', aussi: 'Axolithe ne sait pas encore le faire tourner.' };
  if (place.vive) return { mot: 'avec l’aide de la mémoire vive', aussi: 'Avec l’aide de la mémoire vive.' };
  if (file.vision === false) return { mot: 'texte seul', aussi: 'Texte seul.' };
  return (
    place.table > 0 && {
      mot: `${enGo(place.porte)} sur la carte`,
      bulle: 'Le reste est une grande table, lue sur le disque au fil des mots : elle ne prend ni la carte, ni la mémoire vive.',
      aussi: `${enGo(place.porte)} sur la carte, le reste se lit sur le disque.`,
    }
  );
}
/** La même phrase, plus courte : ce qu'il faut savoir de plus passe dans la bulle du morceau d'avant. */
export function replier(dit) {
  const reste = dit.filter(un => !un.aussi),
    dernier = reste.at(-1),
    { aussi } = dit.find(un => un.aussi);
  return [...reste.slice(0, -1), { ...dernier, bulle: [dernier.bulle, aussi].filter(Boolean).join(' ') }];
}

/** Écrite, elle n'a pas appris de l'original : pourquoi se lit au survol, et le geste est à côté. */
const ignorante = ({ ignore }) => ignore && { mot: 'n’a pas appris de l’original', bulle: ignore },
  apprendre = ({ apprend, appris, inutile }) => apprend && { mot: appris ? 'Apprendre encore' : 'Faire apprendre', geste: 'faireApprendre', bulle: inutile ? INUTILE : '' };

const arreter = geste => ({ mot: 'Arrêter', geste }),
  /** Le geste de la page. Il reste à sa place quand il est impossible, et dit pourquoi. */
  reduire = (eteint = '') => ({ mot: 'Réduire', sorte: 'clair', geste: 'reduire', eteint });

function pendantLEtude({ etude, arrive, part, modele }) {
  if (arrive) return { dit: [{ mot: `${modele.couches} layers` }], gestes: [arreter('arreterLEtude')] };
  const mot = etude.state === 'waiting' && etude.why ? sansPoint(etude.why) : (ETAPES[etude.step] ?? PREMIERE);
  return { dit: [{ mot }], avance: pourcent(part), gestes: [arreter('arreterLEtude')] };
}
function pendantLaLecon({ lecon, apprend }) {
  // (Elle relit une dernière fois ce qu'elle a gagné, puis s'enregistre.)
  if (!apprend) return { dit: [{ mot: 'Elle garde ce qu’elle a appris' }], gestes: [] };
  return {
    dit: [
      { mot: 'Elle apprend de l’original', bulle: 'L’original a répondu à de vrais textes. Votre version y répond aussi, et se corrige un peu à chaque fois.' },
      lecon.proche >= VISIBLE && { mot: `${gagnee(lecon.proche)} plus proche`, bulle: 'Mesuré à l’instant, sur des textes qu’elle n’apprend pas.' },
    ],
    // (Avant le premier pas, personne ne sait ce que dure un autre.)
    avance: lecon.allure ? duree(lecon.secondes) : '',
    gestes: [{ mot: 'S’arrêter là', geste: 'arreterDApprendre' }],
  };
}
function pendantLaReduction(etat) {
  const { travail, place, part, lecon } = etat;
  if (lecon && !travail.why) return pendantLaLecon(etat);
  // (Tout est écrit : ce qu'elle attend maintenant ne se compte pas en octets.)
  const avance = travail.why && part >= 1 ? '' : pourcent(part);
  return { dit: travail.why ? [{ mot: sansPoint(travail.why) }] : [fidelite(place), deplus(etat)], avance, gestes: [arreter('arreterLaReduction')] };
}
function reduite(etat) {
  const { utilisee, modele, place, taille, contexte } = etat,
    { mot, bulle } = fidelite(place),
    dossier = { mot: 'Ouvrir le dossier', geste: 'ouvrirLeDossier' };
  if (utilisee)
    return {
      dit: [{ mot: 'C’est votre modèle', fort: true }, modele.chat && { mot: `contexte ${contexteDit(contexte)}` }, ignorante(place) || deplus(etat)],
      gestes: [dossier, apprendre(place), { mot: 'Utilisé', sorte: 'clair', eteint: modele.chat ? 'Il répond déjà dans le chat.' : 'Axolithe s’en sert déjà.' }],
    };
  return {
    // (Ce qui manque à la version passe devant : la phrase s'arrête où la fenêtre s'arrête.)
    dit: [{ mot: `Prêt pour ${avec(taille, 'Go')}`, fort: true }, ...(place.ignore ? [ignorante(place), { mot: minuscule(mot), bulle, aussi: `${mot}.` }] : [{ mot: minuscule(mot), bulle }, deplus(etat)])],
    // (Un modèle qu'Axolithe ne sait pas faire tourner se réduit, et ne s'utilise pas ici.)
    gestes: [dossier, apprendre(place), modele.file.runs && { mot: 'L’utiliser', sorte: 'clair', geste: 'utiliser' }],
  };
}
function trop(petit, { modele, contexte, remede }) {
  const autre = remede && (remede.taille ? `Prendre ${avec(remede.taille, 'Go')}` : `Contexte à ${contexteDit(remede.contexte)}`),
    // (Pas le poids de sa version : son contexte prend la carte aussi.)
    tailles = modele.tailles(contexte),
    assez = tailles.find(une => une.tient),
    faut = assez ? `il lui en faut au moins ${assez.go}` : `même ${avec(tailles.at(-1).go, 'Go')} n’y suffiraient pas`;
  return {
    dit: [{ mot: `${petit}, c’est trop petit`, fort: true }, { mot: faut + (modele.chat ? ' avec ce contexte' : '') }],
    gestes: [autre && { mot: autre, geste: 'regler', avec: remede }, reduire('Trop petit pour ce modèle.')],
  };
}
function aReduire(etat) {
  const { place, taille, entier, reduit, modele } = etat;
  if (!place.tient) return trop(avec(taille, 'Go'), etat);
  if (entier) return { dit: [{ mot: 'Il tient en entier', fort: true }, { mot: 'rien à réduire' }], gestes: [reduire('L’original suffit.')] };
  if (place.manque) {
    const disque = modele.file.path.match(/^[A-Za-z]:/)?.[0].toUpperCase();
    return { dit: [{ mot: `Il manque ${enGo(place.manque)} sur le disque${disque ? ' ' + disque : ''}`, fort: true }], reduit: true, gestes: [reduire('Pas assez de place sur le disque.')] };
  }
  return { dit: [fidelite(place), deplus(etat)], temps: place.secondes ? duree(place.secondes) : '', reduit: true, gestes: [reduire(reduit ? 'Une conversion est déjà en cours.' : '')] };
}

export function resumer(etat) {
  const parPhase = { analyse: pendantLEtude, cours: pendantLaReduction, fini: reduite, pret: aReduire },
    { dit, temps = '', avance = '', reduit = ['cours', 'fini'].includes(etat.phase), gestes } = parPhase[etat.phase](etat);
  return {
    // Ce qui n'a pas marché se lit à la place du reste, jusqu'au geste suivant.
    dit: etat.echec ? [{ mot: etat.echec }] : dit.filter(Boolean),
    temps,
    avance,
    reduit,
    gestes: gestes.filter(Boolean),
  };
}
