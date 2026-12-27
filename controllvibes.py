#!/usr/bin/env python3
"""ControllVibes — des sons de clavier mécanique sur chaque bouton de la manette."""

from __future__ import annotations

import argparse
import ctypes
import json
import math
import os
import random
import shutil
import sys
import time
import zipfile
from array import array
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

os.environ.setdefault("PYGAME_HIDE_SUPPORT_PROMPT", "1")
# SDL ignore les événements manette quand la fenêtre n'a pas le focus ; on autorise l'arrière-plan.
os.environ["SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS"] = "1"

import pygame
from pygame._sdl2 import controller as sdl_ctrl

FROZEN = bool(getattr(sys, "frozen", False))
if FROZEN:
    BASE_DIR = Path(getattr(sys, "_MEIPASS", Path(sys.executable).resolve().parent))
    APP_DIR = Path(sys.executable).resolve().parent
else:
    BASE_DIR = Path(__file__).resolve().parent
    APP_DIR = BASE_DIR
CONFIG_PATH = APP_DIR / "config.json"
SOUNDS_DIR = BASE_DIR / "sounds"
PACKS_DIR = SOUNDS_DIR / "packs"
CLASSIC_DIR = SOUNDS_DIR / "classic"
DEFAULT_PACK = "classic"
DEFAULT_SOUNDS_DIR = "sounds/classic"

DEFAULT_CONFIG = {
    "pack": DEFAULT_PACK,
    "volume": 1.0,
    "boost": 2.0,
    "normalize": True,
    "always_on_top": False,
    "audio_device": "",
    "input_device": "",
    "sounds_dir": DEFAULT_SOUNDS_DIR,
    "trigger_press_threshold": 0.6,
    "trigger_release_threshold": 0.35,
    "groups": {
        "keys": [f"keyboard/{i}.wav" for i in range(1, 25)],
        "space": ["keyboard/space.wav"],
        "enter": ["keyboard/enter.wav"],
        "mouse": ["mouse/down.wav"],
    },
    "bindings": {
        "cross": "keys",
        "circle": "keys",
        "square": "keys",
        "triangle": "keys",
        "create": "keys",
        "ps": "enter",
        "options": "enter",
        "l3": "mouse",
        "r3": "mouse",
        "l1": "keys",
        "r1": "keys",
        "dpad_up": "keys",
        "dpad_down": "keys",
        "dpad_left": "keys",
        "dpad_right": "keys",
        "touchpad": "space",
        "mute": "mouse",
        "l2": "space",
        "r2": "space",
    },
}

# (index bouton SDL, clé config, nom affiché, symbole)
BUTTONS = [
    (0, "cross", "Croix", "✕"),
    (1, "circle", "Cercle", "○"),
    (2, "square", "Carré", "□"),
    (3, "triangle", "Triangle", "△"),
    (9, "l1", "L1", "L1"),
    (10, "r1", "R1", "R1"),
    (7, "l3", "L3", "L3"),
    (8, "r3", "R3", "R3"),
    (11, "dpad_up", "Croix haut", "↑"),
    (12, "dpad_down", "Croix bas", "↓"),
    (13, "dpad_left", "Croix gauche", "←"),
    (14, "dpad_right", "Croix droite", "→"),
    (4, "create", "Create", "⧉"),
    (6, "options", "Options", "≡"),
    (5, "ps", "PS", "PS"),
    (15, "touchpad", "Touchpad", "▭"),
    (16, "mute", "Mute", "M"),
]

# (axe SDL, clé config, nom affiché, symbole) — gâchettes analogiques
TRIGGERS = [
    (pygame.CONTROLLER_AXIS_TRIGGERLEFT, "l2", "L2", "L2"),
    (pygame.CONTROLLER_AXIS_TRIGGERRIGHT, "r2", "R2", "R2"),
]

GROUP_ORDER = ["keys", "space", "enter", "mouse"]
GROUP_ORDER_V2 = ["keys", "space", "enter", "backspace"]

ANSI = {
    "reset": "\033[0m",
    "bold": "\033[1m",
    "dim": "\033[2m",
    "gold": "\033[38;5;179m",
    "moss": "\033[38;5;107m",
    "rust": "\033[38;5;166m",
    "cream": "\033[38;5;223m",
    "grey": "\033[38;5;245m",
}
USE_COLOR = True


def paint(text: str, *styles: str) -> str:
    if not USE_COLOR or not styles:
        return text
    return "".join(ANSI[s] for s in styles) + text + ANSI["reset"]


def enable_ansi() -> bool:
    if sys.stdout is None or os.environ.get("NO_COLOR") is not None:
        return False
    if not sys.stdout.isatty():
        return True
    if os.name != "nt":
        return True
    try:
        kernel32 = ctypes.windll.kernel32
        handle = kernel32.GetStdHandle(-11)
        mode = ctypes.c_uint32()
        if not kernel32.GetConsoleMode(handle, ctypes.byref(mode)):
            return False
        return bool(kernel32.SetConsoleMode(handle, mode.value | 0x0004))
    except Exception:
        return False


