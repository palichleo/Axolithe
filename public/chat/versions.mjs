/**
 * Les versions qu'une conversation garde (ses maquettes, ses feuilles de calcul), telles que le serveur les donne :
 * `GET /api/<nom>/{conversation}`, relu quand il dit qu'elles ont changé.
 */
export function versionsGardees({ api, nom }) {
  /** conversation → `{ versions, lecture }`. */
  const connues = new Map(),
    ecoutes = new Set();
  function de(conversation) {
    if (!connues.has(conversation)) connues.set(conversation, { versions: [], lecture: null });
    return connues.get(conversation);
  }
  const adresse = (conversation, suite = '') => `${nom}/${encodeURIComponent(conversation)}${suite}`;
  function poser(conversation, versions) {
    const siennes = de(conversation),
      change = JSON.stringify(siennes.versions) !== JSON.stringify(versions);
    siennes.versions = versions;
    if (change) for (const ecoute of ecoutes) ecoute(conversation);
    return versions;
  }
  /** Relues ; une lecture déjà partie sert à tous ceux qui la demandent. */
  function lire(conversation) {
    const siennes = de(conversation);
    siennes.lecture ??= Promise.resolve()
      .then(() => api(adresse(conversation)))
      .then(reponse => reponse.json())
      .then(({ versions }) => poser(conversation, Array.isArray(versions) ? versions : []))
      .finally(() => (siennes.lecture = null));
    return siennes.lecture;
  }
  const une = (conversation, numero) => de(conversation).versions.find(version => version.numero === numero) ?? null;
  return {
    adresse,
    poser,
    lire,
    /** Celle-ci, si la page la connaît déjà. */
    une,
    toutes: conversation => de(conversation).versions,
    /** Celle-ci, telle que `suffit` la demande ; la lecture en route a pu partir avant elle. */
    async avec(conversation, numero, suffit = () => true) {
      const la = () => {
        const version = une(conversation, numero);
        return version && suffit(version);
      };
      for (let essai = 0; essai < 2 && !la(); essai++) await lire(conversation);
      return une(conversation, numero);
    },
    /** Le serveur dit qu'elles ont changé ; une lecture en route a pu partir avant. Sans conversation : toutes celles qu'on connaît. */
    async changees(conversation) {
      const celles = conversation === undefined ? [...connues.keys()] : [conversation].filter(id => connues.has(id));
      await Promise.all(
        celles.map(async id => {
          await connues.get(id).lecture?.catch(() => {});
          await lire(id).catch(() => {});
        }),
      );
    },
    /** `ecoute(conversation)` : ses versions ont changé. */
    ecouter: ecoute => (ecoutes.add(ecoute), () => ecoutes.delete(ecoute)),
  };
}
