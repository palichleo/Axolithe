/**
 * La bande du bas quand la vue des prises montre une maquette : son écran, « Revenir à cette version », « Voir le code »,
 * « Retoucher » ; à droite, « Relancer » et « Ouvrir le dossier ». Les mêmes boutons que ceux d'une prise (vue.css).
 */
import { RETOUCHE } from '../chat/apercu/mots.mjs';
import { noeud } from '../composants/noeud.mjs';
import { action, dessin, griser } from './bande.mjs';
import { tailleDite } from './maquette-ecrans.mjs';

/** La forme d'un écran, à ses proportions, dans un carré de 16. */
export function formeDe({ largeur, hauteur }) {
  const cote = Math.max(largeur, hauteur),
    px = valeur => `${Math.max(6, Math.round((16 * valeur) / cote))}px`;
  return noeud('i', { classe: 'media-tile-shape maquette-forme', style: `width:${px(largeur)};height:${px(hauteur)}` });
}
const REVENIR = 'Revenir à cette version';

/** `milieu`, `bout` : les deux places de la bande ; `gestes` : `taille(ecran)`, `revenir()`, `code()`, `retoucher()`, `relancer()`, `dossier()`. */
export function bandeDeLaMaquette({ milieu, bout, gestes, notice }) {
  let boutons = [],
    revenir = null,
    code = null,
    retoucher = null,
    raison = '',
    pourquoiPas = '';
  return {
    dessiner(ecrans) {
      // (Refaits, le clavier reste sur le même : ← et → n'y passent qu'avec lui.)
      const ici = document.activeElement,
        tenu = milieu.contains(ici) || bout.contains(ici) ? ici.dataset.action : '';
      boutons = ecrans.map(ecran => [
        ecran,
        action({ id: ecran.id, mot: ecran.mot, dit: `${ecran.mot} · ${tailleDite(ecran)}`, signe: formeDe(ecran), geste: () => gestes.taille(ecran) }),
      ]);
      revenir = action({ id: 'revenir', mot: REVENIR, signe: dessin('annule'), geste: () => (raison ? notice(raison) : gestes.revenir()) });
      code = action({ id: 'code', mot: 'Voir le code', signe: dessin('lance'), geste: () => gestes.code() });
      retoucher = action({ id: 'retoucher', mot: RETOUCHE.mot, signe: dessin('ecrit'), geste: () => (pourquoiPas ? notice(pourquoiPas) : gestes.retoucher()) });
      milieu.replaceChildren(
        noeud('div', { classe: 'media-bar-group', role: 'group', 'aria-label': 'Taille de l’écran' }, ...boutons.map(([, element]) => element)),
        noeud('span', { classe: 'media-bar-dot', 'aria-hidden': 'true' }),
        noeud('div', { classe: 'media-bar-group' }, revenir, code, retoucher),
      );
      bout.replaceChildren(
        action({ id: 'relancer', mot: 'Relancer', signe: dessin('refaire'), geste: () => gestes.relancer(), bout: true }),
        action({ id: 'dossier', mot: 'Ouvrir le dossier', signe: dessin('dossier'), geste: () => gestes.dossier(), bout: true }),
      );
      if (tenu) [...milieu.querySelectorAll('button'), ...bout.querySelectorAll('button')].find(bouton => bouton.dataset.action === tenu)?.focus({ preventScroll: true });
    },
    /**
     * `ecran` : celui qui est choisi ; `actuelle` : le fichier est déjà cette version ; `code` : son code est montré ;
     * `retouche` : `{ ouverte, raison }`, `raison` : pourquoi elle ne peut pas s'ouvrir.
     */
    dire({ ecran, actuelle, code: ouvert, retouche = { ouverte: false, raison: '' } }) {
      for (const [un, element] of boutons) element.setAttribute('aria-pressed', String(un === ecran));
      raison = actuelle ? 'Le fichier est déjà à cette version.' : '';
      griser(revenir, REVENIR, raison);
      code.setAttribute('aria-pressed', String(ouvert));
      pourquoiPas = retouche.raison;
      griser(retoucher, RETOUCHE.mot, pourquoiPas);
      retoucher.setAttribute('aria-pressed', String(retouche.ouverte));
    },
  };
}
