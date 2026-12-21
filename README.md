# SKEMZ

Schémas techniques (flux de signal, câblage, régie) sur un tableau blanc local, écrit en Rust avec egui. Pas de compte, pas de cloud, pas de serveur : SKEMZ fonctionne entièrement sans réseau. Le réseau ne sert qu'à une seule chose, facultative : vérifier et télécharger les mises à jour. Sans connexion, rien ne change, rien ne bloque, aucun message d'erreur.

SKEMZ s'appelait « Tableau » jusqu'à la version 0.5.

## Installer sur macOS

1. Installer les outils de compilation d'Apple (une seule fois) :
   ```sh
   xcode-select --install
   ```
2. Installer Rust (une seule fois) :
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
   Puis fermer et rouvrir le Terminal.
3. Dans le dossier du projet :
   ```sh
   ./creer-app-mac.sh
   ```
   La première compilation prend quelques minutes (téléchargement et compilation des dépendances). Elle produit `SKEMZ.app`, à glisser dans `/Applications`.

Pour lancer sans créer l'app : `cargo run --release`.

## Partager avec des collègues (Mac, Windows, Linux)

Les versions à distribuer, une par système :

| Fichier | Pour | Comment |
|---|---|---|
| `SKEMZ-x.y.z-pour-Windows.exe` | Windows 10/11 64 bits | Installateur sans droits administrateur : menu Démarrer, bureau, double-clic sur un `.board`, désinstallation dans Paramètres |
| `SKEMZ-x.y.z-Windows-portable.zip` | Windows, sans installation (clé USB) | `SKEMZ.exe` à lancer tel quel |
| `SKEMZ-x.y.z-x86_64.AppImage` | Ubuntu 20.04+, Debian 10+, Fedora 29+… (PC x86_64) | Un seul fichier : le rendre exécutable, double-clic |
| `SKEMZ-x.y.z-Mac.zip` | Mac Intel et Apple Silicon, macOS 11+ | `SKEMZ.app` à glisser dans Applications |

