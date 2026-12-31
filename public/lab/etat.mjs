/**
 * Ce que la page du Lab sait, et ce qui s'en déduit. Un seul endroit change (`changer`), et tous ceux qui montrent quelque chose sont
 * prévenus. Rien ne se dessine ici, rien ne se demande au serveur.
 */

import { Lecon } from './lecon.mjs';

/** Une étude ou une réduction en route : elle attend, ou elle travaille. */
export const enRoute = travail => ['waiting', 'running'].includes(travail?.state);

export class Etat {
  /** Le modèle montré (modele/modele.mjs), ou pourquoi il n'y en a pas : `{ title, said }`. */
  modele = null;
  refus = null;
  /** Les modèles du dossier choisi, quand il en tient plusieurs. */
  choix = null;
  /** Il manque Python pour travailler ce modèle : `{ chemin, reduire }`, tant que l'utilisateur n'a pas choisi. */
  aPreparer = null;
  /** Il a préféré s'en passer : les modèles de chat passent par l'outil du moteur. */
  sansPython = false;
  /** Le nom de celui que le serveur ouvre. */
  lecture = '';
  /** Les fichiers que le serveur connaît, et la mémoire de la première carte, en octets. */
  fichiers = [];
  memoire = 0;
  taille = 0;
  contexte = 0;
  /** La place de ce qui devine les mots suivants se garde sur la carte. */
  devine = true;
  /** L'étude et la réduction, telles que le serveur les dit, avec toutes leurs parties. */
  etude = null;
  travail = null;
  /** L'utilisateur a arrêté l'étude : elle n'est plus montrée, même si le serveur met un instant à finir. */
  arretee = false;
  /** Un modèle vient d'être choisi : la ville se dresse, son étude ne se raconte pas encore. */
  arrive = false;
  /** La partie choisie, par son rang dans `modele.parties`. */
  choisie = -1;
  /** Celle que le clavier montre, tant que la ville a le focus et que rien n'est choisi. */
  visee = -1;
  /** L'utilisateur a pris la caméra. */
  libre = false;
  /** Le classement des versions est ouvert ; il l'est d'office. */
  classement = true;
  /** La phrase de la visite, -1 quand il n'y en a pas. */
  visite = -1;
  /** Ce qui n'a pas marché, dit jusqu'au geste suivant. */
  echec = '';

  #suivent = [];
  /** `faire()` à chaque changement. */
  suivre(faire) {
    this.#suivent.push(faire);
  }
  changer(neufs) {
    Object.assign(this, neufs);
    for (const faire of this.#suivent) faire();
  }

  // ------------------------------------------------------------------------------------------------ ce qui s'en déduit
  get chemin() {
    return this.modele?.file.path ?? '';
  }
  get reduit() {
    return enRoute(this.travail);
  }
  get etudie() {
    return !this.arretee && enRoute(this.etude);
  }
  /** Sans modèle, pendant son étude, prêt à être réduit, pendant sa réduction, ou déjà réduit à cette taille. */
  get phase() {
    if (!this.modele) return 'vide';
    if (this.reduit && this.travail.path === this.chemin) return 'cours';
    if (this.etudie && this.etude.path === this.chemin) return 'analyse';
    return this.place.faite ? 'fini' : 'pret';
  }
  /** Le modèle se transforme : rien ne se règle ni ne se choisit. */
  get occupe() {
    return ['analyse', 'cours'].includes(this.phase);
  }
  /** Ce que donnent la taille et le contexte choisis. */
  get place() {
    return this.modele.tailles(this.contexte).find(une => une.go === this.taille);
  }
  /** La part faite de l'étude, ou de la réduction. */
  get part() {
    const { etude, travail } = this;
    return this.reduit ? (travail.total ? travail.written / travail.total : 0) : this.etudie ? etude.done : 0;
  }
  /** Ce que la version, une fois écrite, apprend de son original ; null : elle n'en est pas là. */
  get lecon() {
    return this.phase === 'cours' && this.travail.learning ? new Lecon(this.travail.learning) : null;
  }
  /** Elle apprend en ce moment : l'utilisateur peut l'arrêter là, en gardant ce qu'elle a appris. */
  get apprend() {
    const { lecon, travail } = this;
    return Boolean(lecon && !lecon.finie && !travail.why);
  }
  /** La version de cette taille est celle qu'Axolithe emploie. */
  get utilisee() {
    return Boolean(this.fichiers.find(un => un.path === this.place.faite)?.used);
  }
  /** Rien à réduire : la carte choisie porte l'original. */
  get entier() {
    return this.place.entier && !this.place.faite;
  }
  /** Le résultat se compare aux versions ordinaires. */
  get comparable() {
    const { modele, place } = this;
    return Boolean(modele.connues.length && place.rang !== null && !this.occupe && place.tient && !this.entier && this.visite < 0);
  }
  /** Le panneau de droite : la partie choisie, sinon le classement ; rien pendant la visite. */
  get panneau() {
    if (!this.modele || this.visite >= 0) return '';
    if (this.choisie >= 0) return 'partie';
    return this.comparable && this.classement ? 'versions' : '';
  }
  /**
   * Ce qui le ferait tenir : une plus grande taille à ce contexte, sinon le plus long contexte qui tienne à cette taille. De préférence là
   * où ses réponses restent proches de l'original.
   */
  get remede() {
    const { modele, taille, contexte } = this,
      proche = une => une?.tient && !une.juste?.under,
      grandes = modele.tailles(contexte).filter(une => une.go > taille && une.tient),
      grande = grandes.find(proche) ?? grandes[0];
    if (grande) return { taille: grande.go };
    const a = tokens => modele.tailles(tokens).find(une => une.go === taille),
      courts = modele.contextes.filter(un => un.permis && un.tokens < contexte && a(un.tokens)?.tient),
      court = courts.findLast(un => proche(a(un.tokens))) ?? courts.at(-1);
    return court ? { contexte: court.tokens } : null;
  }
}
