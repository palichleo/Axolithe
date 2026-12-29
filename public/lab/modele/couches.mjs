/** Les parties d'un modèle, d'après les tableaux du serveur : une ligne par couche, une case par partie, 0 quand la couche ne l'a pas. */
import { ranger } from '../parties.mjs';

export function lesParties(layers) {
  if (!layers) return [];
  const { parts, cells, weights, changed, serves } = layers,
    parties = cells.flatMap((ligne, couche) =>
    ligne.flatMap((octets, rang) =>
      octets
        ? [
            {
              couche: couche + 1,
              nom: parts[rang].name,
              nombre: weights[couche][rang],
              octets,
              /** Tokens sur 100 qui changent quand elle passe seule à 2 bits ; null : personne n'a comparé. */
              change: changed?.[couche][rang] ?? null,
              /** `{ kind, changed }` : la sorte de texte à laquelle elle sert surtout. */
              sert: serves?.[couche][rang] ?? null,
              /** Sa colonne, et sa case dans une ligne qui les met toutes bout à bout. */
              rang,
              case: couche * parts.length + rang,
            },
          ]
        : [],
    ),
  );
  // Sa rangée dans la ville, et son groupe.
  return ranger(parties);
}
