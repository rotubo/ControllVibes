# ControllVibes

> **Version Rust (v3.0 — clone Mechvibes)** : l'exe téléchargeable est la réécriture complète en Rust, façon Mechvibes : sons sur chaque touche du clavier et clic de souris (hooks globaux Windows), packs clavier / souris / manette, 10 ambiances, thèmes, langues, mode micro virtuel, fenêtre compacte 444×960. Code dans `rust-app/` (voir `rust-app/README.md`). Les sources Python restent dans ce dossier (mode console `--cli`, `site_tools/`, ancienne UI).
>
> Analyse de portage réalisée avec **rust-anything v6.5.0** (`rust-anything doctor`, `rust-anything analyze . --whole-app`) : rapport dans `rust-app/rust-anything-analyze.md` (3 unités : `micmix.py`, `controllvibes.py + gui.py`, `site_tools/` ; dépendances → `cpal`, `sdl2`, `symphonia`, `egui`, `image`).

Des sons de clavier mécanique sur chaque bouton de ta manette (DualSense, Xbox, Switch Pro…), avec une interface pour choisir son pack et un site pour créer les tiens.

## Lancer — exécutable

Double-clique sur **`ControllVibes.exe`** (~48 Mo, tout est dedans : interface, 29 packs, sons, Python, pygame, Pillow). Aucune installation, aucun Python requis sur la machine.

- Au premier lancement, il crée `config.json` à côté de lui (si le dossier est en lecture seule, il bascule dans `%APPDATA%\ControllVibes\config.json`).
- Les sons sont emballés dans l'exe : on peut copier l'exe n'importe où, il fonctionne seul. Compte ~3–4 s au démarrage (décompression en mémoire).
- Pour le reconstruire : double-clique sur `build_exe.bat` (installe PyInstaller si besoin, utilise `assets\icon.ico`).

## Lancer — depuis les sources

Double-clique sur **`lancer.bat`** : l'interface s'ouvre, installe `pygame-ce` et `pillow` si besoin. En console :

```powershell
python controllvibes.py                 # interface graphique
python controllvibes.py --cli           # mode console (sans fenêtre)
python controllvibes.py --list          # manettes, packs et raccordements
python controllvibes.py --test          # joue un échantillon du pack courant
python controllvibes.py --test --pack cherrymx-red-abs
python controllvibes.py --pack classic --volume 0.5
```

## L'interface

