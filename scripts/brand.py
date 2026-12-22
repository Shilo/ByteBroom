# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0", "resvg-py==0.5.0"]
# ///
"""Rebuild the ByteBroom brand files with uv run scripts/brand.py. No fonts needed. See docs/brand.md."""

import re
from io import BytesIO
from math import hypot
from pathlib import Path
from random import Random
from struct import pack, unpack_from

from PIL import Image
from resvg_py import svg_to_bytes

ROOT = Path(__file__).resolve().parents[1]
MASTERS = ROOT / "scripts" / "brand"
ICONS = ROOT / "src-tauri" / "icons"
PUBLIC = ROOT / "public"
BRAND = PUBLIC / "brand"
NIGHT = "#141716"
# The colors on dark backgrounds and what they become on light ones.
CREAM, GREEN = "#f3e6c8", "#1f6f5c"
GOLD, INK = "#f2c14e", "#181c1a"
# Where the broom is inside the icon: x, y, width, height.
BROOM = (38, 34, 158, 182)


def read(path):
    """The drawing inside an SVG and its box: x, y, width, height."""
    text = path.read_text(encoding="utf-8")
    box = [float(n) for n in re.search(r'viewBox="([^"]+)"', text)[1].split()]
    body = re.sub(r"<!--.*?-->|<title>.*?</title>", "", re.search(r"<svg[^>]*>(.*)</svg>", text, re.S)[1])
    return re.sub(r"\s*\n\s*", "", body), box


def place(art, width, x, y):
    """Put a drawing at x, y with this width. Returns the markup and the height."""
    body, (left, top, w, h) = art
    k = width / w
    return f'<g transform="translate({x - left * k:.2f} {y - top * k:.2f}) scale({k:.4f})">{body}</g>', h * k


def svg(width, height, *parts):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">'
            f"<title>ByteBroom</title>{''.join(parts)}</svg>\n")


def write(name, text):
    (BRAND / f"{name}.svg").write_text(text, encoding="utf-8", newline="\n")


def render(text, width):
    return Image.open(BytesIO(svg_to_bytes(svg_string=text, width=width))).convert("RGBA")


def frames(path):
    """The PNG drawings inside an ICO, by size."""
    data = path.read_bytes()
    found = {}
    for i in range(unpack_from("<H", data, 4)[0]):
        size, *_, length, offset = unpack_from("<BBBBHHII", data, 6 + 16 * i)
        found[size or 256] = data[offset:offset + length]
    return found


def ico(images):
    head, body = pack("<HHH", 0, 1, len(images)), b""
    for size, data in images.items():
        head += pack("<BBBBHHII", size, size, 0, 0, 1, 32, len(data), 6 + 16 * len(images) + len(body))
        body += data
    return head + body


def scatter():
    """Zeros and ones that the broom swept into the corners. The same picture every time."""
    random = Random(8)
    colors = [GREEN] * 5 + ["#2c3431"] * 7 + [GOLD, "#d9573f", CREAM]
    bits = []
    for _ in range(4000):
        # How far in from the side, and how far up from the bottom.
        x, up, size = random.uniform(0, 560), random.uniform(0, 520), random.uniform(15, 27)
        in_pile = x / 560 + up / 520 < random.uniform(0.35, 1)
        # Nothing behind or close to the name and the catchphrase, or they get hard to read.
        by_the_text = x > 90 and up > 125
        if in_pile and not by_the_text and all(hypot(x - b[0], up - b[1]) > (size + b[2]) * 0.86 for b in bits):
            bits.append((x, up, size))
    parts = []
    for x, up, size in bits:
        for side in (x, 1280 - x):
            shape = random.choice(('<rect x="-6" y="-10" width="12" height="20" rx="6"/>', '<path d="M-4 -7 1 -10V10"/>'))
            parts.append(f'<g transform="translate({side:.1f} {640 - up:.1f}) rotate({random.uniform(-75, 75):.0f}) '
                         f'scale({size / 15:.2f})" stroke="{random.choice(colors)}">{shape}</g>')
    return f'<g fill="none" stroke-width="5" stroke-linecap="round" stroke-linejoin="round">{"".join(parts)}</g>'


BRAND.mkdir(parents=True, exist_ok=True)
source = (ICONS / "icon.svg").read_text(encoding="utf-8")
name = read(MASTERS / "wordmark.svg")
light_name = (name[0].replace(CREAM, INK).replace(GOLD, GREEN), name[1])

# The app icon is the tile and the favicon. Without its green square, the broom is the symbol.
for file in ("icon", "favicon"):
    write(file, source.strip() + "\n")
render(source, 1024).save(BRAND / "icon.png", optimize=True)
drawing = re.sub(r"<rect[^>]*/>", "", read(ICONS / "icon.svg")[0])
broom = (drawing, BROOM)
light_broom = (drawing.replace(CREAM, GREEN), BROOM)

drawn = frames(ICONS / "icon.ico")
small = {size: drawn[size] for size in (16, 32, 48)}
for size, data in small.items():
    (BRAND / f"favicon-{size}.png").write_bytes(data)
(BRAND / "favicon.ico").write_bytes(ico(small))

for suffix, symbol, word in (("", broom, name), ("-light", light_broom, light_name)):
    write(f"mark{suffix}", svg(256, 256, place(symbol, 196, 30, 16)[0]))
    write(f"horizontal{suffix}", svg(680, 148, place(symbol, 129, 0, 0)[0], place(word, 530, 150, 32)[0]))
    below, word_height = place(word, 560, 0, 288)
    write(f"stacked{suffix}", svg(560, round(288 + word_height), place(symbol, 226, 167, 0)[0], below))

# Social preview: the logo and the catchphrase in the middle, the swept bits in the corners.
logo, logo_height = place(read(BRAND / "horizontal.svg"), 720, 280, 150)
tagline, _ = place(read(MASTERS / "og-tagline.svg"), 730, 275, 150 + logo_height + 46)
preview = svg(1280, 640, f'<rect width="1280" height="640" fill="{NIGHT}"/>', scatter(), logo, tagline)
render(preview, 1280).convert("RGB").save(PUBLIC / "og.png", optimize=True)
if (PUBLIC / "og.png").stat().st_size >= 1_000_000:
    raise ValueError("GitHub takes a social preview only under 1 MB")
