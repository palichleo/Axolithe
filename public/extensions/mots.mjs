/** Les mots des extensions et des skills dans les Paramètres ; rien ici ne touche la page. */
import { compte } from '../chat/demandes/mots.mjs';

/** Où en est une extension : ce qu'il reste à faire, ce qui ne va pas, ou ce qu'elle sait faire. */
export function etatDit(extension) {
  if (!extension.acceptee) return 'Lisez ce qu’elle lance, puis autorisez-la.';
  if (!extension.allumee) return 'Éteinte';
  if (extension.erreur) return extension.erreur;
  return extension.outils.length ? compte(extension.outils.length, 'outil') : 'Aucun outil';
}

/** Les noms de ses clés, jamais leurs valeurs ; '' : elle n'en a pas. */
export function clesDites({ variables, entetes, requete }) {
  const noms = [...(variables ?? []), ...(entetes ?? []), ...(requete ? ['la fin de l’adresse'] : [])];
  return noms.length ? `Au coffre, valeurs cachées : ${noms.join(', ')}` : '';
}

const allumees = extensions => extensions.filter(extension => extension.acceptee && extension.allumee).length;
/** Le compte de leur ligne : « 2 », « 2 · 1 éteinte », « 1 à autoriser », « Aucune ». */
export function extensionsDites(extensions) {
  const servent = allumees(extensions),
    aLire = extensions.filter(extension => !extension.acceptee).length,
    eteintes = extensions.length - servent - aLire;
  const dits = [servent && String(servent), aLire && `${aLire} à autoriser`, eteintes && compte(eteintes, 'éteinte')];
  return dits.filter(Boolean).join(' · ') || 'Aucune';
}

/** Celui des skills, avec ceux qui ne se lisent pas. */
export function skillsDits({ skills, illisibles }) {
  const servent = skills.filter(skill => skill.allume).length,
    dits = [servent && String(servent), illisibles.length && compte(illisibles.length, 'illisible')];
  return dits.filter(Boolean).join(' · ') || 'Aucun';
}
/** Pourquoi ceux-là ne se lisent pas, dans la bulle du compte. */
export const illisiblesDits = ({ illisibles }) => illisibles.map(({ nom, dit }) => `${nom} : ${dit}`).join('\n');
