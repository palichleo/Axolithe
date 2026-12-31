/**
 * Les téléchargements demandés dans la page « Création » : un à la fois, les autres « à la suite ». Demander, c'est lire la licence quand elle a des
 * conditions, puis relier le compte de l'éditeur quand il en veut un ; ensuite seulement il part, ou il attend son tour.
 *
 *   const file = fileDeTelechargements({ enCours, partir, compte });
 *   await file.demander({ id, nom, offer });   file.attend(id)   file.retirer(id)   file.suivant()
 *
 * `enCours()` : un téléchargement tourne ; `partir(id, accepte)` : le lance ; `compte(offre, nom)` : relier son compte Hugging Face. `lire` : ce qui
 * montre les licences (demandes.mjs).
 */
import { lireLesLicences } from './demandes.mjs';
import { restrictedOf } from '../../model-licenses.mjs';

export function fileDeTelechargements({ enCours, partir, compte, change = () => {}, lire = lireLesLicences }) {
  let attendent = [];
  // Les textes acceptés pour un téléchargement qui attend encore son tour : le serveur ne les connaît qu'à son départ.
  const acceptes = new Set(),
    texteDe = licence => [licence.name, licence.limits].join('\n');

  async function demander({ id, nom, offer }) {
    if (attendent.some(un => un.id === id)) return;
    const aLire = restrictedOf(offer.files).filter(licence => !acceptes.has(texteDe(licence)));
    if (
      aLire.length &&
      !(await lire(offer.files.filter(fichier => aLire.some(licence => licence.name === fichier.license?.name))))
    )
      return;
    for (const licence of aLire) acceptes.add(texteDe(licence));
    if (offer.needsToken) return void compte(offer, nom);
    const accepte = restrictedOf(offer.files).length > 0;
    if (!enCours()) return void (await partir(id, accepte));
    attendent.push({ id, accepte });
    change();
  }
  return {
    demander,
    attend: id => attendent.some(un => un.id === id),
    retirer(id) {
      attendent = attendent.filter(un => un.id !== id);
      change();
    },
    /** Celui qui tournait est fini, arrêté ou raté : le premier qui attend part. */
    async suivant() {
      if (enCours() || !attendent.length) return;
      const { id, accepte } = attendent.shift();
      await partir(id, accepte);
    },
  };
}
