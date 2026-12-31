/**
 * La voix d'un personnage : son modèle n'est pas un workflow, ses gestes ont leurs routes (`/api/voice`), sa carte est celle des autres.
 *
 *   lire(route, options), envoyer(route, corps)   ceux de la page ; `redessiner` : son état a changé ; `avance` : ses chiffres seuls ;
 *   rater(pourquoi)                               son téléchargement s'est arrêté sur une erreur
 */
export function suiviDeLaVoix({ lire, envoyer, redessiner, avance, rater }) {
  let voix = null,
    suivie = false;

  /** Regardée toutes les secondes tant qu'elle se télécharge. */
  function suivre() {
    if (suivie || voix?.job?.state !== 'running') return;
    suivie = true;
    const pas = async () => {
      const dite = await lire('voice').catch(() => null);
      if (dite?.model) {
        voix = dite;
        if (dite.job?.state !== 'running') {
          suivie = false;
          if (dite.job?.state === 'error') rater('Téléchargement arrêté : ' + dite.job.error);
          return redessiner();
        }
        avance();
      }
      setTimeout(pas, 1000);
    };
    setTimeout(pas, 1000);
  }
  async function faire(route, corps = {}) {
    const dite = await envoyer(route, corps);
    if (!dite?.model) return;
    voix = dite;
    redessiner();
    suivre();
  }
  return {
    /** Son état, tel que le serveur l'a dit ; rien : il n'en parle pas. */
    etat: () => voix,
    async relire(signal) {
      const dite = await lire('voice', { signal }).catch(() => null);
      voix = dite?.model?.id ? dite : null;
      suivre();
    },
    telecharger: () => faire('voice/download'),
    arreter: () => faire('voice/cancel'),
    effacer: () => faire('voice/delete'),
    ranger: dossier => faire('voice/settings', { folder: dossier }),
  };
}
