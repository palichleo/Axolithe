/**
 * Ce que l'agent a essayé dans sa maquette, tel qu'il l'a lu (`axolithe_outils::apercu::actions`), dit en français : une ligne par
 * geste, « « Envoyer » cliqué : « Merci Ana » apparaît ». Une ligne qui n'a pas ces formes reste telle quelle.
 */
const cite = texte => `« ${texte} »`,
  liste = dite => dite.replace(/"([^"]*)"/g, (_, un) => cite(un)).replace(/ \(\+(\d+) more\)$/, ' et $1 de plus'),
  /** `"a", "b" (+3 more)`, un élément, sa ligne, et combien d'autres. */
  LISTE = String.raw`("[^"]*"(?:, "[^"]*")*(?: \(\+\d+ more\))?)`,
  T = '"([^"]*)"',
  E = '<([^>]*)>',
  L = String.raw`(?: \(line \d+\))?`,
  P = String.raw`(?: \(\+(\d+) more\))?`,
  encore = plus => (plus ? ` (et ${plus} de plus)` : ''),
  ETATS = { checked: 'coché', unchecked: 'décoché', enabled: 'actif', disabled: 'grisé', empty: 'vidé' },
  etat = dit => ETATS[dit] ?? cite(dit.slice(1, -1));

const FAITS = [
  [`script error: (.*?)${L}(?=; |, script error: |$)`, quoi => `erreur de script : ${quoi}`],
  [`it asks ${T} \\(answer with [^)]*\\)`, texte => `demande ${cite(texte)}`],
  [`an alert says ${T}`, texte => `message ${cite(texte)}`],
  [`${T}${L} is required`, texte => `${cite(texte)} est à remplir`],
  [`${T}${L} is not (?:valid|a valid \\S+?)(?=[,;]|$)`, texte => `${cite(texte)} n’est pas valide`],
  ['it leads to (.*?)(?=; |, it |$)', vers => `mène à ${vers}`],
  ['it plays a sound', () => 'un son'],
  ['it opens (.*?), which a mockup cannot show', quoi => `ouvre ${quoi}, impossible dans une maquette`],
  ['the field is now empty', () => 'champ vidé'],
  ['the field stays empty', () => 'champ resté vide'],
  [`the field says ${T}`, texte => `champ rempli, ${cite(texte)}`],
  ['the field is ready to type in', () => 'prêt à écrire'],
  ['it is now ("[^"]*"|checked|unchecked)', dit => etat(dit)],
  [`its list: ${LISTE}`, dite => `ses choix : ${liste(dite)}`],
  [`${T} is now ("[^"]*"|checked|unchecked|enabled|disabled|empty)${P}`, (texte, dit, plus) => `${cite(texte)} ${dit.startsWith('"') ? 'vaut ' : ''}${etat(dit)}${encore(plus)}`],
  [`${T} becomes ${T}${L}${P}`, (avant, apres, plus) => `${cite(avant)} devient ${cite(apres)}${encore(plus)}`],
  [`${T} appears${L}${P}`, (texte, plus) => `${cite(texte)} apparaît${encore(plus)}`],
  [`${T} goes away${P}`, (texte, plus) => `${cite(texte)} disparaît${encore(plus)}`],
  [`${T} shows for a moment, then goes${L}`, texte => `${cite(texte)} apparaît un instant`],
  [`the order changes: ${LISTE}`, dite => `l’ordre change : ${liste(dite)}`],
  [`${E}${L} is redrawn${P}`, quoi => `le dessin ${quoi} change`],
  [`${E} appears${L}${P}`, (quoi, plus) => `${quoi} apparaît${encore(plus)}`],
  [`${E} goes away${P}`, (quoi, plus) => `${quoi} disparaît${encore(plus)}`],
  [`${E}${L} looks different for a moment`, quoi => `${quoi} change un instant`],
  [`${E}${L} looks different(?: \\(class "[^"]*"\\))?${P}`, (quoi, plus) => `${quoi} change d’aspect${encore(plus)}`],
  ['the page scrolls', () => 'la page défile'],
  [`${E}${L} is animated`, quoi => `${quoi} s’anime`],
  [`${E}${L} covers it, so nobody can click it`, quoi => `couvert par ${quoi}`],
  [`${T}${L} is hidden: do first what shows it`, texte => `${cite(texte)} est caché`],
  [`no ${T} there(?:\\. It has: ${LISTE})?`, texte => `${cite(texte)} introuvable`],
  ['say in which field: type TEXT in X', () => 'champ non précisé'],
  [`nothing visible changed, only the code of ${E}${L}`, () => 'rien n’a changé à l’écran'],
  ['nothing changed: the form was sent, but no script answers it', () => 'rien n’a changé, le formulaire part sans réponse'],
  ['nothing changed: it is disabled', () => 'rien n’a changé, il est grisé'],
  ['nothing changed: it is read-only', () => 'rien n’a changé, il ne s’écrit pas'],
  ['nothing changed \\(a CSS :hover cannot be tried\\)', () => 'rien n’a changé'],
  ['nothing seen to change, but the page is too big to see all of it', () => 'rien vu changer, la page est trop grande'],
  ['nothing changed', () => 'rien n’a changé'],
  ['not understood\\. Write .*', () => 'geste pas compris'],
  ['its script never ends .*', () => 'son script tourne sans fin'],
  ['it tries to open another page .*', () => 'elle a voulu ouvrir une autre page'],
  ['the page starts again from scratch .*', () => 'la page repart de zéro'],
  ['it took too long, so the page was closed', () => 'trop long, essai arrêté'],
  ['the page did not (?:answer|say what changed)', () => 'pas de réponse'],
  ['and more', () => 'et d’autres changements'],
].map(([forme, dire]) => [new RegExp(forme, 'y'), dire]);
/** Entre deux faits, et ce qui les annonce. */
const LIENS = [
  [/not sent, /y, () => 'pas envoyé, '],
  [/cannot be told, <([^>]*)>(?: \(line \d+\))? moves by itself; elsewhere, /y, quoi => `impossible à dire, ${quoi} bouge tout seul ; ailleurs, `],
  [/ right away\. Later, probably by itself: /y, () => ' tout de suite. Plus tard, sans doute de lui-même : '],
  [/; /y, () => ' ; '],
  [/, /y, () => ', '],
];