def setup_console() -> None:
    for stream in (sys.stdout, sys.stderr):
        if stream is None:
            continue
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except Exception:
            pass
    if os.name == "nt" and sys.stdout is not None:
        try:
            ctypes.windll.kernel32.SetConsoleTitleW("ControllVibes")
        except Exception:
            pass


def _fallback_config_path() -> Path:
    base = Path(os.environ.get("APPDATA") or str(Path.home()))
    return base / "ControllVibes" / "config.json"


def load_config() -> dict:
    global CONFIG_PATH
    if not CONFIG_PATH.exists():
        try:
            save_config(DEFAULT_CONFIG)
        except OSError:
            CONFIG_PATH = _fallback_config_path()
            if not CONFIG_PATH.exists():
                CONFIG_PATH.parent.mkdir(parents=True, exist_ok=True)
                save_config(DEFAULT_CONFIG)
        return json.loads(json.dumps(DEFAULT_CONFIG))
    try:
        loaded = json.loads(CONFIG_PATH.read_text(encoding="utf-8"))
    except Exception as exc:
        raise SystemExit(f"config.json illisible : {exc}")
    if not isinstance(loaded, dict):
        raise SystemExit("config.json doit contenir un objet JSON.")
    merged = json.loads(json.dumps(DEFAULT_CONFIG))
    merged.update(loaded)
    if not isinstance(merged.get("groups"), dict):
        raise SystemExit("config.json : « groups » doit être un objet.")
    if not isinstance(merged.get("bindings"), dict):
        raise SystemExit("config.json : « bindings » doit être un objet.")
    merged["volume"] = max(0.0, min(1.0, float(merged.get("volume", 1.0))))
    merged["boost"] = max(1.0, min(6.0, float(merged.get("boost", 2.0))))
    merged["normalize"] = bool(merged.get("normalize", True))
    merged["always_on_top"] = bool(merged.get("always_on_top", False))
    merged["audio_device"] = str(merged.get("audio_device") or "")
    merged["input_device"] = str(merged.get("input_device") or "")
    return merged


def save_config(cfg: dict, path: Path | None = None) -> None:
    target = path or CONFIG_PATH
    target.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


# --------------------------------------------------------------------------- packs


@dataclass
class PackInfo:
    id: str
    name: str
    author: str
    kind: str  # "classic" | "v2" | "custom"
    path: Path
    icon: Path | None = None
    keys: int = 0
    sounds: int = 0
    has_release: bool = False
    custom: bool = False


def user_packs_dir(create: bool = True) -> Path:
    """Dossier des packs importés (.mechpack), à côté de l'exe ou dans %APPDATA%."""
    candidates = [APP_DIR / "packs", _fallback_config_path().parent / "packs"]
    for folder in candidates:
        try:
            if create:
                folder.mkdir(parents=True, exist_ok=True)
                probe = folder / ".write_test"
                probe.write_text("ok", encoding="utf-8")
                probe.unlink()
            if folder.is_dir():
                return folder
        except OSError:
            continue
    return candidates[-1]


