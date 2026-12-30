/*
 * Le temps de la maquette, tenu d'ici : ses minuteries sonnent à leur heure, mais personne ne les attend. « Une seconde et demie de
 * chargement » passe d'un coup, et ses horloges peuvent se taire pendant un geste (actions.js).
 */
() => {
  const vrai = { attendre: setTimeout.bind(window), image: requestAnimationFrame.bind(window), heure: performance.now.bind(performance) },
    minuteries = new Map(),
    /** Combien de fois chaque source a sonné : une minuterie, et celles qu'elle pose à son tour (une boucle de dessin). */
    sonnees = new Map();
  /** `saut` : son avance sur le vrai temps ; `courante` : la source qui sonne ; `muette(une)` : celles qui se taisent. */
  let saut = 0,
    rang = 0,
    courante = null,
    muette = () => false;
  const maintenant = () => vrai.heure() + saut;

  function sonner(une) {
    if (une.chaque) une.a = Math.max(une.a + une.chaque, maintenant());
    else minuteries.delete(une.id);
    sonnees.set(une.source, (sonnees.get(une.source) ?? 0) + 1);
    courante = une.source;
    try {
      une.geste.apply(window, une.image ? [maintenant()] : une.avec);
    } catch (erreur) {
      reportError(erreur);
    }
    courante = null;
    if (une.chaque && minuteries.has(une.id)) veiller(une);
  }
  /** Elle sonnera aussi d'elle-même, au vrai temps. */
  function veiller(une) {
    const venue = () => minuteries.get(une.id) === une && !muette(une) && une.a <= maintenant() + 1 && sonner(une);
    if (une.image) vrai.image(() => ((une.a = 0), venue()));
    else vrai.attendre(venue, une.a - maintenant());
  }
  function poser(geste, ms, avec, traits) {
    if (typeof geste !== 'function') return 0;
    const duree = Math.max(0, Number(ms) || 0),
      une = { id: ++rang, geste, avec, a: maintenant() + duree, source: courante ?? {}, chaque: 0, image: false, ...traits?.(duree) };
    minuteries.set(une.id, une);
    veiller(une);
    return une.id;
  }
  const retirer = id => void minuteries.delete(id);
  Object.assign(window, {
    setTimeout: (geste, ms, ...avec) => poser(geste, ms, avec),
    setInterval: (geste, ms, ...avec) => poser(geste, ms, avec, duree => ({ chaque: Math.max(4, duree) })),
    requestAnimationFrame: geste => poser(geste, 16, [], () => ({ image: true })),
    requestIdleCallback: geste => poser(geste, 1, [{ didTimeout: false, timeRemaining: () => 10 }]),
    clearTimeout: retirer,
    clearInterval: retirer,
    cancelAnimationFrame: retirer,
    cancelIdleCallback: retirer,
    Date: new Proxy(Date, {
      construct: (cible, quand, neuve) => Reflect.construct(cible, quand.length ? quand : [cible.now() + saut], neuve),
      apply: cible => new cible(cible.now() + saut).toString(),
      get: (cible, nom) => (nom === 'now' ? () => cible.now() + saut : Reflect.get(cible, nom)),
    }),
  });
  performance.now = maintenant;

  const { port1, port2 } = new MessageChannel(),
    /** Une tâche du navigateur : ce qu'il fait de lui-même (une fenêtre qui se ferme) a eu lieu. */
    souffler = () => new Promise(ok => ((port1.onmessage = ok), port2.postMessage(0))),
    /** Deux de ses images, au vrai temps. */
    deuxImages = () => Promise.race([new Promise(ok => vrai.image(() => vrai.image(ok))), new Promise(ok => vrai.attendre(ok, 100))]);
  return {
    vrai,
    sonnees,
    maintenant,
    souffler,
    deuxImages,
    /** Le rang de la dernière posée : au-delà, celles d'un geste. */
    dernier: () => rang,
    /** Celles posées depuis `apres`. */
    posees: (apres = 0) => [...minuteries.values()].filter(({ id }) => id > apres),
    taire: lesquelles => void (muette = lesquelles),
    parler() {
      muette = () => false;
      for (const une of minuteries.values()) veiller(une);
    },
    /** `ms` passent pour elle, chaque minuterie à son heure, puis `apres()`. Borné : une boucle en poserait sans fin. */
    async avancer(ms, apres) {
      const fin = maintenant() + ms,
        limite = vrai.heure() + 400;
      for (let fois = 0; fois < 400 && vrai.heure() < limite; fois++) {
        const [une] = [...minuteries.values()].filter(celle => celle.a <= fin && !muette(celle)).sort((a, b) => a.a - b.a);
        if (!une) break;
        saut += Math.max(0, une.a - maintenant());
        sonner(une);
        await souffler();
        await apres?.();
      }
      saut += Math.max(0, fin - maintenant());
    },
  };
}