Chaque paquet contient un guide en français pour le collègue (sources dans `distribution-guides/`). L'app n'étant pas signée (c'est payant chez Apple et Microsoft), macOS et Windows affichent un avertissement au premier lancement ; le guide explique comment passer outre.

On transmet les fichiers par mail, disque partagé ou clé USB, ou on les publie sur GitHub : dans ce cas, SKEMZ propose lui-même la mise à jour aux collègues (voir **Mises à jour**).

**Les construire.** Trois chemins :

- **Par GitHub (la façon normale depuis la 0.20, comme pour Didascalia et Multiview)** : pousser une étiquette `v0.20.0` (ou Actions > **Publier une version** > **Run workflow**). Les machines de GitHub lancent les tests, construisent les cinq fichiers (le Mac sur un vrai Mac, sans kit SDK à récupérer), signent les paquets de mise à jour avec la clé rangée dans le secret `SKEMZ_CLE_SECRETE`, et rangent le tout dans une release **brouillon**, invisible des collègues jusqu'à ce qu'on la publie (voir `PUBLIER-UNE-VERSION.md`). À chaque envoi de code, l'action **Tests** lance aussi les tests sur Mac, Windows et Linux : coche verte ou croix rouge à côté du commit.
- **Depuis Linux, les quatre d'un coup** : `./construire-paquets.sh` (prérequis en tête du script : zig, cargo-zigbuild, nsis, windres, llvm, rcodesign, appimagetool). Pour le Mac, il faut un kit `MacOSX*.sdk` (variable `SDKROOT`). Ce kit fait partie de Xcode, dont la licence en réserve l'usage aux Mac : c'est une zone grise, à toi de voir. La version Mac ainsi produite est signée « ad hoc » comme celle faite sur un Mac.
- **Depuis un Mac** : `./construire-tout.sh` (ou `./construire-tout.sh windows`…) produit des archives `.zip`/`.tar.gz` plus simples (pas d'installateur Windows, pas d'AppImage, pas d'extension). Le premier lancement installe les cibles Rust et `zig` et prend une dizaine de minutes. Pour publier une version, préférer GitHub.

## Utilisation

| Action | Comment |
|---|---|
| Outils | Barre du haut, ou touches **V** sélection, **S** post-it, **R** rectangle, **O** ellipse, **T** texte, **G** tableau, **A** flèche |
| Créer | Clic (taille par défaut) ou glisser (taille libre) avec l'outil choisi |
| Texte libre | Double-clic dans le vide |
| Éditer un texte | Double-clic sur l'élément, ou **Entrée** quand il est sélectionné. **Échap** pour terminer |
| Mise en forme | Sélectionner une ou plusieurs formes (ou éditer) : une barre apparaît au-dessus. Police, taille, gras, italique, souligné, barré, alignement. Le style s'applique à tout le texte de la forme. **Cmd+B / Cmd+I / Cmd+U** marchent aussi pendant la frappe |
| Listes | Taper `- ` (ou `* `) en début de ligne crée une puce. **Entrée** continue la liste, **Entrée** sur une puce vide en sort. **Tab / Maj+Tab** changent le niveau (• ◦ ▪). Boutons **• Liste** et **1. Liste** dans la barre ; les numéros se recalculent seuls |
| Importer une image | **Fichier > Importer une image…** (**Maj+Cmd+K**) ou glisser un fichier PNG, JPEG ou SVG depuis le Finder. L'image est enregistrée dans le fichier `.board`. Redimensionner garde les proportions (**Maj** pour les libérer). Une image qui a des connecteurs se règle librement, sans jamais être déformée (**Maj** : proportions) |
| Tableau | Outil **Tableau** (**G**) : un clic crée un tableau de 3 × 3 prêt à remplir. Ou copier des cases dans Excel, Numbers ou Google Sheets puis **Cmd+V** sur le schéma. Voir la section dédiée plus bas |
| Bibliothèque | Bouton **Bibliothèque** (ou **Cmd+L**) : panneau à droite avec des symboles prêts (caméras, mélangeur, matrice, projecteur…). **Clic** sur une vignette : posée au centre de la vue. **Glisser** une vignette : posée là où tu lâches. Clic droit : renommer, afficher dans le dossier, supprimer. Voir la section dédiée plus bas |
| Exporter en PDF | **Fichier > Exporter en PDF…** (**Cmd+E**). Format ajusté au contenu, A4 ou A3, orientation, tout le tableau ou seulement la sélection. Le PDF est vectoriel : texte sélectionnable, logos SVG nets |
| Forme suivante | Survoler une forme ou une image fait apparaître 4 **+**. Clic : crée la forme suivante de ce côté, reliée par une flèche, prête à écrire. Glisser depuis un **+** : relie à l'élément visé, ou crée une forme là où tu lâches. Depuis une image, la forme créée est un rectangle standard |
| Relier | Outil flèche : glisser d'un élément à un autre. La flèche suit les éléments |
| Style de lien | Les liens sont coudés et choisissent seuls leurs côtés d'attache. Sélectionner un lien affiche dans la barre **Coudé / Droit**, puis les pointes : **→** (le signal va dans ce sens), **↔** (dans les deux sens) ou **—** (simple trait, quand il n'y a pas de sens : réseau, alimentation, intercom), **Pointillé** (sans fil, secours) et **Inverser** (échange départ et arrivée, ports de la fiche compris). Le lien suivant reprend les dernières pointes et le dernier trait choisis ; un embranchement reprend ceux de sa flèche mère |
| Déplacer un bout de flèche | Sélectionner la flèche, glisser le rond à son départ ou à sa pointe. Lâché **près d'un bord** : fixé à cet endroit précis (aimant au milieu du côté). Lâché **au centre d'une forme** : côté automatique. Lâché **sur une autre flèche** : embranchement. Lâché **dans le vide** : bout libre |
| Ajuster le tracé | Glisser les petites poignées au milieu des segments : le couloir se décale, des coudes s'ajoutent si besoin. **Route auto** dans la barre revient au tracé automatique |
| Embranchement | Outil flèche (ou **Option**+glisser) en partant d'une flèche existante. La branche garde la couleur de sa mère ; un point marque la jonction |
| Étiquette de flèche | **Entrée** quand elle est sélectionnée, ou bouton **Étiquette**. **Entrée** ou **Échap** pour terminer |
| Fiche d'un objet ou d'une flèche | Double-clic sur le symbole ou sur la flèche (voir « Fiches ») |
| Sélection multiple | **Maj**+clic, ou glisser dans le vide (lasso) |
| Repères | En déplaçant un bloc, il se cale sur les bords et centres des autres (lignes roses) et sur des **écarts égaux** (écart affiché en rose) : entre deux blocs, ou pour prolonger une série régulière. Le redimensionnement se cale aussi. **Cmd** maintenu : déplacement libre |
| Aligner / répartir | Avec 2 blocs ou plus sélectionnés, la barre propose : aligner à gauche, au centre, à droite, en haut, au milieu, en bas. Avec 3 ou plus : **répartir** horizontalement ou verticalement (écarts égaux, les blocs des extrémités ne bougent pas) |
| Redimensionner | Poignée en bas à droite de l'élément sélectionné |
| Couleur | Pastilles de la barre : s'appliquent à la sélection et aux prochains éléments |
| Opacité | Menu **Opacité** de la barre au-dessus de la sélection : **fond**, **contour** et **texte** réglables séparément, de 0 à 100 % (pour une image : son opacité). Pratique pour une zone « Régie » ou « Plateau » en fond, texte bien lisible. **Tout opaque** remet à 100 % |
| Ordre des calques | Menu **Ordre** : **Premier plan** (**Cmd+Maj+]**), **Avancer** (**Cmd+]**), **Reculer** (**Cmd+[**), **Arrière-plan** (**Cmd+Maj+[**). Avancer et reculer passent le bloc au-dessus (ou en dessous) du bloc qu'il chevauche. Déplacer un bloc ne change pas son plan |
| Déplacer la vue | Défilement deux doigts, **Espace**+glisser, ou clic droit/milieu+glisser |
| Zoom | Pincer, ou **Cmd**+molette. **Cmd+0** = 100 %, **Cmd+1** = tout voir |
| Supprimer | **Retour arrière** ou **Suppr** |
| Annuler / Rétablir | **Cmd+Z** / **Maj+Cmd+Z** |
| Dupliquer | **Cmd+D** |
| Copier / Coller | **Cmd+C** / **Cmd+V**, y compris avec les autres apps : coller du texte venu d'ailleurs crée un post-it |
| Déplacer finement | Flèches du clavier (**Maj** = pas de 10) |
| Fichier | **Cmd+N** nouveau, **Cmd+O** ouvrir, **Cmd+S** enregistrer, **Maj+Cmd+S** enregistrer sous |

## Tableaux

Un tableau se comporte comme un bloc : il se déplace, se relie par des flèches, a ses « + » et se cale sur les repères.

- **Remplir** : double-clic sur une case (ou **Entrée** quand le tableau est sélectionné). **Tab** passe à la case suivante ; Tab dans la dernière case ajoute une ligne. **Maj+Tab** recule, **Entrée** descend, **Échap** termine.
- **Coller depuis un tableur** : sur le schéma, crée un nouveau tableau ; dans une case en cours d'édition, remplit à partir de cette case (et agrandit le tableau si besoin). Une colonne copiée seule (sans tabulation) se colle seulement de cette seconde façon : sur le schéma, elle deviendrait un post-it.
- **Copier vers un tableur** : sélectionner le tableau, **Cmd+C**, puis coller dans Excel : les valeurs arrivent dans les cases.
- **Lignes et colonnes** : avec le tableau sélectionné, la barre propose **+ Ligne**, **+ Colonne**, **− Ligne**, **− Colonne** (par rapport à la dernière case cliquée) et **En-tête** (première ligne en titres). Glisser le bord d'une colonne change sa largeur ; la poignée du coin élargit toutes les colonnes. La hauteur des lignes suit le texte.
- **Mise en forme** : police, taille, gras, italique… s'appliquent au tableau entier. Sans alignement choisi, les nombres sont à droite et le texte à gauche.

**Calculs.** Une case qui commence par `=` est une formule :

| Exemple | Résultat |
|---|---|
| `=B2*C2` | produit de deux cases (colonnes en lettres, lignes à partir de 1, en-tête compris, comme dans Excel) |
| `=(B2+B3)/2` | les 4 opérations et les parenthèses |
| `=SOMME(C2:C8)` | aussi `MOYENNE`, `MIN`, `MAX`, `NB` (nombre de cases chiffrées), ou leurs noms anglais `SUM`, `AVERAGE`, `COUNT` |
| `=SOMME(B2;B5;10)` | plusieurs arguments, séparés par `;` |
| `=C2*7,7%` | décimales avec `,` ou `.`, pourcentages |

Les nombres se lisent comme on les écrit : `1'200.50`, `1 200,50`, `CHF 300.–`, `12 %`. Un résultat s'affiche en écriture suisse (`8'400.50`), avec 2 décimales s'il n'est pas entier. Une erreur s'affiche en rouge : `#REF!` (case inexistante ou supprimée), `#DIV/0!`, `#CYCLE!` (formule qui dépend d'elle-même), `#VALEUR!` (texte dans un calcul), `#NOM?` (fonction inconnue), `#ERREUR!` (formule mal écrite).

Ajouter ou supprimer une ligne ou une colonne met les formules à jour, comme Excel. En plus : une ligne ajoutée juste sous la dernière ligne d'une somme placée plus bas entre dans la somme (le cas « ajouter un appareil au-dessus du total »).

## Fiches des objets et des flèches

**Double-clic sur un objet** (un symbole de la bibliothèque ou une image) : sa **fiche** s'ouvre. Pour un rectangle, une ellipse ou un post-it, le double-clic édite le texte ; la fiche est dans la barre au-dessus du bloc (**Fiche…**).

| Champ | Remarque |
|---|---|
| Nom | Facultatif. Vide : « Modèle N », par exemple « Caméra PTZ 2 ». Le numéro commence à 1 pour chaque modèle, il est donné à la pose puis ne bouge plus (supprimer la caméra 2 ne renumérote pas la 3). Une copie reçoit le numéro libre suivant. |
| Fabricant, Modèle | Le modèle est pré-rempli avec le nom du symbole. Le changer (« AW-UE150 ») change le nom par défaut. |
| Emplacement | Régie, plateau cour… |
| Entrées, Sorties, Prises réseau | Nombre de connecteurs dessinés à gauche, à droite et en haut (voir plus bas). |
| Cartes réseau | Bouton **+ Ajouter une carte réseau** : une carte par réseau (Dante primaire, Dante secondaire, contrôle…), chacune avec son nom, son **réseau**, son adresse IP, son masque, sa passerelle, ses DNS, son VLAN, son adresse MAC et ses **ports** TCP/UDP (`53000/udp, 80/tcp` : OSC, page web… ; le protocole est facultatif). Contrôlés à la saisie : IPv4, masque `255.255.255.0` ou `/24`, plusieurs DNS séparés par des virgules, MAC `00:1A:2B:3C:4D:5E`. **Retirer** enlève une carte. |
| N° de série, Prix (CHF), Notes | Le prix est un prix unitaire, écrit comme on veut (`1'250`, `1250.50`). |
| Code-barre, Réf. GDM | L'étiquette d'inventaire et l'identifiant de l'appareil dans GDM, remplis quand on pose un rack depuis la base GDM. |

Chaque champ a sa coche **Sur le schéma** : les champs cochés s'affichent sous l'objet, à l'écran et dans le PDF. Leur taille et leur gras se règlent dans **Réglages** (voir plus bas). Par défaut, seul le nom est coché (et l'IP d'une carte ajoutée). Avec plusieurs cartes, ou une carte qui a un nom, chaque carte fait une ligne : `Dante primaire : IP 10.104.0.10 · VLAN 104`.

**Réseaux nommés et IP en double.** Deux réseaux séparés peuvent utiliser les mêmes adresses (un `192.168.1.x` en lumière, un autre en régie). SKEMZ ne signale donc une **IP en double** qu'entre deux cartes du **même réseau** (même nom, majuscules ou pas), y compris deux cartes du même appareil. Les cartes sans nom de réseau sont toutes considérées comme un seul et même réseau. La fiche signale aussi une **passerelle hors du sous-réseau** de sa carte.

Un fichier enregistré avant la 0.15 s'ouvre sans rien perdre : son adresse IP, son masque, etc. deviennent la carte réseau 1. Un objet posé depuis la bibliothèque reçoit sa fiche tout de suite ; un objet posé avant la 0.12 n'en a pas tant qu'on ne l'ouvre pas.

**Déplacer l'étiquette d'un lien** (0.18.1) : la glisser, elle suit le tracé. **Au milieu**, dans la barre du lien, la remet au centre. Elle garde sa place quand on déplace les objets.

**Double-clic sur une flèche** : sa fiche, avec l'étiquette, la **famille** (vidéo, son… : donne la couleur, voir plus bas), le port de départ, le port d'arrivée, le câble, la longueur, le repère et des notes. Les champs cochés s'ajoutent à l'étiquette sur la flèche : `SDI 12G · → IN 2 · 40 m`. Le bouton **Étiquette** de la barre écrit toujours directement sur la flèche.

**Export PDF, pages en plus** (Fichier > Exporter en PDF, cases à cocher) :

- **Liste du matériel** : regroupée par fabricant et modèle, avec quantité, noms, emplacements, prix unitaire et total. Les images sans fiche ne sont pas comptées, et la page dit combien il y en a.
- **Tableau des connexions** : une ligne par flèche (repère, de, port, vers, port, signal, câble, longueur ; colonne **Famille** dès qu'un lien en a une). Une flèche en embranchement part de la source de sa flèche mère.
- **Plan d'adressage IP** : une ligne par carte réseau, rangées par réseau puis par adresse (colonnes Réseau et Carte dès qu'il y a des réseaux nommés ou plusieurs cartes) ; en rouge, celles qui ont un problème (IP en double dans le même réseau, passerelle hors réseau).
- **Classeur Excel pour la compta** (`.xlsx`, à côté du PDF) : une feuille par tableau coché. Dans la liste du matériel, la colonne Total est une **formule** (`= Qté × Prix`) et la dernière ligne fait la **somme** : on peut corriger une quantité ou un prix dans Excel, tout se recalcule. Les prix sont des nombres au format `1'250.00`.
- **CSV pour Excel** : les mêmes tableaux dans des fichiers à côté du PDF (`schema-materiel.csv`, `schema-connexions.csv`, `schema-adresses-ip.csv`). Séparateur `;`, UTF-8 : Excel les ouvre directement avec les accents. Les prix y sont écrits sans apostrophe (`1250`) pour qu'Excel les reconnaisse comme des nombres.

Ces pages sont en A4 paysage, à la suite du schéma, numérotées. Avec **Sélection seulement**, les tableaux ne reprennent que la sélection.

**Le plan d'adressage révèle l'architecture du réseau.** Le PDF et les CSV ne quittent la machine que si tu les envoies, mais un fichier `.board` contient aussi ces fiches : le partager, c'est partager les adresses.

## Base GDM (inventaire du matériel)

**Fichier > Base GDM…** importe un export de GDM (`.xlsx` tel que GDM le produit, ou `.csv`). SKEMZ n'en garde que : secteur, catégorie, description, marque, n° de série, code-barre, identifiant, prix et date d'achat, hashtags. **Ni factures, ni fournisseurs.** La base reste sur l'ordinateur (`base-gdm.json`, à côté de la session) et n'est jamais envoyée nulle part.

- **Plusieurs secteurs.** Chacun n'exporte que ce à quoi il a accès (vidéo, son, lumière…). Les imports s'additionnent : un nouvel export d'un secteur déjà importé **remplace** l'ancien, un autre secteur **s'ajoute**. **Retirer** enlève une base.
- **Catalogue dans la fiche.** Dans la fiche d'un objet, **Choisir dans la base GDM…** puis taper quelques mots (`RZ970`, `ptz panasonic`, `mélangeur` ; sans se soucier des accents ni des majuscules). Choisir un résultat remplit **fabricant, modèle et prix d'achat**. Le prix retenu est celui de l'achat le plus récent de ce modèle. Changer de modèle efface le n° de série, le code-barre et la référence GDM, qui désignaient un appareil précis.
- **Poser un rack.** La fenêtre liste les **hashtags** de GDM (`#RACK_REGIEVIDEO_GS`…) avec leur nombre d'unités. **Poser sur le schéma** dessine une zone de fond titrée et un bloc par appareil, à droite de ce qui existe déjà. Chaque bloc a sa fiche : fabricant, modèle, n° de série, code-barre, réf. GDM, prix, et un nom numéroté. Les câbles sont laissés de côté, sauf si on coche **Poser aussi les câbles**. On relie ensuite les blocs à la main.

**Prix d'achat, pas coût de production.** Le prix vient de la facture d'achat : c'est une **valeur à neuf**, pas ce que coûte le matériel à une production (amortissement, location interne). La liste du matériel et le classeur Excel additionnent ces prix d'achat ; à la compta de dire si c'est le chiffre qu'elle veut.

## Connecteurs, liens de plusieurs câbles, formes de fond

**Entrées et sorties numérotées.** Dans la fiche d'un objet, les champs **Entrées** et **Sorties** donnent un nombre de connecteurs : ils sont dessinés à gauche (entrées) et à droite (sorties), numérotés à partir de 1. Si l'objet est trop petit pour eux, il s'allonge ; une image de la bibliothèque garde ses proportions, posée au milieu d'un boîtier clair. Un objet à connecteurs se redimensionne **librement** (0.20) : l'élargir ne l'allonge plus, l'image reste non déformée au milieu de son boîtier, et il ne descend jamais sous la hauteur qu'il faut pour ses connecteurs (ni sous la largeur pour ses prises réseau). Pour plus de place entre les connecteurs, l'agrandir à la main. Les numéros s'affichent quand le zoom est assez grand, et toujours dans le PDF.

- **Brancher** : lâcher un lien sur un objet à connecteurs l'accroche au connecteur le plus proche (moitié gauche : une entrée, moitié droite : une sortie). Un lien tiré d'un « + » ou par un agent prend la première sortie libre au départ et la première entrée libre à l'arrivée. Pour changer de connecteur, sélectionner le lien et glisser son extrémité.
- Connecteur libre : rond blanc ; utilisé : rond plein ; **utilisé par plusieurs liens : rouge**, à l'écran, dans le PDF et dans le tableau des connexions.
- **Prises réseau, en haut.** Le réseau n'a pas de sens : ni entrée ni sortie. Un objet a par défaut **une prise réseau par carte réseau**, dessiné sur son bord du haut (`NET 1`, `NET 2`… dans l'ordre des cartes). Le champ **Prises réseau** le remplace : 24 pour un switch qui n'a qu'une IP d'administration. Lâcher un lien dans le haut d'un objet l'accroche au port réseau le plus proche. Entre un appareil et un objet qui n'a que des ports réseau (un switch), un lien tiré d'un « + » va de port réseau à port réseau, **sans pointe**. Dans le tableau des connexions, le port porte le nom de la carte : `NET 2 · Dante secondaire`.
- **Un lien déjà tracé reste où il est** (0.18) : remplir les cartes réseau d'un objet ne fait plus sauter ses liens existants sur les ports réseau. Pour passer un lien sur le réseau, glisser son extrémité sur le port réseau. Seuls les liens tirés ensuite d'un « + » vont d'eux-mêmes au réseau.
- Les ports (« OUT 3 », « IN 1-10 », « NET 2 ») remplissent tout seuls les colonnes Port du tableau des connexions ; un port écrit à la main dans la fiche du lien l'emporte.

**Un lien pour plusieurs câbles.** Dans la fiche d'un lien, **Nombre de câbles** (ex. 10) : un seul trait, barré d'un petit tiret avec le nombre, au lieu de 10 fils. Sur un objet à connecteurs, le lien occupe 10 connecteurs de suite (une barre les regroupe).

**Choisir les connecteurs d'un multipaire** (0.18). Dans la fiche du lien, **Port de départ** ou **Port d'arrivée** accepte une liste de numéros : `1-4, 7, 9-13` (tirets pour une plage, virgules ou points-virgules entre les morceaux). Il faut autant de numéros que de câbles, et des connecteurs qui existent : sinon le champ passe en rouge et dit pourquoi (`IN 13 n'existe pas (12 sur cet objet)`). Le lien s'ouvre alors sur ces connecteurs, les autres restant libres pour d'autres liens : **en peigne** pour un lien coudé (un tronc parallèle au bord, à distance de l'objet, et un départ droit par fil), **en éventail** pour un lien droit (les fils partent d'un point d'autant plus éloigné qu'ils couvrent de connecteurs). Les autres liens contournent le peigne quand ils le peuvent. Une liste qui se suit (`3-12`) est dessinée avec la barre habituelle.

**Numéroter les fils** (0.18.1). Bouton **N° des fils** dans la barre d'un lien de plusieurs câbles : chaque fil reçoit son numéro (1, 2… dans l'ordre des connecteurs), écrit sur son départ, aux deux bouts, en peigne. On lit ainsi que le fil 5 part de OUT 5 et arrive sur IN 6. Les numéros s'affichent quand le zoom est assez grand, et toujours dans le PDF. Changer ensuite le nombre de câbles remet le lien sur des connecteurs à la suite. Un texte qui n'est pas une liste de numéros (`Stagebox A`) reste du texte libre, comme avant. Le tableau des connexions garde **une ligne** pour ce lien, avec une colonne **Qté**, et le total des câbles en bas.

