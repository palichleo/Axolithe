/**
 * Ce que l'utilisateur a déjà vu une fois, et que la page ne remontre pas : la visite du Lab. Gardé avec ses réglages (`seen` des
 * préférences), jamais avec la version : une mise à jour ne la ramène pas.
 */
export function dejaVu(api) {
  let vus = new Set();
  return {
    /** Ce que le serveur en a gardé, au démarrage. */
    relire: gardes => (vus = new Set([...(gardes ?? []), ...vus])),
    vue: nom => vus.has(nom),
    voir(nom) {
      if (vus.has(nom)) return;
      vus.add(nom);
      // (Refusé, il se remontrera une fois : rien à en dire.)
      void api('preferences', { seen: [...vus] }).catch(() => {});
    },
  };
}