def discover_packs() -> list[PackInfo]:
    packs: list[PackInfo] = []
    if CLASSIC_DIR.is_dir():
        packs.append(
            PackInfo(
                id="classic",
                name="Classic Keyboard",
                author="Mechvibes",
                kind="classic",
                path=CLASSIC_DIR,
                icon=None,
                keys=24,
                sounds=28,
                has_release=True,
            )
        )
    if PACKS_DIR.is_dir():
        for folder in sorted(PACKS_DIR.iterdir(), key=lambda p: p.name.lower()):
            cfg_path = folder / "config.json"
            if not folder.is_dir() or not cfg_path.is_file():
                continue
            try:
                meta = json.loads(cfg_path.read_text(encoding="utf-8"))
            except Exception:
                continue
            audio_name = meta.get("audio_file") or "sound.ogg"
            if not (folder / audio_name).is_file():
                continue
            defs = meta.get("definitions") or meta.get("defs") or {}
            if not isinstance(defs, dict):
                continue
            down = up = 0
            for definition in defs.values():
                timing = definition.get("timing") if isinstance(definition, dict) else None
                if not isinstance(timing, list):
                    continue
                if len(timing) == 1:
                    down += 1
                elif len(timing) == 2:
                    down += 1
                    up += 1
            icon_name = meta.get("icon")
            icon = folder / str(icon_name) if icon_name and (folder / str(icon_name)).is_file() else None
            packs.append(
                PackInfo(
                    id=folder.name,
                    name=str(meta.get("name") or folder.name),
                    author=str(meta.get("author") or "Mechvibes"),
                    kind="v2",
                    path=folder,
                    icon=icon,
                    keys=len(defs),
                    sounds=down + up,
                    has_release=up > 0,
                )
            )
    try:
        custom_dir = user_packs_dir(create=False)
    except Exception:
        custom_dir = None
    if custom_dir is not None and custom_dir.is_dir():
        for folder in sorted(custom_dir.iterdir(), key=lambda p: p.name.lower()):
            meta_path = folder / "pack.json"
            if not folder.is_dir() or not meta_path.is_file():
                continue
            try:
                meta = json.loads(meta_path.read_text(encoding="utf-8"))
            except Exception:
                continue
            groups = meta.get("groups") if isinstance(meta, dict) else None
            if not isinstance(groups, dict):
                continue
            presses = releases = 0
            for spec in groups.values():
                if not isinstance(spec, dict):
                    continue
                presses += sum(1 for rel in (spec.get("press") or []) if isinstance(rel, str) and (folder / rel).is_file())
                releases += sum(1 for rel in (spec.get("release") or []) if isinstance(rel, str) and (folder / rel).is_file())
            if presses == 0:
                continue
            key_spec = groups.get("keys") if isinstance(groups.get("keys"), dict) else {}
            keys_count = sum(1 for rel in (key_spec.get("press") or []) if isinstance(rel, str) and (folder / rel).is_file())
            packs.append(
                PackInfo(
                    id=folder.name,
                    name=str(meta.get("name") or folder.name),
                    author=str(meta.get("author") or "Pack custom"),
                    kind="custom",
                    path=folder,
                    icon=None,
                    keys=keys_count,
                    sounds=presses + releases,
                    has_release=releases > 0,
                    custom=True,
                )
            )
    return packs


def _slugify_pack_id(text: str) -> str:
    cleaned = "".join(ch if (ch.isalnum() or ch in "-_") else "-" for ch in text.lower().replace(" ", "-"))
    cleaned = cleaned.strip("-") or "mon-pack"
    return cleaned[:48]


def import_mechpack(zip_path: str | Path) -> PackInfo:
    """Importe une archive .mechpack (pack.json + sons WAV) dans le dossier des packs custom."""
    zip_path = Path(zip_path)
    try:
        zf = zipfile.ZipFile(zip_path)
    except Exception as exc:
        raise ValueError(f"Fichier illisible : {exc}")
    with zf:
        if "pack.json" not in zf.namelist():
            raise ValueError("pack.json manquant : ce n'est pas un pack ControllVibes.")
        try:
            meta = json.loads(zf.read("pack.json").decode("utf-8"))
        except Exception as exc:
            raise ValueError(f"pack.json invalide : {exc}")
        if not isinstance(meta, dict) or not isinstance(meta.get("groups"), dict):
            raise ValueError("pack.json incomplet (groups manquant).")
        files: dict[str, bytes] = {}
        for group, spec in meta["groups"].items():
            if not isinstance(spec, dict):
                continue
            for key_name in ("press", "release"):
                for rel in spec.get(key_name) or []:
                    if not isinstance(rel, str):
                        continue
                    pure = PurePosixPath(rel)
                    if pure.is_absolute() or ".." in pure.parts or not rel.lower().endswith(".wav"):
                        raise ValueError(f"Chemin de son refusé : {rel}")
                    if rel not in files:
                        try:
                            files[rel] = zf.read(rel)
                        except KeyError:
                            raise ValueError(f"Son manquant dans l'archive : {rel}")
        if not files:
            raise ValueError("Aucun son dans le pack.")
        existing = {p.id for p in discover_packs()}
        dest_root = user_packs_dir()
        base_id = _slugify_pack_id(str(meta.get("id") or meta.get("name") or "mon-pack"))
        pack_id = base_id
        counter = 2
        while pack_id in existing or (dest_root / pack_id).exists():
            pack_id = f"{base_id}-{counter}"
            counter += 1
        target = dest_root / pack_id
        target.mkdir(parents=True, exist_ok=False)
        try:
            for rel, data in files.items():
                out = target.joinpath(*PurePosixPath(rel).parts)
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_bytes(data)
            meta["id"] = pack_id
            (target / "pack.json").write_text(
                json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
            )
        except Exception:
            shutil.rmtree(target, ignore_errors=True)
            raise
    info = next((p for p in discover_packs() if p.id == pack_id), None)
    if info is None:
        raise ValueError("Import terminé mais pack introuvable.")
    return info


def resolve_pack(cfg: dict, override: str | None = None) -> tuple[PackInfo | None, list[PackInfo]]:
    packs = discover_packs()
    wanted = override or cfg.get("pack") or DEFAULT_PACK
    for info in packs:
        if info.id == wanted:
            return info, packs
    return (packs[0] if packs else None), packs


