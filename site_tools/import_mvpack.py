#!/usr/bin/env python3
"""Importe des packs de la bibliothèque mechvibes.com (API publique) dans sounds/packs/<id>.

- Télécharge le zip via https://mechvibes.com/api/sound-packs/<mv-id>/download
- Convertit les packs "multi" (un fichier audio par touche) en "single" (un WAV concaténé + timings)
- Réécrit id / nom / description / options pour ControllVibes
"""

from __future__ import annotations

import io
import json
import os
import sys
import tempfile
import time
import urllib.request
import wave
import zipfile
from pathlib import Path

os.environ.setdefault("PYGAME_HIDE_SUPPORT_PROMPT", "1")

ROOT = Path(__file__).resolve().parent.parent
PACKS_DIR = ROOT / "sounds" / "packs"
CACHE_DIR = Path(tempfile.gettempdir()) / "mvb" / "mvpacks"
CACHE_DIR.mkdir(parents=True, exist_ok=True)

# (id mechvibes.com, id ControllVibes, nom affiché, description, modèle clavier, switch)
SELECTION = [
    ("mv-7c8b0d78b8e64ac8a51b6b826edc91b0", "wob-rainy75-pro", "WOB Rainy 75 PRO · Kailh Cocoa", "Wobkey Rainy 75 Pro en FR4 avec switches Kailh Cocoa : le pack le plus téléchargé de la bibliothèque. Creamy, rond, ultra satisfaisant.", "Rainy 75 PRO", "Kailh Cocoa"),
    ("mv-a69be47013ba40fa820791965325c2d0", "aula-f75-max", "Aula F75 Max · Leobog Reaper", "Aula F75 Max avec switches linéaires Leobog Reaper : clic crémeux et feutré, l'un des sons les plus appréciés de la communauté.", "F75 Max", "Leobog Reaper"),
    ("mv-c0cc963b02574868aad1ebcca843abeb", "hyperx-alloy-mx-blue", "HyperX Alloy · Cherry MX Blue", "HyperX Alloy avec Cherry MX Blue : le clic clicky métallique signature, franc et sonore.", "Alloy", "Cherry MX Blue"),
    ("mv-02742ecb10204a3794e99d58ca6b9231", "keychron-q3", "Keychron Q3 · Gateron Red", "Keychron Q3 custom avec Gateron G Pro Red : linéaire propre et réactif, sans fioritures.", "Q3", "Gateron G Pro Red"),
    ("mv-8d737e96cc424a6996bb62de4e36a59c", "aula-f75", "Aula F75", "Aula F75 classique : un thock creamy léger et rapide, très agréable sur les boutons de manette.", "F75", ""),
    ("mv-29262f2ca2114279a6d6ab372da3f2d7", "orange-deluxe", "Orange Deluxe · Ikki68", "Wuque Studio Ikki68 Aurora avec switches C3 Tangerine : un clic orange, vif et juteux.", "Ikki68 Aurora", "C3 Tangerine"),
    ("mv-7869a25c5d844e829e00ff5968d2d8f6", "wooting-60he-v2", "Wooting 60HE v2 · Lekker Tikken", "Wooting 60HE avec switches magnétiques Lekker Tikken : thock profond et rapide, parfait en jeu.", "60HE v2", "Lekker Tikken"),
    ("mv-d8b489290b1a49a99a01d90ce35e737c", "gravastar-v60-pro", "GravaStar V60 Pro · Lubed", "GravaStar V60 Pro lubrifié, switches Hall effect : un clic creamy et clacky très typé.", "V60 Pro", "Hall Effect"),
    ("mv-8254cd65e5c2468b8efdfd7549a9ee46", "creamy-keyboard", "Creamy Keyboard", "Le clavier crémeux par excellence : creamy et thocky à la fois, enregistré par c☆rti.", "Creamy", ""),
    ("mv-4769685bcc3d4c43833120a0bb372048", "leobog-hi75", "LEOBOG Hi75", "LEOBOG Hi75 par c☆rti : le plus creamy et thocky de ses packs, chaud et rond.", "Hi75", ""),
    ("mv-be2dca8115454c0e96edbfbe5d8e33fb", "epomaker-creamy-jade", "Epomaker Creamy Jade", "Epomaker TH85 avec switches Creamy Jade : crémeux et légèrement clicky.", "TH85", "Creamy Jade"),
    ("mv-db386766332040438b7985b75eb73736", "zoom-tkl-morandi", "Zoom TKL · Morandi", "Zoom TKL lubrifié avec switches Morandi : le plus crémeux de la collection Laika/Raika.", "TKL", "Morandi"),
    ("mv-e356765a5e234a5f8b31eaa92098056e", "wooting-60he-lekker-l60", "Wooting 60HE v2 · Lekker L60", "Wooting 60HE avec switches magnétiques Lekker L60 : un thock rond et sec, ultra rapide.", "60HE v2", "Lekker L60"),
    ("mv-b395b066c8c14c39aae35648f2ac979e", "aula-f75-reaper", "AULA F75 · Leobog Reaper", "AULA F75 avec switches Leobog Reaper, enregistré par ! Scarface : creamy léger et rapide, très proche du F75 Max.", "F75", "Leobog Reaper"),
    ("mv-f4f2aa85e746494eb4a9bb9586e8916e", "mchose-k99", "MCHOSE K99", "MCHOSE K99 par c☆rti : un clavier creamy et thocky, rond et feutré, très agréable en jeu.", "K99", ""),
]

