/**
 * L'écran de démarrage quand le serveur tarde : au bout de cinq secondes, le logo dit ce qu'il attend, et propose quoi faire quand
 * plus rien ne répond (Léo, 29/12/2026 : un logo seul ne dit rien). La fenêtre rapporte ce que le serveur dit de lui, deux fois
 * par seconde (serveur.rs, raconter), et son échec dès qu'il s'arrête (serveur.rs, echouer) ; la scène l'écrit (scene.js).
 */
(() => {
  // Rien n'est dit avant ; sans un mot du serveur depuis tant, les gestes paraissent.
  const DIT = 5000,
    MUET = 15000;
  // Les mots de « what » (axolithe-setup, en_attendant).
  const MOTS = {
    copie: 'Copie de vos conversations',
    base: 'Préparation de vos conversations',
    demarre: 'La nouvelle version démarre',
    retenue: 'Un antivirus retient sans doute la nouvelle version',
    arretee: 'La nouvelle version s’est arrêtée, elle repart',
    retour: 'Retour à la version d’avant',
  };

  const { LIGNES } = globalThis.axolitheFilm;

  /** `retour` : la version où revenir, s'il y en a une ; `demander(commande)` : à la fenêtre, « relancer » ou « revenir ». */
  function suivre({ scene, retour = '', demander, maintenant = () => performance.now() }) {
    let debut = maintenant(),
      entendu = debut,
      fini = false;
    const depuis = quand => Math.round((maintenant() - quand) / 1000) + ' s';
    const gestes = [{ mot: 'Réessayer', faire: reessayer }, ...(retour ? [{ mot: 'Revenir à la ' + retour, faire: revenir }] : [])];
    function reessayer() {
      debut = entendu = maintenant();
      fini = false;
      scene.repartir();
      scene.attend();
      demander('relancer');
    }
    function revenir() {
      fini = true;
      scene.echec('');
      scene.attend({ mot: MOTS.retour });
      demander('revenir');
    }
    return {
      /** Ce que le serveur dit de lui ({ what, done, total }) ; null : pas un mot. */
      entendre(dit) {
        if (dit) entendu = maintenant();
        if (fini || maintenant() - debut < DIT) return;
        if (dit) scene.attend({ mot: MOTS[dit.what] ?? LIGNES.serveur + ', depuis ' + depuis(debut), part: dit.total ? dit.done / dit.total : undefined });
        else if (maintenant() - entendu < MUET) scene.attend({ mot: LIGNES.serveur + ', depuis ' + depuis(debut) });
        else scene.attend({ mot: 'Axolithe ne répond pas encore, depuis ' + depuis(entendu), gestes });
      },
      /** Il ne démarre pas : la raison s'écrit sous le logo, et quoi faire, tout de suite. */
      echec(raison) {
        fini = true;
        scene.echec(raison);
        scene.attend({ gestes });
      },
    };
  }

  window.axolitheAttente = { suivre };
})();
