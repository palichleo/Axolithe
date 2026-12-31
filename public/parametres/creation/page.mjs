/**
 * Paramètres › Création : la page des modèles. Quatre vues, chacune dans son module : la liste des familles, une famille, « Qui fait
 * quoi », les réglages de départ d'un modèle (et ses versions) ; plus « Modèles en ligne ». Ici : ce que le serveur a dit, où l'on en
 * est, et ce que chaque geste fait. La page se pose par une seule prise, `creation` de native-workflow-ui.mjs, qui lui donne `kit` :
 *
 *   api, get() { lines, workflows, downloads, families, hiddenWorkflows }, show(page), refresh(), status(texte, rate), setBusy(),
 *   start(id, accepte), stop(), speed(), settings(record, nom), locate(record, nom), pickFolder(chemin), offered(record), setOffered(oui),
 *   use(part), resetControl(record, nom), unhide(), goAccounts(pourquoi), goToken(pourquoi), goLab(fichier)
 */
import { icone } from '../../composants/noeud.mjs';
import { creerCartes } from './cartes.mjs';
import { confirmerEffacer, gardee, relierLeCompte } from './demandes.mjs';
import { SANS_COMPTE, comptesDe, dessinerEnLigne } from './en-ligne.mjs';
import { estLa, famillesDe } from './familles.mjs';
import { dessinerFamille } from './famille.mjs';
import { fileDeTelechargements } from './file.mjs';
import { dessinerListe } from './liste.mjs';
import { dessinerModele } from './modele.mjs';
import { dessinerQui } from './qui.mjs';
import { avancee, bulleDeLAvancee, menuDeLaVersion } from './version.mjs';
import { dessinerVersions } from './versions.mjs';
import { suiviDeLaVoix } from './voix.mjs';

/** Le catalogue d'un compte qui se lit encore est redemandé un peu plus tard, une minute au plus. */
const RELIRE = 1500,
  RELECTURES = 40;

