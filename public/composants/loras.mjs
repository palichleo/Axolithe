/**
 * Les LoRA d'une liste : une ligne par fichier ajouté (loras.css), avec son nom, sa force de 0 à 2, son interrupteur et
 * « Retirer » ; et le menu d'« Ajouter un LoRA », qui montre ceux des dossiers (ceux qui ne vont pas, grisés avec leur raison)
 * avant « Choisir un fichier ». Rien n'est gardé ici : la page redessine quand ce qu'elle tient change, et `changer` reçoit la
 * liste voulue.
 *
 *   lignesLoras({ choisis: [{ path, strength, on }], fichiers: [{ path, reason }], changer })
 *   choixDUnLora({ choisis, fichiers, changer, choisirUnFichier })
 */
import { wholeWhenCut } from '../help-tips.mjs';
import { boutonIcone } from './bouton.mjs';
import { glissiere } from './glissiere.mjs';
import { interrupteur } from './interrupteur.mjs';
import { eteindre, noeud } from './noeud.mjs';

/** La force d'un LoRA, au centième : « 1,00 ». */
export const strengthText = value => (Math.round(value * 100) / 100).toFixed(2).replace('.', ',');

const parties = chemin => String(chemin).split(/[\\/]/);
const nomDuFichier = chemin => parties(chemin).at(-1).replace(/\.gguf$/i, '');

/** Le nom de chacun ; deux fichiers du même nom se distinguent par leur dossier. */
export function nomsDesLoras(chemins) {
  const tous = [...new Set(chemins)],
    fois = new Map();
  for (const chemin of tous) fois.set(nomDuFichier(chemin), (fois.get(nomDuFichier(chemin)) ?? 0) + 1);
  return new Map(
    tous.map(chemin => {
      const nom = nomDuFichier(chemin);
      return [chemin, fois.get(nom) > 1 ? `${nom} (${parties(chemin).at(-2) ?? ''})` : nom];
    }),
  );
}

/** Les lignes du menu « Ajouter » : ceux qui vont au modèle, les autres grisés avec leur raison, puis un fichier à choisir. */
export function choixDUnLora({ choisis, fichiers, changer, choisirUnFichier }) {
  const pris = new Set(choisis.map(lora => lora.path)),
    noms = nomsDesLoras([...pris, ...fichiers.map(fichier => fichier.path)]),
    libres = fichiers.filter(fichier => !pris.has(fichier.path)),
    lignes = [...libres.filter(fichier => !fichier.reason), ...libres.filter(fichier => fichier.reason)].map(fichier => ({
      mot: noms.get(fichier.path),
      eteint: fichier.reason || undefined,
      action: () => changer([...choisis, { path: fichier.path, strength: 1, on: true }]),
    }));
  if (lignes.length) lignes.push(null);
  return [...lignes, { mot: 'Choisir un fichier', icone: 'dossier', action: choisirUnFichier }];
}

/** `classes` : celles d'une ligne et de son nom, pour qu'elle se range comme les autres réglages de l'endroit. */
export function lignesLoras({ choisis, fichiers, changer, classes = {} }) {
  const noms = nomsDesLoras([...choisis, ...fichiers].map(lora => lora.path)),
    raisons = new Map(fichiers.map(fichier => [fichier.path, fichier.reason]));
  return choisis.map((lora, rang) => {
    const nom = noms.get(lora.path),
      raison = raisons.get(lora.path) || '',
      mettre = patch => changer(choisis.map((autre, i) => (i === rang ? { ...autre, ...patch } : autre))),
      etiquette = noeud('span', { classe: ['loras-nom', classes.nom].filter(Boolean).join(' '), texte: nom }),
      force = glissiere({ nom: 'Force du LoRA ' + nom, min: 0, max: 2, pas: 0.05, valeur: lora.strength ?? 1, dit: strengthText, garde: valeur => mettre({ strength: valeur }), large: true, eteint: raison }),
      marche = interrupteur({ nom: 'Utiliser le LoRA ' + nom, mis: lora.on !== false, change: oui => mettre({ on: oui }), eteint: raison }),
      retirer = boutonIcone({ icone: 'x', nom: 'Retirer ce LoRA', action: () => changer(choisis.filter((_, i) => i !== rang)) });
    if (raison) eteindre(etiquette, raison);
    else wholeWhenCut(etiquette, etiquette, nom);
    // Le clavier retrouve sa place quand la ligne est redessinée.
    force.saisie.dataset.foyer = 'force ' + lora.path;
    marche.dataset.foyer = 'marche ' + lora.path;
    return noeud('div', { classe: ['loras-ligne', raison && 'is-refused', classes.ligne].filter(Boolean).join(' ') }, etiquette, force, marche, retirer);
  });
}