- Fenêtre personnalisée : barre du haut avec le logo, l'état de la manette, boutons **–** (réduire dans la barre des tâches) et **✕** (fermer) ; glisse la barre pour déplacer la fenêtre.
- **Onglets en bas** : `Packs` · `Réglages` · `Infos` (indicateur rouille sur l'onglet actif).
- Onglet **Packs** : liste des 29 packs avec vignettes (`assets/pack_icons/`), détail avec grande icône, bouton **Tester le pack**, légende des raccordements, flux **Derniers appuis**, bouton **＋ Importer un .mechpack**, flèches ↑ ↓ pour changer de pack.
- Onglet **Réglages** : volume (+ boost), **Sortie audio**, bouton micro virtuel, **Entrée audio** (voix + clics), case **Rester au-dessus des autres fenêtres**, import de pack et dossier des packs custom.
- Onglet **Infos** : version, crédits, liens (site, GitHub, VB-Audio) et rappel des raccourcis.

## Packs installés (29)

| id | Nom | Particularité |
|---|---|---|
| `classic` | Classic Keyboard | 24 touches + espace + entrée + souris (down/up), WAV |
| `apex-pro-tkl` | APEX Pro TKL | clics feutrés et lubés, appui seul (Wallhack K-001 par enxircy) |
| `rainy75-violet` | Rainy75 • Violet Natural Return | HMX Violet linéaire, appui + relâchement (par boran) |
| `wob-rainy75-pro` | WOB Rainy 75 PRO · Kailh Cocoa | communauté mechvibes.com (Laika/Raika) |
| `aula-f75-max` | Aula F75 Max · Leobog Reaper | communauté (SL4RZX), multi converti |
| `aula-f75` | Aula F75 | communauté (cool guy), multi converti |
| `aula-f75-reaper` | AULA F75 · Leobog Reaper | communauté (! Scarface) |
| `hyperx-alloy-mx-blue` | HyperX Alloy · Cherry MX Blue | communauté (AACON) |
| `keychron-q3` | Keychron Q3 · Gateron Red | communauté (bluecxmbo) |
| `orange-deluxe` | Orange Deluxe · Ikki68 | communauté (Deleted User) |
| `wooting-60he-v2` | Wooting 60HE v2 · Lekker Tikken | communauté (AACON) |
| `wooting-60he-lekker-l60` | Wooting 60HE v2 · Lekker L60 | communauté (AACON) |
| `gravastar-v60-pro` | GravaStar V60 Pro · Lubed | communauté (cpso) |
| `creamy-keyboard` | Creamy Keyboard | communauté (c☆rti) |
| `leobog-hi75` | LEOBOG Hi75 | communauté (c☆rti) |
| `epomaker-creamy-jade` | Epomaker Creamy Jade | communauté (cpso) |
| `zoom-tkl-morandi` | Zoom TKL · Morandi | communauté (Laika/Raika) |
| `mchose-k99` | MCHOSE K99 | communauté (c☆rti) |
| `cherrymx-black-abs` | CherryMX Black - ABS keycaps | appui + relâchement |
| `cherrymx-black-pbt` | CherryMX Black - PBT keycaps | appui + relâchement |
| `cherrymx-blue-abs` | CherryMX Blue - ABS keycaps | appui + relâchement |
| `cherrymx-blue-pbt` | CherryMX Blue - PBT keycaps | appui + relâchement |
| `cherrymx-brown-abs` | CherryMX Brown - ABS keycaps | appui + relâchement |
| `cherrymx-brown-pbt` | CherryMX Brown - PBT keycaps | appui + relâchement |
| `cherrymx-red-abs` | CherryMX Red - ABS keycaps | appui + relâchement |
| `eg-crystal-purple` | EG Crystal Purple | appui + relâchement |
| `eg-oreo` | EG Oreo | appui + relâchement |
| `eg-oreo-classic` | EG Oreo Classic | clic complet, appui seul |
| `topre-purple-hybrid-pbt` | Topre Purple Hybrid - PBT keycaps | appui + relâchement |

Les packs `cherrymx-*`, `eg-*` et `topre-*` viennent de `MechvibesDX\soundpacks\keyboard` et sont copiés dans `sounds\packs\<id>\` (config.json + ogg + image). Le pack `classic` reste dans `sounds\classic\`.

### Packs custom (`.mechpack`)

Dans l'interface, sous la liste des packs : **＋ Importer un .mechpack**. L'archive (pack.json + WAV) est validée puis extraite dans `packs\<id>\` à côté de l'exe (ou `%APPDATA%\ControllVibes\packs\` si le dossier est en lecture seule). Les packs importés apparaissent dans la liste avec leur propre mapping de boutons et sont chargés au démarrage.

## Raccordements par défaut

| Bouton | Son |
|---|---|
| ✕ Croix, ○ Cercle, □ Carré, △ Triangle, L1, R1, croix directionnelle, Create | touche aléatoire (pool `keys`) |
| L2, R2 (gâchettes), Touchpad | espace |
| Options, PS | entrée |
| L3, R3, Mute | clic souris (pack classic) / retour = Backspace (packs v2) |

Sur les packs v2, chaque bouton joue le **down** à l'appui puis le **up** au relâchement (comme Mechvibes). `eg-oreo-classic` n'a qu'un segment par touche : appui seul, pas de son de relâchement.

## Fonctionnement

- Lecture de la manette via **pygame-ce / SDL2 (HIDAPI)** : pas de pilote à installer, pas de fenêtre de jeu, ça marche quand un jeu a le focus.
- Packs v2 : le gros ogg est décodé une fois à la sélection (~200 ms), puis découpé aux timings `[début_ms, fin_ms]` de `config.json` en objets `Sound` préchargés. 208 sons par pack, mémoire légère, latence ~12 ms (buffer 512 à 44,1 kHz, 32 canaux).
- Les gâchettes analogiques se déclenchent au seuil `0.6` et se réarment sous `0.35` (hystérésis), avec anti-rebond de 30 ms sur les boutons.
- Les timings > 2 segments (format v2) sont ignorés conformément à la spec Mechvibes.

## Mode micro (micro virtuel)

L'app peut mélanger **ta voix + les sons du clavier** et envoyer le tout vers une sortie (micro virtuel, casque…) :

1. Installe **VB-Audio Virtual Cable** (gratuit, vb-audio.com/Cable) puis redémarre le PC si demandé.
2. Dans l'app, ligne **SORTIE AUDIO** : clique sur **Configurer le micro virtuel** (choisit « CABLE Input ») — ou sélectionne-le dans la liste.
3. Ligne **ENTRÉE AUDIO** : choisis ton micro (ex. « Microphone (High Definition Audio Device) » ou une entrée SteelSeries Sonar). L'app ouvre le micro, mélange ta voix avec les clics et envoie le résultat dans la sortie choisie. Sans micro sélectionné, seuls les clics sont envoyés.

Quand la sortie choisie est un câble virtuel, l'app joue aussi les clics en **écoute locale** (sortie par défaut, casque) pour que tu les entendes toi-même en même temps que tes amis.
4. Dans Discord / ton jeu / OBS, choisis **« CABLE Output »** comme microphone.

L'app détecte les sorties virtuelles (VB-Cable, VoiceMeeter) et affiche un bouton vert **Envoyer dans le micro**. Le mixeur micro utilise PortAudio (`sounddevice`) : il s'ouvre au taux natif du périphérique (48 kHz en général) et rééchantillonne les clics (44,1 kHz) en temps réel. Les choix sont mémorisés (`audio_device`, `input_device`) et disponibles en CLI : `python controllvibes.py --cli --device "CABLE Input (VB-Audio Virtual Cable)"`.

Sans câble virtuel : `ENTRÉE AUDIO` + sortie casque permet de s'écouter (attention au larsen avec des haut-parleurs).

## Personnalisation — `config.json`

| Clé | Rôle |
|---|---|
| `pack` | id du pack sélectionné (modifié par l'interface) |
| `volume` | volume global `0.0`–`1.0` (défaut `1.0`, modifié par le curseur) |
| `boost` | saturation douce appliquée après normalisation, `1.0`–`6.0` (défaut `2.0`) |
| `normalize` | cale chaque son au maximum (`0.97`) avant le boost (défaut `true`) |
| `always_on_top` | fenêtre épinglée au-dessus des autres, via la case « Rester au-dessus » (défaut `false`, laisse Alt+Tab et les autres fenêtres normales) |
| `audio_device` | sortie audio choisie dans « SORTIE AUDIO » (`""` = sortie par défaut, ou nom exact du périphérique, ex. `CABLE Input (VB-Audio Virtual Cable)`) |
| `input_device` | micro choisi dans « ENTRÉE AUDIO » pour mélanger la voix aux sons (`""` = désactivé ; sinon nom affiché du micro) |
| `sounds_dir` | dossier du pack classic |
| `trigger_press_threshold` / `trigger_release_threshold` | seuils des gâchettes |
| `groups` | (pack classic) groupe → fichiers `.wav` |
| `bindings` | bouton → groupe (`keys`, `space`, `enter`, `mouse`, `backspace`) |

Clés de boutons : `cross`, `circle`, `square`, `triangle`, `l1`, `r1`, `l2`, `r2`, `l3`, `r3`, `dpad_up`, `dpad_down`, `dpad_left`, `dpad_right`, `create`, `options`, `ps`, `touchpad`, `mute`.

Ajouter un pack : dépose un dossier au format v2 (config.json + audio) dans `sounds\packs\<id>\`, il apparaît tout seul dans la liste au prochain lancement. Pour piocher dans la bibliothèque mechvibes.com : `python site_tools\import_mvpack.py` (télécharge, convertit les packs « multi » en « single » et met à jour `sounds\packs\<id>\`).

## Dépannage

- **Manette non détectée** : branche-la en USB, vérifie avec `--list`. Ferme Steam Input / DS4Windows / DualSenseX s'ils l'accaparent, puis relance.
- **Pas de son** : clique « Tester le pack », vérifie la sortie audio par défaut de Windows, monte le curseur VOLUME.
- **Rien dans un jeu** : certains jeux prennent la manette en accès exclusif ; ferme Steam Input ou passe par DS4Windows (émulation manette Xbox), l'app suit le mapping standard.
- **Faux déclenchements L2/R2** : augmente `trigger_press_threshold` (ex. `0.75`).
- **Interface** : `python controllvibes.py` affiche les erreurs en console si `lancer.bat` (pythonw) ne montre rien.

## Site web (`site/`)

Le dossier `site/` contient un site statique complet (aucun serveur, aucune dépendance externe) : ouvre `site\index.html` dans Chrome/Edge, ou héberge le dossier tel quel.

- **Catalogue** : les 13 packs, filtre par famille, bouton « Écouter » (extrait joué dans le navigateur), téléchargement de chaque pack en `.mechpack` (`site\downloads\packs\`).
- **Studio** : partir d'un pack existant ou de zéro, ajouter ses propres sons (WAV/MP3/OGG/FLAC décodés et convertis en WAV 44,1 kHz mono dans le navigateur, 2 s max), choisir les appuis/relâchements par groupe (touches, espace, entrée, souris), afficher les étiquettes PlayStation / Xbox / Switch / Générique, remapper chaque bouton, puis générer et télécharger `<nom>.mechpack`. Tout se passe en local, le zip est construit en JavaScript.
- **Téléchargement** : l'exe est copié dans `site\downloads\ControllVibes.exe`.

Régénérer le site après modification des packs ou de l'exe :

```powershell
python -m PyInstaller --noconfirm --clean --onefile --windowed --name "ControllVibes" --icon "assets\icon.ico" --add-data "sounds;sounds" --add-data "assets;assets" --hidden-import gui --hidden-import pygame._sdl2.controller --collect-submodules pygame --collect-all sounddevice --distpath dist --workpath build "controllvibes.py"
copy "dist\ControllVibes.exe" "ControllVibes.exe"
python site_tools\build_site.py
```

`build_site.py` génère `site\assets\data.js`, les 29 `.mechpack` du catalogue et copie l'exe + l'icône dans `site\`.

## Crédits

Sons : [Mechvibes](https://github.com/hainguyents13/mechvibes) (packs CherryMX, Topre, EG, APEX Pro TKL / Wallhack K-001 par enxircy et [mechvibes-classic-pack](https://github.com/ghoomfrog/mechvibes-classic-pack)).
