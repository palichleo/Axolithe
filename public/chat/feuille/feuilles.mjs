/** Les feuilles de calcul du Chat : leur carte dans chaque réponse (carte.mjs), leurs versions (versions.mjs), et la vue des prises. */
import { feuillesDeReponse } from './carte.mjs';
import { duMemeTitre, versionsDesFeuilles } from './versions.mjs';

/** Une version, telle que la vue des prises tient ce qu'elle montre. */
export const enPrise = (conversation, version) => ({
  id: `feuille-${version.numero}`,
  conversationId: conversation,
  mediaType: 'feuille',
  createdAt: version.creeLe,
  parameters: {},
  outputs: [{}],
  feuille: version,
});

/** `voir(record, index, blob, autour)` : la vue des prises ; `notice(texte)` ; `quandBouge()` : le fil a grandi. */
export function feuillesDuChat({ api, voir, notice, quandBouge }) {
  const versions = versionsDesFeuilles({ api });
  async function ouvrir(conversation, numero) {
    try {
      await versions.lire(conversation);
      const elle = versions.une(conversation, numero);
      if (!elle) return notice('Cette version de la feuille est introuvable.');
      await voir(enPrise(conversation, elle), 0, undefined, {
        thread: () => duMemeTitre(versions.toutes(conversation), elle.titre).map(version => enPrise(conversation, version)),
      });
    } catch (erreur) {
      notice(erreur.message);
    }
  }
  return {
    versions,
    ouvrir,
    /** Le serveur dit quand elles changent. */
    suivre(fil) {
      fil.ecouter('feuilles', ({ conversationId }) => versions.changees(conversationId));
      fil.ecouter('trou', () => versions.changees());
    },
    /** Celles d'une réponse de `conversation` ; `poser(element)` : au bout de cette réponse. */
    deReponse: ({ conversation, poser }) =>
      feuillesDeReponse({ conversation, versions, poser, quandBouge, ouvrir: numero => ouvrir(conversation, numero) }),
  };
}
