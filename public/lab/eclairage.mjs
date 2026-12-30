/**
 * Ce que chaque tour montre : ses bits, sa lumière, et ce qui passe d'irisé sur elle. Une tour est d'autant plus claire que la réponse dépend
 * d'elle, à côté des autres.
 *
 *   eclairer(etat, { texte, onde, lecon, montree }) → { tours: [{ bits, lumiere, teinte }], essayee }
 *
 * `texte`, `onde` : la couche que traverse un texte lu, ou la version que l'on vient de prendre ; null : rien ne passe. `lecon` : pendant que
 * la version apprend, `{ va, vient, reste }` : la couche où en est le texte qui va, ou la correction qui revient, et ce qu'il reste à
 * corriger, de 1 à 0. `montree` : la tour que la visite ou le clavier montre du doigt. `essayee` : celle que l'étude vient de voir, -1 sinon.
 */
const ENTIER = 16,
  /** Avant l'étude, pendant qu'elle lit, et ce qu'elle n'a pas encore vu. */
  NUIT = 0.05,
  PAS_VUE = 0.03,
  /** Ce que personne n'a comparé : une lumière moyenne, la même partout. */
  SANS_MESURE = 0.55,
  /** Une tour montrée du doigt se voit, même quand la réponse ne dépend pas d'elle. */
  MONTREE = 0.95,
  /** Rien ne tient ; ou la partie attend en mémoire vive. */
  TROP_PETIT = 0.4,
  EN_VIVE = 0.32,
  /** Le devant d'une onde s'étend sur quelques couches. */
  LISANT = { large: 3.5, forte: 0.75 },
  ONDE = 4,
  /** Le texte d'une leçon, puis sa correction : les tours s'irisent, et sursautent de tant de bits, de moins en moins jusqu'à la dernière. */
  VA = { large: 3.5, forte: 0.95 },
  VIENT = { large: 3.5, teinte: 0.9, bits: 1.7, calme: 1.3 };
const entre = (bas, compte) => bas + (1 - bas) * compte ** 1.7,
  devant = (couche, ici, large) => Math.max(0, 1 - Math.abs(couche - ici) / large);

/** Le rang de chaque valeur parmi toutes, de 0 à 1 ; à égalité, le même. */
export function rangs(valeurs) {
  const premiers = new Map();
  valeurs.toSorted((a, b) => a - b).forEach((valeur, rang) => premiers.has(valeur) || premiers.set(valeur, rang));
  return valeurs.map(valeur => (valeurs.length > 1 ? premiers.get(valeur) / (valeurs.length - 1) : 1));
}
/** Combien chaque partie compte, de 0 à 1. */
function comptes({ parties }) {
  const mesurees = parties.some(partie => partie.change !== null);
  return mesurees ? rangs(parties.map(partie => partie.change ?? 0)) : parties.map(() => SANS_MESURE);
}

function pendantLEtude({ modele, etude, arrive }, texte) {
  const { parties } = modele,
    toutes = lumiere => ({ essayee: -1, tours: parties.map(partie => ({ bits: ENTIER, lumiere: lumiere(partie) })) });
  if (arrive) return toutes(() => NUIT);
  if (etude.step === 'texts') return toutes(({ couche }) => NUIT + (texte === null ? 0 : LISANT.forte * devant(couche, texte, LISANT.large)));
  // (Une partie peut être vue deux fois, lue puis essayée : ce qu'on y a mesuré reste.)
  const cle = (couche, nom) => `${couche} ${nom}`,
    vues = new Map();
  for (const { layer, part, changed } of etude.parts) vues.set(cle(layer, part), changed ?? vues.get(cle(layer, part)) ?? null);
  const essais = [...vues].filter(([, change]) => change !== null),
    ordre = rangs(essais.map(([, change]) => change)),
    compte = new Map(essais.map(([nom], i) => [nom, ordre[i]])),
    derniere = etude.parts.at(-1);
  const { tours } = toutes(({ couche, nom }) => {
    const sienne = cle(couche - 1, nom);
    if (compte.has(sienne)) return entre(0.06, compte.get(sienne));
    // Pendant qu'elle essaie, seules les parties essayées sont claires.
    return vues.has(sienne) && etude.step !== 'parts' ? entre(0.06, SANS_MESURE) : PAS_VUE;
  });
  const essayee = derniere ? parties.findIndex(partie => partie.couche - 1 === derniere.layer && partie.nom === derniere.part) : -1;
  if (essayee >= 0) tours[essayee].lumiere = 1;
  return { tours, essayee };
}

function leResultat({ modele, place, phase, travail }) {
  const ecrite = phase === 'cours' ? modele.ecrites(travail) : () => true,
    compte = comptes(modele);
  return {
    essayee: -1,
    tours: modele.parties.map((partie, i) => {
      if (!ecrite(partie)) return { bits: ENTIER, lumiere: NUIT };
      const voile = !place.tient ? TROP_PETIT : modele.surLaCarte(place, partie) ? 1 : EN_VIVE;
      return { bits: Math.min(ENTIER, modele.bits(place, partie)), lumiere: entre(0.07, compte[i]) * voile };
    }),
  };
}

export function eclairer(etat, { texte = null, onde = null, lecon = null, montree = null } = {}) {
  const { tours, essayee } = etat.phase === 'analyse' ? pendantLEtude(etat, texte) : leResultat(etat),
    { parties } = etat.modele,
    passe = (couche, ici, large) => (ici === null ? 0 : devant(couche, ici, large)),
    { va, vient, reste } = lecon ?? { va: null, vient: null, reste: 0 };
  tours.forEach((tour, i) => {
    const { couche } = parties[i],
      corrigee = passe(couche, vient, VIENT.large);
    tour.lumiere = Number(Math.max(tour.lumiere, passe(couche, onde, ONDE), VA.forte * passe(couche, va, VA.large), i === montree ? MONTREE : 0).toFixed(2));
    tour.teinte = Number((VIENT.teinte * corrigee).toFixed(2));
    tour.bits += VIENT.bits * reste ** VIENT.calme * corrigee;
  });
  return { tours, essayee };
}
