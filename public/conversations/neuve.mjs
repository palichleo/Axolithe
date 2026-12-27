/**
 * La conversation neuve, avant son premier message : la page n'en a qu'une hors d'un projet (fenetre/onglets.mjs), et elle n'a pas
 * d'identifiant (`state.conversationId` est nul). Un dossier choisi là est pourtant à elle : il lui en réserve un, qu'elle prend en
 * commençant.
 */
const horsProjet = state => (state.projectId || 'inbox') === 'inbox';

const reservee = state => (horsProjet(state) && state.reservee) || '';

/** La conversation montrée ou, neuve, l'identifiant qui lui est réservé ; '' : rien encore. */
export const montree = state => state.conversationId || reservee(state);
/** La même, en réservant s'il le faut. */
export const reserver = state => montree(state) || (state.reservee = crypto.randomUUID());
/** Elle commence : son identifiant. */
export function idNeuf(state) {
  const id = reservee(state) || crypto.randomUUID();
  if (id === state.reservee) state.reservee = null;
  return id;
}
