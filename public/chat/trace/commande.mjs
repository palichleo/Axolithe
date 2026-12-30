/** Aller dans un dossier nommé en entier, avant ce qui se lance : `cd "D:\…\projet" &&`, `cd /home/… ;`. */
const ALLER = /^\s*cd\s+(?:\/d\s+)?(?:"(?:[a-z]:[\\/]|[\\/~])[^"\n]*"|'(?:[a-z]:[\\/]|[\\/~])[^'\n]*'|(?:[a-z]:[\\/]|[\\/~])[^\s;&|"']*)\s*(?:&&|;|\r?\n)\s*(?=\S)/i;

/**
 * Ce qu'une commande lance : « cd "D:\…\projet" && npm test » se lit « npm test ». Un modèle va souvent d'abord là où il est déjà.
 * Un dossier dit depuis le projet reste, il est court et dit où ; la commande entière est dans la bulle et dans le détail.
 */
export function commandeDite(commande) {
  let dite = commande;
  while (ALLER.test(dite)) dite = dite.replace(ALLER, '');
  return dite;
}