UA = {"User-Agent": "Mozilla/5.0 (ControllVibes pack importer)"}


def fetch_json(url: str) -> dict:
    req = urllib.request.Request(url, headers=UA)
    return json.loads(urllib.request.urlopen(req, timeout=40).read().decode("utf-8"))


def download_zip(mv_id: str) -> Path:
    zpath = CACHE_DIR / f"{mv_id}.zip"
    if zpath.is_file() and zpath.stat().st_size > 100:
        return zpath
    url = f"https://mechvibes.com/api/sound-packs/{mv_id}/download"
    req = urllib.request.Request(url, headers=UA)
    data = urllib.request.urlopen(req, timeout=120).read()
    zpath.write_bytes(data)
    time.sleep(0.3)
    return zpath


def find_member(names: list[str], rel: str) -> str | None:
    base = os.path.basename(rel)
    for n in names:
        if n == rel:
            return n
    for n in names:
        if os.path.basename(n) == base:
            return n
    return None


def convert_multi(zf: zipfile.ZipFile, cfg: dict, dest: Path, scratch: Path) -> None:
    import pygame

    if not pygame.mixer.get_init():
        pygame.mixer.pre_init(44100, -16, 2, 512)
        pygame.init()
        pygame.mixer.init()
    freq, fmt, ch = pygame.mixer.get_init()
    frame = ch * (abs(int(fmt)) // 8)
    defs = cfg.get("definitions") or cfg.get("defs") or {}
    names = zf.namelist()
    pcm_parts: list[bytes] = []
    new_defs: dict[str, dict] = {}
    offset = 0
    for key, definition in defs.items():
        if not isinstance(definition, dict):
            continue
        rel = definition.get("audio_file") or cfg.get("audio_file")
        timing = definition.get("timing")
        if not rel or not isinstance(timing, list):
            continue
        member = find_member(names, str(rel))
        if member is None:
            print(f"      ! fichier introuvable : {rel}")
            continue
        tmpf = scratch / os.path.basename(member)
        if not tmpf.exists():
            tmpf.write_bytes(zf.read(member))
        try:
            snd = pygame.mixer.Sound(str(tmpf))
        except pygame.error as exc:
            print(f"      ! audio illisible : {rel} ({exc})")
            continue
        raw = snd.get_raw()
        total = len(raw) // frame
        segs = []
        for seg in timing:
            try:
                a_ms, b_ms = float(seg[0]), float(seg[1])
            except (TypeError, ValueError, IndexError):
                continue
            first = max(0, int(round(a_ms / 1000.0 * freq)))
            last = min(total, int(round(b_ms / 1000.0 * freq)))
            if last - first < 8:
                continue
            pcm_parts.append(raw[first * frame : last * frame])
            segs.append([round(offset / freq * 1000.0, 3), round((offset + (last - first)) / freq * 1000.0, 3)])
            offset += last - first
        if segs:
            new_defs[key] = {"timing": segs}
    if not pcm_parts:
        raise RuntimeError("conversion multi impossible : aucun segment audio")
    wav_path = dest / "sound.wav"
    with wave.open(str(wav_path), "wb") as w:
        w.setnchannels(ch)
        w.setsampwidth(2)
        w.setframerate(freq)
        w.writeframes(b"".join(pcm_parts))
    cfg["definitions"] = new_defs
    cfg["defs"] = None
    cfg.pop("defs", None)
    cfg["definition_method"] = "single"
    cfg["audio_file"] = "sound.wav"
    print(f"      multi -> single : {len(new_defs)} touches, {offset / freq:.1f}s, {wav_path.stat().st_size / 1e6:.2f} Mo")


def install(mv_id: str, target_id: str, display_name: str, description: str, keyboard: str, switch: str) -> None:
    dest = PACKS_DIR / target_id
    zip_path = download_zip(mv_id)
    api = fetch_json(f"https://mechvibes.com/api/sound-packs/{mv_id}")
    meta = api.get("pack", api)
    author = str(meta.get("author") or "Communauté")
    zf = zipfile.ZipFile(zip_path)
    names = zf.namelist()
    cfg_name = next((n for n in names if n.lower().endswith("config.json")), None)
    if not cfg_name:
        raise RuntimeError("config.json absent de l'archive")
    cfg = json.loads(zf.read(cfg_name).decode("utf-8"))
    if "definitions" not in cfg and "defs" in cfg:
        cfg["definitions"] = cfg.pop("defs")
    dest.mkdir(parents=True, exist_ok=True)
    for stale in dest.iterdir():
        if stale.is_file():
            stale.unlink()
    scratch = CACHE_DIR / ("_tmp_" + target_id)
    scratch.mkdir(parents=True, exist_ok=True)
    method = str(cfg.get("definition_method") or "single").lower()
    singles = [n for n in names if n != cfg_name and n.lower().endswith((".ogg", ".wav", ".mp3", ".flac"))]
    if method == "multi":
        convert_multi(zf, cfg, dest, scratch)
    else:
        audio_ref = str(cfg.get("audio_file") or "sound.ogg")
        member = find_member(names, audio_ref)
        if member is None:
            audio_candidates = [n for n in singles if "icon" not in n.lower() and "readme" not in n.lower()]
            if not audio_candidates:
                raise RuntimeError("audio introuvable dans l'archive")
            member = audio_candidates[0]
        audio_out = dest / os.path.basename(member)
        audio_out.write_bytes(zf.read(member))
        cfg["audio_file"] = audio_out.name
        cfg["definition_method"] = "single"
        print(f"      single : {cfg['audio_file']} ({audio_out.stat().st_size / 1e6:.2f} Mo)")
    icon_ref = cfg.get("icon")
    if icon_ref:
        member = find_member(names, str(icon_ref))
        if member:
            icon_out = dest / os.path.basename(member)
            icon_out.write_bytes(zf.read(member))
            cfg["icon"] = icon_out.name
        else:
            cfg.pop("icon", None)
    cfg["id"] = target_id
    cfg["name"] = display_name
    cfg["author"] = author
    cfg["description"] = description
    cfg["config_version"] = "2"
    cfg["definition_method"] = "single"
    cfg["soundpack_type"] = "Keyboard"
    cfg["options"] = {"random_pitch": False, "recommended_volume": 1.0}
    cfg["keyboard"] = keyboard or None
    cfg["switch_name"] = switch or None
    (dest / "config.json").write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    defs = cfg.get("definitions") or {}
    ups = sum(1 for d in defs.values() if isinstance(d, dict) and len(d.get("timing", [])) == 2)
    print(f"   OK {target_id:<22} {len(defs)} touches, {ups} avec relâchement | par {author}")


def main(argv: list[str]) -> int:
    wanted = set(argv[1:])
    for mv_id, target_id, display_name, description, keyboard, switch in SELECTION:
        if wanted and target_id not in wanted and mv_id not in wanted:
            continue
        print(f"-> {target_id} ({mv_id})")
        try:
            install(mv_id, target_id, display_name, description, keyboard, switch)
        except Exception as exc:
            print(f"   ECHEC {target_id}: {exc}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
