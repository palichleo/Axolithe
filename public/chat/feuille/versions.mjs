/**
 * Les versions des feuilles de calcul de chaque conversation (../versions.mjs) : la liste, de quoi faire leur carte, et chacune en
 * entier quand elle s'ouvre. La page ne calcule rien : un nombre changé part au serveur, qui rend la feuille refaite.
 */
import { versionsGardees } from '../versions.mjs';

/** Les versions de la même feuille, la plus récente d'abord, comme les prises. */
export const duMemeTitre = (versions, titre) => versions.filter(version => version.titre === titre).reverse();

/** Ce que l'utilisateur a changé juste après la version `numero`, sans qu'Axolithe y revienne : la dernière de ses versions. */
export function suiteDeVous(versions, numero) {
  const elle = versions.find(version => version.numero === numero),
    apres = elle ? versions.filter(version => version.titre === elle.titre && version.numero > numero) : [],
    reprise = apres.findIndex(version => version.auteur !== 'vous');
  return (reprise < 0 ? apres : apres.slice(0, reprise)).at(-1) ?? null;
}

export function versionsDesFeuilles({ api }) {
  const { poser, adresse, ...gardees } = versionsGardees({ api, nom: 'feuilles' }),
    /** `conversation/numero` → la version entière. Une version de l'utilisateur peut encore changer : elle se relit. */
    entieres = new Map(),
    cle = (conversation, numero) => `${conversation}/${numero}`,
    lue = async reponse => (await reponse).json();
  function retenir(conversation, version) {
    if (!version.ouverte) entieres.set(cle(conversation, version.numero), version);
    return version;
  }
  /** Le serveur l'a refaite ou remise : la liste la suit sans attendre qu'il le redise. */
  function suivre(conversation, version) {
    // (Revenue à celle d'avant, la version de l'utilisateur n'est plus là.)
    const autres = gardees.toutes(conversation).filter(autre => autre.titre !== version.titre || autre.numero < version.numero),
      { vue, ...reste } = version,
      suivantes = [...autres.map(autre => (autre.titre === version.titre ? { ...autre, derniere: false } : autre)), { ...reste, vue }];
    poser(conversation, suivantes.sort((a, b) => a.numero - b.numero));
    return retenir(conversation, version);
  }
  return {
    ...gardees,
    async entiere(conversation, numero) {
      const gardee = entieres.get(cle(conversation, numero));
      if (gardee) return { ...gardee, derniere: gardees.une(conversation, numero)?.derniere ?? gardee.derniere };
      return retenir(conversation, (await lue(api(adresse(conversation, `/${numero}`)))).version);
    },
    /**
     * `geste` : `{ nom }` ou `{ table, colonne, ligne }`, avec `{ texte }` ou `{ crans }`. Rend `{ version }`, ou `{ raison }`.
     * `prendre(version)` : celui qui l'a demandée la reçoit avant tous ceux qui suivent la liste.
     */
    async changer(conversation, numero, geste, prendre = () => {}) {
      const { version, raison } = await lue(api(adresse(conversation, `/${numero}/changer`), geste));
      if (raison) return { raison };
      prendre(version);
      return { version: suivre(conversation, version) };
    },
    async revenir(conversation, numero, prendre = () => {}) {
      const { version } = await lue(api(adresse(conversation, `/${numero}/revenir`), {}));
      prendre(version);
      return suivre(conversation, version);
    },
  };
}
