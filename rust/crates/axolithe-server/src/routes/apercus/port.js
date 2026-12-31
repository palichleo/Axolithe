/*
 * Le port que la page d'Axolithe donne à un cadre qui doit lui parler à part : les pièces de sonde.js qui en ont besoin s'y
 * branchent (retouche/, notes/). La maquette ne l'a jamais.
 *   reçoit { axolithe: 'apercu', quoi: 'port' } avec le port ; répond { quoi: 'prete' } par lui.
 */
({ page }) => {
  // Tenus avant que la maquette ne tourne : elle ne peut pas les remplacer pour prendre le port.
  const lire = nom => Object.getOwnPropertyDescriptor(MessageEvent.prototype, nom).get,
    [source, donnees, ports] = ['source', 'data', 'ports'].map(lire),
    arreter = Event.prototype.stopImmediatePropagation,
    poster = MessagePort.prototype.postMessage,
    ecouterLePort = Object.getOwnPropertyDescriptor(MessagePort.prototype, 'onmessage').set;
  const gestes = new Map();
  let port = null;
  const dire = message => port && poster.call(port, message);
  window.addEventListener(
    'message',
    evenement => {
      if (source.call(evenement) !== page || donnees.call(evenement)?.axolithe !== 'apercu' || donnees.call(evenement).quoi !== 'port') return;
      arreter.call(evenement);
      const [recu] = ports.call(evenement);
      if (!recu) return;
      port = recu;
      ecouterLePort.call(port, message => gestes.get(donnees.call(message)?.quoi)?.(donnees.call(message)));
      gestes.get('port')?.();
      dire({ quoi: 'prete' });
    },
    true,
  );
  return {
    /** Ce qui arrive sous `quoi` va à `geste` ; `port` : le port vient d'arriver. */
    sur: (quoi, geste) => void gestes.set(quoi, geste),
    dire,
    relie: () => Boolean(port),
    /** Ce que l'utilisateur a choisi dans le cadre, et où il a cliqué dedans ; posé par qui choisit. */
    choix: { element: null, x: 0, y: 0 },
  };
}
