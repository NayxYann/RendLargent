# Sécurité

## Signaler une faille

Merci de **ne pas** ouvrir d'issue publique. Utilise le signalement privé de
GitHub : onglet **Security** › **Report a vulnerability**
(https://github.com/NayxYann/RendLargent/security/advisories/new).

N'envoie jamais ton fichier `budget.db` ni une sauvegarde : ils contiennent
toutes tes finances.

## Versions suivies

Seule la dernière version publiée reçoit des correctifs.

## Ce que fait RendLargent pour ta sécurité

- **Données locales** : un fichier SQLite dans `%APPDATA%\RendLargent`. Aucun
  serveur, aucune statistique d'usage. Le fichier n'est pas chiffré, et le mot de
  passe d'une session ne le chiffre pas : il en protège l'ouverture dans
  RendLargent.
- **Partage** (facultatif) : les fichiers du dossier partagé sont chiffrés et
  scellés (XChaCha20-Poly1305), avec une clé tirée d'un code de 80 bits que seuls vos
  deux ordinateurs connaissent. Le code est gardé dans `appareil.json`, à côté des
  données. Un budget personnel privé n'y est jamais écrit.
- **Une seule connexion possible** : la lecture de la liste des versions de ce
  dépôt et le téléchargement d'une mise à jour. Rien du budget n'est envoyé. La
  vérification au démarrage se désactive.
- **Mises à jour** : uniquement depuis les Releases de ce dépôt, en HTTPS, avec
  contrôle SHA-256, et seulement quand tu cliques. Chaque fichier publié porte une
  attestation : `gh attestation verify <fichier> --repo NayxYann/RendLargent`.
- **Interface enfermée** : la fenêtre ne peut charger aucun contenu extérieur
  (politique CSP) ni lire un fichier par elle-même. Les chemins viennent toujours
  des boîtes de dialogue de Windows.
- **Sauvegardes vérifiées** : un fichier restauré est contrôlé (origine, intégrité,
  structure) avant de remplacer quoi que ce soit, après une copie de sécurité.
- **Export pour Excel** : un texte qui ressemble à une formule est neutralisé.
- Dépendances surveillées par Dependabot, `cargo deny` et `npm audit`.