**Formes de fond.** Un rectangle, une ellipse ou un post-it peut devenir un **Fond** (bouton dans la barre au-dessus) : une zone « Régie » ou « Plateau » sur laquelle on pose des objets. Un fond n'a pas de « + », on ne peut pas y accrocher de lien, et les liens la traversent au lieu de la contourner. Activer « Fond » la passe derrière tout le reste : on peut dessiner la zone après les objets. Même sans fond, le « + » d'un petit objet posé sur une grande forme ne saute plus vers la grande quand la souris va le chercher.

**Instruments hors liste du matériel.** Les objets de la catégorie Instruments ne sont pas comptés dans la liste du matériel (ils appartiennent souvent aux musiciens) ; la page le signale. Case **Compter dans la liste du matériel** dans la fiche pour changer, objet par objet.

## Pieuvre et renvois (0.19)

**Un multi vers plusieurs machines : Diviser.** Sélectionner un lien de plusieurs câbles, bouton **Diviser** dans sa barre :

- **Pieuvre à l'arrivée** : le multi s'arrête sur un **point d'éclatement** (un petit rond) posé près de l'arrivée. Le tronc va jusqu'au point ; la machine d'arrivée devient une **branche** qui part du point et porte d'abord toutes les paires.
- **Pieuvre au départ** : l'inverse, pour plusieurs sources qui se rassemblent dans un multi. Le point est posé près du départ.