def sound_label(group: str, rel: str) -> str:
    stem = Path(rel).stem
    if group == "keys" and stem.isdigit():
        return f"touche {int(stem):02d}"
    if group == "space":
        return "espace"
    if group == "enter":
        return "entrée"
    if group == "mouse":
        return "clic souris" if stem == "down" else f"clic souris ({stem})"
    return f"{group} · {stem}"


_KEY_LABELS = {
    "ArrowUp": "flèche haut",
    "ArrowDown": "flèche bas",
    "ArrowLeft": "flèche gauche",
    "ArrowRight": "flèche droite",
    "ShiftLeft": "Maj gauche",
    "ShiftRight": "Maj droite",
    "ControlLeft": "Ctrl gauche",
    "ControlRight": "Ctrl droit",
    "AltLeft": "Alt gauche",
    "AltRight": "Alt droit",
    "MetaLeft": "Windows gauche",
    "MetaRight": "Windows droite",
    "CapsLock": "Verr. Maj",
    "Tab": "Tab",
    "Escape": "Échap",
    "Backquote": "`",
    "Minus": "-",
    "Equal": "=",
    "BracketLeft": "[",
    "BracketRight": "]",
    "Backslash": "\\",
    "Semicolon": ";",
    "Quote": "'",
    "Comma": ",",
    "Period": ".",
    "Slash": "/",
    "ContextMenu": "Menu",
    "PrintScreen": "Impr. écran",
    "ScrollLock": "Arrêt défil",
    "Pause": "Pause",
    "NumLock": "Verr. Num",
    "Insert": "Inser",
    "Delete": "Suppr",
    "Home": "Début",
    "End": "Fin",
    "PageUp": "Pg. préc.",
    "PageDown": "Pg. suiv.",
    "NumpadAdd": "Num +",
    "NumpadSubtract": "Num -",
    "NumpadMultiply": "Num *",
    "NumpadDivide": "Num /",
    "NumpadDecimal": "Num .",
}


def key_display_name(key: str) -> str:
    if key in _KEY_LABELS:
        return _KEY_LABELS[key]
    if key.startswith("Key") and len(key) == 4:
        return key[3]
    if key.startswith("Digit") and len(key) == 6:
        return key[5]
    if key.startswith("Numpad") and key[6:].isdigit():
        return f"Num {key[6:]}"
    if key.startswith("F") and key[1:].isdigit():
        return key
    return key


def group_for_key(key: str) -> str:
    if key == "Space":
        return "space"
    if key in ("Enter", "NumpadEnter"):
        return "enter"
    if key == "Backspace":
        return "backspace"
    return "keys"


def label_for_key(key: str, group: str) -> str:
    if group == "keys":
        return f"touche {key_display_name(key)}"
    if group == "space":
        return "espace"
    if group == "enter":
        return "entrée"
    if group == "backspace":
        return "retour"
    return key_display_name(key)


def group_display(group: str, kind: str) -> str:
    if group == "keys":
        return "touches (aléatoire)"
    if group == "space":
        return "espace"
    if group == "enter":
        return "entrée"
    if group == "backspace":
        return "retour"
    if group == "mouse":
        return "clic souris" if kind in ("classic", "custom") else "retour"
    return group


_AMP_TARGET = 0.97
_LUT_CACHE: dict[float, list[int]] = {}


def _gain_lut(boost: float) -> list[int]:
    key = round(max(0.0, float(boost)), 3)
    lut = _LUT_CACHE.get(key)
    if lut is not None:
        return lut
    if key <= 1.001:
        lut = list(range(-32768, 32768))
    else:
        fs = 32767.0
        denom = math.tanh(key)
        lut = []
        for x in range(-32768, 32768):
            y = fs * math.tanh(key * (x / fs)) / denom
            lut.append(int(round(max(-32768.0, min(32767.0, y)))))
    _LUT_CACHE[key] = lut
    return lut


def _process_samples(samples: array, lut: list[int], normalize: bool) -> array:
    if not normalize:
        return array("h", (lut[s + 32768] for s in samples))
    peak = max(max(samples), -min(samples))
    if peak <= 0:
        return samples
    scale = _AMP_TARGET * 32767.0 / peak
    return array("h", (lut[int(s * scale) + 32768] for s in samples))


def _process_sound(snd: pygame.mixer.Sound, cfg: dict) -> pygame.mixer.Sound:
    normalize = bool(cfg.get("normalize", True))
    boost = float(cfg.get("boost", 2.0))
    if not normalize and boost <= 1.001:
        return snd
    lut = _gain_lut(boost)
    raw = snd.get_raw()
    samples = array("h")
    samples.frombytes(raw)
    if sys.byteorder != "little":
        samples.byteswap()
    out = _process_samples(samples, lut, normalize)
    if sys.byteorder != "little":
        out.byteswap()
    try:
        return pygame.mixer.Sound(buffer=out.tobytes())
    except pygame.error:
        return snd


