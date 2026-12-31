/**
 * La petite barre à côté de ce qui est choisi dans une maquette retouchée : ses deux couleurs, et « Annuler ». Elle est posée
 * par-dessus la maquette, à sa taille de lecture, sous ce qu'elle touche, ou au-dessus quand il n'y a plus de place.
 */
import { COULEUR_IMPOSSIBLE, RETOUCHE } from '../chat/apercu/mots.mjs';
import { bouton } from '../composants/bouton.mjs';
import { eteindre, noeud } from '../composants/noeud.mjs';
import { pastille } from '../composants/pastille.mjs';

/** L'écart à ce qu'elle touche, et au bord de la maquette (px). */
const ECART = 8;

/** Sa place : `rect` et `ecran` sont ceux de la maquette, réduite de `part` ; `barre` : sa taille à elle. */
export function placeDeLaBarre(rect, part, ecran, barre) {
  const large = ecran.largeur * part,
    haut = ecran.hauteur * part,
    dessous = (rect.y + rect.h) * part + ECART,
    dessus = rect.y * part - barre.hauteur - ECART,
    y = dessous + barre.hauteur <= haut - ECART ? dessous : dessus >= ECART ? dessus : haut - barre.hauteur - ECART;
  return { x: Math.max(ECART, Math.min(rect.x * part, large - barre.largeur - ECART)), y: Math.max(ECART, y) };
}

/** `zone` : le cadre de la prise ; `essayer(propriete, valeur)`, `choisir(propriete, valeur)`, `annuler()` ; `plus` : d'autres
 * boutons, avant « Annuler ». */
export function barreDeRetouche({ zone, essayer, choisir, annuler, plus = [] }) {
  const pastilles = Object.fromEntries(
      ['texte', 'fond'].map(propriete => [
        propriete,
        pastille({ nom: RETOUCHE[propriete], essayer: valeur => essayer(propriete, valeur), choisir: valeur => choisir(propriete, valeur) }),
      ]),
    ),
    defaire = bouton({ mot: RETOUCHE.annuler, icone: 'annule', action: annuler }),
    barre = noeud('div', { classe: 'maquette-retouche-barre', role: 'toolbar', 'aria-label': RETOUCHE.mot, hidden: true }, pastilles.texte, pastilles.fond, ...plus, defaire),
    couche = noeud('div', { classe: 'maquette-retouche' }, barre);
  let dernier = null;
  function placer() {
    if (!dernier || barre.hidden) return;
    const { rect, part, ecran } = dernier;
    Object.assign(couche.style, { width: `${ecran.largeur * part}px`, height: `${ecran.hauteur * part}px` });
    const { x, y } = placeDeLaBarre(rect, part, ecran, { largeur: barre.offsetWidth, hauteur: barre.offsetHeight });
    Object.assign(barre.style, { left: `${x}px`, top: `${y}px` });
  }
  return {
    /** `couleurs` : `{ texte, fond }` de ce qui est choisi, chacune `{ valeur, alpha, raison }`. */
    montrer(couleurs, rect, part, ecran) {
      if (!couche.isConnected) zone.append(couche);
      for (const [propriete, element] of Object.entries(pastilles)) {
        const { raison, ...couleur } = couleurs[propriete];
        element.dire({ ...couleur, raison: COULEUR_IMPOSSIBLE[raison] ?? '' });
      }
      barre.hidden = false;
      dernier = { rect, part, ecran };
      placer();
    },
    /** Ce qu'elle touche a bougé, ou la maquette a changé de taille. */
    placer(rect, part, ecran) {
      dernier = { rect: rect ?? dernier?.rect, part, ecran };
      placer();
    },
    cacher: () => (barre.hidden = true),
    annulable: oui => eteindre(defaire, oui ? '' : RETOUCHE.rien),
    retirer() {
      couche.remove();
      barre.hidden = true;
      dernier = null;
    },
  };
}