**Ajouter une branche.** Tirer un lien depuis le « + » du point vers une autre machine (passer d'abord la souris sur le point pour voir ses « + »). Dans la fiche de cette branche, **Port de départ** : taper ses paires, `9-12` (ou `9-12, 14`). Elles sont **retirées des autres branches** : la première, qui avait les 12 paires, passe à 1-8 toute seule, ses connecteurs d'arrivée compris. Le nombre de paires tapées fait le nombre de câbles de la branche. Une branche tirée alors qu'il reste des paires libres les prend d'office. Pour une pieuvre au départ, c'est **Port d'arrivée** de la source qu'on remplit.

- Le point se déplace comme un objet. Sa barre donne le nombre de **Paires** : on ne peut pas descendre sous la plus haute paire branchée.
- Une branche reprend l'allure, la **famille** et la couleur du câble. Changer la famille d'un morceau change tout le câble, point compris.
- **N° des fils** sur un morceau numérote tout le câble, avec les **vrais numéros de paire** : la branche de l'ampli montre 9, 10, 11, 12 en face de ses IN 1 à 4.
- Pas de pointe de flèche sur un point : le câble y continue. **Inverser** est grisé sur un lien branché à un point (il garde son sens).
- **Retirer le point** (dans sa barre) recoud le lien s'il n'y a plus qu'une branche ; sinon SKEMZ dit combien il en reste à supprimer.

**Alléger le schéma : Renvoi.** Un câble qui traverse tout le dessin peut s'arrêter sur une **étiquette** et reprendre plus loin sur une étiquette **du même nom**, sans trait entre les deux. Sélectionner le lien, bouton **Renvoi** : SKEMZ pose une étiquette de **sortie** (« MP1 ▶ ») près du départ et une d'**entrée** (avec une encoche) près de l'arrivée, nommées d'après le **repère** du lien (sinon R1, R2…). Les glisser où elles gênent le moins.

- Sous une étiquette, la **zone** où se trouve l'autre (« → RÉGIE »), si elle est dans une zone de fond. Une étiquette **seule** est **rouge** et dit « sans entrée » ou « sans sortie ».
- **Renommer** : double-clic sur l'étiquette (ou bouton **Renommer**), Entrée pour valider. Ses partenaires suivent. Donner à une étiquette le nom d'**un autre renvoi** la rattache à celui-là.
- **Aller à l'autre** montre l'étiquette partenaire (même hors de l'écran). **Lignes** : le nombre de lignes, pour toutes les étiquettes du renvoi. **Sortie / Entrée** : seulement pour une étiquette sans lien.
- **Le sens compte** : le câble **arrive** sur la sortie et **repart** de l'entrée. Un lien tiré depuis une étiquette de sortie, ou lâché sur une étiquette d'entrée, est refusé (la barre d'état dit pourquoi).
- **Dupliquer ou copier-coller** une étiquette de sortie lui donne un nouveau nom (MP1-2), pour ne pas faire deux câbles du même nom ; une étiquette d'entrée copiée seule garde le sien (une entrée de plus pour le même renvoi).
- **Retirer le renvoi** recoud le lien, s'il ne reste qu'une sortie et qu'une entrée.
- Un renvoi se pose aussi sur une branche de pieuvre, et une pieuvre derrière un renvoi.

**Tableau des connexions.** Chaque fil est suivi à travers les points et les renvois, jusqu'à l'appareil d'où il part : une ligne par trajet, avec une colonne **Paires** (seulement s'il y a des points ou des renvois dans le schéma) : `MP1 · 9-12 · 4 · Patch OUT 9-12 → Ampli IN 1-4`. Repère, signal, câble et longueur viennent du tronc (ou, s'il n'en a pas, du premier morceau qui en a, en partant de la source). Les paires qui ne repartent pas d'un point sont listées comme **paires libres** (de la réserve, pas une erreur). Un fil qu'on ne peut pas suivre jusqu'au bout (renvoi sans entrée ou sans sortie, rien n'arrive au point, paires pas encore choisies) est **en rouge**, avec la raison dans la colonne De ou Vers. Le total en bas compte chaque fil une fois.

**Format 6.** Un schéma qui contient un point d'éclatement ou un renvoi est enregistré au **format 6** : les SKEMZ d'avant la 0.19 refusent de l'ouvrir (« Ce fichier vient d'une version plus récente de SKEMZ »). Sans point ni renvoi, rien ne change. Mettre à jour les postes des collègues avant de leur envoyer un tel schéma.

## Réglages du schéma : épaisseur des liens, taille du texte, familles de câbles

Bouton **Réglages**, à côté de **Fichier**. Les réglages sont **enregistrés dans le schéma** : il s'affiche et s'imprime pareil chez tout le monde. Les changements se voient tout de suite derrière la fenêtre ; **Appliquer** les garde (un **Cmd+Z** les annule), **Annuler** remet tout comme avant.

