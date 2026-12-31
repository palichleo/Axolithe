/**
 * « Réglages de départ » d'un modèle : s'il est proposé à Axolithe, ses réglages et ses LoRA (ceux de native-workflow-ui.mjs, posés
 * ici), sa version et ses fichiers. Pour un modèle d'un compte : son prix et ses limites.
 */
import { noeud } from '../../composants/noeud.mjs';
import { SETTING_NAMES } from '../../setting-names.mjs';
import { badge, bloc, dehors, geste, ligne } from './blocs.mjs';
import { NOMS_DES_COMPTES } from './en-ligne.mjs';

/** Pourquoi « Proposé à Axolithe » ne se change pas pour ce modèle, ou rien. */
function tenu(entree, version, capacites) {
  const usages = (capacites?.usages ?? []).filter(usage => entree.usages?.includes(usage.id));
  if (usages.length && usages.every(usage => usage.hand))
    return entree.media === 'object'
      ? 'Axolithe ne fait pas d’objet 3D : il se fait dans le Studio.'
      : 'Axolithe ne le fait pas : il se fait dans le Studio.';
  if (version?.etat === 'impossible') return version.raison;
  if (['absente', 'telecharge'].includes(version?.etat)) return 'À télécharger d’abord.';
  if (!version && entree.ready === false) return entree.reason || 'Indisponible.';
  return '';
}

function propose({ entree, record, version, nom, capacites, kit, change }) {
  const raison = tenu(entree, version, capacites),
    allume = record ? kit.offered(record) : entree.offered !== false,
    case_ = noeud('input', {
      type: 'checkbox',
      id: 'model-offered',
      role: 'switch',
      'aria-label': `Proposer ${nom} à Axolithe`,
      data: { nativeControl: 'true' },
    }),
    bouton = noeud(
      'label',
      {
        classe: 'mx-switch',
        data: { tip: raison || (allume ? 'Proposé à Axolithe' : 'Pas proposé à Axolithe : il reste dans le Studio') },
      },
      case_,
      noeud('span', { classe: 'mx-switch-track' }),
    );
  case_.checked = !raison && allume;
  if (raison) {
    case_.disabled = true;
    case_.dataset.unavailable = 'true';
    bouton.dataset.held = 'true';
  }
  case_.onchange = async () => {
    const oui = case_.checked;
    if (!(await change(oui))) case_.checked = !oui;
  };
  return bloc('Axolithe', [ligne('Proposé à Axolithe', raison, [bouton])], { classe: 'mx-offer' });
}

function reglages({ record, nom, kit }) {
  let retablir = null;
  if (record.customized) {
    retablir = kit.resetControl(record, nom);
    retablir.className = 'mx-btn bouton doux model-reset bloc-bout';
  }
  return noeud(
    'section',
    { classe: 'settings-block mx-starting' },
    noeud('h3', { texte: 'Ses réglages de départ' }),
    retablir,
    kit.settings(record, nom),
  );
}

/** « 4 fichiers trouvés », ou combien manquent, et ce qu'ils sont. `offre` : ce qu'Axolithe téléchargerait d'eux. */
export function fichiersDe(record, fiche, offre) {
  const roles = Object.entries(record?.components ?? {})
      .filter(([, politique]) => politique && (politique.asset || politique.file))
      .map(([role]) => role),
    manquent = new Set((offre?.files ?? []).map(fichier => fichier.role)),
    noms = roles.map(role =>
      (fiche?.components?.[role]?.label ?? SETTING_NAMES[role] ?? role).replace(/\s*\(.*\)$/, '').toLowerCase(),
    ),
    total = roles.length,
    la = record?.ready === false && !offre ? null : roles.filter(role => !manquent.has(role)).length,
    fichiers = n => `${n} ${n > 1 ? 'fichiers' : 'fichier'}`;
  return {
    total,
    noms: [...new Set(noms)],
    dit:
      la === null
        ? fichiers(total)
        : la === total
          ? `${fichiers(total)} ${total > 1 ? 'trouvés' : 'trouvé'}`
          : `${la} sur ${total} trouvés`,
  };
}

/** Ses licences : la première, celles à conditions devant, et combien d'autres ; ce qu'elles limitent. */
export function licencesDe(licences) {
  const liste = [...(licences ?? [])].sort((a, b) => Number(b.restricted) - Number(a.restricted)),
    noms = [...new Set(liste.map(une => une.name))];
  if (!noms.length) return null;
  const limites = [
    ...new Set(liste.filter(une => une.limits).map(une => (noms.length > 1 ? `${une.name} : ` : '') + une.limits)),
  ];
  return {
    nom: noms.length > 1 ? `${noms[0]} et ${noms.length - 1} autre${noms.length > 2 ? 's' : ''}` : noms[0],
    url: liste[0].url || '',
    dit: limites.join(' ') || noms.join(', '),
    limitee: limites.length > 0,
  };
}

