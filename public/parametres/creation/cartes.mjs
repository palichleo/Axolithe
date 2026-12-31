/**
 * Les cartes de la page « Création » : la scène d'un modèle, puis ses mots. Une carte se garde d'un dessin à l'autre : sa scène continue
 * où elle en était quand la page est relue.
 */
import { noeud } from '../../composants/noeud.mjs';
import { avancer, vif } from '../../vivant/vif.mjs';

export function creerCartes() {
  const cartes = new Map();
  /**
   * La carte `cle`, avec ces `gestes` ({ mot, scene }) ; `balise` : un bouton, ou un article. Rend `{ carte, corps, mots, part }` :
   * `corps` à remplir, `mots(liste)` les noms qui s'allument avec leur geste, `part(p)` sa part en couleurs.
   */
  function carte(cle, { gestes, son, pas, muette, balise, classe = '' }) {
    const signe = JSON.stringify([gestes.map(geste => geste.mot), son, pas, muette, balise]),
      gardee = cartes.get(cle);
    if (gardee?.signe === signe && gardee.gestes.every((geste, i) => geste.scene === gestes[i].scene)) {
      gardee.carte.className = ['neuf modeles-carte', classe].filter(Boolean).join(' ');
      return gardee;
    }
    const carte = noeud(balise, {
        classe: ['neuf modeles-carte', classe].filter(Boolean).join(' '),
        type: balise === 'button' ? 'button' : null,
      }),
      corps = noeud(balise === 'button' ? 'span' : 'div', { classe: 'modeles-mots' });
    let noms = [];
    const toile = vif('scene', {
      souris: carte,
      scene: {
        gestes: gestes.map(geste => geste.scene),
        son,
        pas,
        muette,
        dire: rang =>
          noms.forEach(nom => nom.classList.toggle('joue', rang >= 0 && nom.textContent === gestes[rang].mot)),
      },
    });
    carte.append(toile, corps);
    const une = { signe, gestes, carte, corps, mots: liste => (noms = liste), part: p => avancer(toile, p) };
    cartes.set(cle, une);
    return une;
  }
  return {
    carte,
    /** La part en couleurs d'une carte déjà posée. */
    colorer: (cle, part) => cartes.get(cle)?.part(part),
  };
}
