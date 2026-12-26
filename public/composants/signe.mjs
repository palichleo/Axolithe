/**
 * Les signes (signe.css) : ce qu'une ligne, un onglet, un plan ou un projet dit de son état. « En cours » est le logo vivant.
 *   signe('en-cours') · 'a-vous' · 'a-venir' · 'fait' · 'non-vu' · 'rate' · 'arrete' · 'refuse'
 * `signe('a-vous', { grand: true, souris })` : le logo, 24 px, qui penche la tête ; en petit il se confondrait avec « en cours ».
 */
import { noeud } from './noeud.mjs';
import { vif } from '../vivant/vif.mjs';

const NOMS = {
  'en-cours': 'En cours',
  'a-vous': 'À vous',
  'a-venir': 'À venir',
  fait: 'Fait',
  'non-vu': 'Fini, pas vu',
  rate: 'Raté',
  arrete: 'Arrêté',
  refuse: 'Refusé',
};
function logo(etat, options) {
  const toile = vif('logo', options);
  toile.removeAttribute('aria-hidden');
  toile.setAttribute('role', 'img');
  toile.setAttribute('aria-label', NOMS[etat]);
  return toile;
}
export function signe(etat, { grand = false, souris } = {}) {
  if (!NOMS[etat]) throw new Error(`Signe inconnu : ${etat}`);
  if (etat === 'en-cours') return logo(etat, { etat: 'travaille', uni: true, classe: 'petit' });
  if (etat === 'a-vous' && grand) return logo(etat, { etat: 'demande', souris });
  return noeud('span', { classe: 'neuf signe ' + etat, role: 'img', 'aria-label': NOMS[etat] });
}
