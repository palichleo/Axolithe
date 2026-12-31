/** Les blocs de la page (public/blocs/etat.mjs) sans serveur : tous là, comme chez qui a le Studio, ou aucun. */
import { lesBlocs } from '../../public/blocs/etat.mjs';

export const GO = 1024 ** 3;
/** Ce que `GET /api/blocs` rend ; `bloc`, `python` : ce que l'essai y change. */
export const vueDesBlocs = ({ bloc = {}, python = {} } = {}) => ({
  blocs: [
    {
      id: 'studio', nom: 'Studio', leNom: 'le Studio', phrase: 'Des images, des vidéos, du son et de la 3D.', scenes: ['image', 'object'], apporte: ['creation'],
      reste: 'Vos créations, vos modèles et vos réglages restent.', note: '', octets: 0, etat: 'present', part: null, erreur: '', ...bloc,
    },
  ],
  pieces: { python: { octets: 0, possible: true, la: true, part: null, erreur: '', ...python } },
});
export const ABSENT = { bloc: { etat: 'absent', octets: 2.1 * GO }, python: { la: false, octets: 2.1 * GO } };

/** `appels` : ce que la page a demandé, `[route, demande]` ; `reponses[route]` : la vue rendue. */
export function blocsDEssai(quoi = {}, { appels = [], reponses = {} } = {}) {
  const blocs = lesBlocs({
    page: {},
    async api(route, demande) {
      appels.push([route, demande]);
      return { json: async () => reponses[route] ?? vueDesBlocs(quoi) };
    },
  });
  blocs.recevoir(vueDesBlocs(quoi));
  return blocs;
}
