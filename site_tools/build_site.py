#!/usr/bin/env python3
"""Génère les données du site (assets/data.js), les packs .mechpack et copie l'exe dans site/downloads."""

from __future__ import annotations

import base64
import io
import json
import os
import shutil
import sys
import time
import wave
import zipfile
from array import array
from pathlib import Path

os.environ.setdefault("PYGAME_HIDE_SUPPORT_PROMPT", "1")

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

import pygame

pygame.mixer.pre_init(44100, -16, 2, 512)
pygame.init()
pygame.mixer.init()
MIX_FREQ, MIX_FMT, MIX_CH = pygame.mixer.get_init()
assert MIX_FMT == -16 and MIX_CH == 2

import controllvibes as core
from import_mvpack import SELECTION as MV_SELECTION

SITE = ROOT / "site"
ASSETS = SITE / "assets"
PACK_DOWNLOADS = SITE / "downloads" / "packs"
APP_VERSION = "1.8"

CURATED_KEYS = [
    "KeyA", "KeyS", "KeyD", "KeyF", "KeyJ", "KeyK", "KeyL", "Semicolon",
    "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI",
]

PACK_META = {
    "rainy75-violet": {
        "family": "HMX",
        "switch": "Violet",
        "caps": "Rainy75",
        "desc": "Switch linéaire HMX Violet sur clavier Rainy75 : clic rond et naturel, avec appui et relâchement enregistrés séparément.",
    },
    "apex-pro-tkl": {
        "family": "APEX",
        "switch": "Pro TKL",
        "caps": "—",
        "desc": "Le pack APEX Pro TKL : clics feutrés et lubés, enregistrés sur un vrai clavier TKL. Rond, rapide, très agréable en jeu.",
    },
    "classic": {
        "family": "Mechvibes",
        "switch": "Classic",
        "caps": "—",
        "desc": "Le pack d'origine : 24 touches enregistrées, espace, entrée et clic souris. Le son Mechvibes iconique, chaleureux et net.",
    },
    "cherrymx-black-abs": {"family": "Cherry MX", "switch": "Black", "caps": "ABS", "desc": "Linéaire lourd, thock profond et feutré. Discret et gras."},
    "cherrymx-black-pbt": {"family": "Cherry MX", "switch": "Black", "caps": "PBT", "desc": "Le linéaire lourd du Black avec le rendu plus sec des keycaps PBT."},
    "cherrymx-blue-abs": {"family": "Cherry MX", "switch": "Blue", "caps": "ABS", "desc": "Clicky assumé : le petit clic métallique du Blue avec des touches ABS."},
    "cherrymx-blue-pbt": {"family": "Cherry MX", "switch": "Blue", "caps": "PBT", "desc": "Le clic sec et sonore du Cherry MX Blue, version keycaps PBT."},
    "cherrymx-brown-abs": {"family": "Cherry MX", "switch": "Brown", "caps": "ABS", "desc": "Tactile léger, le bon compromis entre clic et silence."},
    "cherrymx-brown-pbt": {"family": "Cherry MX", "switch": "Brown", "caps": "PBT", "desc": "Cherry MX Brown tactile avec le touché plus ferme des keycaps PBT."},
    "cherrymx-red-abs": {"family": "Cherry MX", "switch": "Red", "caps": "ABS", "desc": "Linéaire rapide et léger, très réactif sur les boutons de manette."},
    "eg-crystal-purple": {"family": "EG", "switch": "Crystal Purple", "caps": "—", "desc": "Switch optique cristallin : clic clair et brillant, très typé arcade."},
    "eg-oreo": {"family": "EG", "switch": "Oreo", "caps": "—", "desc": "Clic sourd et crémeux, avec appui et relâchement séparés."},
    "eg-oreo-classic": {"family": "EG", "switch": "Oreo Classic", "caps": "—", "desc": "Le même EG Oreo en clic complet d'une pièce, sans relâchement séparé."},
    "topre-purple-hybrid-pbt": {"family": "Topre", "switch": "Purple Hybrid", "caps": "PBT", "desc": "Topre à dôme caoutchouc : thock rond, feutré et satisfaisant."},
}

# Packs importés de la bibliothèque mechvibes.com (voir import_mvpack.py)
for _mv, _target, _name, _desc, _keyboard, _switch in MV_SELECTION:
    PACK_META[_target] = {
        "family": "Communauté",
        "switch": _keyboard or "—",
        "caps": _switch or "—",
        "desc": _desc,
    }


