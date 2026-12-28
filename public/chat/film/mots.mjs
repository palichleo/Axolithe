/** Ce qui se dit d'un film dans le Chat. */

export const plansDits = nombre => `${nombre} plan${nombre > 1 ? 's' : ''}`;
export const creerLesPlans = nombre => (nombre > 1 ? `Créer les ${nombre} plans` : 'Créer le plan');
export const resteACreer = nombre => `${plansDits(nombre)} à créer.`;
export const RIEN_LANCE = 'Rien n’est lancé. Les plans restent là, à créer quand vous voulez.';
export const PAS_ECRITS = 'Les plans de ce film ne sont pas écrits.';
export const DISPARUE = 'Cette bobine n’existe plus.';
export const RATEE = 'La création a échoué.';
