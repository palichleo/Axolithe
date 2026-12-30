/**
 * La ville suit ce que la page sait : elle se bâtit pour un modèle, s'éclaire pendant son étude, prend la taille choisie, et la caméra
 * voyage d'elle-même jusqu'à ce que l'utilisateur la prenne. Elle s'ouvre quand la page se montre, et rend la carte graphique dès qu'elle
 * se cache.
 */
import { eclairer } from './eclairage.mjs';
import { Plat } from './plat.mjs';
import { Scene } from './scene/scene.mjs';

/** Ce que dure l'arrivée, puis l'onde d'un texte lu et celle d'une version que l'on prend, en millisecondes. */
const ARRIVEE = 2800,
  TEXTE = 1400,
  PRISE = 1900,
  /** Une leçon : le texte traverse la ville, puis sa correction revient ; ce que dure l'aller, et de combien de couches elles débordent. */
  LECON = 3200,
  ALLER = 0.4,
  BORD = 9,
  /** Une onde avance dix fois par seconde ; la carte adoucit entre deux. */
  PAS = 100,
  /** Une couche après l'autre : ce que chacune attend de plus, en secondes. */
  SE_DRESSE = 0.028,
  TOMBE = 0.016;

export class Ville {
  /** Ce qui la montre : la scène, ou les barres à plat ; null quand la page est cachée. */
  vue = null;
  /** La tour dont parle la visite. */
  visitee = -1;
  #batie = '';
  #phase = '';
  #pose = '';
  /** Le modèle qui arrive, et l'horloge de son arrivée. */
  #arrivee = { chemin: '', horloge: 0 };
  #horloge = 0;
  /** L'heure où chaque onde est partie ; 0 : aucune. */
  #ondes = { texte: 0, prise: 0 };
  /** L'heure où la version a commencé d'apprendre ; 0 : elle n'apprend pas. */
  #lecon = 0;
  #lu = 0;

  /** `cadre()` : le rectangle libre, en pixels. `nommer(k, x, y)` : la tour sous la souris, -1 quand il n'y en a plus. */
  constructor(boite, etat, { cadre, nommer }) {
    Object.assign(this, { boite, etat, cadre, nommer });
  }

  ouvrir() {
    if (this.vue) return;
    const { etat } = this;
    this.vue =
      Scene.ouvrir(this.boite, {
        cadre: this.cadre,
        survol: this.nommer,
        clic: k => {
          if (etat.occupe || etat.visite >= 0) return;
          this.nommer(-1);
          etat.changer({ choisie: k === etat.choisie ? -1 : k, libre: false });
        },
        main: () => {
          if (!etat.libre && etat.visite < 0) etat.changer({ libre: true });
        },
        perdue: () => this.#aPlat(),
      }) ?? new Plat(this.boite);
    this.montrer();
  }
  fermer() {
    this.vue?.fermer();
    this.vue = null;
    this.#batie = this.#pose = '';
    clearInterval(this.#horloge);
    this.#horloge = 0;
  }
  /** La carte graphique ne revient pas : les mêmes bits, sans elle. */
  #aPlat() {
    this.fermer();
    this.vue = new Plat(this.boite);
    // (Toute la page l'apprend : la visite, qui vole, s'arrête là.)
    this.etat.changer({});
  }

  /** Le nom de la tour que le clavier montre, au-dessus d'elle. */
  nommerLaVisee() {
    const { visee, choisie } = this.etat;
    if (visee >= 0 && choisie < 0) this.nommer(visee, ...this.vue.ou(visee));
  }
  /** Une onde traverse la ville : la version que l'on vient de prendre. */
  saluer() {
    this.#ondes.prise = performance.now();
    this.montrer();
  }