- **Épaisseur des liens** : six crans, du plus fin (2, l'épaisseur d'avant la 0.16) au plus épais (9). Les pointes grossissent avec le trait.
- **Taille des étiquettes** des liens : petite, normale, grande, très grande.
- **Texte sous les objets** : pour **chaque champ** de la fiche (nom, modèle, emplacement…) et chaque champ des cartes réseau (nom de la carte, IP, VLAN, ports…), une taille (petit, normal, grand, très grand) et le gras. Par exemple le nom en grand et gras, l'IP en petit. Sur une ligne qui réunit plusieurs champs (`Dante primaire : IP … · VLAN …`), chaque morceau garde sa taille, aligné sur la même ligne de base. Ce tableau règle la **taille** ; ce qui s'affiche se choisit toujours dans chaque fiche (case **Sur le schéma**).
- **Utiliser pour mes nouveaux schémas** : tes prochains schémas (**Fichier > Nouveau**, et ceux créés par un agent) démarrent avec ces réglages. Gardé sur cet ordinateur, dans `reglages-nouveaux-schemas.json` à côté de la session. **Réglages d'usine** remet tout comme à l'origine.

**Familles de câbles** (onglet de **Réglages**, 0.18). Une famille donne sa **couleur** au lien (et à son étiquette) et propose ses **câbles types** dans la fiche. Au départ : Vidéo (vert), Son primaire (jaune), Son secondaire (bleu), Réseau (violet), DMX (orange), Alimentation (rouge), Autre (gris). Tout se change : couleur, nom, liste des câbles (séparés par des virgules), **+ Ajouter une famille**, **Retirer**.

- **Choisir la famille d'un lien** : bouton de famille dans la barre du lien, ou champ **Famille** de sa fiche. **Aucune** remet la couleur par défaut.
- **Le lien suivant reprend la famille du dernier** : après un lien Son primaire, le prochain tracé est Son primaire (couleur comprise).
- **Câble** : dans la fiche, bouton **Liste** à côté du champ : les câbles types de la famille (SDI 12G, XLR, Cat6…). Le champ reste libre.
- Renommer ou recolorer une famille dans Réglages entraîne ses liens. Un lien dont on a changé la couleur à la main garde la sienne.
- Le PDF ajoute sous le schéma une légende **Câbles :** avec les familles utilisées.

Un lien peut aussi avoir **sa propre épaisseur** : bouton **Épaisseur** de sa barre, six crans ou **Comme le schéma**. Un lien réglé à la main garde son cran quand on change l'épaisseur du schéma ; le prochain lien tracé reprend le dernier cran choisi.

## Remplacer un objet (0.18)

Sélectionner **un** objet (image, rectangle, ellipse ou post-it ; pas une zone de fond), bouton **Remplacer** dans sa barre :

- **Par un symbole de la bibliothèque…** : la bibliothèque s'ouvre avec un bandeau « Remplacer … » ; cliquer le nouveau symbole (**Annuler** ou Échap pour renoncer).
- **Par une image de l'ordinateur…** : PNG, JPEG ou SVG.
- **Par un rectangle** (pour une image).

L'objet garde sa place, ses **liens**, sa **fiche** et ses **connecteurs** : on passe d'un rectangle « Console son » posé en vitesse au vrai symbole sans rien recâbler. Le dessin garde la hauteur de l'ancien, sans être déformé. Un rectangle devenu image : son texte devient le nom de la fiche, affiché dessous. Une image devenue rectangle : le nom passe dans le rectangle. Une fiche vide reçoit le modèle du symbole choisi. **Cmd+Z** annule.

## Bibliothèque d'objets

La bibliothèque est **un simple dossier d'images** (PNG, JPEG ou SVG). Chaque sous-dossier devient une catégorie du panneau, à tous les niveaux (`Son/Micros/HF` s'affiche « Son › Micros › HF », jusqu'à 8 niveaux) ; une image posée à la racine va dans « Sans catégorie ». Les dossiers dont le nom commence par un point sont ignorés. Le panneau relit le dossier toutes les 2 secondes : une image copiée depuis le Finder ou l'Explorateur apparaît d'elle-même.

- **Filtrer (0.20)** : le menu au-dessus de la recherche (« Toutes les catégories ») ne montre qu'un dossier, **sous-dossiers compris** : « Son » montre aussi Son › Micros. Chaque dossier y donne son nombre d'images. La recherche cherche alors dans ce dossier. Le choix est gardé d'un lancement à l'autre ; si le dossier disparaît (renommé, vidé, autre bibliothèque), SKEMZ revient à toutes les catégories et le dit.
- **Ajouter** : menu **Options > Ajouter des images…**, ou sélectionner une image du schéma puis **Options > Ajouter l'image sélectionnée** (une fenêtre propose aussitôt de la renommer). Les images vont **dans le dossier choisi par le filtre** (à la racine avec « Toutes les catégories »). Ou tout simplement copier des fichiers dans le dossier (**Options > Ouvrir le dossier**). Un fichier existant n'est jamais écrasé : le nouveau devient « Nom (2) ».
- **Fiche type (0.20)** : les caractéristiques d'un modèle sont rangées **dans l'image elle-même** et voyagent avec elle (copie, mail, autre bibliothèque). Remplir la fiche d'un objet posé sur le schéma, le laisser sélectionné, puis clic droit sur son symbole dans la bibliothèque > **Prendre la fiche de l'objet sélectionné**. Chaque objet posé ensuite depuis ce symbole reçoit cette fiche, connecteurs compris ; une pastille **i** sur la vignette le signale et l'infobulle la résume (« Shure SM58 · 1 sortie »). **Ajouter l'image sélectionnée** garde aussi la fiche de l'objet. **Retirer la fiche type** dans le même menu.
  - Gardé : fabricant, modèle, entrées, sorties, prises réseau, cartes réseau (nom, réseau, ports), « hors liste », et ce qui était affiché sur le schéma. **Jamais** : nom, emplacement, n° de série, code-barre, réf. GDM, prix, notes, ni l'IP, la MAC, le masque, la passerelle, le DNS ou le VLAN des cartes (propres à chaque exemplaire).
  - PNG : un bloc de texte `skemz:fiche` dans le fichier, l'image n'est pas réencodée. SVG : un bloc `<metadata id="skemz-fiche">`. JPEG : converti en PNG du même nom au moment de prendre la fiche (le JPEG est supprimé).
  - Pas de lien vivant : changer la fiche type ne change pas les objets déjà posés.
