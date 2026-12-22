"""Build grayscale idle sprites for units that have completed their map action."""

import json
from pathlib import Path

from PIL import Image, ImageOps

ROOT = Path(__file__).resolve().parents[1]
data = json.loads((ROOT / "assets/frontier.json").read_text(encoding="utf-8-sig"))
for path in sorted({path for side in data["animations"] for path in side}):
    source = ROOT / "assets" / path
    output = source.parent / "gray" / source.name
    output.parent.mkdir(parents=True, exist_ok=True)
    with Image.open(source) as sheet:
        idle = sheet.convert("RGBA").crop((0, 0, 512, 512))
        gray = ImageOps.grayscale(idle)
        gray.putalpha(idle.getchannel("A"))
        gray.save(output, optimize=True)
