/**
 * Le nom d'une partie d'un modèle, tel que son fichier le donne, en mots du métier ; ce qu'elle fait ; et sa rangée dans la ville.
 * Un nom qui n'est pas ici se lit tel quel : c'est celui du fichier.
 */

/** Dans l'ordre où la réponse les traverse. `ssm_…` : ce qui tient la place de l'attention dans une couche qui n'en a pas. */
const CONNUES = [
  { forme: /^attn_(q|qkv)$/, dit: 'Attention', fait: 'Compare chaque token à ceux d’avant.' },
  { forme: /^(attn_k|ssm_beta)$/, dit: 'Attention, keys', fait: 'Repère les tokens qui comptent.' },
  { forme: /^attn_v$/, dit: 'Attention, values', fait: 'Porte ce que chaque token apporte.' },
  { forme: /^(attn_output|ssm_out)$/, dit: 'Attention, output', fait: 'Rassemble ce que l’attention a trouvé.' },
  { forme: /^ffn_gate(_exps)?$/, dit: 'MLP, gate', fait: 'Choisit ce qui va servir.' },
  { forme: /^ffn_up(_exps)?$/, dit: 'MLP, input', fait: 'Cherche dans ce que le modèle a appris.' },
  { forme: /^ffn_down(_exps)?$/, dit: 'MLP, output', fait: 'Ajoute ce qu’il sait à la réponse.' },
];
const connue = nom => CONNUES.find(({ forme }) => forme.test(nom));

export const nommer = nom => connue(nom)?.dit ?? nom;
/** Son titre : dans une couche à experts, c'est entre eux que le MLP est partagé. (Sa rangée reste celle du MLP.) */
export const intituler = nom => (nom.endsWith('_exps') ? nommer(nom).replace('MLP', 'Experts') : nommer(nom));
export const expliquer = nom => connue(nom)?.fait ?? '';

/** Ce qui va ensemble : « Attention », « MLP » ; d'un nom de fichier, son début (« cross_attn.to_q », « ssm_in »). */
const groupeDe = nom => connue(nom)?.dit.split(',')[0] ?? nom.split(nom.includes('.') ? '.' : '_')[0];

/** Le rang de la plus lourde partie de cette couche : celle qui se voit le mieux. La première de toutes, quand la couche n'en a pas. */
export function laPlusLourde(parties, couche) {
  const siennes = parties.filter(une => une.couche === couche);
  return Math.max(0, parties.indexOf(siennes.toSorted((a, b) => b.nombre - a.nombre)[0]));
}

/**
 * La rangée et le groupe de chaque partie. Deux parties du même nom partagent leur rangée tant qu'aucune couche n'a les deux : dans un
 * modèle dont les couches ne se ressemblent pas, la même place dit la même chose.
 * `parties` : `{ couche, nom, … }`. Rend les mêmes, avec `rangee` et `groupe`.
 */
export function ranger(parties) {
  const place = nom => {
      const rang = CONNUES.indexOf(connue(nom));
      return rang < 0 ? CONNUES.length : rang;
    },
    noms = [...new Set(parties.map(une => une.nom))],
    couchesDe = new Map(noms.map(nom => [nom, new Set(parties.filter(une => une.nom === nom).map(une => une.couche))])),
    rangees = [];
  for (const nom of noms.toSorted((a, b) => place(a) - place(b))) {
    const siennes = couchesDe.get(nom),
      libre = rangees.find(rangee => rangee.dit === nommer(nom) && siennes.isDisjointFrom(rangee.couches));
    if (libre) {
      libre.noms.push(nom);
      siennes.forEach(couche => libre.couches.add(couche));
    } else rangees.push({ dit: nommer(nom), groupe: groupeDe(nom), noms: [nom], couches: new Set(siennes) });
  }
  // Les rangées d'un même groupe se suivent, où que son fichier les ait mises.
  const groupes = [...new Set(rangees.map(rangee => rangee.groupe))],
    suite = groupes.flatMap(groupe => rangees.filter(rangee => rangee.groupe === groupe)),
    ou = new Map(suite.flatMap((rangee, rang) => rangee.noms.map(nom => [nom, { rangee: rang, groupe: groupes.indexOf(rangee.groupe) }])));
  return parties.map(une => ({ ...une, ...ou.get(une.nom) }));
}
