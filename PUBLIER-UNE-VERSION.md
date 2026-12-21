# Publier une version de SKEMZ

Comme pour Didascalia et Multiview : **GitHub construit, signe et prépare la version en brouillon ; tu la publies d'un clic.** Les collègues reçoivent la mise à jour d'un clic **seulement si** la version est publiée comme « Latest release », avec, pour chaque paquet de mise à jour, son fichier de signature `.minisig`.

## Une seule fois : la clé et le secret GitHub

La clé de signature existe déjà : `~/.minisign/minisign2.key` sur ton Mac (minisign 2, installé par `brew install minisign`). Sa clé publique, identifiant `78F6AE319CF42397`, est inscrite dans SKEMZ (`src/maj.rs`, `CLE_PUBLIQUE`) : tous les SKEMZ installés ne font confiance qu'à elle.

Pour que GitHub signe à ta place, il lui faut une **copie de cette clé sans mot de passe**, rangée dans un secret du dépôt :

1. Dans le Terminal, fais la copie et retire-lui son mot de passe (minisign demande le mot de passe actuel de la clé ; `-W` enregistre la copie sans mot de passe) :
   ```sh
   cp ~/.minisign/minisign2.key ~/skemz-ci.key
   minisign -C -s ~/skemz-ci.key -W
   pbcopy < ~/skemz-ci.key
   ```
2. Sur GitHub, dans le dépôt : **Settings › Secrets and variables › Actions › New repository secret** (sous « Repository secrets »).
   - **Name** : `SKEMZ_CLE_SECRETE`
   - **Secret** : colle (⌘V). Deux lignes : `untrusted comment: …` puis une longue ligne de lettres.
   - **Add secret**.
3. Efface la copie et vide le presse-papiers :
   ```sh
   rm ~/skemz-ci.key
   pbcopy < /dev/null
   ```

Précautions :

- Ne colle jamais cette clé ailleurs : ni dans une conversation, ni dans un fichier du dépôt.
- GitHub ne laisse plus relire un secret. `~/.minisign/minisign2.key` (avec son mot de passe) reste ta seule copie : garde-en une sauvegarde hors du Mac (clé USB rangée, gestionnaire de mots de passe).
- **Quiconque prend la main sur ton compte GitHub peut faire signer une fausse version** par le workflow. Active la double authentification sur le compte, et regarde le brouillon avant de le publier.
- Clé perdue : les postes ne pourront plus se mettre à jour d'un clic. Clé volée : supprime tout de suite le secret. Dans les deux cas, il faut une nouvelle clé, intégrée dans une version que chacun installera une fois à la main.

## Une seule fois : le dossier du dépôt

Le dossier où tu commites doit être un **clone de GitHub fait par GitHub Desktop** (File › Clone Repository › `deliphop/skemz`). Lui seul connaît l'adresse du dépôt (sinon GitHub Desktop propose « Publish repository », qui créerait un second dépôt) et règle les accents des noms de fichiers comme il faut sur un Mac (`core.precomposeunicode`). Jamais un dossier dézippé, ni un dossier copié par-dessus le clone : le zip n'est qu'une source pour la copie ci-dessous.

## À chaque version

