/**
 * Un modèle tel que la page le montre, quelle que soit la façon de le réduire. Le reste du Lab ne connaît que ceci ; une façon de plus est
 * un fichier de plus à côté de `chat.mjs` et de `creation.mjs`, et une ligne ici.
 *
 *   { file, chat,
 *     couches,                      combien
 *     parties,                      [{ couche (à partir de 1), nom, nombre, octets, change, sert, rangee, groupe }]
 *     contextes,                    [{ tokens, permis, pourquoi, devine }] ; vide : il n'en a pas
 *                                   (`devine` : ce qu'y prend le devineur sur la carte, en octets)
 *     devineur,                     { nom, mis } : ce qui devine les mots suivants, et si sa place se garde ; null : il n'en a pas
 *     cartes,                       [{ go, mot }] : les tailles qu'il a, sa première carte, puis toutes ensemble ; vide : inconnues
 *     garde,                        ce que son analyse garde sur le disque pour ses prochaines versions, en octets
 *     depart,                       { taille, contexte } : ce qui se montre d'abord
 *     connues,                      les versions ordinaires, de la plus fidèle à la moins fidèle ; vide : rien à comparer
 *                                   (`porte`, `card` : ce que la carte en tient ; une grande table peut rester sur le disque)
 *     sortes,                       « au code », par sorte de texte
 *     tailles(contexte),            [{ go, tient, entier, octets, porte, table, hauteur, faite, juste, appris, apprend, ignore, inutile, vive, qualite, rang, vaut, nom, dit, secondes, manque }]
 *                                   (`table` : ce qui s'en lit sur le disque au fil des mots ; `appris` : de combien, de 0 à 1, la
 *                                   version faite s'est rapprochée de l'original en apprenant de lui ; `apprend` : elle peut le faire, pour
 *                                   la première fois ou encore ; `ignore` : pourquoi elle ne l'a pas fait ; `inutile` : elle n'y gagnerait
 *                                   presque rien)
 *     bits(place, partie), pese(place, partie), surLaCarte(place, partie), ecrites(travail) }
 */
import { unChat } from './chat.mjs';
import { uneCreation } from './creation.mjs';

const FACONS = { gguf: unChat, int8: uneCreation };

/** `lu` : la réponse de `POST /api/lab/preview`. `memoire` : celle de la première carte, en octets. Null : il ne se réduit pas. */
export const lire = (lu, memoire) => FACONS[lu.file.method]?.(lu, memoire) ?? null;
