/**
 * Les fiches des modèles de création (runner/families), telles que le serveur les donne à l'ouverture (`families` de
 * /api/bootstrap) : ce que la page décide pour un modèle s'y lit, jamais d'après son nom. Un modèle sans fiche ici (une
 * prise d'un modèle retiré) a une fiche vide.
 */
let lues = [];

/** Les fiches lues à l'ouverture, rangées dans l'ordre des modèles (`model.order`, puis leur nom). */
export function poserLesFiches(liste) {
  lues = [...(liste ?? [])].sort(
    (a, b) => (a.model?.order ?? Number.MAX_VALUE) - (b.model?.order ?? Number.MAX_VALUE) || String(a.model?.name).localeCompare(String(b.model?.name)),
  );
}

/** La fiche d'une famille. */
export const fiche = famille => lues.find(item => item.family === famille) ?? {};

/** Les fiches qui répondent à `quoi`, dans leur ordre. */
export const fiches = quoi => lues.filter(quoi);

/** Leurs noms, chacun une fois. */
export const nomsDesModeles = quoi => [...new Set(fiches(quoi).map(item => item.model.name))];

/** « A », « A ou B », « A, B ou C » ; '' sans aucun. */
export const orList = names => (names.length > 1 ? names.slice(0, -1).join(', ') + ' ou ' + names.at(-1) : (names[0] ?? ''));