function fichiers({ record, nom, parts, fiche, offre, licences, kit, versions }) {
  const lignes = [],
    utilisee = parts.find(part => part.serves) ?? parts[0],
    garde = utilisee?.version?.kept,
    donnees = [utilisee?.label !== nom ? utilisee?.label : '', ...(utilisee?.data ?? [])].filter(Boolean).join(' · ');
  if (utilisee)
    lignes.push(
      ligne(
        'Version',
        garde || donnees || '—',
        [
          ['ready', 'waiting', 'problem', 'off'].includes(utilisee.state) && badge('Utilisée', { accent: true }),
          parts.length > 1 &&
            geste('Changer', versions, { id: 'model-versions-open', bulle: `${parts.length} versions de ce modèle` }),
        ],
        { mono: !garde },
      ),
    );
  const siens = fichiersDe(record, fiche, offre);
  if (siens.total)
    lignes.push(
      ligne(
        siens.dit,
        siens.noms.join(' · '),
        [
          geste('Localiser', () => kit.locate(record, nom), {
            dessin: 'cible',
            id: 'model-files-locate',
            bulle: 'Ses fichiers : où ils sont, en désigner un autre',
          }),
        ],
        { mono: true },
      ),
    );
  const licence = licencesDe(licences);
  if (licence) {
    const une = ligne(
      'Licence',
      licence.nom,
      [licence.url && dehors('Lire', licence.url, 'Lire le texte de la licence (s’ouvre dans le navigateur)')],
      { bulle: licence.dit },
    );
    une.classList.add('mx-license');
    if (licence.limitee) une.sous.dataset.limits = 'true';
    lignes.push(une);
  }
  return bloc('Ses fichiers', lignes);
}

/** Le compte par lequel passe un modèle en ligne, et son prix publié ; deux comptes : lequel prendre. */
function compte({ entree, nom, prendreParCe, retirer }) {
  const routes = entree.routes ?? [],
    lignes = routes.map((route, rang) => {
      const chez = NOMS_DES_COMPTES[route.account] ?? route.account,
        une = ligne(chez, rang === 0 && routes.length > 1 ? 'Par ce compte' : 'Votre compte', [
          noeud('span', { classe: 'mx-price', texte: route.label || 'Prix connu seulement après la création' }),
        ]);
      une.dataset.account = route.account;
      if (routes.length > 1) {
        const choix = noeud('input', {
          type: 'radio',
          name: 'model-via',
          classe: 'mx-radio',
          'aria-label': 'Passer par ' + chez,
        });
        choix.checked = rang === 0;
        choix.onchange = () => choix.checked && prendreParCe(route.account);
        une.prepend(choix);
        une.dataset.choice = 'true';
      }
      return une;
    });
  return bloc('Son compte et son prix', lignes, {
    bulle: 'Le prix exact s’affiche avant chaque création, et rien ne part sans votre accord.',
    bout: geste('Retirer de vos modèles', retirer, {
      sorte: 'doux',
      classe: 'bloc-bout',
      bulle: `${nom} reste au catalogue de son compte : « Modèles en ligne » le remet.`,
    }),
  });
}
/** « À savoir » : ses limites, trois à l'écran, les autres dans la bulle de la dernière ligne. */
function aSavoir(entree) {
  const limites = [...new Set(entree.limits ?? [])],
    refuse = Object.values(entree.said ?? {})[0]?.refuses ?? [],
    dites = limites.length ? limites.slice(0, 3) : refuse.length ? ['Ne prend pas ' + refuse.join(', ') + '.'] : [];
  if (!dites.length) return null;
  const liste = noeud('ul', { classe: 'mx-know' }, ...dites.map(texte => noeud('li', { texte })));
  if (limites.length > 3)
    liste.append(
      noeud('li', {
        classe: 'mx-know-more',
        tabindex: 0,
        texte: `Et ${limites.length - 3} de plus`,
        data: { tip: limites.slice(3).join(' ') },
      }),
    );
  return bloc('À savoir', [liste], { bulle: entree.maker ? 'Son fabricant : ' + entree.maker : '' });
}

/** Les blocs de la page. `de` : l'entrée du modèle, son workflow, sa version, et ce que la page sait faire (page.mjs). */
export function dessinerModele(de) {
  const { record, entree } = de;
  return [
    propose(de),
    record && reglages(de),
    record && fichiers(de),
    entree.where !== 'local' && compte(de),
    entree.where !== 'local' && aSavoir(entree),
  ].filter(Boolean);
}