/** Une suite de faits en français ; rien quand l'un d'eux est inconnu. */
function faitsDits(texte) {
  let ici = 0,
    dit = '';
  const lire = formes => {
    for (const [forme, dire] of formes) {
      forme.lastIndex = ici;
      const lu = forme.exec(texte);
      if (!lu) continue;
      ici = forme.lastIndex;
      dit += dire(...lu.slice(1));
      return true;
    }
    return false;
  };
  lire(LIENS);
  while (lire(FAITS)) {
    if (ici === texte.length) return dit;
    if (!lire(LIENS)) return null;
  }
  return null;
}

const TOUCHES = { escape: 'Échap', esc: 'Échap', enter: 'Entrée', return: 'Entrée', space: 'Espace', arrowup: '↑', arrowdown: '↓', arrowleft: '←', arrowright: '→' },
  nu = texte => cite(texte.trim().replace(/^(['"«“`])\s*(.*?)\s*(['"»”`])$/, '$2').replace(/(.)[\s:]+$/, '$1'));
/** Un geste, comme l'agent l'a écrit. */
const GESTES = [
  [/^(?:click|tap) (?:on )?(.*)$/i, quoi => `${nu(quoi)} cliqué`],
  [/^(?:double-?click|dblclick) (?:on )?(.*)$/i, quoi => `${nu(quoi)} cliqué deux fois`],
  [/^hover (?:over )?(.*)$/i, quoi => `souris sur ${nu(quoi)}`],
  [/^check (.*)$/i, quoi => `${nu(quoi)} coché`],
  [/^uncheck (.*)$/i, quoi => `${nu(quoi)} décoché`],
  [/^(?:type|enter|write|fill) (.*) (?:in|into) (.*)$/i, (texte, ou) => `${nu(texte)} écrit dans ${nu(ou)}`],
  [/^(?:choose|select|pick) (.*) (?:in|into) (.*)$/i, (texte, ou) => `${nu(texte)} choisi dans ${nu(ou)}`],
  [/^(?:type|enter|write) (.*)$/i, texte => `${nu(texte)} écrit`],
  [/^(?:choose|select|pick) (.*)$/i, texte => `${nu(texte)} choisi`],
  [/^press (\S+)(?: in (.*))?$/i, (touche, ou) => `touche ${TOUCHES[touche.toLowerCase()] ?? touche}${ou ? ` dans ${nu(ou)}` : ''}`],
  [/^wait\b\D*([\d.]+).*$/i, duree => `${duree.replace('.', ',')} s plus tard`],
];
function gesteDit(ecrit) {
  const [, geste, combien] = /^(.*?)(?: \(first of (\d+)\))?$/.exec(ecrit),
    premier = combien ? ` (le premier de ${combien})` : '';
  for (const [forme, dire] of GESTES) {
    const lu = forme.exec(geste);
    if (lu) return dire(...lu.slice(1)) + premier;
  }
  return geste + premier;
}

/** `2. click Envoyer: "Merci Ana" appears (line 42)`, en français ; rien : ce n'est pas un geste, ou il a une forme inconnue. */
export function essaiDit(ligne) {
  const essai = /^\d+\. (.*)$/.exec(ligne)?.[1];
  if (!essai) return null;
  // (Un nom de champ peut contenir deux-points : le premier après lequel tout se lit.)
  for (let place = essai.indexOf(': '); place > 0; place = essai.indexOf(': ', place + 1)) {
    const faits = faitsDits(essai.slice(place + 2));
    if (faits) return `${gesteDit(essai.slice(0, place))} : ${faits}`;
  }
  return null;
}
