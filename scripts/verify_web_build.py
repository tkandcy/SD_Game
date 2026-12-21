"""Check the built Pages entry point, subdirectory URLs and required game assets."""
import argparse
import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

parser = argparse.ArgumentParser()
parser.add_argument("directory", type=Path)
parser.add_argument("--base-path", required=True)
args = parser.parse_args()
root = args.directory.resolve()
base = "/" + args.base_path.strip("/") + "/"
if base == "//":
    base = "/"
html = (root / "index.html").read_text(encoding="utf-8")
assert "data-trunk" not in html, "Unbuilt Trunk source was uploaded"
urls = re.findall(r'''(?:src|href)=["']([^"']+)["']''', html)
urls += re.findall(r'''from\s+["']([^"']+\.js)["']''', html)
checked = 0
for url in urls:
    parsed = urlsplit(url)
    if parsed.scheme or parsed.netloc or not parsed.path or parsed.path == base:
        continue
    path = unquote(parsed.path)
    if path.startswith("/"):
        assert path.startswith(base), f"Asset misses Pages base path: {url}"
        path = path[len(base):]
    target = (root / path).resolve()
    assert target.is_relative_to(root), f"Asset escapes build directory: {url}"
    assert target.is_file(), f"Missing built asset: {url}"
    checked += 1
assert checked > 0, "No built script or preload links found"
assert list(root.glob("*.wasm")), "Missing WebAssembly binary"
for asset in ["assets/frontier.json", "assets/weapons.json", "assets/battlefields.json",
              "assets/art/terrain.png", "assets/art/powder-barrel.png",
              "assets/art/animations/zhao.png", "assets/audio/explosion.wav",
              "assets/fonts/ThreeKingdomsTC.ttf"]:
    assert (root / asset).is_file(), f"Missing game asset: {asset}"
print(f"Verified {checked} entry-point assets and game data for {base}")
