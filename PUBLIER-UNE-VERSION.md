# Publier une version de SKEMZ

Les collègues reçoivent la mise à jour d'un clic **seulement si** la version est publiée sur GitHub comme « Latest release », avec, pour chaque paquet, son fichier de signature `.minisig`. Sans signature, SKEMZ leur propose seulement de télécharger à la main.

## Une seule fois : la clé de signature

Sur ton Mac :

```sh
brew install minisign
minisign -G
```

- Choisis un mot de passe solide. Il est demandé à chaque signature.
- `minisign -G` écrit deux fichiers :
  - la **clé secrète** dans `~/.minisign/minisign.key` ;
  - la **clé publique** dans `minisign.pub`, dans le dossier courant.
- La clé publique est la 2e ligne de `minisign.pub` (`U0…` avec minisign 2, post-quantique, installé par Homebrew ; `RW…` avec l'ancien minisign). Elle est dans `src/maj.rs` (`CLE_PUBLIQUE`). Elle n'a rien de secret.
- Celle de SKEMZ : identifiant `78F6AE319CF42397`.
- La clé secrète **ne quitte jamais ton ordinateur** : pas dans le dépôt, pas par mail, pas dans une conversation.
  - Fais-en une copie de secours (clé USB rangée, gestionnaire de mots de passe).
  - Si elle est perdue, les postes ne pourront plus se mettre à jour d'un clic. Il faudra une nouvelle clé, intégrée dans une version que chacun installera une fois à la main.
  - Si elle est volée, quelqu'un pourrait publier une fausse mise à jour. Change-la tout de suite, de la même façon.

## À chaque version

1. **Paquets.** Vérifie le numéro dans `Cargo.toml`, puis construis les paquets (`./construire-paquets.sh`). Tu as aussi pu les recevoir tout faits.
2. **Signer** les trois paquets que SKEMZ sait installer, depuis le dossier qui les contient :
   ```sh
   minisign -Sm SKEMZ-0.19.0-Mac.zip SKEMZ-0.19.0-Windows-portable.zip SKEMZ-0.19.0-x86_64.AppImage
   ```
   Cela crée une signature par paquet. **minisign 2 (Homebrew) les nomme `.minisig2`** : renomme-les en `.minisig`. Les SKEMZ 0.18.1 et plus anciens ne cherchent que `<nom du paquet>.minisig` ; la 0.19.0 accepte les deux noms, mais tant qu'un poste a une version plus ancienne, renommer reste obligatoire (et ne gêne jamais) :

   ```sh
   for f in *.minisig2; do mv "$f" "${f%2}"; done
   ```
3. **Vérifier** (facultatif, rassurant) :
   ```sh
   minisign -Vm SKEMZ-0.19.0-Mac.zip -p minisign.pub
   ```
4. **Pousser le code d'abord** (GitHub Desktop : copier les fichiers de `skemz.zip` dans le dossier du dépôt, Commit, puis Push). Sinon la release pointe sur l'ancien code et l'archive « Source code » de GitHub est fausse.
5. **Publier** la release sur GitHub. L'étiquette doit être `v0.19.0`, le même numéro que `Cargo.toml`. Tu peux le faire avec `gh`, depuis le dossier du projet :
   ```sh
   gh release create v0.19.0 --title "SKEMZ 0.19.0" --notes-file NOUVEAUTES-0.19.0.txt \
     SKEMZ-0.19.0-Mac.zip SKEMZ-0.19.0-Mac.zip.minisig \
     SKEMZ-0.19.0-Windows-portable.zip SKEMZ-0.19.0-Windows-portable.zip.minisig \
     SKEMZ-0.19.0-x86_64.AppImage SKEMZ-0.19.0-x86_64.AppImage.minisig \
     SKEMZ-0.19.0-pour-Windows.exe SKEMZ-0.19.0.mcpb
   ```
   Tu peux aussi passer par la page Releases du site.
   - Pas de case « pre-release », pas de brouillon : GitHub ne montre comme « Latest » que les versions publiées.
   - L'installateur Windows et l'extension `.mcpb` servent aux nouvelles installations. La mise à jour automatique utilise le zip portable même pour une installation faite avec l'installateur : elle n'y remplace que `SKEMZ.exe`.
6. **Contrôler** : sur un poste en version précédente, **Fichier > Rechercher une mise à jour**.

## Ce que fait SKEMZ de son côté

- Une fois par jour au plus, au lancement, il lit `https://api.github.com/repos/<dépôt>/releases/latest`. Cette lecture est anonyme. GitHub accepte 60 demandes par heure et par adresse IP, ce qui suffit largement pour une équipe derrière la même connexion.
- Si le numéro est plus grand que le sien, il affiche le petit cadre en bas à droite.
- Sur « Mettre à jour », il télécharge le paquet de son système et sa `.minisig`. Il vérifie la signature avec la clé publique intégrée, puis remplace le programme. Si la signature ne correspond pas, rien n'est installé.
