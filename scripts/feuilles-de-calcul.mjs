/**
 * Le contrôle d'interface (check-ui.mjs) des feuilles de calcul, avec le vrai outil et le vrai serveur : la carte dans le fil, la feuille
 * ouverte alignée au pixel dans deux tailles de fenêtre, un nombre que l'on tire, tape ou rate, et ce qu'Axolithe change pendant ce temps.
 *
 * `outils` : ceux de check-ui.mjs (`js`, `run`, `until`, `send`, `wait`, `development`, `talkInPanel`).
 */
import { randomUUID } from 'node:crypto';
import { BUDGET, POUTRE } from './scenes/feuilles.mjs';

/** Les bords qui doivent tomber juste : ceux des noms, des contenus, des signes, de la légende. Rend ceux qui dépassent. */
const ALIGNES = `(() => {
  const mauvais = [], vus = {},
    meme = (sorte, qui, x) => { vus[sorte] ??= x; if (Math.abs(vus[sorte] - x) > 0.5) mauvais.push(sorte + ' : ' + qui + ' à ' + x.toFixed(1) + ' au lieu de ' + vus[sorte].toFixed(1)); },
    vu = element => element?.checkVisibility() && element.getBoundingClientRect().width > 0,
    texte = element => { const r = document.createRange(); r.selectNodeContents(element); return r.getBoundingClientRect(); },
    feuille = document.querySelector('.feuille');
  meme('nom', 'le titre', texte(feuille.querySelector('h2')).left);
  for (const rang of feuille.querySelectorAll('.rang, .feuille-pied')) {
    const qui = rang.dataset.cle ?? rang.className, nom = rang.querySelector(':scope > .rang-nom'), corps = rang.querySelector(':scope > :is(.rang-corps, .donnees, .pied-dit)'), signe = rang.querySelector(':scope > .rang-signe > .signe');
    if (vu(nom)) meme('nom', qui, texte(nom).left);
    if (vu(corps)) meme('contenu', qui, corps.getBoundingClientRect().left);
    if (vu(rang.querySelector('.rang-large'))) meme('contenu', qui + ' (jauge)', rang.querySelector('.rang-large').getBoundingClientRect().left);
    if (vu(signe)) meme('signe', qui, signe.getBoundingClientRect().right);
  }
  const doute = feuille.querySelector('.feuille-tete > .feuille-doute');
  if (vu(doute)) meme('signe', 'le doute du titre', doute.getBoundingClientRect().right);
  const { left, right, top, bottom } = feuille.getBoundingClientRect(), barre = document.getElementById('media-take-actions').getBoundingClientRect();
  if (left < 0 || right > innerWidth || top < 40 || bottom > barre.top) mauvais.push('la feuille sort de sa place');
  if (document.documentElement.scrollHeight > innerHeight || document.documentElement.scrollWidth > innerWidth) mauvais.push('la page défile');
  for (const cellule of feuille.querySelectorAll('.tableau :is(th, td)')) if (cellule.getClientRects().length > 1 || cellule.offsetHeight > 40) mauvais.push('deux lignes : ' + cellule.textContent);
  return mauvais;
})()`;

