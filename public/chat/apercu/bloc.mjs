/**
 * Les maquettes d'une réponse, dans le fil : un bloc par fichier, à la place où Axolithe l'a montré la dernière fois, avec
 * l'image fixe de sa dernière version. Jamais de maquette vivante ici : un clic l'ouvre dans la vue des prises.
 *
 * Le cadre est celui d'une image créée (creations/cadre.mjs) : les mêmes carrés pendant qu'elle se prépare, la même largeur, les
 * mêmes coins, la même façon de dire pourquoi il n'y a rien à voir. Son nom est dessous : l'image d'une page se voit entière.
 */
import { bouton } from '../../composants/bouton.mjs';
import { noeud } from '../../composants/noeud.mjs';
import { avancee, graineDe } from '../../vivant/avancee.mjs';
import { blocVide, blocsDeReponse } from '../blocs.mjs';
import { poserLEchec } from '../creations/echec.mjs';
import { SANS_IMAGE, erreurDite, ligneDite, nomDit } from './mots.mjs';
import { imageDe } from './versions.mjs';

/** L'écran d'une maquette dont on ne sait encore rien : celui de l'outil. */
const ECRAN = { largeur: 1280, hauteur: 800 };

const entier = valeur => Number.isInteger(valeur) && valeur > 0;
/** Ce que l'étape garde de sa maquette, si elle a une version à montrer. */
const versionDe = ({ apercu } = {}) => (apercu && ['numero', 'version', 'largeur', 'hauteur'].every(nom => entier(apercu[nom])) ? apercu : null);
const ENTIER = /^(?:[a-z]:\/|\/)/i;
const droit = chemin => String(chemin ?? '').replaceAll('\\', '/').replace(/^(?:\.\/)+/, '').toLowerCase();
/** Le même fichier, tel que le modèle l'a écrit : depuis son dossier de travail, ou par son chemin entier. */
export function memeFichier(a, b) {
  const [un, autre] = [droit(a), droit(b)];
  if (un === autre) return true;
  if (ENTIER.test(un) === ENTIER.test(autre)) return false;
  return un.endsWith(`/${autre}`) || autre.endsWith(`/${un}`);
}

/** Le bloc d'un fichier. */
function blocDuFichier({ conversation, versions, ouvrir }) {
  const { place, cadre, nom } = blocVide('maquettes', { media: 'image', ...ECRAN });
  let suite = null,
    dite = '';

  /** Une phrase à la place de l'image ; le cadre entier s'ouvre au clic. */
  function sansImage(phrase) {
    cadre.image.hidden = true;
    cadre.cadre.append(
      noeud('div', { classe: 'bloc-dit' }, noeud('p', { texte: phrase }), bouton({ mot: 'Ouvrir', action: () => cadre.ouvrir.click() })),
    );
  }
  const vider = () => cadre.cadre.querySelectorAll('.creation-echec, .bloc-dit').forEach(element => element.remove());

  async function montrer(vue, cle) {
    const { numero, largeur, hauteur } = vue,
      ecran = { largeur, hauteur },
      arretee = vue.etat === 'arretee',
      verifiee = Number.isInteger(vue.defauts);
    // Lue ici, son adresse est déjà là : une conversation redessinée ne clignote pas.
    let adresse = arretee ? '' : imageDe(versions.une(conversation, numero), ecran);
    if (verifiee && !adresse) {
      try {
        adresse = imageDe(await versions.avec(conversation, numero, ecran), ecran);
      } catch {
        // Le serveur n'a pas répondu : la maquette est là quand même, et s'ouvre.
      }
      if (dite !== cle) return;
    }
    vider();
    cadre.etat('faite');
    cadre.former({ media: 'image', ...ecran });
    nom.replaceChildren(...ligneDite(vue.nom, vue.version));
    cadre.ouvrir.disabled = arretee;
    cadre.ouvrir.setAttribute('aria-label', `Ouvrir la maquette ${nomDit(vue.nom, vue.version)}`);
    cadre.ouvrir.onclick = () => ouvrir(numero);
    if (arretee) poserLEchec(cadre, vue.erreur ?? '', [{ mot: 'Rouvrir', action: () => ouvrir(numero, { rouvrir: true }) }], 'arrete');
    else if (!adresse) {
      sansImage((!verifiee && vue.erreur) || SANS_IMAGE);
      attendreLImage(vue, cle);
    }
    else {
      cadre.image.alt = '';
      cadre.image.onerror = () => dite === cle && !cadre.image.hidden && sansImage(SANS_IMAGE);
      if (cadre.image.getAttribute('src') !== adresse) cadre.image.src = adresse;
      cadre.image.hidden = false;
    }
    cadre.element.setAttribute('aria-label', ['Maquette', nomDit(vue.nom, vue.version), arretee && vue.erreur].filter(Boolean).join(' · '));
    const fini = suite;
    suite = null;
    if (arretee) fini?.arreter();
    else await fini?.finir(adresse);
  }

  /** Elle peut encore se faire : la fenêtre était réduite, ou on ouvre la maquette. */
  function attendreLImage(vue, cle) {
    const oter = versions.ecouter(changee => {
      const ici = dite === cle && place.isConnected;
      if (ici && (changee !== conversation || !imageDe(versions.une(conversation, vue.numero), vue))) return;
      oter();
      if (ici) void montrer(vue, cle);
    });
  }

  function preparer(chemin) {
    const fichier = String(chemin).split(/[\\/]/).at(-1);
    if (!nom.children.length) nom.replaceChildren(...ligneDite(fichier));
    vider();
    cadre.etat('encours');
    cadre.ouvrir.disabled = true;
    cadre.element.setAttribute('aria-label', `Maquette en préparation · ${fichier}`);
    suite ??= avancee(cadre.cadre, { graine: graineDe({ requestId: chemin }), mot: 'En préparation' });
  }

  return {
    element: place,
    /** `vue` : ce que l'étape garde de sa version ; à sa place, `chemin` : une nouvelle se prépare. Rend vrai si elle a changé. */
    dire(vue, chemin = '') {
      // (L'agent n'a pas encore écrit le nom du fichier.)
      if (!chemin && !vue) return false;
      const cle = JSON.stringify(chemin || vue);
      if (cle === dite) return false;
      dite = cle;
      if (chemin) preparer(chemin);
      else void montrer(vue, cle);
      return true;
    },
  };
}

/** Ce que la vue des prises saura d'une version (versions.mjs). */
const noteDe = ({ appel, contenu }, { largeur, hauteur, etat, erreur, defauts }) => ({
  ecran: { largeur, hauteur },
  etat,
  erreur,
  defauts,
  appel,
  ...(typeof contenu?.resultat === 'string' ? { resultat: contenu.resultat } : {}),
});

/** Celles d'une réponse (../blocs.mjs). `versions` (versions.mjs) ; `ouvrir(numero, options)` : dans la vue des prises. */
export const maquettesDeReponse = ({ conversation, versions, ouvrir, ...ou }) =>
  blocsDeReponse({
    meme: memeFichier,
    versionDe,
    bloc: () => blocDuFichier({ conversation, versions, ouvrir }),
    erreur: ({ apercu, issue }) => erreurDite(apercu, issue),
    retenir: (etape, version) => versions.noter(conversation, version.numero, noteDe(etape, version)),
    ...ou,
  });
