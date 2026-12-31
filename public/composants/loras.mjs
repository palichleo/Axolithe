/**
 * Les LoRA d'une liste : une ligne par fichier ajouté (loras.css), avec son nom, sa force de 0 à 2, son interrupteur et
 * « Retirer » ; et le menu d'« Ajouter un LoRA », qui montre ceux des dossiers (ceux qui ne vont pas, grisés avec leur raison)
 * avant « Choisir un fichier ». Celui qui se prépare d'abord a sa ligne aussi : son avancée, ou ce qui lui manque et le bouton
 * qui le prend. Rien n'est gardé ici : la page redessine quand ce qu'elle tient change, et `changer` reçoit la liste voulue.
 *
 *   lignesLoras({ choisis: [{ path, strength, on }], fichiers: [{ path, name, reason }], preparations, changer, prendre, annuler })
 *   choixDUnLora({ choisis, fichiers, preparations, prendre, choisirUnFichier })
 *
 * Une préparation : `{ path, name, state: 'running' | 'installing' | 'error', written, total, reason, need, replaces }` ;
 * `prendre(path, accords)` la commence, ou choisit ce fichier s'il est prêt ; `annuler(path)` l'arrête.
 */
import { wholeWhenCut } from '../help-tips.mjs';
import { bouton, boutonIcone } from './bouton.mjs';
import { glissiere } from './glissiere.mjs';
import { interrupteur } from './interrupteur.mjs';
import { eteindre, noeud } from './noeud.mjs';

/** La force d'un LoRA, au centième : « 1,00 ». */
export const strengthText = value => (Math.round(value * 100) / 100).toFixed(2).replace('.', ',');

const parties = chemin => String(chemin).split(/[\\/]/);
const nomDuFichier = chemin => parties(chemin).at(-1).replace(/\.gguf$/i, '');

/** Le nom de chacun, par son chemin ; deux du même nom se distinguent par leur dossier (celui d'au-dessus quand il le porte). */
export function nomsDesLoras(loras) {
  const noms = new Map(loras.map(({ path, name }) => [path, name ?? nomDuFichier(path)])),
    fois = new Map();
  for (const nom of noms.values()) fois.set(nom, (fois.get(nom) ?? 0) + 1);
  const dossier = (chemin, nom) => parties(chemin).slice(0, -1).findLast(partie => partie !== nom) ?? '';
  return new Map([...noms].map(([chemin, nom]) => [chemin, fois.get(nom) > 1 ? `${nom} (${dossier(chemin, nom)})` : nom]));
}

/** Les lignes du menu « Ajouter » : ceux qui vont au modèle, les autres grisés avec leur raison, puis un fichier à choisir. */
export function choixDUnLora({ choisis, fichiers, preparations = [], prendre, choisirUnFichier }) {
  const pris = new Set([...choisis, ...preparations].map(lora => lora.path)),
    noms = nomsDesLoras([...choisis, ...fichiers]),
    libres = fichiers.filter(fichier => !pris.has(fichier.path)),
    lignes = [...libres.filter(fichier => !fichier.reason), ...libres.filter(fichier => fichier.reason)].map(fichier => ({
      mot: noms.get(fichier.path),
      eteint: fichier.reason || undefined,
      action: () => prendre(fichier.path),
    }));
  if (lignes.length) lignes.push(null);
  return [...lignes, { mot: 'Choisir un fichier', icone: 'dossier', action: choisirUnFichier }];
}

/** Ce qui débloque une préparation : le mot du bouton, et ce qu'il accorde. */
const BESOINS = {
  engine: { mot: 'Installer', accords: { install: true } },
  description: { mot: 'Télécharger', accords: { download: true } },
  retry: { mot: 'Réessayer', accords: {} },
};

/** Où en est une préparation : « Préparation… 45 % ». */
export function avancee({ state, written, total }) {
  if (state === 'installing') return 'Installation du moteur…';
  return written ? `Préparation… ${Math.floor((100 * written) / total)} %` : 'Préparation…';
}

function lignePreparation(preparation, nom, { prendre, annuler, classes }) {
  const { path, state, need, reason } = preparation,
    ratee = state === 'error',
    etiquette = noeud('span', { classe: ['loras-nom', classes.nom].filter(Boolean).join(' '), texte: nom }),
    dit = noeud('span', { classe: 'loras-dit', role: 'status', texte: ratee ? reason : avancee(preparation) }),
    { mot, accords } = BESOINS[need] ?? {},
    geste = ratee && mot && bouton({ mot, action: () => prendre(path, accords) }),
    retirer = boutonIcone({ icone: 'x', nom: ratee ? 'Retirer ce LoRA' : 'Arrêter la préparation', action: () => annuler(path) });
  wholeWhenCut(etiquette, etiquette, nom);
  if (geste) geste.dataset.foyer = 'geste ' + path;
  retirer.dataset.foyer = 'retirer ' + path;
  return noeud('div', { classe: ['loras-ligne', classes.ligne].filter(Boolean).join(' ') }, etiquette, dit, geste, retirer);
}

/** `classes` : celles d'une ligne et de son nom, pour qu'elle se range comme les autres réglages de l'endroit. */
export function lignesLoras({ choisis, fichiers, preparations = [], changer, prendre, annuler, classes = {} }) {
  const noms = nomsDesLoras([...choisis, ...fichiers, ...preparations]),
    preparation = une => lignePreparation(une, noms.get(une.path), { prendre, annuler, classes }),
    // Celui qui se refait (son original a changé) garde sa place ; raté, il sert encore, et la raison est dite plus bas.
    refaits = new Map(preparations.filter(une => une.replaces && une.state !== 'error').map(une => [une.replaces, une])),
    raisons = new Map(fichiers.map(fichier => [fichier.path, fichier.reason]));
  const lignes = choisis.map((lora, rang) => {
    if (refaits.has(lora.path)) return preparation(refaits.get(lora.path));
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
  const enPlace = new Set(choisis.map(lora => refaits.get(lora.path)));
  return [...lignes, ...preparations.filter(une => !enPlace.has(une)).map(preparation)];
}
