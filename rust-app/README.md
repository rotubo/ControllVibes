# ControllVibes — version Rust (v3.0, clone Mechvibes)

Réécriture complète en Rust, inspirée de **Mechvibes 3** (mêmes idées, mêmes packs, même vocabulaire) mais sous le nom **ControllVibes** : sons sur chaque touche du clavier et clic de souris, packs clavier / souris / manette, ambiances, thèmes, réglages.

Stack : **egui/eframe** (UI 444×960), **cpal** (audio WASAPI), **symphonia** (OGG/WAV/MP3/FLAC), **SDL2** (manettes, statique), **windows-sys** (hooks clavier/souris globaux), **zip + rfd** (import de packs), **include_dir** (packs + ambiances + icônes embarqués).

## Lancer

Double-clique sur `..\ControllVibes.exe` (ou `cargo run --release` ici).

- L'exe contient tout : 29 packs clavier, 4 packs souris, 10 ambiances MP3, icônes, police. Extrait dans `runtime/sounds_v2/` au 1er lancement s'il n'y a pas de dossier `sounds/` à côté.
- `config.json` est partagé avec les anciennes versions (mêmes clés + nouvelles clés : `keyboard_pack`, `mouse_pack`, `keyboard_volume`, `mouse_volume`, `gamepad_volume`, `starred`, `ambient`, `lang`, `theme`, `accent`, `random_pitch`, `muted`, `hotkey_enabled`, …).

## Ce que fait l'app (de A à Z, comme Mechvibes)

| Page (onglets en bas) | Contenu |
|---|---|
| 🏠 **Accueil** | Volume principal, bloc **Clavier** (pack, volume, Écouter, **clavier visuel** dont les touches s'allument en direct), bloc **Souris** (pack, volume, Écouter, activation), bloc **Manette** (pack, volume, Écouter, état de la manette), **Ambiance** active, **Derniers appuis**. |
| 📦 **Packs** | Onglets **Clavier / Souris / Manette**, liste avec vignettes, auteur, touches, sons, badges perso, ★ épingler sur l'Accueil, **Utiliser**, **Écouter**, **✕** supprimer (packs custom), **＋ Ajouter un ZIP**, dossier des packs, lien bibliothèque mechvibes.com. |
| 🌧 **Ambiance** | 10 sons d'ambiance en boucle (pluie, forêt, océan, feu de cheminée, rivière, ruisseau, orage, vent, grillons, bavardages), chacun avec lecture/arrêt et volume propre, mélangés aux clics et à la voix. |
| 🎨 **Personnaliser** | 5 thèmes (Défaut, Bleu minuit, Café pluvieux, Rétro beige, Nuit RGB), 12 couleurs d'accent, aperçu. Appliqué et mémorisé immédiatement. |
| ⚙ **Réglages** | Langue (Français / English), démarrage avec Windows, rester au-dessus, activation clavier / souris / manette, raccourci **Ctrl+Alt+M**, hauteur aléatoire (±7 %), **Sortie audio**, **Entrée audio (micro)**, micro virtuel VB-Cable, à propos + liens. |

**Fonctionnement interne**
- **Hooks Windows** (`WH_KEYBOARD_LL` + `WH_MOUSE_LL`) : écoute globale même quand la fenêtre n'a pas le focus ; répétitions ignorées ; `Ctrl+Alt+M` coupe/réactive tout ; touches virtuelles → noms Mechvibes (`KeyA`, `Digit1`, `ArrowUp`, `ShiftLeft`, `Space`, `MouseLeft`, `MouseRight`, `MouseMiddle`…).
- **Packs v2** : découpage aux timings `[début, fin]` (1 segment = appui, 2 = appui + relâchement), par touche précise ; packs `classic` et custom : tirage aléatoire par groupe. Packs souris (`MouseLeft`/`MouseRight`) séparés.
- **Mixeur cpal** : 44,1 kHz → taux du périphérique, 32 voix, gains séparés (principal × clavier × souris × manette), pitch aléatoire optionnel, ambiance en boucle, micro rééchantillonné et mélangé, écoute locale des clics quand la sortie est un câble virtuel.
- **Import `.mechpack`/ZIP** : validation + extraction dans `packs/` à côté de l'exe.
- **Sons** : packs Mechvibes (CherryMX, Topre, EG, Classic), packs souris Mechvibes (Chat, Ping, Vibrate, Wooden), ambiances Mechvibes, + 19 packs de la bibliothèque mechvibes.com (Rainy75, Aula F75, Wooting, MCHOSE, LEOBOG…).

## Construire

Prérequis : Rust stable-msvc, Visual Studio Build Tools (C++), CMake ≥ 3.20 (`pip install cmake`).

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;<chemin cmake>\bin;" + $env:PATH
$env:CMAKE_POLICY_VERSION_MINIMUM = "3.5"
$env:CMAKE_GENERATOR = "Visual Studio 17 2022"
cargo build --release
copy target\release\ControllVibes.exe ..\ControllVibes.exe
```

`build_rs.bat` fait la même chose (et `cargo run -- --devices` liste sorties/micro).

## Fichiers

| Fichier | Rôle |
|---|---|
| `src/main.rs` | app egui : 5 pages, clavier visuel, UI 444×960 |
| `src/audio.rs` | moteur cpal : sortie, mixeur multi-voix, micro, ambiance, écoute locale |
| `src/packs.rs` | découverte, décodage symphonia, découpage timings, gain, import `.mechpack`, lookup par touche |
| `src/hotkeys.rs` | hooks clavier/souris globaux Windows + raccourci Ctrl+Alt+M |
| `src/vkeys.rs` | touches virtuelles Windows → noms/labels Mechvibes |
| `src/pad.rs` | manettes SDL2 (boutons + gâchettes L2/R2) |
| `src/themes.rs` | 5 thèmes + accents |
| `src/config.rs` | config JSON partagée |
| `rust-anything-analyze.md` | rapport `rust-anything analyze . --whole-app` |