  montrer() {
    const { etat } = this;
    this.#suivreLArrivee();
    if (!this.vue || !etat.modele) return;
    this.#batir();
    this.#ecouterLesTextes();
    this.#eclairer();
    this.vue.choisir(this.#montree() ?? etat.choisie);
    if (etat.visite >= 0 || etat.libre) this.#pose = '';
    else this.#regarder();
    this.vue.remuer();
  }

  /** La tour que la visite ou le clavier montre du doigt ; null : aucune. */
  #montree() {
    const { visite, choisie, visee } = this.etat;
    if (visite >= 0) return this.visitee;
    return choisie < 0 && visee >= 0 ? visee : null;
  }
  /** Une ville par modèle : relu après son étude, c'est la même. */
  #batir() {
    const { modele, phase } = this.etat,
      { parties, couches, file } = modele,
      cle = [file.path, parties.length, couches].join('|');
    // (Des poids sans couches qui se répètent : rien à bâtir, et la ville d'avant ne reste pas.)
    this.boite.hidden = !parties.length;
    if (cle === this.#batie || !parties.length) return;
    this.#batie = cle;
    this.#pose = '';
    this.vue.batir(parties, couches);
    if (phase === 'analyse' && this.etat.arrive) this.vue.arriver();
  }
  /** La ville se dresse un instant avant que l'étude se raconte. */
  #suivreLArrivee() {
    const { arrive, chemin } = this.etat,
      attendu = arrive ? chemin : '';
    if (attendu === this.#arrivee.chemin) return;
    clearTimeout(this.#arrivee.horloge);
    const dure = this.vue?.vole && !this.vue.calme ? ARRIVEE : 0;
    this.#arrivee = { chemin: attendu, horloge: attendu && setTimeout(() => this.etat.changer({ arrive: false }), dure) };
  }
  /** Chaque texte lu traverse le modèle, s'il n'y en a pas déjà un en route. */
  #ecouterLesTextes() {
    const { phase, etude, arrive } = this.etat,
      lu = phase === 'analyse' && !arrive && etude.step === 'texts' ? etude.n : 0;
    if (lu > this.#lu && !this.#ondes.texte) this.#ondes.texte = performance.now();
    this.#lu = lu;
  }
  /** Où en est une onde, en couches ; null quand elle est sortie. */
  #onde(nom, dure) {
    if (!this.#ondes[nom] || this.vue.calme) return null;
    const { couches } = this.etat.modele,
      part = (performance.now() - this.#ondes[nom]) / dure;
    if (part < 1) return part * (couches + 8) - 1;
    this.#ondes[nom] = 0;
    return null;
  }
  /** Où en est la leçon : le texte qui va, ou la correction qui revient ; null : elle n'apprend pas. */
  #enLecon() {
    const { apprend, lecon, modele } = this.etat;
    this.#lecon = apprend ? this.#lecon || performance.now() : 0;
    if (!apprend || this.vue.calme) return null;
    const ici = ((performance.now() - this.#lecon) / LECON) % 1,
      chemin = modele.couches + BORD,
      { reste } = lecon;
    return ici < ALLER
      ? { va: (chemin * ici) / ALLER - BORD / 3, vient: null, reste }
      : { va: null, vient: modele.couches + BORD / 2 - (chemin * (ici - ALLER)) / (1 - ALLER), reste };
  }
  #eclairer() {
    const { etat, vue } = this,
      { modele, phase, arrive } = etat;
    if (!modele.parties.length) return;
    const ondes = { texte: this.#onde('texte', TEXTE), onde: this.#onde('prise', PRISE), lecon: this.#enLecon() },
      { tours, essayee } = eclairer(etat, { ...ondes, montree: this.#montree() }),
      attend = arrive ? SE_DRESSE : this.#phase === 'analyse' && phase !== 'analyse' ? TOMBE : 0;
    tours.forEach((tour, k) => vue.regler(k, { ...tour, retard: modele.parties[k].couche * attend }));
    vue.essayer(essayee);
    this.#phase = phase;
    const passe = Object.values(ondes).some(onde => onde !== null);
    if (passe && !this.#horloge) this.#horloge = setInterval(() => (this.#eclairer(), vue.remuer()), PAS);
    if (passe || !this.#horloge) return;
    clearInterval(this.#horloge);
    this.#horloge = 0;
  }

  /** La caméra voyage d'elle-même : autour pendant l'étude, le long des couches qui s'écrivent, devant la ville qui apprend, puis le résultat. */
  #regarder() {
    const { vue, etat } = this,
      { phase, part, arrive, choisie, modele } = etat;
    if (!vue.vole || !modele.parties.length) return;
    if (etat.occupe) this.#pose = '';
    if (phase === 'analyse')
      return vue.regarder({ tour: -74 + 40 * part, pente: arrive ? 20 : 30 + 10 * Math.sin(part * 3.1), pres: 1, x: null }, arrive ? 1.5 : 0.9);
    if (etat.lecon) return vue.regarder({ tour: -64 + (12 * etat.lecon.pas) / etat.lecon.bout, pente: 26, pres: 1, x: null }, 1.3);
    if (phase === 'cours') {
      const { originale, fond } = vue.tours,
        ici = Math.min(modele.couches, part * (modele.couches + 1) + 1.5);
      return vue.regarder({ tour: -68, pente: 25, pres: 2.1, x: ici, y: (originale * 3) / 16, z: fond / 2 }, 1.5);
    }
    // (Prêt ou réduit, c'est la même vue : seule une autre partie la change.)
    if (this.#pose === String(choisie)) return;
    this.#pose = String(choisie);
    if (choisie >= 0) vue.approcher(choisie);
    else vue.regarder({ tour: -57, pente: 24, pres: 1, x: null }, 1.9);
  }
}
