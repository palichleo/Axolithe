/**
 * Une recherche de fichiers dite en mots (« les fichiers .js dans src ») : sa ligne ne montre jamais un motif, qui reste
 * dans sa bulle. Par leur nom (`glob`) ou par ce qu'ils disent (`grep`) : une règle sur la forme du motif, quel qu'il
 * soit ; celui qu'elle ne sait pas dire se dit sans détail.
 */
import { argumentsLus } from './appels.mjs';

/** Un motif qui prend tout (étoiles seules, avec ou sans « .* », à toute profondeur). */
const TOUT = /^(?:\*\*\/)*\*{1,2}(?:\.\*)?$/;
const JOKERS = /[*?{}[\]]/;
/** « a », « a ou b », « a, b ou c ». */
const ou = mots => (mots.length > 1 ? `${mots.slice(0, -1).join(', ')} ou ${mots.at(-1)}` : mots[0]);
/** « .js » ; « .{ts,tsx} » : « .ts ou .tsx » ; « .* » : n'importe laquelle. */
const extensionsDites = ext => {
  if (!ext || ext === '.*') return '';
  const choix = /^\.\{([^{}]+)\}$/.exec(ext);
  return ou(choix ? choix[1].split(',').map(une => '.' + une.trim()) : [ext]);
};

/** Ce qu'un motif de noms vise, et le dossier qu'il nomme. */
function nomsDits(motif) {
  if (TOUT.test(motif)) return { quoi: 'tous les fichiers', lieu: '' };
  const parts = motif.replaceAll('\\', '/').split('/'),
    nom = parts.pop(),
    lieu = parts.filter(part => part !== '**' && part !== '.').join('/'),
    flou = { quoi: 'des fichiers, par leur nom', lieu: '' };
  if (JOKERS.test(lieu)) return flou;
  if (/^\*{1,2}(?:\.\*)?$/.test(nom)) return { quoi: 'tous les fichiers', lieu };
  const sorte = /^\*\.([^*?[\]]+)$/.exec(nom);
  if (sorte) return { quoi: `les fichiers ${extensionsDites('.' + sorte[1])}`, lieu };
  if (!JOKERS.test(nom)) return { quoi: `les fichiers « ${nom} »`, lieu };
  const lu = /^(\*?)([^*?{}[\]./]+)(\*?)(\.\*|\.\{[^{}*?]+\}|\.[^*?{}[\]]+)?$/.exec(nom);
  if (!lu) return flou;
  const [, avant, mot, apres, ext] = lu,
    tient = avant && apres ? 'contient' : avant ? 'finit par' : apres ? 'commence par' : '',
    extension = extensionsDites(ext),
    fichiers = extension ? `les fichiers ${extension}` : 'les fichiers';
  return { quoi: tient ? `${fichiers} dont le nom ${tient} « ${mot} »` : `${fichiers} nommés « ${mot} »`, lieu };
}

/** Des mots cherchés tels quels (ou l'un d'eux, « a|b »), sinon rien : une forme de texte ne se lit pas. */
function motsDits(motif) {
  const bords = /^(?:\^|\\b)+|(?:\$|\\b)+$/g,
    lettres = /^(?:\\[^a-z0-9]|[^\\^$.*+?()[\]{}|])+$/i,
    choix = motif.split(/(?<!\\)\|/).map(un => un.replace(bords, ''));
  if (!choix.every(un => lettres.test(un))) return 'un texte précis';
  return choix.length > 3 ? `l’un de ${choix.length} textes` : ou(choix.map(un => `« ${un.replace(/\\(.)/g, '$1')} »`));
}

/**
 * `{objet, motif}` d'une étape qui cherche des fichiers ; null pour toute autre, ou quand on ne sait pas avec quel
 * outil. Son appel le dit quand la page l'a ; sinon sa ligne, « motif in dossier ». `dit` : comment un dossier se lit.
 */
export function rechercheDeFichiers(etape, dit = chemin => chemin) {
  const outil = etape.outil ?? etape.contenu?.nom;
  if (etape.genre !== 'cherche' || (outil !== 'glob' && outil !== 'grep')) return null;
  const lus = etape.contenu ? argumentsLus(etape.contenu) : {},
    ligne = /^(.*) in (.*)$/s.exec(etape.resume);
  const motif = typeof lus.pattern === 'string' ? lus.pattern : ligne?.[1],
    chemin = typeof lus.pattern === 'string' ? lus.path : ligne?.[2];
  if (!motif) return null;
  const dossier = typeof chemin === 'string' && chemin !== '.' ? dit(chemin.replace(/^\.[\\/]|[\\/]+$/g, '')) : '',
    noms = outil === 'glob' ? nomsDits(motif.trim()) : { quoi: motsDits(motif), lieu: '' },
    lieu = [dossier, noms.lieu].filter(Boolean).join('/'),
    dedans = lieu || (outil === 'grep' ? 'les fichiers' : '');
  return { objet: dedans ? `${noms.quoi} dans ${dedans}` : noms.quoi, motif: dossier ? `${motif} (dans ${dossier})` : motif };
}
