/**
 * Le temps que prendra « Créer », à côté de lui. Le serveur le dit d'une demande faite sans rien créer (`estimate`) ; une
 * fois par réglage, le texte et la graine à part : ils n'y changent rien.
 */
import { tempsDeCreation, tempsDeLaDemande } from '../../durees.mjs';

/** Le temps que les réglages se posent, avant de demander. */
const POSE = 300;
/** Les réponses gardées, au plus. */
const GARDEES = 100;

export function temps(studio) {
  const { etat, node, api, current, request, refilming, blocked, conversation, project, triesHeld, answering } = studio;
  const connues = new Map();
  let montre = null, // { cle, modele, secondes, place, fois }
    minuterie = null;
  const ecrire = () => {
    montre.place.textContent = tempsDeCreation(montre.secondes, montre.fois);
  };
  async function demander(cle, corps) {
    if (blocked()) return;
    let dit;
    try {
      dit = await (await api('tools/action', corps)).json();
    } catch {
      // Pas su cette fois (le moteur démarre, une image partie) : rien n'est dit, et le prochain dessin redemande.
      return;
    }
    // (Un modèle que le serveur n'a pas encore : redemandé de même.)
    if (dit.missing) return;
    const secondes = dit.expected ?? null;
    if (connues.size >= GARDEES) connues.clear();
    connues.set(cle, secondes);
    if (montre?.cle !== cle) return;
    montre.secondes = secondes;
    ecrire();
  }
  /**
   * Sa place, remplie tout de suite quand on le sait déjà. `null` là où rien ne se dit : une création en ligne (ce n'est
   * pas cet ordinateur), une prise de la bobine, l'angle d'une vidéo (dit sous la barre des tailles), une demande
   * incomplète.
   */
  function tempsDeCreer(workflow) {
    clearTimeout(minuterie);
    if (workflow.cloud || workflow.missing || workflow.unavailable || etat.bound || etat.checking || refilming()) return null;
    const place = node('span', 'studio-time'),
      proposee = answering() ? etat.proposal : null;
    // Une proposition d'Axolithe attend : le chat est occupé, le serveur ne répondrait pas. Telle quelle, sa durée est la
    // sienne ; changée ici, on ne la sait pas.
    if (proposee) {
      if (!proposee.asSet || studio.asShown(proposee) === proposee.asSet) place.textContent = tempsDeLaDemande(proposee.request);
      return place;
    }
    let voulue;
    try {
      // (Un texte à la place du sien : la durée se dit avant qu'il soit écrit.)
      voulue = request('Prise.');
    } catch {
      return null;
    }
    const { prompt: _texte, intention: _intention, seed: _graine, ...args } = voulue.args,
      { seed: _seed, ...changes } = voulue.edits,
      // (Une prise de plus faite ici : le serveur en sait davantage.)
      cle = JSON.stringify([workflow.id, voulue.verb, args, changes, etat.nextTake]),
      connue = connues.has(cle),
      // En l'attendant, celui d'avant du même modèle reste : rien ne saute. Pas quand on ne peut pas demander.
      secondes = connue ? connues.get(cle) : !blocked() && montre?.modele === workflow.id ? montre.secondes : null;
    montre = { cle, modele: workflow.id, secondes, place, fois: triesHeld() || voulue.finish ? 1 : etat.tries };
    ecrire();
    if (!connue)
      minuterie = setTimeout(
        () =>
          demander(cle, {
            conversationId: conversation() ?? globalThis.crypto.randomUUID(),
            project: project(),
            studio: true,
            name: voulue.verb,
            arguments: voulue.args,
            edits: voulue.edits,
            estimate: true,
          }),
        POSE,
      );
    return place;
  }
  return { tempsDeCreer };
}
