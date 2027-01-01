/**
 * Le contrôle des gestes du Studio (lot 388), par de vraies mains dans la page : le petit menu d'un plan, ce qu'on lâche sur la
 * bobine, le petit chat, les gestes d'une prise ouverte en grand, ce qu'annonce « Upscale », le choix d'un son. Appelé
 * par check-ui.mjs, qui donne la page, ses aides et les outils du Studio.
 */
import { randomUUID } from 'node:crypto';
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

const PHOTO = [640, 366];

export async function studioGestes({ js, run, until, send, wait, click, socket, app, data, putTake, takeIn, newMontage, noter, miseEnPage }) {
  const TAILLES = [[1280, 720], [1920, 1080]];
  const fenetre = (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  const souris = (type, x, y, plus = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...plus });
  const cliquer = async (x, y) => {
    await souris('mouseMoved', x, y, { button: 'none' });
    await souris('mousePressed', x, y);
    await souris('mouseReleased', x, y);
  };
  /** Le milieu et la boîte d'un élément montré ; null sans lui. */
  const boite = selecteur =>
    js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(selecteur)})].find(e => e.getClientRects().length);
      if (!e) return null; const b = e.getBoundingClientRect();
      return { x: b.x + b.width / 2, y: b.y + b.height / 2, gauche: b.x, droite: b.right, haut: b.y, bas: b.bottom }; })()`);
  /** La même, une fois qu'elle ne bouge plus : la bobine s'ouvre en glissant, et l'on lâcherait à côté de la piste visée. */
  const immobile = async selecteur => {
    let ici = null,
      pareilles = 0;
    await until(async () => {
      const avant = JSON.stringify(ici);
      ici = await boite(selecteur);
      pareilles = ici && JSON.stringify(ici) === avant ? pareilles + 1 : 0;
      return pareilles >= 5;
    }, 3000);
    return ici;
  };
  const appuyer = async selecteur => {
    const ou = await boite(selecteur);
    if (!ou) return false;
    await cliquer(ou.x, ou.y);
    return true;
  };
  const rien = faits => {
    for (const fait of faits) noter(fait);
    return faits.length === 0;
  };
  const avis = () => js(`document.getElementById('notice').hidden ? '' : document.getElementById('notice-text').textContent`);
  const taire = () => js(`document.getElementById('notice').hidden || document.getElementById('notice-close').click()`);

  // ---------- les prises : dans une conversation que la page ne montre pas
  const dessine = await js(`(() => { const toile = Object.assign(document.createElement('canvas'), { width: ${PHOTO[0]}, height: ${PHOTO[1]} }),
      pinceau = toile.getContext('2d'); pinceau.fillStyle = '#2c4a5e'; pinceau.fillRect(0, 0, ${PHOTO[0]}, ${PHOTO[1]});
    pinceau.fillStyle = '#e9d8a6'; pinceau.fillRect(120, 90, 200, 120); return toile.toDataURL('image/png').split(',')[1]; })()`);
  // (Une seconde de couleur enregistrée par la page : un WebM sans durée écrite, comme ceux des navigateurs.)
  const enregistree = await js(`(async () => {
    if (typeof MediaRecorder !== 'function' || !MediaRecorder.isTypeSupported('video/webm')) return null;
    const toile = Object.assign(document.createElement('canvas'), { width: 320, height: 180 }), pinceau = toile.getContext('2d'),
      enregistreur = new MediaRecorder(toile.captureStream(12), { mimeType: 'video/webm' }), morceaux = [];
    enregistreur.ondataavailable = e => morceaux.push(e.data);
    const fini = new Promise(suite => (enregistreur.onstop = suite));
    enregistreur.start();
    for (let k = 0; k < 14; k++) { pinceau.fillStyle = k % 2 ? '#553322' : '#225533'; pinceau.fillRect(0, 0, 320, 180); await new Promise(r => setTimeout(r, 80)); }
    enregistreur.stop(); await fini;
    const octets = new Uint8Array(await new Blob(morceaux).arrayBuffer());
    return btoa(Array.from(octets, o => String.fromCharCode(o)).join(''));
  })()`);
  const dossier = join(data, 'gestes');
  await mkdir(dossier, { recursive: true });
  await mkdir(join(data, 'output', 'image'), { recursive: true });
  const fichiers = {
    image: join(dossier, 'port.png'),
    video: enregistree ? join(dossier, 'vague.webm') : null,
    texte: join(dossier, 'notes.txt'),
  };
  await writeFile(fichiers.image, Buffer.from(dessine, 'base64'));
  if (fichiers.video) await writeFile(fichiers.video, Buffer.from(enregistree, 'base64'));
  await writeFile(fichiers.texte, 'pas une image');
  await writeFile(join(data, 'output', 'image', 'gestes.png'), Buffer.from(dessine, 'base64'));
  const ailleurs = randomUUID(),
    prises = [1, 2].map(n => ({ id: randomUUID(), numero: 970 + n }));
  for (const [n, prise] of prises.entries())
    await putTake({
      id: prise.id,
      conversationId: ailleurs,
      provider: 'native',
      workflowId: 'verification',
      workflowName: 'Vérification',
      prompt: 'Gestes du Studio',
      parameters: { seed: 5, width: PHOTO[0], height: PHOTO[1] },
      createdAt: new Date(Date.now() + 10800000 + n * 1000).toISOString(),
      outputs: [{ source: { filename: 'gestes.png', subfolder: 'image', type: 'output' }, take: prise.numero, width: PHOTO[0], height: PHOTO[1] }],
    });
  await takeIn();
  const { token } = await (await fetch(app.url + '/api/bootstrap?brief=1')).json(),
    appeler = async (route, corps) => {
      const reponse = await fetch(app.url + '/api/' + route, {
        method: 'POST',
        headers: { Authorization: 'Bearer ' + token, 'Content-Type': 'application/json' },
        body: JSON.stringify(corps),
      });
      if (!reponse.ok) throw new Error(`${route} : ${reponse.status} ${await reponse.text()}`);
      return reponse.json();
    };
  const nomDuProjet = await js(`document.getElementById('thread-project-name')?.textContent.trim() ?? ''`),
    projets = await (await fetch(app.url + '/api/projects', { headers: { Authorization: 'Bearer ' + token } })).json(),
    projet = (projets.projects ?? []).find(un => un.name === nomDuProjet)?.id;
  await appeler('history/save', { id: ailleurs, ...(projet ? { projectId: projet } : {}), messages: [{ role: 'user', content: 'Gestes du Studio, ailleurs' }] });
  const plan = n => `${String(n).padStart(8, '0')}-0000-4000-8000-000000000388`,
    bobine = await appeler('montages/save', {
      montage: {
        ...newMontage({ name: 'Gestes du Studio', format: '16:9' }),
        plans: prises.map((prise, n) => ({ id: plan(n + 1), source: { conversationId: ailleurs, runId: prise.id, output: 0 }, kind: 'image', to: 3 })),
      },
    });
  const tuile = numero =>
    `[...document.querySelectorAll('#bobine-view .montage-take .library-pick')].find(e => (e.getAttribute('aria-label') || '').startsWith('Prise ${numero},'))`;
  const ouvrirLeStudio = async () => {
    await send('Page.reload');
    await wait(2000);
    await until(async () => {
      if (await js(`document.body.dataset.view === 'studio'`)) return true;
      await click('#studio-open');
      await wait(400);
      return false;
    }, 10000);
    await click('#tab-new');
    await until(() => js(`document.body.dataset.view === 'studio'`), 3000);
    await click('#studio-open');
    await click('#studio-kinds .kind-tab[data-mode="image"]');
    return until(() => js(`Boolean(${tuile(971)}) && Boolean(document.querySelector('#studio-view .studio-go'))`), 8000);
  };
  const plier = oui =>
    js(`(() => { const page = document.getElementById('atelier');
      if ((page.dataset.bobine === 'pliee') !== ${oui}) page.querySelector('.bord-haut').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
      return page.dataset.bobine; })()`);
  const bobineEst = () => js(`document.getElementById('atelier').dataset.bobine`);
  const poses = () => js(`document.querySelectorAll('#bobine-view .montage-track[data-track="plans"] .montage-piece').length`);

  miseEnPage(true);
  await send('Fetch.enable', {
    patterns: [
      { urlPattern: '*/api/studio', requestStage: 'Request' },
      { urlPattern: '*/api/tools/actions', requestStage: 'Request' },
    ],
  });
  await fenetre(...TAILLES[0]);
  await run('Studio (gestes) : une conversation neuve, deux prises d’une autre, une bobine de deux plans', ouvrirLeStudio,
    () => js(`Boolean(${tuile(972)})`), { within: 10000 });

  // ---------- 1 et 2 : le petit menu d'un plan, entier, sans bulle dessus
  for (const [width, height] of TAILLES)
    await run(
      `Studio (gestes) : le menu d’un plan entier dans la fenêtre, sa bulle tue, au zoom et défilé (${width} × ${height})`,
      async () => {
        await fenetre(width, height);
        await wait(300);
        await plier(false);
        await wait(500);
      },
      async () => {
        const faits = [];
        const voir = async quand => {
          const vu = await js(`(() => {
            const menu = document.querySelector('#bobine-view .montage-pop');
            if (!menu) return ['pas de menu'];
            const faits = [], m = menu.getBoundingClientRect(), bulle = document.getElementById('help-bubble');
            if (m.left < 0 || m.right > innerWidth || m.top < 0 || m.bottom > innerHeight) faits.push('hors de la fenêtre : ' + [m.left, m.top, m.right, m.bottom].map(Math.round));
            for (const part of menu.children) {
              const b = part.getBoundingClientRect();
              for (const [x, y] of [[b.left + 2, b.top + 2], [b.right - 3, b.bottom - 3]])
                if (!menu.contains(document.elementFromPoint(x, y))) { faits.push('coupé ou couvert à ' + [x, y].map(Math.round)); break; }
            }
            if (!bulle.hidden) faits.push('une bulle : ' + bulle.textContent);
            if (!/^Prise 97[12] · 03\\.00 s$/.test(menu.querySelector('.montage-pop-name')?.textContent ?? '')) faits.push('le menu ne dit pas la prise et sa durée');
            return faits;
          })()`);
          faits.push(...vu.map(fait => quand + ' : ' + fait));
        };
        const premier = `#bobine-view .montage-piece[data-id="${plan(1)}"]`;
        await appuyer(premier);
        // (La souris reste sur le plan : sa bulle, elle, viendrait en 150 ms.)
        await wait(600);
        await voir('choisi');
        for (let k = 0; k < 5; k++) await click('#bobine-view .bobine-zoom-button[aria-label^="Voir de plus près"]');
        await wait(400);
        await voir('de près');
        await js(`document.querySelector('#bobine-view .bobine-reel').scrollLeft = 1e6`);
        await wait(400);
        await voir('défilé au bout');
        const range = await boite('#bobine-view .bobine-zoom-range');
        await cliquer(range.gauche + 2, range.y);
        await appuyer(premier);
        return rien(faits);
      },
    );

  // ---------- 3 : lâcher sur la bobine
  const porter = chemin => ({ items: [], files: [chemin], dragOperationsMask: 1 });
  const glisser = async (donnees, etapes) => {
    for (const [type, x, y] of etapes) await send('Input.dispatchDragEvent', { type, x, y, data: donnees });
  };
  await run(
    'Studio (gestes) : la bobine repliée s’ouvre sous un fichier porté, se replie s’il repart, prend ce qu’on y lâche (1280 × 720)',
    async () => {
      await fenetre(...TAILLES[0]);
      await plier(true);
      await wait(400);
      await taire();
    },
    async () => {
      const faits = [], barre = await immobile('#bobine-view .bobine-barre'), bas = [barre.gauche + 260, barre.y];
      await glisser(porter(fichiers.image), [['dragEnter', ...bas], ['dragOver', bas[0] + 2, bas[1]]]);
      if ((await bobineEst()) !== 'ouverte') faits.push('repliée, elle ne s’ouvre pas sous le fichier');
      await glisser(porter(fichiers.image), [['dragOver', 640, 200], ['dragOver', 642, 200]]);
      if ((await bobineEst()) !== 'pliee') faits.push('elle reste ouverte une fois le fichier reparti');
      await send('Input.dispatchDragEvent', { type: 'dragCancel', x: 642, y: 200, data: porter(fichiers.image) });
      const avant = await poses();
      await glisser(porter(fichiers.image), [['dragEnter', ...bas], ['dragOver', bas[0] + 2, bas[1]], ['drop', bas[0] + 2, bas[1]]]);
      if (!(await until(async () => (await poses()) === avant + 1, 8000))) faits.push('une image lâchée n’est pas posée : ' + (await avis()));
      if ((await bobineEst()) !== 'ouverte') faits.push('posée, la bobine se replie');
      await taire();
      // (Pas tout au bout : la boule d'Axolithe s'y tient.)
      const piste = await immobile('#bobine-view .montage-track[data-track="plans"] .montage-lane');
      if (!piste) return rien(faits);
      const x = piste.gauche + (piste.droite - piste.gauche) * 0.6;
      const lacher = chemin => glisser(porter(chemin), [['dragEnter', x, piste.y], ['dragOver', x - 2, piste.y], ['drop', x - 2, piste.y]]);
      if (fichiers.video) {
        await lacher(fichiers.video);
        if (!(await until(async () => (await poses()) === avant + 2, 15000))) {
          const dit = await avis();
          // (Sans FFmpeg sur cette machine, la raison est dite : c'est aussi ce qu'on attend.)
          if (!/FFmpeg/i.test(dit)) faits.push('une vidéo lâchée n’est pas posée : ' + dit);
          else console.log('Vidéo lâchée non essayée : ' + dit);
        }
        await taire();
      }
      const posees = await poses();
      await lacher(fichiers.texte);
      await wait(300);
      if (!/« notes\.txt » n’est pas posé : la bobine prend une image/.test(await avis()) || (await poses()) !== posees)
        faits.push('un fichier d’un autre genre : « ' + (await avis()) + ' »');
      await taire();
      return rien(faits);
    },
    // (La vidéo refusée faute de FFmpeg répond par une erreur.)
    { allowed: /\/api\/distribution\/import$/ },
  );
  await run(
    'Studio (gestes) : une prise des Prises, portée à la main sur la bobine repliée, s’y pose',
    async () => {
      await plier(true);
      await wait(400);
    },
    async () => {
      const faits = [], avant = await poses();
      const source = await js(`(() => { const e = ${tuile(971)}; e.scrollIntoView({ block: 'nearest' }); const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`);
      let porte = null;
      const ecouter = event => {
        const message = JSON.parse(event.data);
        if (message.method === 'Input.dragIntercepted') porte = message.params.data;
      };
      socket.addEventListener('message', ecouter);
      try {
        await send('Input.setInterceptDrags', { enabled: true });
        await souris('mouseMoved', source.x, source.y, { button: 'none' });
        await souris('mousePressed', source.x, source.y, { buttons: 1 });
        for (let k = 1; k <= 6; k++) await souris('mouseMoved', source.x - k * 6, source.y + k * 6, { buttons: 1 });
        await until(async () => Boolean(porte), 3000);
        if (!porte) return rien(['la prise ne se porte pas']);
        const barre = await immobile('#bobine-view .bobine-barre'), x = barre.gauche + 260, y = barre.y;
        await glisser(porte, [['dragEnter', x, y], ['dragOver', x + 2, y]]);
        if ((await bobineEst()) !== 'ouverte') faits.push('repliée, elle ne s’ouvre pas sous la prise');
        await glisser(porte, [['dragOver', x + 4, y], ['drop', x + 4, y]]);
        await souris('mouseReleased', x + 4, y);
      } finally {
        await send('Input.setInterceptDrags', { enabled: false });
        socket.removeEventListener('message', ecouter);
      }
      if (!(await until(async () => (await poses()) === avant + 1, 5000))) faits.push('la prise n’est pas posée : ' + (await avis()));
      return rien(faits);
    },
  );

  // ---------- 4 : le petit chat, le dossier et le nom du modèle
  await run(
    'Studio (gestes) : dans le petit chat, le dossier à 8 px du nom du modèle, qui se coupe avant celui du dossier',
    async () => {
      await fenetre(...TAILLES[0]);
      await appuyer('#agent-open');
      return until(() => js(`document.body.dataset.chat === 'open' && Boolean(document.getElementById('model-choice').getClientRects().length)`), 3000);
    },
    async () => {
      const faits = await js(`(() => {
        const by = id => document.getElementById(id), dossier = by('workspace-choice'), texte = by('workspace-choice-text'),
          modele = by('model-choice-text'), avant = [dossier.hidden, dossier.className, texte.textContent, modele.textContent], faits = [];
        const lu = () => ({ ecart: modele.getBoundingClientRect().left - (dossier.classList.contains('is-none') ? dossier.querySelector('svg') : texte).getBoundingClientRect().right,
          dossier: texte.scrollWidth > texte.clientWidth + 1, modele: modele.scrollWidth > modele.clientWidth + 1 });
        dossier.hidden = false;
        modele.textContent = 'Un-modele-au-nom-vraiment-tres-long-35B';
        dossier.classList.add('is-none');
        let vu = lu();
        if (vu.ecart < 8) faits.push('sans dossier : ' + Math.round(vu.ecart) + ' px avant le nom du modèle');
        dossier.classList.remove('is-none');
        texte.textContent = 'Affiches';
        vu = lu();
        if (vu.ecart < 8) faits.push('avec un dossier : ' + Math.round(vu.ecart) + ' px');
        if (!vu.modele || vu.dossier) faits.push('le nom du modèle ne se coupe pas le premier : ' + JSON.stringify(vu));
        texte.textContent = 'Un-dossier-au-nom-vraiment-tres-long-2026';
        vu = lu();
        if (vu.ecart < 8 || !vu.modele || !vu.dossier) faits.push('deux noms longs : ' + JSON.stringify(vu));
        [dossier.hidden, dossier.className, texte.textContent, modele.textContent] = avant;
        return faits;
      })()`);
      await appuyer('#agent-open');
      await until(() => js(`document.body.dataset.chat !== 'open'`), 3000);
      return rien(faits);
    },
  );

  // ---------- 5 et 6 : « Upscale » d'une prise ouverte en grand montre ce qu'il donnera, puis part aussitôt, sans quitter le Studio
  const grande = `document.querySelector('#media-rail .take-card.is-here')`;
  await run(
    'Studio (gestes) : la souris sur « Upscale », la prise ouverte en grand montre dans son coin ce qu’il donnera',
    async () => {
      await taire();
      // (La demande ne part pas au serveur : aucune création ici.)
      // (Le temps prévu du panneau se demande au même endroit : il n'est pas une création.)
      await js(`(() => { const vrai = window.fetch; window.envois = [];
        window.fetch = (ou, quoi) => String(ou?.url ?? ou).endsWith('/api/tools/action') && !JSON.parse(quoi.body).estimate
          ? new Promise((_, rate) => window.envois.push({ corps: JSON.parse(quoi.body), rate: () => rate(new TypeError('essai')) })) : vrai(ou, quoi);
        window.rendreFetch = () => (window.fetch = vrai); })()`);
      const ou = await js(`(() => { const e = ${tuile(972)}; e.scrollIntoView({ block: 'nearest' }); const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`);
      await cliquer(ou.x, ou.y);
      const bouton = `[...document.querySelectorAll('#media-take-actions button')].find(b => b.textContent.trim() === 'Upscale' && b.getAttribute('aria-disabled') !== 'true')`;
      if (!(await until(() => js(`document.getElementById('original-dialog').open && Boolean(${bouton})`), 8000))) return false;
      await js(`${bouton}.setAttribute('data-geste', 'upscale'); window.avantUpscale = [document.querySelector('#window-bar .onglet.ouvert')?.textContent.trim(), document.querySelector('#studio-view .studio-write').innerText];`);
      await immobile('[data-geste="upscale"]');
      const la = await boite('[data-geste="upscale"]');
      await souris('mouseMoved', la.x, la.y, { button: 'none' });
      return until(() => js(`Boolean(${grande}?.querySelector('.finir-carte.est-la'))`), 3000);
    },
    async () => {
      await wait(600);
      return rien(
        await js(`(() => {
          const faits = [], la = ${grande}, carte = la.querySelector('.finir-carte').getBoundingClientRect(),
            image = [...la.querySelectorAll('img')].find(e => e.getClientRects().length).getBoundingClientRect(),
            mots = [...la.querySelectorAll('.finir-carte figcaption')].map(mot => mot.textContent).join(' → ');
          if (mots !== '640 × 366 → 1280 × 732') faits.push('avant « Upscale » : « ' + mots + ' »');
          if (carte.left < image.left + 4 || carte.bottom > image.bottom - 4 || carte.top < image.top || carte.right > image.left + image.width / 2)
            faits.push('hors du coin de la prise : ' + [carte.left, carte.top, carte.right, carte.bottom].map(Math.round) + ' dans ' + [image.left, image.top, image.right, image.bottom].map(Math.round));
          return faits;
        })()`),
      );
    },
  );
  await run(
    'Studio (gestes) : « Upscale » d’une prise d’une autre conversation part d’un clic, d’ici : elle est à l’écran, voilée, et le panneau n’a pas changé',
    () => appuyer('[data-geste="upscale"]'),
    async () => {
      if (!(await until(() => js(`window.envois.length > 0`), 5000))) return rien(['rien n’est demandé']);
      await wait(300);
      return rien(
        await js(`(() => {
          const faits = [], [onglet, panneau] = window.avantUpscale, view = document.getElementById('studio-view'), { name, arguments: dit } = window.envois[0].corps;
          if (window.envois.length !== 1 || name !== 'upscale' || dit.scale !== 2) faits.push('demandé : ' + JSON.stringify(window.envois.map(un => un.corps)));
          if (document.getElementById('original-dialog').open) faits.push('la prise reste ouverte en grand');
          if (document.querySelector('#window-bar .onglet.ouvert')?.textContent.trim() !== onglet) faits.push('la conversation a changé');
          if (document.body.dataset.view !== 'studio') faits.push('le Studio quitté');
          if (!view.querySelector('.studio-frame.is-finishing .studio-frame-result')) faits.push('la prise n’est pas à l’écran, voilée');
          if (!view.querySelector('#studio-prompt') || view.querySelector('.studio-write').innerText.split('\\n')[0] !== panneau.split('\\n')[0]) faits.push('le panneau a changé : ' + JSON.stringify([panneau, view.querySelector('.studio-write').innerText]));
          return faits;
        })()`),
      );
    },
  );
  await run(
    'Studio (gestes) : « Upscale » refusé : la raison se dit, le panneau est celui d’avant',
    () => js(`(() => { window.envois[0].rate(); window.rendreFetch(); return true; })()`),
    async () => {
      if (!(await until(() => js(`!document.querySelector('#studio-view .is-finishing')`), 5000))) return rien(['la prise reste voilée']);
      return rien(
        await js(`(() => {
          const dit = document.querySelector('#studio-view .studio-write').innerText;
          return document.querySelector('#studio-view .studio-error') && dit.startsWith(window.avantUpscale[1].split('\\n')[0]) ? [] : ['après le refus : ' + JSON.stringify([window.avantUpscale[1], dit])];
        })()`),
      );
    },
  );

  // ---------- 8 : un son se choisit une fois
  await run(
    'Studio (gestes) : « Son » se choisit une fois, le nom du modèle en haut seulement s’il offre un autre choix',
    () => click('#studio-kinds .kind-tab[data-mode="audio"]'),
    async () =>
      rien(
        await js(`(() => {
          const faits = [], sortes = document.querySelectorAll('#studio-view .modele-sorte').length,
            listes = [...document.querySelector('#studio-view .studio-model-pick')?.options ?? []],
            haut = document.querySelector('#studio-view .studio-create-line .modele-bouton');
          if (sortes !== 2) faits.push(sortes + ' touches de sorte');
          if (haut || listes.length) faits.push('le modèle se choisit deux fois : « ' + haut?.textContent + ' » en haut');
          return faits;
        })()`),
      ),
    { within: 3000 },
  );

  // Comme avant : la bobine retirée, la page relue, la taille des étapes d'après.
  await appeler('montages/remove', { id: bobine.id });
  await click('#studio-kinds .kind-tab[data-mode="image"]');
  await send('Fetch.disable');
  miseEnPage(false);
  await fenetre(1440, 900);
}
