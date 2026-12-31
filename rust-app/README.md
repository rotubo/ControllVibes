# ControllVibes — version Rust (v2.1)

Réécriture complète de l'app en Rust : interface minimaliste **egui/eframe**, audio **cpal**, décodage **symphonia**, manettes **SDL2** (bundled), import `.mechpack` avec **zip**.

## Lancer

Double-clique sur `..\ControllVibes.exe` (le binaire Rust est copié à la racine du projet) ou `cargo run --release` ici.

- L'exe contient tout : les 29 packs + icônes (`include_dir!`), et les extrait au 1er lancement dans `runtime/sounds_v1/` s'il n'y a pas de dossier `sounds/` à côté.
- `config.json` est partagé avec l'ancienne version (mêmes clés : `pack`, `volume`, `boost`, `normalize`, `always_on_top`, `audio_device`, `input_device`, `bindings`).

## Ce que fait la version Rust

- **UI minimaliste** : en-tête « ControllVibes » + état manette, liste des packs avec vignettes (défilement fluide egui), détail du pack, bouton « Tester le pack », volume, « Sortie audio », « Entrée audio », micro virtuel, « Derniers appuis », import `.mechpack`.
- **Sons** : mêmes packs que la version Python (classic WAV, packs v2 `config.json` découpés aux timings, packs custom `pack.json`), normalisation + boost ×2 (tanh) identiques.
- **Audio** : `cpal` (WASAPI) — mixeur multi-voix 44,1 kHz → taux du périphérique (rééchantillonnage linéaire), capture micro rééchantillonnée et mélangée, écoute locale des clics quand la sortie est un câble virtuel (VB-Cable / VoiceMeeter).
- **Manettes** : SDL2 GameController (DualSense, Xbox, Switch Pro, 8BitDo…), événements en arrière-plan autorisés, gâchettes analogiques L2/R2 avec hystérésis (0.6 / 0.35).
- **Import** `.mechpack` : validation + extraction dans `packs/` à côté de l'exe.

## Construire

Prérequis : Rust (stable-msvc), Visual Studio Build Tools (C++), CMake ≥ 3.20 (ou `pip install cmake`).

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;<chemin cmake>\bin;" + $env:PATH
$env:CMAKE_POLICY_VERSION_MINIMUM = "3.5"
$env:CMAKE_GENERATOR = "Visual Studio 17 2022"
cargo build --release
copy target\release\ControllVibes.exe ..\ControllVibes.exe
```

`build_rs.bat` fait exactement ça.

## Non repris (par rapport à la version Python)

- L'écran d'infos/onglets de la v3 (remplacé par l'UI minimaliste).
- `--cli`, `--list`, `--test`, `--devices` (la version Python reste dispo dans le dossier parent pour ça).
- Le réglage fin `trigger_press_threshold` en config (constantes 0.6/0.35 dans le code).

## Fichiers

| Fichier | Rôle |
|---|---|
| `src/main.rs` | app egui, UI minimaliste, logique |
| `src/audio.rs` | moteur cpal : sortie, mixeur, micro, écoute locale |
| `src/packs.rs` | découverte, décodage symphonia, découpage timings, gain, import `.mechpack` |
| `src/pad.rs` | manettes SDL2 (boutons + gâchettes) |
| `src/config.rs` | config JSON partagée avec la version Python |