def wav_bytes(samples: array, rate: int) -> bytes:
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(samples.tobytes())
    return buf.getvalue()


def stereo_to_mono(samples: array, out_rate: int, target_peak: float | None = None) -> array:
    mono = [(samples[i] + samples[i + 1]) * 0.5 for i in range(0, len(samples) - 1, 2)]
    if out_rate * 2 == MIX_FREQ:
        mono = [(mono[i] + mono[i + 1]) * 0.5 for i in range(0, len(mono) - 1, 2)]
    elif out_rate != MIX_FREQ:
        raise ValueError("fréquence de sortie non gérée")
    if target_peak is not None:
        peak = max((abs(x) for x in mono), default=0.0)
        if peak > 0:
            scale = target_peak * 32767.0 / peak
            mono = [x * scale for x in mono]
    return array("h", (max(-32768, min(32767, int(round(x)))) for x in mono))


def studio_b64(stereo: array) -> str:
    mono = stereo_to_mono(stereo, 22050, target_peak=0.9)
    return base64.b64encode(wav_bytes(mono, 22050)).decode("ascii")


def raw_wav(stereo: array) -> bytes:
    mono = stereo_to_mono(stereo, 44100, target_peak=None)
    return wav_bytes(mono, 44100)


def load_wav_stereo(path: Path) -> array:
    snd = pygame.mixer.Sound(str(path))
    arr = array("h")
    arr.frombytes(snd.get_raw())
    return arr


def classic_entries(info: core.PackInfo) -> dict:
    base = info.path
    keys = []
    for i in range(1, 25):
        p = base / "keyboard" / f"{i}.wav"
        if p.is_file():
            keys.append({"key": f"k{i}", "down": load_wav_stereo(p), "up": None})
    return {
        "keys": keys,
        "space": [{"key": "Space", "down": load_wav_stereo(base / "keyboard" / "space.wav"), "up": None}],
        "enter": [{"key": "Enter", "down": load_wav_stereo(base / "keyboard" / "enter.wav"), "up": None}],
        "mouse": [
            {
                "key": "Mouse",
                "down": load_wav_stereo(base / "mouse" / "down.wav"),
                "up": load_wav_stereo(base / "mouse" / "up.wav"),
            }
        ],
    }


