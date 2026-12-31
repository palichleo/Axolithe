/**
 * Le port entre la page et la maquette vivante, que les scripts de la maquette n'ont jamais (routes/apercus/port.js) : ouvert
 * quand un cadre qui l'attend est chargé, ce qu'il dit va à ceux qui s'y sont inscrits. Rien de ce qu'il dit n'est cru sans être
 * relu par eux.
 */
export function portDeLaMaquette() {
  const inscrits = new Map();
  let port = null;
  return {
    /** Ce que le cadre dit sous `quoi` va à `geste(message)`. */
    sur(quoi, geste) {
      if (!inscrits.has(quoi)) inscrits.set(quoi, []);
      inscrits.get(quoi).push(geste);
    },
    /** `element` (cadre.mjs) vient de se charger : il reçoit son bout. */
    relier(element) {
      port?.close();
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = ({ data }) => {
        if (port === port1) for (const geste of inscrits.get(data?.quoi) ?? []) geste(data);
      };
      port = port1;
      element.envoyer({ quoi: 'port' }, [port2]);
    },
    dire: message => port?.postMessage(message),
    fermer() {
      port?.close();
      port = null;
    },
  };
}
