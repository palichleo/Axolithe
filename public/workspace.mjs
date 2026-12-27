/**
 * Le dossier dans la saisie (20/12) : celui qu'Axolithe lit et modifie pour toutes les conversations du projet. Jamais
 * grisé ; montré seulement quand la capacité Agent est allumée (éteinte, il ne sert à rien). Son panneau dit le dossier
 * et son chemin, en change ou le retire (l'agent range alors son travail dans le sien, qui est dit pareil), et montre les accords
 * retenus pour le projet, chacun retirable.
 *
 * Le serveur garde tout : `GET /api/agent?project=…&conversation=…`, `POST /api/agent/workspace`, `POST /api/agent/accords/forget`.
 */
import { boutonIcone } from './composants/bouton.mjs';
import { icone, noeud } from './composants/noeud.mjs';
import { basculer, fermer as fermerLePanneau, ouvertIci, panneau, replacer } from './composants/panneau.mjs';

/** Un accord retenu, comme le menu le dit. */
export function accordDit(retenu) {
  if (retenu?.genre === 'commande') return retenu.commande;
  if (retenu?.genre === 'site') return retenu.commande ? `Pages de ${retenu.commande}` : '';
  if (retenu?.genre === 'recherche') return 'Chercher sur le web';
  if (retenu?.genre === 'conversations') return 'Chercher dans vos conversations';
  if (retenu?.genre === 'lecture-dossier') return `Lire dans ${retenu.commande}`;
  if (retenu?.genre === 'ecriture-dossier') return `Écrire dans ${retenu.commande}`;
  return (
    {
      'lecture-dehors': 'Lire hors du dossier',
      'lecture-partout': 'Lire sur tout l’ordinateur',
      'ecriture-dedans': 'Écrire dans le dossier',
      'ecriture-dehors': 'Écrire hors du dossier',
      'ecriture-partout': 'Écrire sur tout l’ordinateur',
    }[retenu?.genre] ?? ''
  );
}

/**
 * Où il travaille : `{nom, chemin, etat}`, jamais rien. `choisi` ; `perdu` (renommé, supprimé, disque débranché) ; sans dossier choisi,
 * `range`, celui de ce travail dans les données d'Axolithe (leur racine tant qu'il n'a rien fait), ou `personnel`, dans un autre projet.
 */
export function ouIlTravaille(vue) {
  const { workspace, travail, travaux, personnel } = vue ?? {};
  if (workspace) return { nom: workspace.name, chemin: workspace.path, etat: workspace.exists === false ? 'perdu' : 'choisi' };
  if (personnel) return { nom: 'Dossier personnel', chemin: personnel, etat: 'personnel' };
  return { nom: 'Dossier d’Axolithe', chemin: travail || travaux || '', etat: 'range' };
}
/** Ce que dit la bulle de la puce : la phrase, puis le chemin. */
const BULLES = {
  choisi: 'Il travaille dans',
  perdu: 'Dossier introuvable :',
  range: 'Aucun dossier choisi. Il range ce travail dans',
  personnel: 'Aucun dossier choisi. Il travaille dans',
};
export const bulleDuDossier = ({ chemin, etat }) =>
  etat === 'perdu' ? `${BULLES.perdu} ${chemin}\nRenommé, supprimé, ou disque débranché.` : `${BULLES[etat]}\n${chemin}`;

/**
 * Un modèle distant : ce que l'agent lit part chez son service, et une copie réduite de vos créations s'il voit les
 * images. L'annonce pour ce dossier et ce service (`{service, dossier, images, phrase, faite}`), rien quand il n'y a rien
 * à dire (un modèle de cet ordinateur ; l'Agent éteint et un modèle qui ne voit pas). `dossier` : null, l'Agent éteint.
 * `faite` : déjà dite une fois, elle ne se redit pas ; tant que les copies n'ont pas été dites, le serveur les garde ici.
 */
export function annonceDistante(vue, remote) {
  const agent = vue?.agent === true,
    images = remote?.vision === true;
  if (!vue || !remote || remote.leaves === false || !(agent || images)) return null;
  const service = String(remote.host || remote.name || '').trim();
  if (!service) return null;
  const dossier = agent ? (vue.workspace?.path ?? '') : null,
    nom = remote.name || service,
    ou = vue.workspace ? `dans « ${vue.workspace.name} »` : 'sur cet ordinateur';
  const dites = (Array.isArray(vue.avertis) ? vue.avertis : []).filter(a => a?.service === service),
    faite = (!agent || dites.some(a => a.dossier === dossier)) && (!images || dites.some(a => a.images === true)),
    part = [agent && `ce qu’Axolithe lit ${ou}`, images && 'une copie réduite de vos créations'].filter(Boolean);
  return { service, dossier, images, faite, phrase: `Avec ${nom}, ${part.join(' et ')} ${part.length > 1 ? 'partent' : 'part'} chez ce service.` };
}

