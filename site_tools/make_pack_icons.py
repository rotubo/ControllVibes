#!/usr/bin/env python3
"""Génère assets/pack_icons/<id>.png (256x256) pour tous les packs (icône du pack ou monogramme stylé)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
PACKS_DIR = ROOT / "sounds" / "packs"
CLASSIC = ROOT / "sounds" / "classic"
OUT = ROOT / "assets" / "pack_icons"
SIZE = 256
FONT_BOLD = "C:/Windows/Fonts/georgiab.ttf"
FONT_UI = "C:/Windows/Fonts/segoeuib.ttf"

# id -> (fond, texte, monogramme)
GENERATED = {
    "classic": ("#b0532c", "#fff7ec", "CK"),
    "eg-crystal-purple": ("#7a5a8a", "#fff7ec", "CP"),
    "wob-rainy75-pro": ("#b98a3e", "#fff7ec", "W75"),
    "aula-f75-max": ("#5c6b3a", "#fff7ec", "A75"),
    "aula-f75": ("#6f7d4e", "#fff7ec", "AULA"),
    "aula-f75-reaper": ("#3f4a2c", "#fff7ec", "F75"),
    "keychron-q3": ("#2b2622", "#fff7ec", "Q3"),
    "orange-deluxe": ("#c46a2e", "#fff7ec", "IKKI"),
    "gravastar-v60-pro": ("#7a5140", "#fff7ec", "V60"),
    "epomaker-creamy-jade": ("#6b8a7a", "#fff7ec", "JADE"),
    "epomaker-creamy-jade": ("#6b8a7a", "#fff7ec", "JADE"),
    "zoom-tkl-morandi": ("#7a6a8a", "#fff7ec", "ZTKL"),
    "rainy75-violet": ("#6b4f7a", "#fff7ec", "R75"),
}


def darker(hex_color: str, factor: float = 0.72) -> tuple[int, int, int]:
    hex_color = hex_color.lstrip("#")
    r, g, b = (int(hex_color[i : i + 2], 16) for i in (0, 2, 4))
    return (int(r * factor), int(g * factor), int(b * factor))


def make_monogram(pack_id: str, bg: str, fg: str, text: str) -> Image.Image:
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    edge = darker(bg) + (255,)
    d.rounded_rectangle([8, 8, SIZE - 8, SIZE - 8], radius=52, fill=bg, outline=edge, width=6)
    # liseré intérieur discret
    hi = tuple(min(255, c + 26) for c in darker(bg)) + (90,)
    d.rounded_rectangle([24, 24, SIZE - 24, SIZE - 24], radius=40, outline=hi, width=2)
    # monogramme auto-ajusté
    size = 100 if len(text) <= 3 else 72
    font = ImageFont.truetype(FONT_BOLD, size)
    while True:
        box = d.textbbox((0, 0), text, font=font)
        if box[2] - box[0] <= 184 or size <= 40:
            break
        size -= 4
        font = ImageFont.truetype(FONT_BOLD, size)
    tw, th = box[2] - box[0], box[3] - box[1]
    d.text(((SIZE - tw) / 2 - box[0], (SIZE - th) / 2 - box[1] - 4), text, font=font, fill=fg)
    # petit trait décoratif sous le monogramme
    bar_w = 44
    d.rounded_rectangle([(SIZE - bar_w) / 2, 196, (SIZE + bar_w) / 2, 203], radius=3, fill=fg)
    return img


def from_source(path: Path) -> Image.Image:
    img = Image.open(path).convert("RGB")
    w, h = img.size
    side = min(w, h)
    left = (w - side) // 2
    top = (h - side) // 2
    img = img.crop((left, top, left + side, top + side)).resize((SIZE, SIZE), Image.LANCZOS)
    # coins arrondis transparents pour un rendu homogène
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, SIZE, SIZE], radius=48, fill=255)
    out = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    out.paste(img, (0, 0), mask)
    return out


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    made = 0
    # classic
    src = GENERATED if False else None
    classic_gen = GENERATED["classic"]
    make_monogram("classic", *classic_gen).save(OUT / "classic.png")
    made += 1
    for folder in sorted(PACKS_DIR.iterdir()):
        if not folder.is_dir():
            continue
        cfg_path = folder / "config.json"
        if not cfg_path.is_file():
            continue
        pack_id = folder.name
        cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
        icon_name = cfg.get("icon")
        icon_path = folder / str(icon_name) if icon_name else None
        if icon_path and icon_path.is_file():
            try:
                from_source(icon_path).save(OUT / f"{pack_id}.png")
                made += 1
                print(f"  {pack_id:<26} icone du pack")
                continue
            except Exception as exc:
                print(f"  {pack_id:<26} image illisible ({exc}), monogramme")
        bg, fg, text = GENERATED.get(pack_id, ("#5c6b3a", "#fff7ec", "".join(w[0] for w in cfg.get("name", pack_id).split()[:3]).upper()[:4] or "CV"))
        make_monogram(pack_id, bg, fg, text).save(OUT / f"{pack_id}.png")
        made += 1
        print(f"  {pack_id:<26} monogramme {text}")
    print(f"{made} icones -> {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
