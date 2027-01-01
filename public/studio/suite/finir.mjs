/**
 * « Upscale » et « Interpoler » : faits d'un clic, de la prise montrée, sans rien changer au panneau ; et ce qu'ils donneront, montré
 * sur elle tant qu'on est sur leur bouton (finir/apercu.mjs).
 */
import { ACTIONS } from '../../output-actions.mjs';
import { FINISH } from '../mots.mjs';
import { mediaOf } from '../valeurs.mjs';
import { poserLApercu } from './finir/apercu.mjs';
import { facteurDe, refusDeLaCarte, tailleFinie } from './finir/calcul.mjs';

export function finir(studio) {
  const { etat, outputSource, sizeOfRecord } = studio;
  let enlever = null; // de quoi retirer l'aperçu montré

  /**
   * Ce qu'une prise deviendra : `{ modele, facteur, de, vers, cadence }`, avec le modèle que le serveur met en tête ; ou `{ refus }`,
   * pourquoi cet ordinateur ne le peut pas.
   */
  function finition(record, verbe) {
    const media = mediaOf(record),
      modeles = (etat.info?.tools?.[verbe] ?? []).filter(un => un.media === media),
      modele = modeles.find(un => !un.unavailable && !un.missing);
    if (!modele) {
      const absent = modeles.find(un => un.missing);
      return { refus: absent ? studio.telechargement.pourquoi(absent, 'dans Paramètres › Création') : modeles[0]?.unavailable || ACTIONS.find(action => action.id === verbe).missing(media) };
    }
    const regles = modele.finish ?? {},
      de = sizeOfRecord(record),
      facteur = facteurDe(regles, de),
      refus = refusDeLaCarte(regles, de, facteur);
    if (refus) return { refus };
    return { modele, facteur, de, vers: tailleFinie(regles, de, facteur), cadence: Number(record.parameters?.fps) || null };
  }
  /** Pourquoi elle ne peut pas l'être, '' quand elle le peut. (Les modèles pas encore lus : le serveur répondra.) */
  const refusDeFinir = (record, verbe) => (etat.info ? (finition(record, verbe).refus ?? '') : '');

  /** Le clic : la création part, du modèle et du facteur réglés dans Paramètres › Création. */
  function finirLaPrise(record, verbe) {
    const { modele, facteur } = finition(record, verbe),
      cle = modele.finish?.key;
    montrerLaFinition(record, verbe, null);
    return studio.generate({
      verb: verbe,
      args: { source: outputSource(record), workflow: modele.id, intention: FINISH[verbe].intention(mediaOf(record)), ...(cle ? { [cle]: facteur } : {}) },
      edits: {},
      styles: [],
      finish: { verb: verbe, record },
    });
  }
  /** La souris ou le clavier arrive sur son bouton : ce qu'elle donnera se montre sur la prise, que `hote` couvre ; null, il en part. */
  function montrerLaFinition(record, verbe, hote) {
    enlever = void enlever?.();
    const sera = hote && etat.info ? finition(record, verbe) : null;
    // (Un modèle qui ne dit pas son facteur : rien de vrai à montrer.)
    if (!sera?.facteur) return;
    const adresse = verbe === 'interpolate' ? record.outputs?.[record.outputIndex ?? 0]?.originalUrl : null;
    enlever = poserLApercu(hote, { ...sera, adresse });
  }
  return { refusDeFinir, finirLaPrise, montrerLaFinition };
}
