# Journal des versions

Toutes les évolutions notables de RendLargent sont décrites ici.
Numérotation : `0.0.1`, `0.0.2`… `0.0.9`, puis `0.1.0`. Tout ce qui précède la
`1.0.0` est une alpha. Les notes de chaque Release GitHub sont tirées de ce
fichier.

## [Non publié]

## [0.0.5] — 2026-12-23 · Groupes d'onglets et réglages

### Ajouté

- Plusieurs onglets dans une même fenêtre détachée : glissez un onglet sur ceux
  d'une autre fenêtre, un repère montre où il se posera. On peut aussi le reposer à
  l'endroit voulu dans la fenêtre principale, ou passer par le clic droit.
- « Remettre avec les autres » ramène tous les onglets de la fenêtre d'un seul coup.
  La croix de la fenêtre fait la même chose.
- `Ctrl 1` à `4` change d'onglet aussi dans une fenêtre détachée.

### Modifié

- Réglages : un menu à gauche et une page par sujet (profils, affichage, catégories,
  partage, données et sauvegardes, mises à jour, raccourcis clavier, remise à zéro).
  Une pastille signale un problème de partage ou une mise à jour disponible.

## [0.0.4] — 2026-12-23 · Onglets et envois

### Ajouté

- Onglets à ranger comme dans un navigateur : on les déplace à la souris, et on en
  tire un hors de la barre pour l'ouvrir dans sa propre fenêtre (ou clic droit).
  Deux pages, ou deux mois, côte à côte. L'ordre et les fenêtres sont retrouvés au
  démarrage suivant.
- Bouton « Envoyer » pour le partage entre deux ordinateurs : allumé seulement
  quand des modifications attendent (`Ctrl S`).
- « Réinitialiser » remet l'application à neuf, après une confirmation à recopier.
  Au choix : effacer aussi les copies automatiques, vider aussi le dossier partagé.
- « RendLargent », en haut à gauche, ouvre la page GitHub du projet.

### Modifié

- Le dossier partagé n'est plus réécrit à chaque saisie : l'envoi se fait au clic et
  à la fermeture. Si le dossier est inaccessible au moment de fermer, l'application
  prévient ; après un arrêt brutal, l'envoi se fait au démarrage suivant.
- Le premier écran demande seulement les prénoms.
- Interrupteurs verts et cochés quand ils sont activés, gris sinon.

### Corrigé

- Mot de passe : le curseur est déjà dans le champ, on tape directement.

## [0.0.3] — 2026-12-23 · À deux ordinateurs

### Ajouté

- Partage entre deux ordinateurs : chacun le sien, un seul budget. RendLargent
  dépose les saisies, chiffrées, dans un dossier que vous partagez déjà à deux
  (iCloud Drive, OneDrive, disque réseau). Aucun serveur, aucun compte à créer.
  Réglages › « Partage entre deux ordinateurs ».
- On peut continuer à saisir sans Internet : tout se recopie au retour. Si la même
  ligne a été changée des deux côtés, la plus récente est gardée et l'autre
  version reste proposée.
- Sessions : chacun la sienne, avec un mot de passe facultatif et un code de
  secours en cas d'oubli.
- « Garder mon budget personnel pour moi » : il n'est plus visible par l'autre, et
  n'est pas envoyé dans le dossier partagé.

### Modifié

- Deux ordinateurs qui commencent le même mois ne créent pas de doublon.
- Restaurer une sauvegarde vaut pour les deux ordinateurs quand ils sont reliés.

## [0.0.2] — 2026-12-23 · Chacun sa couleur

### Ajouté

- Budget personnel : un affichage pour chacun, avec le choix entre les deux en
  haut de la page. Le bandeau prend la couleur de la personne et montre son
  prénom en grand.
- Une couleur par personne, à choisir parmi douze (Réglages, ou au premier
  démarrage). Elle est reprise partout : barres, pastilles, graphiques.
- Annuler et rétablir : flèches en haut de l'application, `Ctrl Z` et `Ctrl Y`.
  Tout ce qui touche au budget est concerné, y compris une clôture ou la création
  d'un mois.
- Vue d'ensemble du foyer, ou d'une seule personne.

### Modifié

- Le réglage « suivre le budget du conjoint » disparaît : les deux budgets
  personnels sont toujours là, chacun dans son espace.
- Les données de la 0.0.1 sont converties au premier démarrage.

## [0.0.1] — 2026-12-22 · Premiers comptes

### Ajouté

- Budget couple : revenus de chacun, dépenses communes, répartition
  proportionnelle aux revenus retenus, montant exact à virer et par qui, avec
  l'explication du calcul.
- Choix, mois par mois, des revenus pris en compte dans la répartition (les APL,
  par exemple).
- Virements de régularisation : ils règlent le solde sans compter comme une
  dépense. Les soldes encore dus sur d'autres mois sont rappelés.
- Budget personnel : revenus, dépenses, participation et reste disponible, sans
  double déduction. Le suivi du conjoint est possible, dans un espace séparé.
- Suivi par mois : clôture et réouverture, opérations récurrentes reconduites
  sans doublon, correction d'un mois passé sans effet sur les autres.
- Graphiques par catégorie et par mois, comparaison de deux mois.
- Vue d'ensemble et objectifs d'épargne, tous deux facultatifs.
- Recherche dans tous les mois, filtres, annulation d'une suppression.
- Sauvegarde et restauration, copies automatiques quotidiennes, export pour
  Excel.
- Thème clair ou sombre, mises à jour en un clic, désinstallation en gardant ou
  en supprimant les données.
