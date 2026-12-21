"""Subset the OFL-licensed Noto Sans TC font to the game's displayed characters."""

from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "target/font-cache/NotoSansTC-variable.ttf"
OUTPUT = ROOT / "assets/fonts/ThreeKingdomsTC.ttf"

font = TTFont(SOURCE)
font = instantiateVariableFont(font, {"wght": 500}, inplace=True)
paths = list((ROOT / "src").glob("*.rs")) + [
    ROOT / "assets/frontier.json",
    ROOT / "assets/campaign.json",
    ROOT / "assets/endings.json",
    ROOT / "assets/weapons.json",
]
characters = set("".join(path.read_text(encoding="utf-8-sig") for path in paths))
characters.update(chr(code) for code in range(32, 127))
characters.update("體力回合招募行走揮砍受擊蜀魏弓箭主城城邑中立秒")
options = subset.Options()
subsetter = subset.Subsetter(options=options)
subsetter.populate(text="".join(sorted(characters)))
subsetter.subset(font)

# Give the modified subset its own family name.
for record in font["name"].names:
    names = {1: "Three Kingdoms TC", 2: "Medium", 3: "ThreeKingdomsTC-Medium",
             4: "Three Kingdoms TC Medium", 6: "ThreeKingdomsTC-Medium"}
    if record.nameID in names:
        record.string = names[record.nameID].encode(record.getEncoding())
font.save(OUTPUT)
print(f"Saved {OUTPUT.name}, {OUTPUT.stat().st_size} bytes")
