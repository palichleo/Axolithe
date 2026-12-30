/** La partie choisie : son nom, sa layer, sa précision, son poids, et à quoi elle sert. */
import { noeud } from '../../composants/noeud.mjs';
import { INSECABLE, avec, enMo, nombre } from '../mots.mjs';
import { expliquer, intituler } from '../parties.mjs';
import { leCadre } from './cadre.mjs';

/** Les bits de ses poids dans l’original : 16, ou 8 quand on ne le trouve qu’ainsi. */
const dOrigine = partie => Math.min(16, Math.floor((8 * partie.octets) / partie.nombre)),
  tokens = change => {
    const combien = Math.max(1, Math.round(change));
    return `${combien} token${combien > 1 ? 's' : ''} sur 100`;
  };

/** À quoi elle sert surtout, d'après l'étude ; rien quand personne n'a comparé. */
function usage(partie, sortes) {
  if (!partie.sert) return '';
  const { kind, changed } = partie.sert,
    surtout = sortes[kind];
  return surtout
    ? `Cette partie sert surtout ${surtout}. Réduite à 2${INSECABLE}bits, elle y changerait ${tokens(changed)}.`
    : `Cette partie sert un peu à tout. Réduite à 2${INSECABLE}bits, elle changerait ${tokens(changed)}.`;
}

export function laPartie(fermer) {
  const titre = noeud('h2'),
    ou = noeud('p'),
    fait = noeud('p'),
    [precision, parametres, vram] = [noeud('dd'), noeud('dd'), noeud('dd')],
    ligne = (mot, valeur) => noeud('div', {}, noeud('dt', { texte: mot }), valeur),
    sert = noeud('p', { classe: 'lab-sert' }),
    cadre = leCadre({ nom: 'La partie choisie', annonce: true, fermer }, titre, ou, fait, noeud('dl', {}, ligne('Précision', precision), ligne('Paramètres', parametres), ligne('VRAM', vram)), sert);
  return {
    element: cadre.element,
    montrer({ modele, place, choisie, panneau }) {
      const ouvert = panneau === 'partie';
      cadre.ouvrir(ouvert);
      if (!ouvert) return;
      const partie = modele.parties[choisie],
        bits = modele.bits(place, partie),
        siens = dOrigine(partie),
        entiere = bits >= siens;
      titre.textContent = intituler(partie.nom);
      titre.classList.toggle('brut', intituler(partie.nom) === partie.nom);
      ou.textContent = `Layer ${partie.couche} sur ${modele.couches}`;
      fait.textContent = expliquer(partie.nom);
      precision.textContent = entiere ? `entière, ${avec(bits, 'bits')}` : `${avec(bits, 'bits')} au lieu de ${siens}`;
      parametres.textContent = `${nombre(partie.nombre / 1e6, partie.nombre < 1e7 ? 1 : 0)} millions`;
      vram.textContent = entiere ? avec(enMo(partie.octets), 'Mo') : `${avec(enMo(modele.pese(place, partie)), 'Mo')} au lieu de ${enMo(partie.octets)}`;
      sert.textContent = usage(partie, modele.sortes);
      for (const phrase of [fait, sert]) phrase.hidden = !phrase.textContent;
    },
  };
}
