/**
 * Les fichiers qui peuvent servir de version à un modèle, à la place de sa page (« Changer ») : « Utiliser », « Télécharger », ou pourquoi
 * pas. Un GGUF ne sert pas tel quel : « Convertir » mène au Lab, ce fichier déjà choisi ; sa version convertie prend ensuite sa
 * place dans la liste.
 */
import { noeud } from '../../composants/noeud.mjs';
import { resteAPreparer } from '../../missing-file.mjs';
import { sizeText } from '../../models-page.mjs';
import { badge, bloc, geste, ligne } from './blocs.mjs';

// Un GGUF de Q5 ou moins d'un modèle qu'Axolithe livre en INT8 (`version.official`, dit par le serveur) : l'officiel
// passe d'abord, à télécharger ou, déjà là, à utiliser ; la conversion reste en second.
function officielDe(part, parts) {
  const fichier = String(part.version.official ?? '').toLowerCase();
  if (!fichier) return null;
  const officiel = parts.find(
    autre =>
      autre.entry.id === part.entry.id &&
      String(autre.version?.file ?? autre.item?.file ?? '').toLowerCase() === fichier,
  );
  if (!officiel) return null;
  if (officiel.version) return officiel.version.how === 'direct' ? officiel : null;
  return officiel.download || officiel.state === 'downloading' ? officiel : null;
}
/** Pourquoi l'officiel passe d'abord, en une phrase, sous la ligne du GGUF. */
function pourquoiLOfficiel(officiel) {
  if (officiel.kind === 'used') return 'Vous utilisez déjà son INT8 officiel : même taille, meilleure image.';
  if (officiel.version) return 'Son INT8 officiel est déjà sur votre ordinateur : même taille, meilleure image.';
  return 'L’INT8 officiel donne la même taille à l’arrivée et une meilleure image.';
}

export function dessinerVersions(parts, { utiliser, telecharger, attend, arreter, auLab }) {
  /** « Télécharger », ou « À la suite » quand un autre se télécharge. */
  const prendre = (part, mot, sorte, classe) =>
    attend(part.download.id)
      ? badge('À la suite')
      : geste(mot, () => telecharger({ id: part.download.id, nom: part.name, offer: part.download.offer }), {
          sorte,
          dessin: 'tele',
          classe,
        });
  const servir = (part, mot, sorte, classe) =>
    geste(mot, () => utiliser(part), {
      sorte,
      classe,
      // (Une version qui n'était pas proposée la dernière fois qu'elle a servi revient ainsi : dit, jamais une surprise.)
      bulle:
        `Prendre ${part.label} : ${part.line.name} n’utilise qu’une version à la fois.` +
        (part.offered === false ? ' Avec elle, il n’est pas proposé à Axolithe (réglé ainsi la dernière fois).' : ''),
    });
  function convertir(part) {
    if (part.version.converted)
      return [
        badge('Déjà convertie', { bulle: 'Sa version convertie est dans la liste : choisissez-la avec « Utiliser ».' }),
      ];
    const officiel = officielDe(part, parts),
      lancer = geste(officiel ? 'Convertir quand même' : 'Convertir', () => auLab(part.version.path), {
        sorte: officiel ? 'doux' : 'creux',
        classe: 'model-convert',
      });
    if (!officiel || officiel.kind === 'used') return [lancer];
    if (officiel.version) return [servir(officiel, 'Utiliser l’INT8 officiel', 'clair', 'model-use-official'), lancer];
    return [
      officiel.download &&
        prendre(
          officiel,
          'Télécharger l’INT8 officiel · ' + sizeText(officiel.download.bytes),
          'clair',
          'model-download-official',
        ),
      lancer,
    ].filter(Boolean);
  }
  const lignes = parts.flatMap(part => {
    const gestes =
        part.state === 'downloading'
          ? [
              geste('Arrêter', arreter, {
                classe: 'model-stop',
                bulle: 'Arrêter le téléchargement ; il reprendra où il en était.',
              }),
            ]
          : part.download
            ? [prendre(
                part,
                resteAPreparer(part.download.offer) ? 'Préparer' : 'Télécharger · ' + sizeText(part.download.bytes),
                'creux',
                'model-download',
              )]
            : part.serves
              ? [badge('Utilisée', { accent: true })]
              : part.kind === 'other'
                ? [servir(part, 'Utiliser', 'creux', 'model-use')]
                : part.kind === 'convert'
                  ? convertir(part)
                  : part.kind === 'refused'
                    ? [badge('Non lu')]
                    : [],
      une = ligne(part.label, part.note || (part.data ?? []).join(' · '), gestes, {
        mono: !part.note,
        bulle: part.held || part.version?.file || part.item?.file || '',
      });
    une.dataset.kind = part.kind;
    if (part.held && !part.serves && part.kind !== 'other') une.dataset.held = 'true';
    const officiel = part.kind === 'convert' && !part.version.converted ? officielDe(part, parts) : null;
    return officiel ? [une, noeud('div', { classe: 'mx-convert-why', texte: pourquoiLOfficiel(officiel) })] : [une];
  });
  // (Sans titre : celui de la page dit déjà « Versions de … ».)
  return bloc('', lignes);
}