- **Emplacement par défaut** : dossier `Bibliothèque` à côté de la session (`~/Library/Application Support/SKEMZ/` sur Mac, `%APPDATA%\SKEMZ\` sur Windows, `~/.local/share/skemz/` sur Linux). Au tout premier lancement, SKEMZ y dépose 32 symboles génériques. Une mise à jour qui apporte de nouveaux symboles les ajoute une seule fois (la 0.9 ajoute Caméra NDI, Mur LED et Routeur ; la 0.14 un kit plan de scène : guitare, basse, violon, violoncelle, piano, clavier, batterie, lutrin, chaise, ampli de puissance, ampli guitare, DI, retour de scène). Seulement dans le dossier par défaut : une bibliothèque partagée n'est jamais modifiée d'office, il faut y faire **Remettre les symboles de départ**. Un symbole que tu as supprimé ne revient pas tout seul : **Options > Remettre les symboles de départ** les recopie (sans rien écraser).
- **Partager avec l'équipe** : **Options > Changer d'emplacement…** et choisir un dossier commun (disque réseau, dossier synchronisé, clé USB). Tout le monde voit alors les mêmes objets. Supprimer ou renommer une vignette agit sur le fichier, donc pour tout le monde : la fenêtre de suppression le rappelle. **Revenir au dossier par défaut** ne supprime rien.
- **Dans le schéma**, une image posée depuis la bibliothèque est **copiée** dans le fichier `.board`, comme une image importée. Modifier ou supprimer l'objet de la bibliothèque ne change pas les schémas déjà faits, et un `.board` envoyé à un collègue s'ouvre sans sa bibliothèque.
- **Symboles fournis** : dessins génériques faits pour SKEMZ (mêmes couleurs que le logo), sans marque. Ce ne sont **pas** des représentations d'un ATEM ou d'une caméra précise. Pour des modèles réels, importer ses propres images (photos produit, pictos du fabricant) : vérifier alors que leur licence permet cet usage, surtout si les schémas sortent de la maison.

## Piloter SKEMZ par un agent (MCP)

SKEMZ contient un serveur MCP : un agent comme **Claude Desktop** peut dessiner un schéma à partir d'une demande en langage courant (« 3 caméras PTZ en SDI vers l'ATEM, sortie vers la matrice, 2 projecteurs »). L'agent pose les symboles de la bibliothèque, trace les flèches avec leurs étiquettes, range le tout, ajoute un tableau, exporte en PDF.

**Confidentialité.** Le serveur lui-même ne touche pas au réseau : il dialogue avec l'agent par un simple canal entre deux programmes (entrée et sortie standard), sans port ouvert. Mais **ce que l'agent lit part chez le fournisseur de son modèle** (Anthropic pour Claude), fiches comprises. N'activer le serveur que si c'est acceptable pour les schémas concernés.

**Brancher Claude Desktop (Mac, Windows) : l'extension.** Double-cliquer sur `SKEMZ-x.y.z.mcpb` (ou le glisser sur la fenêtre de Claude, ou Paramètres > Extensions > Paramètres avancés > Installer une extension), puis **Installer**. Claude demande alors les **dossiers autorisés** (par défaut : Documents) : SKEMZ refuse de lire ou d'écrire un schéma ailleurs, même si l'agent le demande (les liens et les `..` ne permettent pas d'en sortir). L'extension s'allume et s'éteint d'un interrupteur dans Paramètres > Extensions ; les dossiers s'y changent aussi. L'extension contient sa propre copie de SKEMZ : la réinstaller à chaque nouvelle version.

**À la main (Linux, ou sans extension).** Ajouter dans `claude_desktop_config.json` (Paramètres > Développeur > Modifier la configuration), **à l'intérieur** de `"mcpServers"` s'il existe déjà, puis relancer Claude Desktop :

```json
{
  "mcpServers": {
    "skemz": {
      "command": "/Applications/SKEMZ.app/Contents/MacOS/skemz",
      "args": ["mcp", "/Users/toi/Documents/Schemas"]
    }
  }
}
```

Les chemins après `"mcp"` sont les dossiers autorisés ; sans eux, l'agent peut écrire partout où l'utilisateur le peut.

- Windows (installateur) : `"command": "C:\\Users\\<toi>\\AppData\\Local\\Programs\\SKEMZ\\SKEMZ.exe"`.
- Linux : `"command": "/chemin/vers/SKEMZ-x.y.z-x86_64.AppImage"`.

Ensuite, demander par exemple : « Crée ~/Documents/regie.board et dessine… ». Les chemins sont absolus (ou commencent par `~`) et doivent être dans un dossier autorisé. Si le schéma est ouvert dans SKEMZ, l'app le **recharge toute seule** dès qu'il change sur le disque, et **Cmd+Z** annule ce que l'agent a fait. Si tu as des modifications non enregistrées, SKEMZ demande quelle version garder.

**Outils proposés à l'agent** : `schema_creer`, `schema_lire` (fiches, alertes réseau et trajets des fils à travers les points et les renvois), `bibliotheque_lister` (avec `categorie` pour un seul dossier ; les fiches types entre parenthèses), `objet_ajouter` (symbole avec sa fiche ; `legende` = nom), `bloc_ajouter` (zone de fond, point d'éclatement et étiquette de renvoi compris), `tableau_ajouter` (formules comprises), `relier` (avec étiquette, pointes `fin` / `deux` / `aucune`, pointillés, épaisseur (cran 1 à 6), nombre de câbles, n° de sortie et d'entrée, ou `NET 2` pour un port réseau ; depuis ou vers un point d'éclatement, les paires `9-12`), `fiche_modifier` (fiche d'un objet ou d'une flèche, mêmes contrôles que la fenêtre ; `cartes` pour plusieurs cartes réseau), `modifier` (texte, couleur, taille, opacité, plan ; pointes, pointillés, épaisseur et sens d'un lien ; `diviser` et `renvoi` pour couper un lien, `lignes`, `sens` et `recoudre` pour un point ou une étiquette), `reglages_schema` (épaisseur des liens, taille et gras de chaque champ), `supprimer`, `disposer` (rangement automatique dans le sens du signal), `exporter_pdf` (avec liste du matériel, connexions, plan d'adressage, CSV, classeur Excel). Le serveur n'écrit que des fichiers `.board`, `.pdf` et les `.csv` et `.xlsx` à côté du PDF.

**Attention aux fiches** : un agent qui lit un schéma lit aussi ses adresses IP, MAC et numéros de série, et les envoie au fournisseur du modèle. Ne pas brancher l'agent sur des schémas dont le plan d'adressage est confidentiel.

## Où sont mes données ?

- **Tes tableaux** : fichiers `.board` là où tu les enregistres. C'est du JSON lisible, que tu peux sauvegarder, versionner avec git ou ouvrir dans un éditeur de texte. Les images importées sont dedans (en base64) : un fichier se partage seul. Une image de plus de 3000 px est réduite à l'import.
- **Compatibilité** : un fichier sans image ni texte mis en forme reste au format 1, lisible par la version 0.3. Avec ces nouveautés, il passe au format 2, que la 0.3 refusera d'ouvrir. Un fichier qui contient un tableau passe au format 3 : les versions avant la 0.10 refusent de l'ouvrir (avec un message clair). Les fiches (0.12) et l'opacité (0.11) ne changent pas le format : une version plus ancienne ouvre le fichier mais **ne les voit pas, et les perd si elle enregistre**. Mettre à jour tous les postes de l'équipe en même temps.
- **La bibliothèque** : un dossier d'images ordinaire (voir plus haut). Son emplacement, s'il a été changé, est noté dans `reglages.json`, à côté de la session.
- **Base GDM et mises à jour** : `base-gdm.json` (l'inventaire importé) et `mises-a-jour.json` (vérification active ou non, date de la dernière), à côté de la session.
- **Verrou de présence** : quand un schéma est ouvert, un petit fichier caché `.nom-du-schema.board.verrou` est posé à côté (voir plus bas). Il disparaît à la fermeture.
- **La session en cours** : `~/Library/Application Support/SKEMZ/session.json`, réécrite quelques secondes après chaque modification et à la fermeture. Au lancement suivant, tu retrouves exactement ton travail, même non enregistré. Au premier lancement, SKEMZ reprend la session laissée par l'ancienne app « Tableau ».

Rien d'autre n'est écrit nulle part, et rien de tes schémas ne sort de la machine (sauf ce que tu choisis de montrer à un agent, voir MCP).

## Schéma ouvert par un collègue (verrou de présence)

Sur un dossier partagé (SharePoint, OneDrive, disque réseau), deux personnes peuvent ouvrir le même `.board`, et le dernier qui enregistre écrase le travail de l'autre. Pour l'éviter, SKEMZ pose à l'ouverture un petit fichier caché à côté du schéma : qui, sur quelle machine, depuis quand. Il le rafraîchit chaque minute et l'enlève à la fermeture.

Si quelqu'un d'autre l'a déjà ouvert, SKEMZ le dit avant d'ouvrir : « marie a ce schéma ouvert sur MAC-REGIE depuis 25 min », avec trois choix :

- **Lecture seule** : on voit le schéma, et il se met à jour tout seul quand le collègue enregistre. **Enregistrer** propose un autre nom. Le mot **Lecture seule** reste affiché en bas ; un clic dessus permet de modifier quand même.
- **Ouvrir quand même** : à vos risques ; SKEMZ le rappelle en bas.
- **Annuler**.

Ce n'est **pas une protection**, c'est un avertissement entre collègues :

- Le fichier de verrou voyage avec la synchronisation : sur OneDrive ou SharePoint, il peut mettre quelques secondes, voire une minute, à arriver chez l'autre. Deux personnes qui ouvrent dans la même minute ne se verront pas.
- Un verrou sans nouvelles depuis 5 minutes (SKEMZ planté, ordinateur éteint, synchro coupée) est ignoré.
- La même personne sur la même machine n'est jamais bloquée par son propre verrou.
- Un agent (MCP) ne regarde pas le verrou.

## Mises à jour

Une fois par jour au plus, au lancement, SKEMZ demande à GitHub s'il existe une version plus récente. C'est **la seule** connexion qu'il fait. Sans réseau, derrière un pare-feu, ou si GitHub ne répond pas : rien ne s'affiche, rien ne bloque.

S'il y en a une, un petit cadre apparaît en bas à droite : « SKEMZ 0.18 est disponible », avec **Mettre à jour**, **Nouveautés** (la page de la version) et **Plus tard**. **Mettre à jour** télécharge le paquet de ce système, **vérifie sa signature**, remplace le programme et propose **Redémarrer maintenant**. Les schémas, la bibliothèque, la base GDM et la session ne sont pas touchés ; le travail en cours est retrouvé au redémarrage.

- **Signature.** Chaque paquet publié est signé avec la clé [minisign](https://jedisct1.github.io/minisign/) de l'auteur ; la clé publique est inscrite dans le programme. Depuis la 0.20, une copie de cette clé est rangée dans un secret du dépôt GitHub pour que la publication signe elle-même les paquets. Un paquet dont la signature ne correspond pas (fichier abîmé, paquet remplacé sur la page de la version) est **refusé et rien n'est installé**. Limite : quelqu'un qui prendrait la main sur le compte GitHub de l'auteur pourrait faire signer une fausse version ; le compte doit donc être protégé (double authentification). Sans signature, pas de mise à jour automatique : seulement **Télécharger**, qui ouvre la page dans le navigateur.
- **Ce qui se met à jour tout seul** : l'app installée avec l'installateur Windows, la version portable Windows (si son dossier est modifiable), l'AppImage Linux, `SKEMZ.app` sur Mac (si son dossier est modifiable : `/Applications` l'est pour un compte administrateur). Ailleurs (dossier protégé, version compilée à la main), SKEMZ propose **Télécharger** à la place.
- **Couper la vérification** : **Fichier > Vérifier les mises à jour** (case à décocher). **Fichier > Rechercher une mise à jour** vérifie tout de suite, et dit cette fois si l'on est à jour ou si GitHub est injoignable.

## Vérifier toi-même l'usage du réseau

Le seul code réseau est dans `src/maj.rs` (bibliothèque `ureq`, chiffrement `rustls`). Il n'est appelé que par la vérification des mises à jour :

```sh
grep -rnE "ureq|TcpStream|UdpSocket|std::net" src/ | grep -v "^src/maj.rs"   # ne doit rien afficher
grep -n "api.github.com\|fn get\|fn check\|fn install" src/maj.rs
```

À l'exécution : décocher **Vérifier les mises à jour**, relancer, puis `lsof -i -a -c skemz` (Mac, Linux) ne doit rien afficher. Avec la case cochée, on voit au plus une connexion à `api.github.com` au lancement, une fois par jour.

## Limites connues (version 0.20.0)

- Un seul utilisateur à la fois par schéma : pas d'édition à plusieurs. Le verrou de présence prévient, il n'empêche pas.
- La mise en forme s'applique au bloc entier : pas de gras sur un seul mot.
- Une ligne de liste trop longue revient à la marge gauche (pas de retrait suspendu).
- Coller une image depuis le presse-papiers n'est pas pris en charge : passer par l'import ou le glisser-déposer.
- Pas d'export PNG ni SVG, seulement PDF.
- Pas de groupes, ni de grille magnétique.
- Épaisseur et réglages de texte : seulement pour les liens et le texte sous les objets. Le contour des formes garde son épaisseur, et une étiquette de lien a une seule taille (pas par lien). L'épaisseur se change lien par lien (on ne sélectionne qu'un lien à la fois) ou pour tout le schéma dans Réglages.
- Une version d'avant la 0.16 ouvre un schéma réglé, mais l'affiche avec les réglages d'usine (et les perd si elle l'enregistre). Les cartes réseau, elles, sont protégées par le format 4 (voir 0.15).
- Les repères ne prennent en compte que les blocs à portée de vue, et pas les flèches.
- Une image redimensionnée en gardant ses proportions ne se cale pas sur les repères.
- Routage automatique : chaque flèche essaie plusieurs tracés (L, Z, U et couloirs parallèles) et garde le meilleur, en évitant les formes et les autres flèches. Des flèches qui partent du même point partagent un tronc, si elles ont la même allure (mêmes pointes, même trait) ; sinon, ou accrochées à des points différents, elles gardent chacune leur couloir. Les liens contournent aussi les lignes de fiche affichées sous les objets. Ce n'est pas un contournement complet : dans un tableau très dense, une flèche peut traverser une forme. Il reste alors l'ajustement à la main.
- Sur une ellipse, un bout fixé se place toujours au milieu d'un côté.
- Une étiquette se déplace le long de son lien, pas à côté. Sur un lien sélectionné, la poignée du segment du milieu peut tomber sous l'étiquette : attraper l'étiquette par un autre endroit du texte.
- Numéros des fils : sur un lien simple, 1, 2… dans l'ordre des connecteurs, pas le numéro de paire réel (une paire 7 câblée sur l'IN 1 s'appelle « 1 ») ; le vrai numéro de paire seulement à travers un point d'éclatement ou un renvoi.
- Points et renvois : la paire k qui entre ressort en k. Pour changer la numérotation (paire 9 qui devient paire 1), il faut un appareil entre les deux (un patch). Un point ou un renvoi n'a pas de fiche : repère, câble, longueur se mettent sur le tronc ; ceux d'une branche ne s'affichent dans le tableau que si le tronc n'en a pas.
- Retours dans le même multi (des paires qui vont dans l'autre sens) : un second lien, dans l'autre sens, avec le même repère. SKEMZ ne sait pas que c'est le même câble physique : pas de total commun, pas de contrôle que les paires ne se chevauchent pas.
- Le nom de zone sous une étiquette de renvoi disparaît en dessous d'environ 60 % de zoom (comme les numéros des connecteurs). L'étiquette d'un lien peut se retrouver serrée contre une étiquette de renvoi ou un point : déplacer l'un ou l'autre.
- Le tableau des connexions garde les colonnes « De » et « Vers » même pour un lien sans pointe : c'est l'ordre dans lequel il a été tracé.
- Connecteurs : entrées à gauche, sorties à droite, réseau en haut ; jamais en bas. Pas de nom par connecteur (« SDI 1 », « Ref ») mais un numéro ; au plus 512 de chaque. Sur une image agrandie pour ses connecteurs, les ronds sont sur le boîtier, pas sur le dessin.
- Un port réseau est rattaché à la carte de même numéro (NET 2 = carte 2) : retirer une carte décale les suivantes, et les liens restent sur leur numéro de port. Plusieurs ports pour une même carte (deux prises en redondance sur une seule IP) : saisir le nombre de ports à la main, le nom de carte n'apparaît alors que sur les premiers.
- Avec beaucoup de connecteurs serrés, les pointes des liens se touchent : agrandir l'objet.
- Le tableau des connexions ne détaille pas un lien de 10 câbles en 10 lignes (choix voulu : une ligne avec la quantité).
- Un lien n'a que trois allures (→, ↔, —) en trait plein ou pointillé, en 6 épaisseurs : pas de pointe pleine, pas de rond ou de carré au bout.
- Au-delà de quelques centaines de flèches, le recalcul pendant un déplacement peut ralentir.
- Ouvrir un `.board` par double-clic : Windows (avec l'installateur) et Mac (depuis la 0.10.2). Pas sous Linux avec l'AppImage : passer par **Fichier > Ouvrir**.
- Windows : testée sous Wine (Linux), installateur compris, jamais sur un vrai PC Windows.
- Mac : la version compilée depuis Linux n'a jamais été lancée sur un vrai Mac.
- Linux : PC 64 bits x86_64 seulement (pas de version ARM).
- Bibliothèque : seulement des images. Enregistrer un groupe de formes et de flèches comme objet réutilisable est prévu pour plus tard.
- Fiche type : certains logiciels effacent les blocs de texte d'une image quand ils la réenregistrent ou l'« optimisent » (ImageOptim, TinyPNG, certains éditeurs). La fiche disparaît alors sans prévenir : la pastille **i** de la vignette permet de le voir. Une seule personne à la fois devrait changer la fiche d'un même symbole partagé (la dernière enregistrée gagne).
- Bibliothèque sur un disque réseau lent : la relecture du dossier s'espace d'elle-même (jusqu'à 30 s) pour ne pas figer l'app, une image ajoutée par un collègue peut donc mettre un peu plus de temps à apparaître. Pas de verrou : deux personnes qui renomment le même fichier en même temps, la dernière gagne.
- Tableaux : pas de fusion de cases, pas de mise en forme case par case (ni couleur, ni gras sur une seule case), pas de tri, pas de hauteur de ligne réglable à la main.
- Formules : uniquement les opérations et fonctions listées plus haut (pas de `SI`, pas de texte entre guillemets, pas de référence vers un autre tableau). Coller depuis Excel apporte les **valeurs**, jamais les formules : un total collé ne se recalcule pas.
- Coller dans une case remplace le contenu des cases visées, formules comprises (comme dans Excel).
- Ordre des calques : les flèches sont toujours dessinées sous les blocs ; sur une zone de fond, elles en prennent la teinte (baisser l'opacité du fond).
- Raccourcis Cmd+] / Cmd+[ : sur un clavier suisse romand ou français, les crochets demandent Alt (ou Option) et le raccourci peut ne pas répondre ; le menu **Ordre** marche toujours.
- MCP : un seul schéma ouvert dans l'app à la fois ; deux agents qui écrivent le même fichier en même temps, le dernier gagne. Le rangement automatique (`disposer`) range les blocs reliés en colonnes et aligne tous les autres (tableau, zone de fond comprise) sur une rangée à la suite : à appeler avant d'ajouter tableau et zones, pas après.
- Fiches : les champs sont fixes (pas de champ personnalisé), un seul prix par objet, une seule adresse IP par carte réseau (pas d'alias : en ajouter une carte), IPv4 seulement. Le prix est en CHF, sans TVA ni remise.
- Les lignes de fiche sous un objet ne sont pas cliquables et ne comptent pas pour les repères d'alignement. Un objet posé juste en dessous peut les recouvrir.
- Tableau des connexions : un port écrit en texte libre (`Stagebox A`) n'est pas vérifié ; une liste de numéros (`1-4, 7`) l'est.
- **Format 5 (0.18)** : un schéma où un multipaire est sur des connecteurs choisis (`1-4, 7…`) est enregistré au format 5, que la 0.17 refuse d'ouvrir (elle le dessinerait faux). Les autres schémas restent lisibles par la 0.17. Si un collègue n'a pas encore la 0.18, éviter les listes non suivies.
- Éventail : la pointe de flèche n'est pas dessinée du côté de l'éventail (le sens se lit à l'autre bout et dans le tableau des connexions).
- Familles : une par lien. Le même câble ne peut pas être « Vidéo » et « Réseau » à la fois (un NDI : choisir).
- Liste du matériel : les objets sont regroupés par fabricant et modèle exactement (« AW-UE150 » et « AWUE150 » font deux lignes).
- Base GDM : lue depuis un export, jamais depuis GDM directement (pas de connexion) : refaire l'export pour avoir les dernières entrées. Un rack posé l'est en grille, sans câblage ni ordre dans la baie. La colonne identifiant doit s'appeler « ID » ou être la dernière colonne sans titre, comme dans l'export actuel ; si GDM change son export, l'import peut demander une adaptation.
- Mises à jour : il faut que les paquets soient publiés sur GitHub **avec leur fichier `.minisig`**, sinon SKEMZ se contente de proposer le téléchargement. Une mise à jour ne revient pas en arrière : pour reprendre une ancienne version, la télécharger à la main.
- L'historique d'annulation garde les 200 dernières étapes et ne survit pas à la fermeture.

## Structure du code

- `src/board.rs` : modèle de données, historique, caméra. Aucune dépendance à l'interface, entièrement testé (`cargo test`).
- `src/route.rs` : routage des flèches, testé.
- `src/app.rs` : interface et interactions.
- `src/files.rs` : enregistrement atomique, session, boîtes de dialogue.
- `src/text.rs` : mise en page du texte, partagée par l'écran, l'éditeur et le PDF.
- `src/lists.rs` : listes et indentation automatiques, testées.
- `src/fonts.rs` : polices embarquées.
- `src/images.rs` : import et affichage des images.
- `src/export.rs` : export PDF (via SVG et svg2pdf).
- `src/layout.rs` : alignement, répartition et repères, testés.
- `src/table.rs` : tableaux (grille, formules, lecture des nombres, collage), testé.
- `src/table_ui.rs` : tableaux à l'écran (dessin, édition des cases, barre).
- `src/fiche.rs` : fiches (champs, contrôles, numérotation), liste du matériel, connexions, plan d'adressage, CSV, testé.
- `src/fiche_ui.rs` : fenêtre Fiche et lignes affichées sous les objets.
- `src/rapport.rs` : pages de tableaux du PDF et assemblage d'un PDF de plusieurs pages.
- `src/gdm.rs` : lecture des exports GDM (xlsx, csv), bases, catalogue des modèles, racks, testé ; `src/gdm_ui.rs` : fenêtre Base GDM et recherche depuis la fiche.
- `src/maj.rs` : mises à jour (GitHub, signature minisign, remplacement du programme), testé ; `src/maj_ui.rs` : le cadre en bas à droite. Le seul code qui touche au réseau.
- `src/verrou.rs` : verrou de présence, testé ; sa fenêtre est dans `src/disk_ui.rs`.
- `src/mcp.rs` : serveur MCP (JSON-RPC sur l'entrée/sortie standard), testé.
- `src/passage.rs` : points d'éclatement et renvois (couper un lien, le recoudre, suivre un fil jusqu'à sa source, lignes des branches), testé ; `src/passage_ui.rs` : leurs boutons et leur barre.
- `src/ports.rs` : connecteurs dessinés, peignes et éventails des multipaires, numéros des fils.
- `src/layer_ui.rs`, `src/disk_ui.rs` : menus Opacité et Ordre, rechargement d'un fichier modifié ailleurs.
- `src/ouverture.rs` : fichiers ouverts depuis le Finder (macOS).
- `src/library.rs` : dossier de la bibliothèque (lecture, ajout, renommage, réglages), testé.
- `src/library_panel.rs` : panneau de la bibliothèque (filtre, fiches types).
- `src/fiche_type.rs` : fiche type rangée dans une image (bloc iTXt d'un PNG, `<metadata>` d'un SVG), testé.
- `paquets/` : installateur Windows (NSIS), AppImage Linux, assemblage de l'app Mac depuis Linux.
- `assets/bibliotheque/` : sources SVG des symboles de départ.

## Icône

`assets/icon/icon.svg` (grandes tailles) et `assets/icon/icon-petit.svg` (16 et 32 px, simplifiée pour rester lisible) sont les sources. `SKEMZ.icns` (macOS) et `icon-256.png` (icône de fenêtre) en sont tirés. Le symbole : une route coudée, comme les flèches de l'app, qui dessine un S, d'un point de départ à un bloc d'arrivée. Si le Finder affiche encore l'ancienne icône après une mise à jour, déplacer `SKEMZ.app` hors de `/Applications` puis l'y remettre.

## Polices

Inter, Poppins, Source Serif 4 et JetBrains Mono sont embarquées dans l'app (licence SIL Open Font License, textes dans `assets/fonts/`). Elles sont réduites aux alphabets latin, grec et cyrillique et aux symboles courants. Aucune police système n'est utilisée, pour que l'écran et le PDF soient identiques sur toutes les machines.