export function pageDeCreation(kit) {
  const $ = id => document.getElementById(id),
    { api, get } = kit,
    lire = (route, options) => api(route, undefined, options).then(reponse => reponse.json()),
    cartes = creerCartes();
  let capacites = null,
    licences = {},
    poids = null,
    comptes = [],
    catalogues = {},
    genre = 'image',
    // Où l'on en est : la famille ouverte, le modèle dont on voit les réglages, ses versions à leur place, et d'où l'on vient.
    famille = '',
    modele = '',
    versions = false,
    venu = '',
    // Un choix part à la fois.
    envoie = false,
    relecture = null,
    relues = 0,
    // Ce que la source a refusé : ses conditions sont à accepter sur la page de l'éditeur.
    refusees = new Map();

  // ------------------------------------------------------------------------------------------------ ce que dit le serveur
  async function load(signal) {
    const sinon = valeur => () => valeur;
    let table, connues;
    [table, connues, poids] = await Promise.all([
      lire('capabilities', { signal }).catch(sinon(null)),
      lire('model-licenses', { signal }).catch(sinon({})),
      lire('generation/storage', { signal }).catch(sinon(null)),
      voix.relire(signal),
    ]);
    if (table?.usages) capacites = table;
    licences = connues && typeof connues === 'object' ? connues : {};
    relireSiBesoin();
    comptes = [];
    catalogues = {};
    if (!capacites?.cloud?.on) return;
    const nuage = await lire('cloud', { signal }).catch(sinon(null));
    comptes = (nuage?.accounts ?? []).filter(compte => compte.creations && compte.connected);
    await Promise.all(
      comptes.map(
        async compte =>
          (catalogues[compte.id] = await lire('cloud/catalog?account=' + encodeURIComponent(compte.id), {
            signal,
          }).then(lu => lu.models ?? [], sinon(null))),
      ),
    );
  }
  function relireSiBesoin() {
    clearTimeout(relecture);
    if (!capacites?.cloud?.reading) return void (relues = 0);
    if (++relues <= RELECTURES) relecture = setTimeout(() => void kit.refresh(), RELIRE);
  }
  /** Envoie un choix ; la table revient avec lui. Faux : refusé, et c'est dit. */
  async function envoyer(route, corps) {
    if (envoie) return false;
    envoie = true;
    kit.status('');
    try {
      const dit = await (await api(route, corps)).json();
      if (dit?.usages) capacites = dit;
      return dit;
    } catch (refus) {
      kit.status(refus.message, true);
      return false;
    } finally {
      envoie = false;
    }
  }
  const entreeDe = id => capacites?.models?.find(entree => entree.id === id) ?? null,
    recordDe = id => get().workflows?.find(record => record.id === id) ?? null,
    familles = () => {
      const { lines, workflows, downloads, families } = get();
      return famillesDe(capacites, { lignes: lines, workflows, downloads, fiches: families, poids }, voix.etat());
    },
    // Le travail d'une version : celui des modèles, ou celui de la voix.
    jobDe = version => (version.voix ? voix.etat().job : get().downloads?.job),
    partDe = version => {
      if (estLa(version) || (version.voix && version.etat === 'probleme')) return 1;
      const job = version.etat === 'telecharge' ? jobDe(version) : null;
      return job?.total ? Math.min(1, job.received / job.total) : 0;
    };

  // ------------------------------------------------------------------------------------------------ télécharger
  const file = fileDeTelechargements({
    enCours: () => get().downloads?.job?.state === 'running',
    partir: (id, accepte) => kit.start(id, accepte),
    compte: async (offre, nom) =>
      (await relierLeCompte(offre)) && kit.goToken(`${nom} se télécharge avec votre compte Hugging Face.`),
    change: () => redessiner(),
  });
  const telecharger = version => {
    refusees.delete(version.cle);
    return version.voix
      ? voix.telecharger()
      : file.demander({ id: version.offre.id, nom: version.famille, offer: version.offre.offer });
  };
  /** Un téléchargement est fini, arrêté ou raté : le suivant part ; refusé par sa source, le lien vers ses conditions vient sur sa carte. */
  function fini(job, offre) {
    if (job.state === 'error' && offre?.gated && offre.page) {
      refusees.set(job.workflowId, offre.page);
      renderFamille();
    }
    return file.suivant();
  }

  const voix = suiviDeLaVoix({
    lire,
    envoyer,
    redessiner: () => redessiner(),
    avance: () => progress(),
    rater: pourquoi => kit.status(pourquoi, true),
  });

  // ------------------------------------------------------------------------------------------------ les gestes d'une version
  async function effacer(version) {
    if (!(await confirmerEffacer(version))) return;
    if (version.voix) return void (await voix.effacer());
    const bilan = await envoyer('generation/storage/delete', { key: version.cle });
    if (!bilan) return;
    await kit.refresh();
    if (bilan.left?.length)
      kit.status(bilan.left.map(reste => `Resté sur le disque : ${reste.name}. ${reste.error}`).join('\n'), true);
  }
  async function localiser(version) {
    if (!version.voix) return void kit.locate(version.record, version.titre);
    const dossier = await kit.pickFolder(voix.etat().folder ?? '');
    if (dossier) await voix.ranger(dossier);
  }
  const gestes = {
    telecharger,
    arreter: version => (version.voix ? voix.arreter() : kit.stop()),
    attend: version => !version.voix && file.attend(version.offre?.id),
    retirer: version => file.retirer(version.offre.id),
    refusee: version => refusees.get(version.offre?.id),
    job: jobDe,
    vitesse: kit.speed,
    part: partDe,
    menu: version =>
      menuDeLaVersion(version, {
        garde: gardee(version, {
          travaille: document.documentElement?.dataset.creation === 'true',
          telecharge: get().downloads?.job?.state === 'running' && !version.voix,
        }),
        utiliser: () => kit.use(version.part),
        reglages: () => ouvrirModele(version.entree.id, 'famille', version.titre),
        localiser: () => localiser(version),
        effacer: () => effacer(version),
      }),
  };

  // ------------------------------------------------------------------------------------------------ les vues
  /**
   * Pose dans un endroit ce que rend `dessiner` ; le clavier reste sur le geste où il était, même refait. (Lu avant de dessiner : un
   * élément repris, déplacé, perd la main.)
   */
  function poser(ou, dessiner) {
    if (!ou) return;
    const tenu = ou.contains(document.activeElement) ? document.activeElement : null,
      nom = tenu?.closest?.('[data-geste]')?.dataset.geste;
    ou.replaceChildren(...dessiner());
    if (!tenu) return;
    const retrouve = tenu.isConnected
      ? tenu
      : nom && [...ou.querySelectorAll('[data-geste]')].find(un => un.dataset.geste === nom);
    (retrouve || null)?.focus?.({ preventScroll: true });
  }
  function choisirLeGenre(id, { focus = false } = {}) {
    genre = id;
    renderTable();
    if (focus) $('modeles-genre-' + id)?.focus();
  }
  function ouvrirFamille(nom) {
    famille = nom;
    kit.status('');
    renderFamille();
    kit.show('famille');
    $('family-page-back')?.focus?.();
  }
  function renderTable() {
    renderEntree();
    const ou = $('workflow-list');
    if (!ou) return;
    if (!capacites) return void (ou.textContent = 'La liste des modèles se lit…');
    poser(ou, () =>
      dessinerListe({
        familles: familles(),
        genre,
        choisir: choisirLeGenre,
        ouvrir: ouvrirFamille,
        watermark: $('watermark-choices')?.querySelector('[aria-checked="true"]')?.textContent.trim() ?? '',
        capacites,
        total: (poids?.total ?? 0) + (voix.etat()?.storage?.here ?? 0),
        part: partDe,
        cartes,
        caches: get().hiddenWorkflows ?? 0,
        remontrer: () => kit.unhide(),
      }),
    );
  }
  function renderFamille() {
    const ouverte = famille && familles().find(une => une.nom === famille);
    if (!ouverte) return;
    $('family-page-title').textContent = ouverte.nom;
    poser($('family-page-body'), () => dessinerFamille(ouverte, { cartes, gestes }));
  }
  function renderQui() {
    if (!capacites) return;
    poser($('who-page-body'), () =>
      dessinerQui({
        capacites,
        familles: familles(),
        voix: voix.etat(),
        choisir: async (usage, id) =>
          (await envoyer('capabilities/default', { usage, model: id })) && (renderQui(), renderTable()),
      }),
    );
  }

  // ------------------------------------------------------------------------------------------------ les réglages de départ d'un modèle
  let titre = '';
  /** `page` : la sous-page d'où l'on vient, où ramène « ‹ » (sa famille, ou « Modèles en ligne »). */
  function ouvrirModele(id, page, nom = '') {
    modele = id;
    versions = false;
    venu = page;
    titre = nom;
    kit.status('');
    renderModel();
    kit.show('modele');
    $('model-page-back')?.focus?.();
  }
  function revenir() {
    if (versions) {
      versions = false;
      renderModel();
      return void $('model-page-back')?.focus?.();
    }
    const quitte = modele;
    modele = '';
    if (venu === 'famille') renderFamille();
    kit.show(venu);
    const ou = venu === 'famille' ? $('family-page-body') : $('model-add-list'),
      pastille = [...(ou?.querySelectorAll('.mx-chip') ?? [])].find(une => une.dataset.model === quitte);
    (pastille ?? $(venu === 'famille' ? 'family-page-back' : 'model-add-back'))?.focus?.();
  }
  function renderModel() {
    const page = $('model-page');
    if (!page || !modele) return;
    const entree = entreeDe(modele);
    if (!entree) {
      // Parti depuis (un modèle retiré, un compte coupé).
      modele = '';
      return void kit.show('');
    }
    const record = recordDe(modele),
      siennes = familles()
        .flatMap(une => une.versions)
        .filter(une => une.entree?.id === modele),
      version = siennes.find(une => une.etat === 'la') ?? siennes[0],
      parts = siennes.flatMap(une => une.parts),
      nom = titre || version?.titre || entree.name,
      enLigne = entree.where !== 'local';
    $('model-page-title').textContent = versions ? `Versions de « ${nom} »` : nom;
    $('model-page-badge').textContent = 'CLOUD';
    $('model-page-badge').hidden = versions || !enLigne;
    if (enLigne) $('model-page-badge').dataset.tip = 'Payant, par votre compte ' + comptesDe(entree);
    const origine = versions ? nom : venu === 'famille' ? famille : 'Modèles en ligne',
      retour = $('model-page-back');
    retour.querySelector('span').textContent = origine;
    retour.setAttribute('aria-label', 'Revenir à ' + origine);
    page.dataset.model = modele;
    page.dataset.state = version?.etat ?? '';
    poser($('model-page-body'), () =>
      versions
        ? [
            dessinerVersions(parts, {
              utiliser: part => kit.use(part),
              telecharger: demande => file.demander(demande),
              attend: file.attend,
              arreter: () => kit.stop(),
              auLab: fichier => kit.goLab(fichier),
            }),
          ]
        : dessinerModele({
            entree,
            record,
            version,
            nom,
            parts,
            capacites,
            kit,
            fiche: get().families?.find(une => une.family === record?.pipeline),
            offre: get().downloads?.offers?.[modele] ?? null,
            licences: licences[modele],
            change: async oui => {
              if (!enLigne) return kit.setOffered(oui);
              const fait = Boolean(await envoyer('cloud/models', { model: modele, offered: oui }));
              if (fait) redessiner();
              return fait;
            },
            versions() {
              versions = true;
              renderModel();
              $('model-page-back')?.focus?.();
            },
            prendreParCe: async compte =>
              (await envoyer('cloud/via', { model: modele, account: compte })) && (await kit.refresh()),
            retirer: async () => {
              if (!(await envoyer('cloud/models', { model: modele, added: false }))) return;
              revenir();
              redessiner();
            },
          }),
    );
    kit.setBusy();
  }

  // ------------------------------------------------------------------------------------------------ les modèles en ligne
  /** Le bouton en tête de la page : grisé sans compte qui crée, sa raison en bulle ; son clic mène alors aux comptes. */
  function renderEntree() {
    const bouton = $('models-cloud-open');
    if (!bouton) return;
    const oui = comptes.length > 0;
    bouton.dataset.off = String(!oui);
    bouton.dataset.tip = oui
      ? 'Les modèles de vos comptes : un clic en ajoute un à votre liste.'
      : 'Aucun compte qui crée n’est connecté : ajoutez-en un dans l’onglet Cloud.';
    if (oui) bouton.dataset.settingsOpen = 'ajouter';
    else delete bouton.dataset.settingsOpen;
    bouton.onclick = oui ? null : () => kit.goAccounts(SANS_COMPTE);
  }
  function renderAdd() {
    renderEntree();
    poser($('model-add-list'), () =>
      dessinerEnLigne({
        comptes,
        catalogues,
        capacites,
        ajouter: async id => {
          if (await envoyer('cloud/models', { model: id, added: true })) redessiner();
        },
        ouvrir: id => ouvrirModele(id, 'ajouter'),
        auxComptes: () => kit.goAccounts(SANS_COMPTE),
      }),
    );
  }

  function redessiner() {
    renderTable();
    renderFamille();
    renderQui();
    renderModel();
    renderAdd();
    kit.setBusy();
  }
  /** L'avancée d'un téléchargement, sans rien refaire : ses chiffres, et les couleurs qui viennent sur sa scène. */
  function progress() {
    for (const une of familles()) {
      const montree = une.nom === famille;
      for (const version of une.versions.filter(autre => autre.etat === 'telecharge')) {
        const part = partDe(version);
        cartes.colorer('famille ' + version.genre + ' ' + une.nom, Math.max(...une.versions.map(partDe)));
        cartes.colorer('version ' + version.id, part);
        const chiffres =
          montree && $('family-page-body')?.querySelector(`[data-version="${version.id}"] .modeles-avancee`);
        if (!chiffres) continue;
        chiffres.textContent = avancee(jobDe(version));
        chiffres.dataset.tip = bulleDeLAvancee(jobDe(version), kit.speed());
      }
    }
  }

  $('model-page-back').onclick = revenir;
  $('model-page-back').replaceChildren(icone('chev'), document.createElement('span'));
  return {
    load,
    render: redessiner,
    progress,
    fini,
    /** Un modèle est ouvert : ce qui se dit va dans sa page. */
    opened: () => modele,
    reset() {
      modele = '';
      famille = '';
      versions = false;
    },
    /** Une page de l'onglet vient d'être montrée (la coquille des Paramètres le dit). */
    shown(page) {
      if (page === 'ajouter') renderAdd();
      if (page === 'qui') renderQui();
      if (page) return;
      famille = '';
      renderTable();
    },
    tableData: () => capacites,
  };
}
