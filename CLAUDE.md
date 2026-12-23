# RendLargent — notes pour reprendre le travail

Budget de couple et budget personnel pour Windows : Rust (calculs, SQLite) +
Tauri 2, interface Svelte 5. Le propriétaire (NayxYann) écrit en français :
réponses, textes de l'interface, messages de commit et documentation **en
français**. L'interface vouvoie, la documentation tutoie.

## À lire d'abord

- `docs/cahier-des-charges.md` : **la référence**, avec les règles de calcul et les
  décisions prises. Toute décision nouvelle y est reportée.
- `docs/feuille-de-route.md` : ce qui est fait, ce qui vient ensuite.

## Organisation

- `crates/rendlargent-core` : tout ce qui touche à l'argent. `calc.rs` (fonctions
  pures), `store.rs` (base, mois, récurrences), `journal.rs`
  (historique des modifications), `sync.rs` (partage par dossier), `secret.rs`
  (chiffrement), `backup.rs`, `api.rs` (porte
  d'entrée unique), `update.rs`, `demo.rs` (budget fictif).
- `crates/rendlargent` : les fenêtres (`windows.rs` : principale et onglets
  détachés), fichiers, mises à jour, désinstallation.
- `ui/` : l'interface. **Elle ne calcule pas** le budget : elle affiche ce que le
  moteur renvoie. Types dans `ui/src/lib/types.ts`, reflet de `model.rs`.
- `packaging/windows/` : installeur Inno Setup et son essai réel (`essai.ps1`).

## Règles de travail

- Une branche + une PR par chantier ; fusion quand la CI est verte. Pas de push
  direct sur `main`.
- Avant de pousser : `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --all`, puis dans `ui/` : `npm run check`, `npm run build`, `npm test`.
- Les montants sont des centimes entiers (`i64`). Jamais de `f64` pour de l'argent.
- Un calcul qui change = un scénario dans `tests/scenarios.rs`.
- Base : une colonne ou une table en plus = nouvelle valeur de `SCHEMA`, une
  migration dans `Store::init` et un test avec un fichier de l'ancienne version.
  Ne jamais modifier `SCHEMA_V1` ni `SCHEMA_V2`. Toute table du budget est déclarée
  dans `journal::TABLES` (annuler / rétablir en dépend).
- Le format de `sync.rs` est lu par une autre version de l'application, sur un autre
  ordinateur : changer le schéma ou `Snapshot` impose de réfléchir aux deux sens.
  `tests/partage.rs` simule plusieurs ordinateurs ; toute règle de fusion y a son cas.
- Le dossier partagé n'est écrit que si `sync.send` est vrai. Une action automatique
  qui crée des lignes doit appeler `sync_prepared`, sinon elle ne partirait jamais.
- `ui/tests/windows.mjs` pilote l'application installée, sur Windows, dans la CI.
- Une nouvelle commande de lecture s'ajoute à `READS` (`main.rs`) et doit filtrer `hidden` (budget privé) dans `api.rs`.
- Jamais de `DELETE` sur une table du budget : `deleted = 1`. Un identifiant se crée
  avec `journal::new_id()`.
- Jamais de données réelles dans le dépôt, il est public : captures avec `--demo`.
- Version : `0.0.1` … `0.0.9`, puis `0.1.0` … `0.9.9`, puis `1.0.0` (sortie
  officielle). Les 0.x s'appellent « Alpha » et sortent en « pre-release ».
- Publier : dans une PR « Alpha X.Y.Z : nom », renommer « Non publié » en
  `## [X.Y.Z] — AAAA-MM-JJ · Nom` (et recréer « Non publié » vide), changer la
  version dans `Cargo.toml` (et `Cargo.lock`). **La fusion dans `main` publie** :
  `release.yml` construit, essaie l'installeur sur Windows, puis crée
  l'étiquette et la Release.
- `RendLargent-<version>-windows-setup.exe` et `SHA256SUMS.txt` sont lus par
  `update.rs` : ne pas changer ces noms sans changer le code.
- L'identifiant `io.github.nayxyann.rendlargent`, l'`AppId` de l'installeur et
  le dossier `%APPDATA%\RendLargent` ne changent plus.
