/**
 * Le cadre d'un plan : vide tant qu'il est à créer, sous ses carrés pendant qu'il se crée, son image ensuite ; un clic ouvre
 * alors sa prise. Du début à la fin, le même élément.
 */
import { noeud } from '../../composants/noeud.mjs';
import { signe } from '../../composants/signe.mjs';
import { avancee, graineDe } from '../../vivant/avancee.mjs';

/** `ouvrir()` : sa prise, en grand. */
export function cadreDePlan({ ouvrir }) {
  const image = noeud('img', { alt: '', decoding: 'async', hidden: true }),
    voir = noeud('button', { classe: 'film-voir', type: 'button', disabled: true, 'aria-label': 'Voir en grand', onclick: () => ouvrir() }, image),
    element = noeud('span', { classe: 'film-cadre' }, voir);
  let suite = null,
    rate = null;

  function montrer(adresse) {
    image.hidden = !adresse;
    if (!adresse) image.removeAttribute('src');
    else if (image.getAttribute('src') !== adresse) image.src = adresse;
  }
  /** Rien à ouvrir pour l'instant ; `echec` : il porte son signe. */
  function fermer(echec = false) {
    voir.disabled = true;
    voir.setAttribute('aria-label', 'Voir en grand');
    if (echec === Boolean(rate)) return;
    rate?.remove();
    rate = echec ? signe('rate') : null;
    if (rate) element.append(rate);
  }
  return {
    element,
    /** À créer ; `avant` : l'image de la prise qu'il remplacera, voilée ; `echec` : il a raté. */
    vide({ avant = '', echec = false } = {}) {
      suite?.arreter();
      suite = null;
      fermer(echec);
      montrer(avant);
    },
    /** Il se crée : ses carrés le couvrent, et `dire(ou)` dit où il en est (vivant/avancee.mjs). `plan` : son identifiant. */
    creer(plan) {
      if (suite) return;
      fermer();
      montrer('');
      suite = avancee(element, { image, sorte: 'video', graine: graineDe({ plan }), petit: true });
    },
    dire: ou => suite?.dire(ou),
    /** Sa prise est là : `adresse`, son image. Sous les carrés, la grille s'efface sur elle ; rend la main ensuite. */
    async faire(adresse, nom) {
      const ouverte = suite;
      if (ouverte) {
        await ouverte.finir(adresse);
        if (suite !== ouverte) return;
        suite = null;
      }
      fermer();
      if (adresse || !ouverte) montrer(adresse);
      voir.disabled = false;
      voir.setAttribute('aria-label', `Voir en grand : ${nom}`);
    },
  };
}
