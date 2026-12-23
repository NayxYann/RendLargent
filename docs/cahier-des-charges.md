# Cahier des charges

Application de bureau Windows, en français, locale, pour gérer les finances d'un
couple en séparant les dépenses communes des dépenses personnelles. Priorité :
des calculs fiables. Ensuite : une utilisation simple au quotidien.

## Budget couple

- Revenus de chaque personne (salaire, APL, prime d'activité, autres), différents
  chaque mois.
- Dépenses communes : nom, montant, catégorie, date, **personne qui a payé**,
  récurrente ou ponctuelle. Catégories libres.
- **Répartition proportionnelle** aux revenus retenus. Chaque catégorie de
  revenus peut être retenue ou non.
- Affichage de la part de chacun, de ce que chacun a payé, du solde, et de la
  personne qui doit virer, avec le montant.

Référence : revenus 2 000 € et 1 500 €, dépenses 1 400 € → 57,14 % / 42,86 %, soit
800 € / 600 €. Payé 1 360 € et 40 € → la personne 2 doit 560 €.

## Budget personnel

- Un espace par personne, au choix, à sa couleur et à son nom. Jamais mélangés.
  Celui du conjoint n'a pas besoin d'être rempli.
- **Reste disponible = revenus personnels − participation aux dépenses communes −
  dépenses personnelles.** Référence : 2 000 − 800 − 200 = 1 000 €.

## Mois, historique, statistiques

- Chaque opération appartient à son mois. Consultation, comparaison, correction,
  clôture, réouverture.
- Dépenses récurrentes reconduites sans doublon.
- Graphiques : catégories, évolution, revenus face aux dépenses, répartition,
  comparaison de deux mois.
- Facultatif : vue d'ensemble, épargne et objectifs.

## Données

Sauvegarde, restauration, fonctionnement sans Internet, aucun envoi automatique.

---

# Décisions

Choix faits là où le cahier des charges laissait la place.

## Calculs

- **Centimes entiers** partout. L'arrondi a lieu une seule fois, sur le total : la
  part de la personne 1 est arrondie au centime le plus proche, la personne 2
  prend le reste. La somme des parts est donc toujours le total exact.
- **Aucun revenu retenu** : le prorata n'existe pas. Partage moitié-moitié,
  signalé comme provisoire à l'écran.
- **La participation est la part théorique**, quel que soit le compte débité :
  c'est ce qui évite la double déduction. L'écran « Vérifier avec le compte
  bancaire » montre que les deux raisonnements donnent le même résultat.
- **Virements** : notés à part, ils réduisent le solde du mois et rien d'autre.
  Leur date est libre, car on règle souvent un mois au début du suivant.
- **Soldes d'un mois à l'autre** : ils ne s'additionnent pas en silence. Les autres
  mois non réglés sont rappelés à côté.
- **Revenus personnels** : les revenus du budget couple sont repris
  automatiquement (désactivable ligne par ligne). Un revenu ajouté dans le budget
  personnel n'entre jamais dans la répartition.
- **Un revenu appartient à une personne.** APL versées aux deux : deux lignes.
- **Épargne** : suivie à part. La formule du reste disponible ne change pas ;
  « après épargne » est affiché en plus.

## Mois et récurrences

- Le mois en cours est créé à l'ouverture, avec les mois manqués depuis la
  dernière utilisation (24 au plus). Un mois futur se commence d'un clic.
- Une récurrence copie la **dernière** opération connue (montant corrigé compris)
  et garde le jour voulu : le 31 redevient le 31 après février.
- Un mois déjà créé n'est **jamais modifié en douce**. Une récurrence ajoutée après
  coup dans un mois passé est proposée (« Ajouter » ou « Ignorer »).
- Suppression d'une récurrente : ce mois-ci seulement, ou ce mois-ci et les
  suivants. Les mois déjà enregistrés ne changent pas.
- Le choix des revenus retenus appartient à chaque mois ; un nouveau mois reprend
  celui du précédent.
- Une catégorie qui a servi est masquée au lieu d'être supprimée.
- Un mois clôturé refuse toute écriture, virements et épargne compris.

## Données

- Un fichier SQLite, non chiffré. Copie automatique au premier démarrage du jour,
  refaite à la fermeture ; 14 conservées. Copie de sécurité avant restauration ou
  remise à zéro ; 5 conservées.
- Base illisible : elle est mise de côté, jamais effacée, et une copie est proposée.

## Annuler et rétablir

- Toutes les actions sur le budget, 200 au plus, jusqu'à la fermeture. Les réglages
  et les profils n'en font pas partie.
- L'application se rend au mois concerné. Une ligne modifiée entre-temps n'est
  jamais écrasée : l'annulation est refusée avec une explication.
- Rien n'est effacé de la base : une ligne supprimée est marquée `deleted`.

## Couleurs des personnes

- Douze teintes préparées (claire, sombre, bandeau) plutôt qu'une couleur libre :
  le texte reste lisible partout. Deux personnes ne peuvent pas avoir la même.

## Sessions

- Une session par personne. Sans mot de passe, celle de la dernière personne
  s'ouvre toute seule. Dès qu'un mot de passe existe, l'application demande « Qui
  êtes-vous ? » (sauf sur un ordinateur relié dont la personne n'en a pas).
- Le moteur, pas seulement l'écran, refuse toute lecture sans session et cache le
  budget privé de l'autre : listes, totaux, recherche, historique, export.
- Mot de passe : empreinte Argon2id, cinq essais puis trente secondes d'attente.
  Oublié : un code de secours, affiché une seule fois, le retire.
- **Limite assumée** : le mot de passe n'est pas un chiffrement. Le fichier de
  données reste lisible par qui a accès à la session Windows, et une sauvegarde
  contient tout.

## Partage entre ordinateurs

- Un dossier recopié par iCloud, OneDrive ou un disque réseau. RendLargent ne se
  connecte à aucun de ces services.
- Chaque ordinateur n'écrit que **son** fichier : l'état complet de ce qu'il
  partage, compressé puis chiffré (XChaCha20-Poly1305, clé tirée d'un code de 80
  bits par Argon2id). Un fichier incomplet ou abîmé est ignoré, puis relu.
- **Envoi à la demande** : au clic sur « Envoyer » et à la fermeture, jamais à chaque
  saisie, pour ne pas solliciter iCloud sans arrêt. Chaque saisie reste enregistrée
  aussitôt sur l'ordinateur. Partent d'eux-mêmes, une fois : le premier envoi, la
  préparation d'un nouveau mois, un budget rendu privé et un changement de mot de
  passe. La réception est automatique.
- Fermer avec un dossier inaccessible : l'application prévient et laisse réessayer
  ou fermer. Ce qui n'est pas parti l'est au démarrage suivant.
- Fusion ligne par ligne : la modification la plus récente gagne, quel que soit
  l'ordre d'arrivée. Une ligne modifiée des deux côtés sans que l'un ait vu l'autre
  est signalée à celui qui le constate, avec les deux versions.
- Les opérations reconduites ont un identifiant déduit de la série et du mois : pas
  de doublon. Elles gardent la date de l'opération copiée, donc une vraie saisie
  passe devant. Une récurrence arrêtée d'un côté ne revient pas par l'autre.
- Rejoindre **remplace** le budget de l'ordinateur (copie de sécurité avant). Deux
  budgets commencés séparément ne sont pas additionnés.
- Budget privé : jamais envoyé, et retiré de l'ordinateur de l'autre. Il n'est
  donc pas recopié non plus entre deux ordinateurs d'une même personne. Les noms
  de catégories, eux, restent communs.
- Les deux ordinateurs doivent avoir le même format de base ; sinon l'application
  demande la mise à jour.

## Onglets et fenêtres

- Un onglet est à un seul endroit : dans la fenêtre principale ou dans une fenêtre
  détachée, qui peut en réunir plusieurs. La principale en garde toujours un.
- Glisser un onglet hors de la barre ouvre une fenêtre ; le glisser sur les onglets
  d'une autre fenêtre l'y dépose à l'endroit visé. Une fenêtre cachée derrière une
  autre ne reçoit rien.
- « Remettre avec les autres » et la croix d'une fenêtre détachée ramènent tout le
  groupe : chaque onglet retrouve sa place. Une fenêtre vidée se ferme.
- Fermer la principale ferme l'application ; les groupes reviennent au démarrage.
- Chaque fenêtre a son mois. Une modification se voit aussitôt dans les autres.
- L'ordre et les fenêtres appartiennent à l'ordinateur : ni partagés, ni sauvegardés.

## Premier démarrage et remise à neuf

- Le premier écran ne demande que les prénoms, les couleurs et qui utilise
  l'ordinateur.
- Réinitialiser efface tout sur cet ordinateur après avoir recopié « tout effacer ».
  Une copie de sécurité est gardée, sauf si l'on demande de l'effacer aussi.

## Technique

- Rust pour la logique et la sécurité, Tauri 2 (WebView2, présent dans Windows 11)
  pour une interface soignée et un installeur léger.
- Installation sans droits administrateur, mise à jour en un clic, désinstallation
  « garder mes données » ou « tout supprimer ».