export function setupWorkspace({
  $,
  api,
  getProject,
  getConversation = () => '',
  getStatus = () => null,
  notice = () => {},
  onChange = () => {},
}) {
  const bouton = $('workspace-choice'),
    texte = $('workspace-choice-text'),
    marque = $('workspace-choice-remote');
  /** Ce que le serveur dit de l'agent pour le projet montré. */
  let vue = null,
    lectures = 0,
    travail = false;

  /** La conversation montrée et son projet, tels qu'une demande au serveur les dit. */
  const ici = () => ({ project: getProject(), conversation: getConversation() });

  function dessinerLaPuce() {
    const allume = vue?.agent === true;
    bouton.hidden = !allume;
    if (!allume) return;
    const ou = ouIlTravaille(vue);
    texte.textContent = ou.nom;
    bouton.classList.toggle('is-none', !vue.workspace);
    bouton.classList.toggle('is-missing', ou.etat === 'perdu');
    const annonce = annonceDistante(vue, getStatus()?.remote);
    if (marque) marque.hidden = !annonce?.faite;
    bouton.title = bulleDuDossier(ou) + (annonce?.faite ? `\n${annonce.phrase}` : '');
  }

  /** Avant un message : un modèle distant pas encore annoncé pour ce dossier et ce service l'est, une fois. */
  async function avertir() {
    const annonce = annonceDistante(vue, getStatus()?.remote);
    if (!annonce || annonce.faite) return;
    notice(annonce.phrase);
    try {
      const { service, dossier, images } = annonce;
      vue = await (await api('agent/averti', { ...ici(), service, images, ...(dossier !== null && { path: dossier || null }) })).json();
    } catch {
      // Pas retenue : elle sera redite au message suivant.
    }
    dessinerLaPuce();
  }

  /** Relit ce que le serveur dit pour le projet montré. */
  async function lire() {
    const mienne = ++lectures;
    let recu = null;
    try {
      recu = await (await api(`agent?project=${encodeURIComponent(getProject())}&conversation=${encodeURIComponent(getConversation())}`)).json();
    } catch {
      // Rien à montrer.
    }
    // (Dépassée par une autre lecture, ou par un choix que le serveur a gardé entre-temps.)
    if (mienne !== lectures) return;
    vue = recu;
    dessinerLaPuce();
    if (ouvertIci(menu)) dessinerLeMenu();
    onChange(vue);
  }

  /** Vrai : le serveur l'a gardé. */
  async function faire(route, corps) {
    if (travail) return false;
    travail = true;
    dessinerLeMenu();
    try {
      const recu = await (await api(route, corps)).json();
      // (Une autre conversation est montrée depuis : la puce garde le sien.)
      if (corps.project !== getProject() || corps.conversation !== getConversation()) return true;
      lectures++;
      vue = recu;
      dessinerLaPuce();
      onChange(vue);
      return true;
    } catch (error) {
      notice(error?.message ?? String(error));
      return false;
    } finally {
      travail = false;
      if (ouvertIci(menu)) dessinerLeMenu();
    }
  }

  /** Le sélecteur de Windows, puis ce dossier pour le projet montré quand il s'ouvre. Vrai : c'est fait. */
  async function choisirUnDossier() {
    const la = ici();
    let chemin = '';
    try {
      chemin = (await (await api('files/choose', { kind: 'project', initialPath: vue?.workspace?.path ?? '' })).json()).path || '';
    } catch (error) {
      notice(error?.message ?? String(error));
      return false;
    }
    return Boolean(chemin) && faire('agent/workspace', { ...la, path: chemin });
  }

  // ---------- son panneau, contre la puce
  const menu = panneau({ nom: 'Dossier', classe: 'menu-dossier' });
  /** La place de l'accord dont la croix vient d'être pressée : le clavier y retourne. */
  let retire = null;
  /** La liste des accords se fond en bas tant qu'il en reste plus bas. */
  const fondre = liste => liste.toggleAttribute('data-more', liste.scrollHeight - liste.scrollTop - liste.clientHeight > 1);
  /** Une icône du panneau : éteinte pendant qu'un choix se garde. */
  const geste = (dessin, nom, action, bulle = nom, taille = '') => {
    const element = boutonIcone({ icone: dessin, nom, action, taille });
    element.dataset.tip = bulle;
    element.disabled = travail;
    return element;
  };
  /** Un geste du panneau, sur sa ligne. */
  const rang = (dessin, mot, action, bulle = '') => {
    const element = noeud('button', { classe: 'rang', type: 'button', onclick: action, data: bulle ? { tip: bulle } : {} }, icone(dessin), noeud('span', { classe: 'nom coupe', texte: mot }));
    element.disabled = travail;
    return element;
  };
  const partie = (...enfants) => noeud('div', { classe: 'panneau-partie' }, ...enfants);
  function dessinerLeMenu() {
    const tenu = menu.contains(document.activeElement),
      haut = menu.querySelector('.menu-dossier-accords')?.scrollTop ?? 0,
      dossier = vue?.workspace,
      ou = ouIlTravaille(vue),
      retenus = (Array.isArray(vue?.retenus) ? vue.retenus : []).filter(accordDit),
      parties = [];
    parties.push(
      noeud(
        'div',
        { classe: 'panneau-tete' },
        noeud(
          'span',
          { classe: 'menu-dossier-nom' },
          noeud('span', { classe: 'coupe', texte: ou.nom }),
          noeud('span', { classe: 'coupe mono', texte: ou.chemin, title: ou.chemin }),
          ou.etat === 'perdu' && noeud('span', { texte: 'Ce dossier est introuvable.' }),
        ),
        dossier && geste('dossierp', 'Choisir un autre dossier', () => void choisirUnDossier()),
        dossier && geste('x', 'Retirer ce dossier', () => void faire('agent/workspace', { ...ici(), path: null })),
      ),
    );
    if (!dossier) parties.push(partie(rang('dossierp', 'Choisir un dossier', () => void choisirUnDossier())));
    if (retenus.length) {
      const liste = noeud(
        'div',
        { classe: 'menu-dossier-accords', onscroll: () => fondre(liste) },
        ...retenus.map((retenu, place) =>
          noeud(
            'div',
            { classe: 'menu-dossier-accord' },
            noeud('span', { classe: retenu.genre === 'commande' ? 'coupe mono' : 'coupe', texte: accordDit(retenu), title: accordDit(retenu) }),
            geste('x', `Ne plus autoriser : ${accordDit(retenu)}`, () => ((retire = place), void faire('agent/accords/forget', { ...ici(), ...retenu })), 'Ne plus autoriser', 'petite'),
          ),
        ),
      );
      parties.push(partie(noeud('p', { classe: 'intitule', texte: 'Toujours autorisé' }), liste));
    }
    menu.replaceChildren(...parties);
    // (Redessiné : le clavier reste dedans, et le panneau contre la puce.)
    if (tenu) menu.querySelector('button')?.focus();
    replacer(menu, bouton);
    // La liste reste où elle était ; après une croix pressée, le clavier prend celle qui est montée à sa place.
    const liste = menu.querySelector('.menu-dossier-accords');
    if (liste) {
      liste.scrollTop = haut;
      fondre(liste);
    }
    if (retire === null || travail) return;
    const croix = liste?.querySelectorAll('button') ?? [];
    (croix[Math.min(retire, croix.length - 1)] ?? menu.querySelector('button'))?.focus({ preventScroll: true });
    retire = null;
  }
  const fermer = () => fermerLePanneau(menu);
  bouton.onclick = () => {
    if (!ouvertIci(menu)) dessinerLeMenu();
    basculer(menu, bouton, { ecart: 12, prefere: 'above' });
    if (!ouvertIci(menu)) return;
    menu.querySelector('button')?.focus({ preventScroll: true });
    const liste = menu.querySelector('.menu-dossier-accords');
    if (liste) fondre(liste);
    void lire();
  };
  bouton.hidden = true;

  return {
    /** Le projet montré a changé, ou la capacité Agent : la puce se relit. */
    lire,
    avertir,
    /** Le modèle choisi a changé : la marque du service suit. */
    peindre: () => dessinerLaPuce(),
    vue: () => vue,
    choisir: choisirUnDossier,
    fermer,
  };
}
