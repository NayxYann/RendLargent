# RendLargent

Le budget d'un couple et le budget personnel de chacun, dans une application
Windows simple. Qui doit combien à l'autre, et combien il te reste vraiment à
la fin du mois.

> 🚧 Version alpha. Les calculs sont testés au centime ; l'interface peut encore bouger.

![Budget couple](docs/images/couple.png)

## Ce que fait RendLargent

- **Répartition juste** : les dépenses communes sont partagées selon les revenus
  de chacun, pas moitié-moitié. Tu choisis les revenus qui comptent.
- **Qui vire quoi** : l'application tient compte de qui a réellement payé et
  donne le montant exact du virement.
- **Reste disponible** : revenus − participation − dépenses personnelles, sans
  jamais déduire deux fois une dépense commune.
- **Mois par mois** : les dépenses récurrentes reviennent seules, un mois peut
  être clôturé, l'historique reste.
- **Graphiques, comparaisons, épargne, recherche.**
- **À deux ordinateurs** : le même budget chez chacun, par un dossier partagé
  (iCloud Drive, OneDrive…) où tout est chiffré.
- **Sessions** : un profil et une couleur par personne, mot de passe facultatif,
  budget personnel privé si tu veux.
- **Privé** : tout est dans un fichier sur ton ordinateur. Pas de serveur, pas de
  connexion à la banque.

![Budget personnel](docs/images/perso.png)

## Installer

Télécharge `RendLargent-<version>-windows-setup.exe` dans les
[Releases](https://github.com/NayxYann/RendLargent/releases), puis lance-le.
Windows 10 ou 11, 64 bits, sans droits administrateur.

L'installeur n'est pas signé : Windows SmartScreen peut afficher un
avertissement (« Informations complémentaires » › « Exécuter quand même »).

Pour essayer avec un budget fictif, sans toucher au tien :
`rendlargent.exe --demo`.

## Où sont mes données ?

Dans `%APPDATA%\RendLargent` : `budget.db`, et le dossier `sauvegardes` (une
copie par jour d'utilisation, les 14 dernières). Le fichier n'est pas chiffré :
quelqu'un qui a accès à ta session Windows peut le lire. Pense à enregistrer une
sauvegarde sur un autre support (Réglages › Sauvegarder dans un fichier).

## Partager entre deux ordinateurs

1. Crée un dossier dans iCloud Drive (ou OneDrive) et partage-le avec l'autre
   personne, avec le droit de modifier. Demande à Windows de le garder toujours sur
   l'appareil.
2. Premier ordinateur : Réglages › Partage entre deux ordinateurs › Partager ce
   budget. Choisis ce dossier et note le code.
3. Second ordinateur : installe RendLargent, « Rejoindre un budget partagé », même
   dossier, même code.

Tes saisies partent quand tu cliques sur « Envoyer » et à la fermeture ; celles de
l'autre arrivent toutes seules.

Ne mets jamais `budget.db` lui-même dans un dossier synchronisé.

## Raccourcis

| Touche | Action |
|---|---|
| `Ctrl Z` / `Ctrl Y` | annuler / rétablir |
| `Ctrl S` | envoyer au dossier partagé |
| `Ctrl N` | ajouter une dépense |
| `Ctrl F` | rechercher dans tous les mois |
| `Alt ←` / `Alt →` | mois précédent / suivant |
| `Ctrl 1` à `4` | changer d'onglet |
| `Entrée` / `Échap` | valider / annuler un montant modifié sur place |

## Compiler

Rust stable et Node 22.

```sh
cd ui && npm ci && npm run build && cd ..
cargo run -p rendlargent -- --demo
```

Pour travailler sur l'interface dans un navigateur, avec le vrai moteur :

```sh
cargo run -p rendlargent-core --example serveur -- --demo
cd ui && npm run dev      # http://localhost:5178
```

## Licence

[GPL-3.0-or-later](LICENSE). Icônes [Lucide](https://lucide.dev) (ISC). Polices
Bricolage Grotesque et Hanken Grotesk (SIL Open Font License).