1. **Le code** porte le nouveau numéro dans `Cargo.toml` et son fichier `NOUVEAUTES-x.y.z.txt` (le texte de la release). C'est le cas du zip `skemz-x.y.z.zip` que tu reçois.
2. **Copier les sources dans le clone**, avec le Finder, sans commande :
   - Dans GitHub Desktop, vérifier que la barre du haut affiche **Fetch origin** (jamais « Publish repository » : ce dossier-là n'est pas relié à GitHub), puis **Repository › Show in Finder**.
   - Dans cette fenêtre, afficher les fichiers cachés (⌘⇧.), tout sélectionner (⌘A), **désélectionner `.git`** (⌘-clic ; et `.gitattributes` s'il y en a un), puis mettre à la corbeille (⌘⌫). `.git` est le lien avec GitHub : il ne doit jamais partir.
   - Dézipper le zip reçu : il donne un dossier `skemz-x.y.z`, sans `.git`. L'ouvrir, tout sélectionner (⌘A, fichiers cachés compris : `.github` contient les workflows), copier (⌘C), revenir dans le clone, coller (⌘V).
   - Dans GitHub Desktop : relire la liste des changements, Commit, puis **Push origin**. Ne vider la corbeille qu'après le push. Dans l'onglet Actions, **Tests** doit passer au vert (Windows est encore « non bloquant »).
3. **Étiquette** : dans GitHub Desktop, **History**, clic droit sur ce commit › **Create Tag…** › `v0.20.0` (v minuscule, sans espace, même numéro que `Cargo.toml`), puis **Push origin**. Ou, sans étiquette : Actions › **Publier une version** › **Run workflow**.
4. **Attendre** environ 30 minutes que **Publier une version** passe au vert. La page **Releases** montre alors un **brouillon** « SKEMZ 0.20.0 » avec huit fichiers : les cinq paquets et les trois `.minisig` (Mac.zip, Windows-portable.zip, AppImage). Vérifie le texte (tu peux le remplacer par une note plus soignée), coche « Set as the latest release », puis **Publish release**. C'est seulement à ce moment que les SKEMZ installés voient la version.
5. **Contrôler** : sur un poste en version précédente, **Fichier > Rechercher une mise à jour**.

## Si l'action Publier une version échoue

Ouvre-la : le détail de l'étape en rouge dit pourquoi. Les cas connus, dont ceux appris sur Multiview et Didascalia :

| Symptôme | Cause | Que faire |
|---|---|---|
| « Secret SKEMZ_CLE_SECRETE absent » | Secret jamais déposé, ou dépôt recréé | Le déposer (plus haut) |
| « minisign n'a pas pu signer » | La copie déposée a encore un mot de passe | Refaire la copie avec `minisign -C … -W`, remplacer le secret |
| « La signature … ne correspond pas à la clé de SKEMZ » | Le secret contient une autre clé que celle de SKEMZ | Redéposer la copie de `~/.minisign/minisign2.key` |
| Rien ne démarre après l'envoi d'une étiquette | Étiquette restée sur l'ordinateur, ou envoyée avec le tout premier commit du dépôt | Actions › Publier une version › **Run workflow** |
| « L'étiquette … ne correspond pas à Cargo.toml » | Étiquette créée avec un autre numéro | Supprimer l'étiquette (sur GitHub et dans GitHub Desktop), la recréer au bon numéro |
| « NOUVEAUTES-x.y.z.txt manque » | Fichier des nouveautés oublié | L'ajouter, pousser, relancer |
| Une relance refait une erreur déjà corrigée | **Re-run** rejoue l'ancien commit, avec ses anciens fichiers | Pousser la correction, puis **Run workflow** depuis la branche |
| « v… est déjà publiée » | Le numéro de `Cargo.toml` n'a pas changé depuis la dernière version | Monter le numéro |

Relancer **Run workflow** pour un même numéro complète le brouillon existant (les fichiers sont remplacés), tant qu'il n'est pas publié.

## À la main, si GitHub ne peut pas signer

Construire les paquets (`./construire-paquets.sh` sur Linux, ou les télécharger d'un brouillon), puis, sur ton Mac, depuis le dossier qui les contient :

```sh
F=(SKEMZ-0.20.0-Mac.zip SKEMZ-0.20.0-Windows-portable.zip SKEMZ-0.20.0-x86_64.AppImage)
minisign -Sm "${F[@]}"
ok=1
for f in "${F[@]}"; do
  minisign -Vm "$f" -x "$f.minisig2" -P U0yXI/ScMa72eNiicG9PguwBNMeCV8uL/clfPQEOp1syiQfIxzmtIVpV || ok=0
done
[ $ok = 1 ] && for f in "${F[@]}"; do mv "$f.minisig2" "$f.minisig"; done
ls -l SKEMZ-0.20.0-*.minisig*
```

- Le mot de passe est demandé une fois pour les trois. Attendu : trois fois `Signature and comment signature verified`, puis trois `.minisig` d'environ 10 Ko. Si une vérification échoue, rien n'est renommé : ne pas publier.
- minisign 2 nomme ses signatures `.minisig2` ; les SKEMZ 0.18.1 et plus anciens ne cherchent que `.minisig` (la 0.19.0 et après acceptent les deux). Tant qu'un poste a une version plus ancienne, renommer reste obligatoire.

Puis déposer les trois `.minisig` dans le brouillon et publier, ou tout envoyer d'un coup avec `gh`, depuis le dossier du projet :

```sh
gh release create v0.20.0 --title "SKEMZ 0.20.0" --notes-file NOUVEAUTES-0.20.0.txt \
  SKEMZ-0.20.0-Mac.zip SKEMZ-0.20.0-Mac.zip.minisig \
  SKEMZ-0.20.0-Windows-portable.zip SKEMZ-0.20.0-Windows-portable.zip.minisig \
  SKEMZ-0.20.0-x86_64.AppImage SKEMZ-0.20.0-x86_64.AppImage.minisig \
  SKEMZ-0.20.0-pour-Windows.exe SKEMZ-0.20.0.mcpb
```

- Pas de case « pre-release » : GitHub ne montre comme « Latest » que les versions publiées.
- L'installateur Windows et l'extension `.mcpb` servent aux nouvelles installations. La mise à jour automatique utilise le zip portable même pour une installation faite avec l'installateur : elle n'y remplace que `SKEMZ.exe`.

## Ce que fait SKEMZ de son côté

- Une fois par jour au plus, au lancement, il lit `https://api.github.com/repos/<dépôt>/releases/latest`. Cette lecture est anonyme. GitHub accepte 60 demandes par heure et par adresse IP, ce qui suffit largement pour une équipe derrière la même connexion.
- Si le numéro est plus grand que le sien, il affiche le petit cadre en bas à droite.
- Sur « Mettre à jour », il télécharge le paquet de son système et sa `.minisig`. Il vérifie la signature avec la clé publique intégrée, puis remplace le programme. Si la signature ne correspond pas, rien n'est installé.
