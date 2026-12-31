Axolithe : un seul programme, avec son installeur, pour Windows et pour Linux. Une version d’essai pour Mac.

- **Le Chat crée.** Images, vidéos, sons, objets 3D et films, demandés en français, avec leurs réglages sous les yeux avant de lancer.
- **Le Studio**, pour tout régler à la main ; la caméra se tourne autour du sujet ; un film se monte plan par plan.
- **Le Lab** fait d'un modèle de chat une version à la taille de votre carte, la plus proche possible de l'original.
- **Un agent** qui lit, écrit et cherche, dans les limites que vous choisissez.
- Tout tourne sur votre ordinateur. Rien ne part ailleurs sans que vous l'ayez choisi.

## Installer

Téléchargez **`{installeur}`** ci-dessous ({taille}) et lancez-le. Windows 64 bits. Pour créer des images et des vidéos sur l'ordinateur, il faut une carte NVIDIA.

Windows peut dire « Windows a protégé votre ordinateur » : l'installeur n'a pas de certificat payant. « Informations complémentaires », puis « Exécuter quand même ».

**Linux et Mac** : prenez `…-linux-x86_64.tar.gz` ou `…-macos-aarch64.dmg` quand ils sont dans la liste des fichiers. Celui du Mac n'a jamais été ouvert sur un vrai Mac par nous : le README dit comment passer le blocage de macOS.

**Vous aviez l'ancienne version, écrite en Node ?** L'installeur retrouve son dossier et reprend vos conversations, vos prises, vos bobines et vos réglages, sans rien y modifier.

{mises-a-jour}

Ce qu'Axolithe sait faire, et la machine qu'il faut : [README]({readme}).

<details><summary>Vérifier le fichier</summary>

SHA-256 de l'installeur, à comparer avec `Get-FileHash` dans PowerShell :

```
{empreinte}
```

`{paquet}` sert aux mises à jour des Axolithe installés : rien à en faire.
</details>
