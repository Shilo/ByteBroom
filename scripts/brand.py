# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0", "resvg-py==0.5.0"]
# ///
"""Rebuild the ByteBroom brand files with uv run scripts/brand.py. No fonts needed. See docs/brand.md."""

import re
from io import BytesIO
from math import exp, hypot, sin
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
MINT = "#7fd0b6"
# Where the broom is inside the icon: x, y, width, height.
BROOM = (38, 34, 158, 182)
# Where the text of the social preview is: left, top, right, bottom.
TEXT = (140, 158, 800, 426)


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


def clear(x, y, size):
    """Nothing behind or close to the text, or it gets hard to read."""
    return not (TEXT[0] - 30 - size < x < TEXT[2] + 30 + size and y < TEXT[3] + 26 + size)


def crest(x, height, phase):
    """The top edge of a wave: low on the right, where the broom starts, and higher to the left."""
    return 640 - height * (70 + 95 * exp(-(((x - 250) / 420) ** 2)) + 45 * exp(-(((x - 1000) / 260) ** 2))) - 9 * sin(x / 105 + phase)


def hill(height, phase, color):
    edge = "L".join(f"{x} {crest(x, height, phase):.1f}" for x in range(0, 1281, 10))
    return f'<path fill="{color}" d="M0 640L{edge}L1280 640Z"/>'


def scene():
    """A pile of swept zeros and ones along the bottom. The same picture every time."""
    random = Random(3)
    parts = [hill(1.0, 0.6, "#192b26"), hill(0.68, 2.4, "#1b4036"), hill(0.36, 4.4, GREEN)]
    taken = []
    for _ in range(4000):
        x, size = random.uniform(24, 1256), random.uniform(16, 25)
        top = crest(x, 1.0, 0.6)
        y = random.uniform(top - 6, 622)
        if len(taken) == 24:
            break
        if not clear(x, y, size) or any(hypot(x - a, y - b) < (size + c) * 1.7 for a, b, c in taken):
            continue
        taken.append((x, y, size))
        color = random.choice([MINT] * 6 + [CREAM] * 2 + [GOLD] * 2)
        shape = random.choice(('<rect x="-6" y="-10" width="12" height="20" rx="6"/>', '<path d="M-4 -7 1 -10V10"/>'))
        parts.append(f'<g transform="translate({x:.1f} {y:.1f}) rotate({random.uniform(-50, 50):.0f}) scale({size / 15:.2f})" stroke="{color}">{shape}</g>')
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

# Social preview: the name, the catchphrase, and the broom behind a pile of bytes.
title, title_height = place(name, TEXT[2] - TEXT[0], TEXT[0], TEXT[1])
tagline, _ = place(read(MASTERS / "og-tagline.svg"), TEXT[2] - TEXT[0], TEXT[0], TEXT[1] + title_height + 34)
sweeper, _ = place(broom, 340, 868, 130)
preview = svg(1280, 640, f'<rect width="1280" height="640" fill="{NIGHT}"/>', sweeper, scene(), title, tagline)
render(preview, 1280).convert("RGB").save(PUBLIC / "og.png", optimize=True)
if (PUBLIC / "og.png").stat().st_size >= 1_000_000:
    raise ValueError("GitHub takes a social preview only under 1 MB")