export async function feuillesDeCalcul({ js, run, until, send, wait, development, talkInPanel }) {
  const conversationId = randomUUID(),
    TITRE = POUTRE.demande,
    calculer = lignes => development('essai/feuille', { conversationId, messages: [{ role: 'user', content: TITRE }], appel: { lines: lignes } }),
    montree = (rang, { feuille, texte }) => {
      const id = 'call_feuille' + rang;
      return [
        {
          ...{ role: 'assistant', content: '' },
          tool_calls: [{ id, type: 'function', function: { name: 'worksheet', arguments: JSON.stringify({ lines: POUTRE.lignes }) } }],
          etapes: [{ genre: 'calcule', resume: feuille.titre, ms: 12, appel: id, feuille: { numero: feuille.numero, version: feuille.version } }],
        },
        { role: 'tool', tool_call_id: id, content: texte },
      ];
    },
    souris = (type, x, y) => send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1 }),
    milieu = selecteur => js(`(() => { const e = document.querySelector(${JSON.stringify(selecteur)}); e?.scrollIntoView({ block: 'nearest' }); const b = e?.getBoundingClientRect(); return b?.width ? { x: b.x + b.width / 2, y: b.y + b.height / 2 } : null; })()`),
    cliquer = async selecteur => {
      const ou = await milieu(selecteur);
      if (!ou) return false;
      for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await souris(type, ou.x, ou.y);
      return true;
    },
    ecrire = async texte => {
      await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'a', code: 'KeyA', modifiers: 2, windowsVirtualKeyCode: 65 });
      await send('Input.insertText', { text: texte });
    },
    fenetre = (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false }),
    q = '.donnee[data-nom="q"] input',
    dit = motif => js(`${motif}.test(document.querySelector('.feuille').innerText.replace(/[\\u00a0\\u202f]/g, ' '))`),
    taille = await js(`({ largeur: innerWidth, hauteur: innerHeight })`);

  const premiere = await calculer(POUTRE.lignes);
  await development('history/save', {
    id: conversationId,
    messages: [{ role: 'user', content: TITRE }, ...montree(1, premiere), { role: 'assistant', content: 'Oui, elle passe.' }],
    incomplete: false,
  });
  await run(
    'Feuille de calcul : sa carte dans le fil, sa légende sous le titre de la carte',
    async () => {
      await send('Page.reload');
      await wait(2000);
      await talkInPanel(TITRE);
      return until(() => js(`Boolean(document.querySelector('#messages .carte-dit'))`), 6000);
    },
    () =>
      js(`(() => { const carte = document.querySelector('#messages .carte-feuille'), titre = carte.querySelector('.carte-titre').getBoundingClientRect().left,
        nom = document.querySelector('#messages .feuilles > .bloc-nom'), r = document.createRange(); r.selectNodeContents(nom);
        const b = r.getBoundingClientRect(); return /11,5/.test(carte.textContent) && Math.abs(b.left - titre) <= 0.5 && b.top - carte.getBoundingClientRect().bottom < 10; })()`),
  );
  for (const [large, haut] of [
    [1280, 800],
    [900, 600],
  ])
    await run(
      `Feuille de calcul ouverte, ${large} × ${haut} : tout tombe sur la même grille`,
      async () => {
        await fenetre(large, haut);
        if (!(await js(`document.getElementById('original-dialog').open`))) await cliquer('#messages .carte-feuille .creation-image');
        return until(() => js(`Boolean(document.querySelector('.feuille:not([hidden]) .rang-etape .katex'))`), 8000);
      },
      async () => {
        const mauvais = await js(ALIGNES);
        if (mauvais.length) console.error('  ' + mauvais.join('\n  '));
        return mauvais.length === 0 && js(`document.body.dataset.chat !== 'open'`);
      },
      { within: 2000 },
    );
  await fenetre(1280, 800);
  await run(
    'Feuille de calcul : un nombre tiré à la souris refait tout, et devient votre version',
    async () => {
      const { x, y } = await milieu(q);
      await souris('mouseMoved', x, y);
      await souris('mousePressed', x, y);
      for (let pas = 1; pas <= 6; pas++) await souris('mouseMoved', x + pas * 4, y);
      await souris('mouseReleased', x + 24, y);
      return true;
    },
    // (Trois crans de 1 : 12, 13, 14, 15.)
    async () => (await dit(/67,5 kN·m/)) && (await js(`document.querySelector('${q}').value === '15' && document.querySelector('.feuille-version').textContent === 'v2' && document.querySelectorAll('.media-fil-take').length === 2`)),
    { within: 4000 },
  );
  await run(
    'Feuille de calcul : un nombre impossible se dit, plus aucun résultat, et rien ne bouge',
    async () => {
      const avant = await js(`document.querySelector('.rang-limite').getBoundingClientRect().top`);
      await cliquer('.donnee[data-nom="L"] input');
      await ecrire('-6');
      if (!(await until(() => js(`document.querySelector('.feuille').classList.contains('en-panne')`), 4000))) return false;
      return Math.abs((await js(`document.querySelector('.rang-limite').getBoundingClientRect().top`)) - avant) < 0.5;
    },
    async () =>
      (await dit(/Pas sous 0\./)) &&
      js(`getComputedStyle(document.querySelector('.rang-etape .rang-res')).visibility === 'hidden' && document.querySelector('.feuille-version').textContent === 'v2'`),
    { within: 3000 },
  );
  await run('Feuille de calcul : « Remettre 6 » la rétablit', () => cliquer('.donnee[data-nom="L"] .donnee-faux .bouton'), () => dit(/La poutre passe/), { within: 3000 });
  await run(
    'Feuille de calcul : ce qui a changé, puis le signe dit comment c’est vérifié',
    async () => (await cliquer('#media-bar-middle [data-action="comparer"]')) && cliquer('[data-cle="M"] .rang-signe'),
    async () => (await js(`[...document.querySelectorAll('.feuille .rang-avant')].filter(e => e.checkVisibility()).length >= 3`)) && dit(/Un second calcul, par un autre chemin, donne aussi/),
    { within: 4000 },
  );
  await run(
    'Feuille de calcul : ce qu’Axolithe y ajoute se voit, votre nombre reste',
    () => calculer('S [m] = L/2 | Milieu'),
    async () => (await dit(/Milieu/)) && js(`document.querySelector('${q}').value === '15' && document.querySelector('.feuille-version').textContent === 'v3'`),
    { within: 5000 },
  );
  await run(
    'Feuille de calcul : revenir à la première version en fait une autre',
    async () => {
      await cliquer('.media-fil-take:last-child');
      if (!(await until(() => js(`document.querySelector('.feuille-version').textContent === 'v1' && document.querySelector('${q}').readOnly`), 4000))) return false;
      return cliquer('#media-bar-middle [data-action="revenir"]');
    },
    () => js(`document.querySelector('.feuille-version').textContent === 'v4' && document.querySelector('${q}').value === '12' && !document.querySelector('${q}').readOnly`),
    { within: 4000 },
  );
  await run(
    'Feuille de calcul : à côté du petit chat, elle ne passe pas dessous',
    async () => (await cliquer('#agent-open')) && until(() => js(`document.body.dataset.chat === 'open'`), 3000),
    () => js(`document.querySelector('.feuille').getBoundingClientRect().right <= document.getElementById('chat-panel').getBoundingClientRect().left`),
    { within: 3000 },
  );
  await js(`document.getElementById('original-dialog').close(); true`);
  await calculer(BUDGET.lignes.replace('title: Budget du mois', 'title: Budget'));
  await fenetre(taille.largeur, taille.hauteur);
}
