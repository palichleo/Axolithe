/**
 * Ce que dit une mise à jour, partout où elle se montre : son nom, une phrase vraie, où elle en est, les gestes possibles. Rien
 * d'autre n'écrit ces mots. Règle (Léo, 29/12/2026) : après un clic, l'écran dit toujours ce qui se passe, et propose une sortie.
 */

/** En secondes : au-delà, une phrase qui n'a pas bougé dit depuis quand. */
const LONG = 5;
const MO = 1024 ** 2;
const mo = octets => Math.max(0, Math.round(octets / MO)).toLocaleString('fr-FR');
const depuis = secondes => (secondes >= LONG ? `, depuis ${secondes} s` : '');

/** « 21 décembre · 84 Mo » : ce que le canal dit de la version ; ce qu'il ne dit pas n'y est pas. */
export function ditDeLaVersion({ date = '', size = 0 } = {}, maintenant = new Date()) {
  const [, an, mois, jour] = /^(\d{4})-(\d\d)-(\d\d)/.exec(date) ?? [],
    le = an ? new Date(Number(an), Number(mois) - 1, Number(jour)) : null,
    annee = le && le.getFullYear() !== maintenant.getFullYear() ? { year: 'numeric' } : {};
  return [le && le.toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', ...annee }), size > 0 && `${mo(size)} Mo`]
    .filter(Boolean)
    .join(' · ');
}

/** Pourquoi un essai a manqué (axolithe-setup, `insistance::Pourquoi` et `mise_a_jour::relance::Echec`). */
const MANQUE = {
  silence: 'GitHub ne répond pas',
  refus: 'GitHub refuse pour l’instant',
  coupure: 'La connexion s’est coupée',
  publication: 'GitHub reçoit une version neuve',
  retenue: 'Un antivirus la retient sans doute',
  arretee: 'Elle s’est arrêtée',
};
const nouvelEssai = (pourquoi, dans) => `${MANQUE[pourquoi] ?? MANQUE.coupure}, nouvel essai dans ${dans} s`;

/** GitHub se fait attendre : `retry` ({ why, in }), le nouvel essai prévu ; `quiet`, les secondes sans rien recevoir. */
export function ditDeGitHub({ retry = null, quiet = 0 } = {}) {
  if (retry) return nouvelEssai(retry.why, retry.in);
  return quiet >= LONG ? `Connexion à GitHub${depuis(quiet)}` : 'Connexion à GitHub…';
}

/** Ce qui doit finir avant qu'Axolithe redémarre. */
const DABORD = {
  creation: 'Dès que la création sera finie',
  reponse: 'Dès que la réponse sera finie',
  vous: 'Dès que vous aurez répondu à Axolithe',
  telechargement: 'Dès que le téléchargement en cours sera fini',
  travail: 'Dès que ce qui est en cours sera fini',
};
/** Ce qui se passe entre l'ancien Axolithe et le nouveau (axolithe-setup, `en_attendant::Attendu`). */
const REDEMARRE = {
  travail: 'Fin de ce qui était en cours',
  telechargement: 'Pause du téléchargement en cours',
  moteurs: 'Fermeture de vos modèles',
  copie: 'Copie de vos conversations',
  base: 'Préparation de vos conversations',
  retour: 'Retour à la version d’avant',
};
/** `update` : ce que dit qui a la main ; `la` : les secondes depuis qu'il le dit, ou que personne ne dit plus rien. */
function ditDuRedemarrage({ update = null, la = 0, annulee }) {
  if (annulee !== undefined) return REDEMARRE.retour + depuis(la);
  if (MANQUE[update?.what]) return update.in ? nouvelEssai(update.what, update.in) : MANQUE[update.what];
  const quoi = REDEMARRE[update?.what] ?? 'Axolithe redémarre';
  return update?.total ? quoi : quoi + depuis(la);
}

/**
 * Ce que montre `suivi` : { titre, mot, bulle, fait, gestes }. `fait` : de 0 à 1 ; null, ça travaille sans se mesurer ; absent,
 * rien n'avance. `installee` : la version qui tourne.
 */
export function ditDeLaMiseAJour(suivi, installee = '') {
  const titre = `Axolithe ${suivi.version || installee}`,
    dit = (mot, champs = {}) => ({ titre, mot, bulle: '', gestes: [], ...champs }),
    mesure = (fait, total) => (total ? fait / total : null);
  switch (suivi.etat) {
    case 'cherche':
      return dit(suivi.searching?.retry || suivi.searching?.quiet >= LONG ? ditDeGitHub(suivi.searching) : 'Recherche…', { titre: `Axolithe ${installee}`, fait: null });
    case 'disponible':
      return dit(ditDeLaVersion(suivi), { titre: titre + ' est disponible', gestes: ['installer'] });
    case 'telechargement': {
      // (Rien n'est encore arrivé, ou plus rien : la raison, jamais un « 0 Mo » qui ne bouge pas.)
      const recu = `${mo(suivi.fait)} Mo sur ${mo(suivi.total)}`,
        mot = !suivi.fait || suivi.retry ? ditDeGitHub(suivi) : suivi.quiet >= LONG ? `${recu}, rien depuis ${suivi.quiet} s` : recu;
      return dit(mot, { fait: suivi.fait ? mesure(suivi.fait, suivi.total) : null, gestes: ['annuler'] });
    }
    case 'installation':
      return dit('Installation', { fait: mesure(suivi.fait, suivi.total), gestes: ['annuler'] });
    case 'attend':
      return dit(DABORD[suivi.attend] ?? DABORD.travail, { fait: null, gestes: ['annuler'] });
    case 'annonce':
      return dit('Axolithe va redémarrer', { fait: null, gestes: ['annuler'] });
    case 'redemarrage': {
      // (Tant que quelqu'un répond, il peut encore annuler ; après une minute sans personne, la fenêtre ramène l'autre version.)
      const sortie = suivi.muet ? 'revenir' : suivi.update && suivi.total >= LONG ? 'annuler' : '';
      return dit(ditDuRedemarrage(suivi), { fait: mesure(suivi.update?.done, suivi.update?.total), gestes: sortie && suivi.annulee === undefined ? [sortie] : [] });
    }
    case 'echec':
      return dit(suivi.mot, { titre: `Axolithe ${installee}`, bulle: suivi.raison ?? '', gestes: suivi.sansReprise ? ['fermer'] : ['reessayer', 'plus-tard'] });
    case 'refusee':
      return dit(`La ${suivi.version} n’a pas démarré ici`, { titre: `Axolithe ${installee}`, gestes: ['reessayer'] });
    case 'sans-installateur':
      return dit('Cette copie ne se met pas à jour seule', { titre: `Axolithe ${installee}`, gestes: ['installateur'] });
    default:
      return dit(suivi.mot ?? '', { titre: `Axolithe ${installee}`, bulle: suivi.raison ?? '', gestes: ['chercher'] });
  }
}

/** Ce qui a manqué, en deux lignes au plus. Le titre nomme la version qui tourne : Axolithe marche toujours. */
export function ditDeLEchec(quoi, { version = '', installee = '' } = {}) {
  if (quoi === 'silence' || quoi === 'refus') return 'GitHub ne répond pas : rien n’a changé';
  if (quoi === 'telechargement') return 'Le téléchargement s’est coupé : rien n’a changé';
  if (quoi === 'installation') return 'L’installation n’a pas abouti : rien n’a changé';
  if (quoi === 'session') return 'Votre travail n’est pas enregistré : Axolithe ne redémarre pas';
  if (quoi === 'retenue') return `Un antivirus a sans doute retenu la ${version}`;
  if (quoi === 'retour') return `La ${version} n’a pas démarré : la ${installee} est revenue`;
  if (quoi === 'muet') return 'Axolithe n’a pas redémarré : fermez-le, puis rouvrez-le';
  return 'La mise à jour s’est arrêtée : rien n’a changé';
}

/**
 * `version` est-elle plus récente que `installee` ? Un programme de travail (x.y.z-dev) vient avant x.y.z, et n'est jamais
 * plus récent qu'un autre de sa sorte.
 */
export function plusRecente(version, installee) {
  const lire = valeur => {
      const lue = /^(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.-]+)?$/.exec(String(valeur ?? ''));
      return lue && [Number(lue[1]), Number(lue[2]), Number(lue[3]), lue[4] ? 0 : 1];
    },
    [celleCi, celleLa] = [lire(version), lire(installee)];
  if (!celleCi || !celleLa) return false;
  const rang = celleCi.findIndex((nombre, i) => nombre !== celleLa[i]);
  return rang >= 0 && celleCi[rang] > celleLa[rang];
}

/**
 * L'état du bloc après une recherche : « À jour » seulement quand elle a eu sa réponse. Une source muette, ou qui répond une
 * erreur, est « Vérification impossible », sa raison dans la bulle ; une recherche pas encore revenue ne compte pas (`faite`).
 * `refused` : la dernière version n'a pas démarré ici ; `standalone` : cette copie n'a pas été posée par l'installateur, elle
 * n'a rien demandé à personne.
 */
export function ditDeLaRecherche({ available = false, error = '', checked = true, refused = '', standalone = false } = {}, heure = '') {
  const repos = (mot, raison = '') => ({ etat: 'repos', version: '', mot, raison, faite: true });
  if (available) return repos('');
  if (standalone) return { etat: 'sans-installateur', version: '', faite: true };
  if (error) return repos('Vérification impossible', 'Vérification impossible : ' + error);
  if (checked === false) return { ...repos(''), faite: false };
  if (refused) return { etat: 'refusee', version: refused, faite: true };
  return repos('À jour · vérifié à ' + heure);
}