class PackBank:
    """Sons préchargés d'un pack : groupes d'appui (press) et de relâchement (release)."""

    def __init__(self, info: PackInfo, cfg: dict):
        self.info = info
        self.cfg = cfg
        self.volume = max(0.0, min(1.0, float(cfg.get("volume", 1.0))))
        self.press: dict[str, list[tuple[str, pygame.mixer.Sound]]] = {}
        self.release: dict[str, list[tuple[str, pygame.mixer.Sound]]] = {}
        self.bindings: dict | None = None
        self.player = None  # callable(pcm_bytes) : utilisé par le mixeur micro
        self._all: list[pygame.mixer.Sound] = []
        if info.kind == "classic":
            self._load_classic(cfg)
        elif info.kind == "custom":
            self._load_custom()
        else:
            self._load_v2()
        self.set_volume(self.volume)

    def _add(self, table: dict, group: str, label: str, snd: pygame.mixer.Sound) -> None:
        try:
            raw = snd.get_raw()
        except Exception:
            raw = None
        table.setdefault(group, []).append((label, snd, raw))
        self._all.append(snd)

    def _prep(self, snd: pygame.mixer.Sound) -> pygame.mixer.Sound:
        return _process_sound(snd, self.cfg)

    def _load_classic(self, cfg: dict) -> None:
        base = self.info.path
        groups = cfg.get("groups") or DEFAULT_CONFIG["groups"]
        for group, files in groups.items():
            for rel in files or []:
                path = base / rel
                if not path.is_file():
                    continue
                try:
                    snd = self._prep(pygame.mixer.Sound(str(path)))
                except pygame.error:
                    continue
                self._add(self.press, group, sound_label(group, rel), snd)
        up = base / "mouse" / "up.wav"
        if up.is_file():
            try:
                self._add(self.release, "mouse", "relâchement souris", self._prep(pygame.mixer.Sound(str(up))))
            except pygame.error:
                pass

    @staticmethod
    def _custom_label(group: str, index: int) -> str:
        if group == "keys":
            return f"touche {index + 1:02d}"
        if group == "space":
            return "espace"
        if group == "enter":
            return "entrée"
        if group == "mouse":
            return "clic souris"
        return group

    def _load_custom(self) -> None:
        meta = json.loads((self.info.path / "pack.json").read_text(encoding="utf-8"))
        groups = meta.get("groups") or {}
        for group, spec in groups.items():
            if not isinstance(spec, dict):
                continue
            for release, key_name in ((False, "press"), (True, "release")):
                table = self.release if release else self.press
                for index, rel in enumerate(spec.get(key_name) or []):
                    if not isinstance(rel, str):
                        continue
                    path = self.info.path / rel
                    if not path.is_file():
                        continue
                    try:
                        snd = self._prep(pygame.mixer.Sound(str(path)))
                    except pygame.error:
                        continue
                    self._add(table, group, self._custom_label(group, index), snd)
        raw_bindings = meta.get("bindings")
        if isinstance(raw_bindings, dict):
            self.bindings = {str(k): str(v) for k, v in raw_bindings.items()}

    def _load_v2(self) -> None:
        meta = json.loads((self.info.path / "config.json").read_text(encoding="utf-8"))
        audio_path = self.info.path / str(meta.get("audio_file") or "sound.ogg")
        mixer = pygame.mixer.get_init()
        if not mixer:
            raise RuntimeError("mixer audio non initialisé")
        freq, fmt, channels = mixer
        frame_size = channels * (abs(int(fmt)) // 8)
        src = pygame.mixer.Sound(str(audio_path))
        raw = src.get_raw()
        del src
        total_frames = len(raw) // frame_size

        def slice_sound(start_ms: float, end_ms: float) -> pygame.mixer.Sound | None:
            first = max(0, int(round(start_ms / 1000.0 * freq)))
            last = min(total_frames, int(round(end_ms / 1000.0 * freq)))
            if last - first < 16:
                return None
            chunk = raw[first * frame_size : last * frame_size]
            try:
                return self._prep(pygame.mixer.Sound(buffer=chunk))
            except pygame.error:
                return None

        defs = meta.get("definitions") or meta.get("defs") or {}
        for key in sorted(defs):
            definition = defs[key]
            timing = definition.get("timing") if isinstance(definition, dict) else None
            if not isinstance(timing, list) or len(timing) not in (1, 2):
                continue
            group = group_for_key(key)
            label = label_for_key(key, group)
            segments: list[pygame.mixer.Sound | None] = []
            for segment in timing:
                try:
                    start_ms, end_ms = float(segment[0]), float(segment[1])
                except (TypeError, ValueError, IndexError):
                    segments.append(None)
                    continue
                if end_ms <= start_ms:
                    segments.append(None)
                    continue
                segments.append(slice_sound(start_ms, end_ms))
            if segments[0] is not None:
                self._add(self.press, group, label, segments[0])
            if len(segments) == 2 and segments[1] is not None:
                self._add(self.release, group, label, segments[1])

        if "mouse" not in self.press:
            alias = self.press.get("backspace") or self.press.get("keys")
            if alias:
                self.press["mouse"] = alias
        if "mouse" not in self.release:
            alias = self.release.get("backspace") or self.release.get("keys")
            if alias:
                self.release["mouse"] = alias

    def set_volume(self, volume: float) -> None:
        self.volume = max(0.0, min(1.0, float(volume)))
        for snd in self._all:
            snd.set_volume(self.volume)

    def play(self, group: str | None, release: bool = False) -> str | None:
        if not group:
            return None
        table = self.release if release else self.press
        entries = table.get(group)
        if not entries and not release:
            entries = self.press.get("keys")
        if not entries:
            return None
        label, snd, raw = random.choice(entries)
        if self.player is not None and raw:
            self.player(raw)
        else:
            snd.play()
        return label

    def test_order(self) -> list[str]:
        return GROUP_ORDER_V2 if self.info.kind == "v2" else GROUP_ORDER


# --------------------------------------------------------------------------- audio / manette


VIRTUAL_OUTPUT_HINTS = (
    "cable input",
    "vb-audio",
    "voicemeeter input",
    "voicemeeter aux input",
    "virtual cable",
    "virtual audio cable",
    "cable-a",
    "cable-b",
)


def _apply_mixer_device(device_name: str | None) -> None:
    """(Ré)initialise le mixer pygame sur une sortie précise (None = sortie par défaut)."""
    pygame.mixer.quit()
    try:
        pygame.mixer.init(frequency=44100, size=-16, channels=2, buffer=512, devicename=device_name or None)
    except pygame.error:
        if device_name:
            pygame.mixer.init(frequency=44100, size=-16, channels=2, buffer=512)
        else:
            raise
    pygame.mixer.set_num_channels(32)


def init_audio(device_name: str | None = None) -> None:
    pygame.mixer.pre_init(44100, -16, 2, 512)
    pygame.init()
    try:
        _apply_mixer_device(device_name)
    except pygame.error:
        _apply_mixer_device(None)
    try:
        sdl_ctrl.init()
    except Exception:
        pass


def list_output_devices() -> list[str]:
    try:
        from pygame._sdl2 import audio as sdl_audio

        return [str(name) for name in sdl_audio.get_audio_device_names(False)]
    except Exception:
        return []


def set_audio_device(device_name: str | None) -> None:
    """Change la sortie audio du mixer (lève pygame.error si le périphérique refuse l'ouverture)."""
    _apply_mixer_device(device_name or None)


def is_virtual_output(name: str | None) -> bool:
    low = (name or "").lower()
    return any(hint in low for hint in VIRTUAL_OUTPUT_HINTS)


def find_virtual_output(devices: list[str]) -> str | None:
    for hint in ("cable input", "cable-a", "cable-b", "voicemeeter input", "voicemeeter aux input"):
        for device in devices:
            if hint in device.lower():
                return device
    for device in devices:
        if is_virtual_output(device):
            return device
    return None


def list_controllers() -> list[str]:
    names: list[str] = []
    try:
        count = pygame.joystick.get_count()
    except pygame.error:
        return names
    for i in range(count):
        try:
            names.append(pygame.joystick.Joystick(i).get_name())
        except pygame.error:
            continue
    return names


def try_attach():
    try:
        if pygame.joystick.get_count() == 0:
            return None
    except pygame.error:
        return None
    try:
        return sdl_ctrl.Controller(0)
    except pygame.error:
        return None


def is_attached(ctrl) -> bool:
    try:
        return bool(ctrl.attached())
    except Exception:
        return False


def trigger_value(raw: float, shifted: bool) -> float:
    """pygame-ce renvoie les axes bruts (-32768..32767) ; les gâchettes vont de 0 à 32767."""
    if shifted:
        value = (raw + 32768.0) / 65535.0
    else:
        value = raw / 32767.0
    return max(0.0, min(1.0, value))


class PadListener:
    """Lit la manette, joue les sons du pack courant et remonte les appuis."""

    def __init__(
        self,
        bank: PackBank,
        bindings: dict,
        press_t: float = 0.6,
        release_t: float = 0.35,
        on_press=None,
        on_status=None,
        debounce: float = 0.03,
    ):
        self.bank = bank
        self.bindings = bindings
        self.press_t = press_t
        self.release_t = release_t
        self.on_press = on_press
        self.on_status = on_status
        self.debounce = debounce
        self.ctrl = None
        self._pressed = [False] * 17
        self._trig_down = {ax: False for ax, *_ in TRIGGERS}
        self._trig_shifted = {ax: False for ax, *_ in TRIGGERS}
        self._last_fire: dict[str, float] = {}

    def set_bank(self, bank: PackBank) -> None:
        self.bank = bank

    def _attach(self, ctrl) -> None:
        self.ctrl = ctrl
        self._pressed = [False] * 17
        self._trig_down = {ax: False for ax, *_ in TRIGGERS}
        self._trig_shifted = {}
        for ax, *_ in TRIGGERS:
            try:
                rest = float(ctrl.get_axis(ax))
            except pygame.error:
                rest = 0.0
            self._trig_shifted[ax] = rest < -0.5
        self._last_fire.clear()
        if self.on_status:
            self.on_status(True, ctrl.name)

    def _detach(self) -> None:
        self.ctrl = None
        if self.on_status:
            self.on_status(False, None)

    def _fire(self, key: str, human: str, sym: str, release: bool) -> None:
        bindings = getattr(self.bank, "bindings", None) or self.bindings
        group = bindings.get(key)
        label = self.bank.play(group, release=release)
        if release or not label:
            return
        if self.on_press:
            self.on_press(key, human, sym, label)

    def poll(self) -> None:
        try:
            pygame.event.get()
        except pygame.error:
            pass

        if self.ctrl is None:
            ctrl = try_attach()
            if ctrl is None:
                return
            self._attach(ctrl)

        if not is_attached(self.ctrl):
            self._detach()
            return

        now = time.perf_counter()
        for idx, key, human, sym in BUTTONS:
            try:
                down = bool(self.ctrl.get_button(idx))
            except pygame.error:
                down = False
            if down and not self._pressed[idx]:
                if now - self._last_fire.get(key, 0.0) >= self.debounce:
                    self._last_fire[key] = now
                    self._fire(key, human, sym, release=False)
            elif not down and self._pressed[idx]:
                self._fire(key, human, sym, release=True)
            self._pressed[idx] = down

        for ax, key, human, sym in TRIGGERS:
            try:
                raw = float(self.ctrl.get_axis(ax))
            except pygame.error:
                raw = 0.0
            value = trigger_value(raw, self._trig_shifted.get(ax, False))
            if not self._trig_down[ax] and value >= self.press_t:
                self._trig_down[ax] = True
                self._fire(key, human, sym, release=False)
            elif self._trig_down[ax] and value <= self.release_t:
                self._trig_down[ax] = False
                self._fire(key, human, sym, release=True)


# --------------------------------------------------------------------------- affichage / CLI


def print_banner() -> None:
    print()
    print(paint("  CONTROLLVIBES", "gold", "bold") + paint("  ·  sons mécaniques pour ta manette", "grey"))
    print(paint("  " + "─" * 52, "dim"))
    print()


def build_legend(bindings: dict, kind: str) -> list[tuple[str, str]]:
    by_group: dict[str, list[str]] = {}
    for _, key, _human, sym in BUTTONS + TRIGGERS:
        group = bindings.get(key)
        if group:
            by_group.setdefault(group, []).append(sym)
    order = GROUP_ORDER_V2 if kind == "v2" else GROUP_ORDER
    lines: list[tuple[str, str]] = []
    for group in order + [g for g in by_group if g not in order]:
        if group not in by_group:
            continue
        lines.append((" ".join(by_group[group]), group_display(group, kind)))
    return lines


def print_list(cfg: dict, selected: PackInfo | None, packs: list[PackInfo]) -> None:
    print_banner()
    pygame.init()
    names = list_controllers()
    if names:
        print(paint("  Manette(s) détectée(s) :", "gold", "bold"))
        for name in names:
            print(f"  {paint('●', 'moss')} {name}")
    else:
        print(paint("  Aucune manette détectée pour le moment.", "rust"))
    print()
    print(paint("  PACKS", "gold", "bold") + paint(f"  ({len(packs)})", "grey"))
    print(paint("  " + "─" * 58, "dim"))
    for info in packs:
        marker = paint("●", "moss") if selected and info.id == selected.id else paint("○", "dim")
        print(f"  {marker} {info.id:<26} {paint(info.name, 'cream')}  {paint(f'· {info.sounds} sons', 'grey')}")
    print()
    if selected:
        print(paint(f"  RACCORDEMENTS — {selected.name}", "gold", "bold"))
        print(paint("  " + "─" * 58, "dim"))
        for left, right in build_legend(cfg.get("bindings", {}), selected.kind):
            print(f"  {paint(f'{left:<28}', 'cream')} {paint('→', 'dim')}  {paint(right, 'moss')}")
        print()
    pygame.quit()


def test_bank(bank: PackBank) -> int:
    print_banner()
    print(paint(f"  Pack : {bank.info.name}  ·  {bank.info.sounds} sons", "cream"))
    print()
    played = 0
    for group in bank.test_order():
        entries = bank.press.get(group) or []
        if not entries:
            continue
        label = bank.play(group)
        print(f"  {paint(group_display(group, bank.info.kind), 'gold'):<22} {paint('→', 'dim')} {paint(str(label), 'moss')}", flush=True)
        played += 1
        pygame.time.delay(280)
        if bank.release.get(group):
            up_label = bank.play(group, release=True)
            print(f"  {paint('  relâchement', 'grey'):<22} {paint('→', 'dim')} {paint(str(up_label), 'moss')}", flush=True)
            played += 1
            pygame.time.delay(200)
    print()
    print(paint(f"  {played} son(s) joué(s)." if played else "  Aucun son à jouer.", "grey"))
    return 0 if played else 1


def run_cli(cfg: dict, bank: PackBank) -> int:
    bindings = cfg.get("bindings", {})

    def on_status(connected: bool, name: str | None) -> None:
        if connected:
            print(f"  {paint('●', 'moss')} Manette connectée : {paint(str(name), 'cream', 'bold')}")
            print(paint("  Appuie sur les boutons — Ctrl+C pour quitter.", "dim"))
            print(flush=True)
        else:
            print(paint("  En attente d'une manette… branche ta DualSense en USB ou Bluetooth.", "grey"), flush=True)

    def on_press(key: str, human: str, sym: str, label: str) -> None:
        stamp = time.strftime("%H:%M:%S")
        print(
            f"{paint(stamp, 'dim')}  {paint(f'{sym}  {human}', 'gold', 'bold')}  {paint('→', 'dim')}  {paint(label, 'moss')}",
            flush=True,
        )

    print_banner()
    print(paint(f"  Pack : {bank.info.name}  ·  volume {int(round(bank.volume * 100))}%", "grey"))
    print()
    listener = PadListener(
        bank,
        bank.bindings or bindings,
        float(cfg.get("trigger_press_threshold", 0.6)),
        float(cfg.get("trigger_release_threshold", 0.35)),
        on_press=on_press,
        on_status=on_status,
    )
    on_status(False, None)
    clock = pygame.time.Clock()
    try:
        while True:
            listener.poll()
            clock.tick(240)
    except KeyboardInterrupt:
        print()
        print(paint("  À bientôt.", "grey"))
    return 0


def main(argv: list[str] | None = None) -> int:
    global USE_COLOR

    setup_console()
    USE_COLOR = enable_ansi()

    parser = argparse.ArgumentParser(description="ControllVibes — sons mécaniques pour ta manette (DualSense, Xbox, Switch Pro…).")
    parser.add_argument("--test", action="store_true", help="joue un échantillon du pack puis quitte")
    parser.add_argument("--list", action="store_true", help="affiche manettes, packs et raccordements")
    parser.add_argument("--cli", action="store_true", help="mode console sans interface graphique")
    parser.add_argument("--devices", action="store_true", help="liste les sorties audio et les entrées micro disponibles")
    parser.add_argument("--pack", default=None, help="id du pack à utiliser (ex. cherrymx-red-abs)")
    parser.add_argument("--volume", type=float, default=None, help="volume de la session (0.0 à 1.0)")
    parser.add_argument("--device", default=None, help="sortie audio à utiliser (ex. « CABLE Input » pour le micro virtuel)")
    args = parser.parse_args(argv)

    cfg = load_config()
    if args.volume is not None:
        cfg["volume"] = max(0.0, min(1.0, args.volume))
    if args.device is not None:
        cfg["audio_device"] = args.device

    if args.list:
        info, packs = resolve_pack(cfg, args.pack)
        print_list(cfg, info, packs)
        return 0

    if args.devices:
        init_audio(cfg.get("audio_device") or None)
        print("Sorties audio :")
        for name in list_output_devices():
            print("  -", name)
        try:
            import micmix

            print("Entrées micro :")
            for name, _index in micmix.list_input_choices():
                print("  -", name)
        except Exception as exc:
            print("  (entrées indisponibles :", exc, ")")
        try:
            pygame.quit()
        except Exception:
            pass
        return 0

    if args.test or args.cli:
        init_audio(cfg.get("audio_device") or None)
        try:
            info, _packs = resolve_pack(cfg, args.pack)
            if info is None:
                print(paint("Aucun pack trouvé dans sounds/.", "rust"))
                return 1
            bank = PackBank(info, cfg)
            if args.test:
                return test_bank(bank)
            return run_cli(cfg, bank)
        finally:
            try:
                pygame.quit()
            except Exception:
                pass

    import gui

    return gui.run_gui(cfg, pack_override=args.pack)


if __name__ == "__main__":
    sys.exit(main())
