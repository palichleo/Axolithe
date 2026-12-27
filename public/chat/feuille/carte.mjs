/**
 * La carte d'une feuille de calcul dans le fil : son titre, sa réponse en grand, sa limite ou sa courbe. Un clic l'ouvre dans la vue
 * des prises. Elle garde les nombres de sa réponse ; ce que vous avez changé après se dit dessous.
 *
 * Son cadre est celui d'une image créée (../creations/cadre.mjs), à sa propre hauteur.
 */
import { bouton } from '../../composants/bouton.mjs';
import { noeud } from '../../composants/noeud.mjs';
import { avancee, graineDe } from '../../vivant/avancee.mjs';
import { blocVide, blocsDeReponse } from '../blocs.mjs';
import { doutesDits, jauge } from '../../composants/jauge.mjs';
import { avecUnite, ligneDite, limiteDite, nomDit } from './mots.mjs';
import { suiteDeVous } from './versions.mjs';

const SVG = 'http://www.w3.org/2000/svg',
  LARGE = 210,
  HAUT = 70;
/** La courbe en petit, sans un nombre : `points`, de 0 à 1 depuis le coin du haut. */
function trait(points) {
  const dessin = (nom, traits) => {
      const element = document.createElementNS(SVG, nom);
      for (const [cle, valeur] of Object.entries(traits)) element.setAttribute(cle, valeur);
      return element;
    },
    ligne = points.map(([x, y], rang) => `${rang ? 'L' : 'M'}${(x * LARGE).toFixed(1)} ${(4 + y * (HAUT - 4)).toFixed(1)}`).join(''),
    svg = dessin('svg', { viewBox: `0 0 ${LARGE} ${HAUT + 2}`, 'aria-hidden': 'true' });
  svg.append(
    dessin('path', { d: `${ligne}L${points.at(-1)[0] * LARGE} ${HAUT}L${points[0][0] * LARGE} ${HAUT}Z`, class: 'trait-fond' }),
    dessin('path', { d: ligne, class: 'trait-ligne' }),
    dessin('path', { d: `M0 ${HAUT}H${LARGE}`, class: 'trait-sol' }),
  );
  return noeud('div', { classe: 'carte-trait' }, svg);
}
/** Ce que la carte dit d'une version (`vue` du serveur, sans ses blocs). */
export function dedans({ titre, grand, trait: points, reponse, doutes }) {
  return noeud(
    'div',
    { classe: 'carte-dit' },
    noeud('span', { classe: 'carte-titre coupe', texte: titre }),
    doutesDits(doutes) ?? noeud('span'),
    grand
      ? noeud(
          'div',
          { classe: 'carte-grand' },
          noeud('b', { texte: avecUnite(grand.valeur) }),
          noeud('span', { texte: grand.limite ? limiteDite(grand.limite) : grand.libelle }),
          grand.limite && jauge(grand.limite),
        )
      : noeud('p', { classe: 'carte-reponse', texte: reponse ?? '' }),
    points?.length > 1 && trait(points),
  );
}

/** Le bloc d'une feuille. */
function blocDeLaFeuille({ conversation, versions, ouvrir }) {
  const { place, cadre, nom } = blocVide('feuilles', { media: 'image' });
  cadre.element.classList.add('carte-feuille');
  let suite = null,
    dite = '',
    ici = null;

  const vider = () => cadre.cadre.querySelectorAll('.carte-dit, .bloc-dit').forEach(element => element.remove());
  const legende = () => ici && nom.replaceChildren(...ligneDite(ici.titre, ici.version, suiteDeVous(versions.toutes(conversation), ici.numero)));

  async function montrer({ numero, version, titre }, cle) {
    let elle = null;
    try {
      elle = await versions.avec(conversation, numero);
    } catch {
      // Le serveur n'a pas répondu : la feuille est là quand même, et s'ouvre.
    }
    if (dite !== cle) return;
    ici = { numero, version, titre };
    vider();
    cadre.etat('faite');
    cadre.ouvrir.disabled = false;
    cadre.ouvrir.setAttribute('aria-label', `Ouvrir la feuille ${nomDit(titre, version)}`);
    cadre.ouvrir.onclick = () => ouvrir(numero);
    cadre.element.setAttribute('aria-label', `Feuille ${nomDit(titre, version)}`);
    cadre.cadre.append(elle ? dedans(elle.vue) : noeud('div', { classe: 'bloc-dit' }, noeud('p', { texte: titre }), bouton({ mot: 'Ouvrir', action: () => ouvrir(numero) })));
    legende();
    const finie = suite;
    suite = null;
    await finie?.arreter();
  }
  function preparer(titre) {
    if (!ici) nom.replaceChildren(...ligneDite(titre, '').slice(0, 2));
    vider();
    cadre.etat('encours');
    cadre.ouvrir.disabled = true;
    cadre.element.setAttribute('aria-label', `Feuille en préparation · ${titre}`);
    suite ??= avancee(cadre.cadre, { graine: graineDe({ requestId: titre }), mot: 'En préparation' });
  }
  const oter = versions.ecouter(changee => {
    // (Une conversation redessinée a laissé celle-ci.)
    if (ici && !place.isConnected) return oter();
    if (changee === conversation) legende();
  });

  return {
    element: place,
    /** `version` : `{ numero, version, titre }` ; à sa place, `titre` : une nouvelle se prépare. Rend vrai si elle a changé. */
    dire(version, titre = '') {
      const cle = JSON.stringify(titre || version);
      if (cle === dite) return false;
      dite = cle;
      if (titre) preparer(titre);
      else void montrer(version, cle);
      return true;
    },
  };
}

/** Celles d'une réponse. Un appel qui rate ne se dit pas : le modèle corrige, ou répond avec des mots. */
export function feuillesDeReponse({ conversation, versions, ouvrir, ...ou }) {
  const blocs = blocsDeReponse({
    meme: (a, b) => a === b,
    versionDe: ({ feuille, resume } = {}) => (Number.isInteger(feuille?.numero) ? { numero: feuille.numero, version: feuille.version, titre: resume } : null),
    bloc: () => blocDeLaFeuille({ conversation, versions, ouvrir }),
    ...ou,
  });
  return { ...blocs, dire: (etapes, vivante) => blocs.dire(suivies(etapes, vivante), vivante) };
}
/** Refusée tant de fois, le modèle répond sans feuille (`REFUS_MAX`, axolithe_outils::feuille). */
const REFUS_MAX = 5;
/**
 * Les étapes qui parlent d'une feuille. Le modèle demande d'abord comment l'écrire : cette étape n'en a pas. Refusée, il la
 * corrige, sans toujours redire son titre : elle se prépare encore, à la même place.
 */
function suivies(etapes, vivante) {
  const siennes = [];
  let refus = 0;
  for (const etape of etapes) {
    const resume = etape.resume || (refus ? siennes.at(-1).resume : '');
    if (!resume) continue;
    refus = etape.issue === 'echec' ? refus + 1 : etape.feuille ? 0 : refus;
    siennes.push({ ...etape, resume });
  }
  if (vivante && refus && refus < REFUS_MAX) siennes.push({ ...siennes.pop(), vivante: true });
  return siennes;
}