def v2_entries(info: core.PackInfo) -> dict:
    meta = json.loads((info.path / "config.json").read_text(encoding="utf-8"))
    audio_path = info.path / str(meta.get("audio_file") or "sound.ogg")
    frame_size = MIX_CH * (abs(MIX_FMT) // 8)
    snd = pygame.mixer.Sound(str(audio_path))
    raw = snd.get_raw()
    del snd
    total = len(raw) // frame_size
    entries: dict[str, list] = {"keys": [], "space": [], "enter": [], "mouse": []}
    defs = meta.get("definitions") or {}
    for key in sorted(defs):
        if key == "NumpadEnter":
            continue
        definition = defs[key]
        timing = definition.get("timing") if isinstance(definition, dict) else None
        if not isinstance(timing, list) or len(timing) not in (1, 2):
            continue
        group = core.group_for_key(key)
        if group == "backspace":
            group = "mouse"
        segs = []
        for seg in timing:
            first = max(0, int(round(float(seg[0]) / 1000.0 * MIX_FREQ)))
            last = min(total, int(round(float(seg[1]) / 1000.0 * MIX_FREQ)))
            if last - first < 16:
                continue
            arr = array("h")
            arr.frombytes(raw[first * frame_size : last * frame_size])
            segs.append(arr)
        if not segs:
            continue
        entries[group].append({"key": key, "down": segs[0], "up": segs[1] if len(segs) == 2 else None})
    return entries


def curated(entries: dict, info: core.PackInfo) -> dict:
    if info.kind == "classic":
        keys = entries["keys"][:12]
    else:
        by_name = {it["key"]: it for it in entries["keys"]}
        keys = [by_name[name] for name in CURATED_KEYS if name in by_name][:12]
        if len(keys) < 8:
            for it in entries["keys"]:
                if it not in keys:
                    keys.append(it)
                if len(keys) >= 12:
                    break
    out = {
        "keys": {
            "press": [studio_b64(it["down"]) for it in keys],
            "release": [studio_b64(it["up"]) for it in keys if it["up"] is not None],
        }
    }
    for group in ("space", "enter", "mouse"):
        items = entries.get(group) or []
        if not items:
            continue
        out[group] = {
            "press": [studio_b64(items[0]["down"])],
            "release": [studio_b64(items[0]["up"])] if items[0]["up"] is not None else [],
        }
    return out


def write_mechpack(info: core.PackInfo, entries: dict, meta: dict) -> tuple[Path, int]:
    pack_id = info.id
    pack_json = {
        "format": "mechvibes-ps5-pack",
        "version": 1,
        "id": pack_id,
        "name": info.name,
        "author": info.author,
        "description": meta.get("desc", ""),
        "volume": 1.0,
        "bindings": dict(core.DEFAULT_CONFIG["bindings"]),
        "groups": {},
    }
    out_path = PACK_DOWNLOADS / f"{pack_id}.mechpack"
    with zipfile.ZipFile(out_path, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        for group in ("keys", "space", "enter", "mouse"):
            items = entries.get(group) or []
            if not items:
                continue
            press_files = []
            release_files = []
            for index, item in enumerate(items, start=1):
                press_name = f"sounds/{group}/press_{index:02d}.wav"
                zf.writestr(press_name, raw_wav(item["down"]))
                press_files.append(press_name)
                if item.get("up") is not None:
                    release_name = f"sounds/{group}/release_{index:02d}.wav"
                    zf.writestr(release_name, raw_wav(item["up"]))
                    release_files.append(release_name)
            pack_json["groups"][group] = {"press": press_files, "release": release_files}
        zf.writestr("pack.json", json.dumps(pack_json, indent=2, ensure_ascii=False) + "\n")
    return out_path, out_path.stat().st_size


def human_size(b: int) -> str:
    kb = b / 1024.0
    if kb < 1024:
        return f"{kb:.0f} Ko"
    return f"{kb / 1024.0:.1f} Mo".replace(".", ",")


def main() -> int:
    ASSETS.mkdir(parents=True, exist_ok=True)
    PACK_DOWNLOADS.mkdir(parents=True, exist_ok=True)
    packs = core.discover_packs()
    data_packs = []
    t0 = time.time()
    for info in packs:
        entries = classic_entries(info) if info.kind == "classic" else v2_entries(info)
        meta = PACK_META.get(info.id, {"family": "Custom", "switch": info.name, "caps": "—", "desc": ""})
        zip_path, zip_size = write_mechpack(info, entries, meta)
        studio = curated(entries, info)
        data_packs.append(
            {
                "id": info.id,
                "name": info.name,
                "author": info.author,
                "kind": info.kind,
                "family": meta.get("family", ""),
                "switch": meta.get("switch", ""),
                "caps": meta.get("caps", "—"),
                "desc": meta.get("desc", ""),
                "hasRelease": info.has_release,
                "keyCount": info.keys,
                "soundCount": info.sounds,
                "download": f"downloads/packs/{info.id}.mechpack",
                "downloadSize": human_size(zip_size),
                "studio": studio,
            }
        )
        print(f"  {info.id:<26} mechpack {human_size(zip_size):>8} | studio {sum(len(v['press']) + len(v['release']) for v in studio.values()):>2} sons")
    icon_src = ROOT / "assets" / "icon.png"
    if icon_src.is_file():
        shutil.copy2(icon_src, ASSETS / "icon.png")
    exe_src = ROOT / "ControllVibes.exe"
    downloads_dir = SITE / "downloads"
    downloads_dir.mkdir(parents=True, exist_ok=True)
    for old_name in ("Mechvibes PS5.exe", "MechvibesPS5.exe"):
        old_file = downloads_dir / old_name
        if old_file.exists():
            old_file.unlink()
    exe_size = 0.0
    if exe_src.is_file():
        shutil.copy2(exe_src, downloads_dir / "ControllVibes.exe")
        exe_size = round(exe_src.stat().st_size / (1024 * 1024), 1)
    payload = {
        "generated": time.strftime("%Y-%m-%d"),
        "app": {
            "name": "ControllVibes",
            "version": APP_VERSION,
            "exe": "downloads/ControllVibes.exe",
            "exeSize": exe_size,
            "os": "Windows 10 / 11 (64 bits)",
        },
        "defaultBindings": dict(core.DEFAULT_CONFIG["bindings"]),
        "packs": data_packs,
    }
    js = "window.MVPS5_DATA = " + json.dumps(payload, ensure_ascii=False, separators=(",", ":")) + ";\n"
    (ASSETS / "data.js").write_text(js, encoding="utf-8")
    print(f"data.js: {len(js) / 1024 / 1024:.2f} Mo | {len(data_packs)} packs | {time.time() - t0:.1f}s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
