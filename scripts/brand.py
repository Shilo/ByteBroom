# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0", "resvg-py==0.5.0"]
# ///
"""Rebuild the ByteBroom brand files with uv run scripts/brand.py. No fonts needed. See docs/brand.md."""

import re
from io import BytesIO
from math import atan2, cos, degrees, hypot, sin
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
TEXT = (228, 168, 858, 424)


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
    """Nothing behind or close to the name and the catchphrase, or they get hard to read."""
    return not (TEXT[0] - 28 - size < x < TEXT[2] + 28 + size and TEXT[1] - 28 - size < y < TEXT[3] + 28 + size)


# The path of the swept bytes on the social preview, from the broom under the text and up the left side: x, y, half width.
PATH = [(1128, 566, 1), (1075, 578, 30), (965, 588, 58), (790, 598, 74), (590, 602, 84), (380, 586, 90), (188, 524, 96), (88, 392, 82),
        (80, 254, 60), (158, 138, 36), (285, 82, 15), (420, 62, 0), (600, 58, 0)]


def along(t):
    """A smooth curve through PATH. t goes from 0 to 1. Returns x, y, half width."""
    i, t = min(int(t * (len(PATH) - 1)), len(PATH) - 2), t * (len(PATH) - 1)
    t -= i
    near = [PATH[max(0, min(j, len(PATH) - 1))] for j in range(i - 1, i + 3)]
    return [0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3)
            for a, b, c, d in zip(*near)]


def beside(t, side):
    """A point next to the path: side 0 is the middle, 1 the outer edge, -1 the edge at the text. And the direction there."""
    (x, y, half), (x2, y2, _) = along(t), along(min(t + 0.004, 1))
    (x1, y1, _) = along(max(t - 0.004, 0))
    turn = atan2(y2 - y1, x2 - x1)
    return x + sin(turn) * half * side, y - cos(turn) * half * side, turn


def wave(inner, outer, phase, color):
    """One layer of the wave, with edges that swell and shrink."""
    steps = [i / 98 for i in range(91)]  # It ends where the dust begins.
    edge = [beside(t, inner + 0.16 * sin(17 * t + phase)) for t in steps]
    edge += [beside(t, outer + 0.2 * sin(13 * t + 2 * phase)) for t in reversed(steps)]
    return f'<path fill="{color}" d="M{"L".join(f"{x:.0f} {y:.0f}" for x, y, _ in edge)}Z"/>'


def scene():
    """A big broom sweeps a wave of zeros, ones and dust around the text. The same picture every time."""
    random = Random(1)
    parts = [wave(-1.05, 1.5, 0.4, "#182421"), wave(-0.75, 1.15, 2.1, "#1a3a31"), wave(-0.4, 0.8, 4.0, "#1b5144")]
    taken = []
    for _ in range(5200):
        t = random.random()
        side = random.gauss(0.12, 0.62)
        x, y, turn = beside(t, side)
        # Toward its end the wave breaks up into dust that drifts apart.
        drift = max(0, t - 0.62) * 60
        x, y = x + random.gauss(0, drift), y + random.gauss(0, drift)
        size = random.uniform(5, 27) * (1 - 0.6 * t) * (1 - 0.28 * min(abs(side), 2))
        if random.random() < (t - 0.7) * 3:
            continue
        if size < 3.4 or not clear(x, y, size) or any(hypot(x - a, y - b) < (size + c) * 0.74 for a, b, c in taken):
            continue
        taken.append((x, y, size))
        color = random.choice([MINT] * 5 + [GREEN] * 5 + [CREAM] * 3 + [GOLD] * 4 + ["#d9573f"] * 2)
        if size < 8:
            parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{size / 2.6:.1f}" fill="{color}"/>')
            continue
        shape = random.choice(('<rect x="-6" y="-10" width="12" height="20" rx="6" fill="none"/>', '<path d="M-4 -7 1 -10V10" fill="none"/>'))
        lean = degrees(turn) + 90 + random.gauss(0, 32)
        parts.append(f'<g transform="translate({x:.1f} {y:.1f}) rotate({lean:.0f}) scale({size / 15:.2f})" stroke="{color}" '
                     f'stroke-width="5" stroke-linecap="round" stroke-linejoin="round">{shape}</g>')
    # What the broom leaves behind shines.
    for x, y, size in ((1178, 474, 20), (1142, 530, 11), (1210, 534, 8)):
        parts.append(f'<path transform="translate({x} {y}) scale({size})" fill="{CREAM}" d="M0-1Q.12-.12 1 0 .12.12 0 1-.12.12-1 0-.12-.12 0-1Z"/>')
    return "".join(parts)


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

# Social preview: the name and the catchphrase, and the broom at work around them.
title, title_height = place(name, TEXT[2] - TEXT[0], TEXT[0], TEXT[1])
tagline, _ = place(read(MASTERS / "og-tagline.svg"), TEXT[2] - TEXT[0], TEXT[0], TEXT[1] + title_height + 34)
sweeper, _ = place(broom, 318, 898, 146)
preview = svg(1280, 640, f'<rect width="1280" height="640" fill="{NIGHT}"/>', scene(), sweeper, title, tagline)
render(preview, 1280).convert("RGB").save(PUBLIC / "og.png", optimize=True)
if (PUBLIC / "og.png").stat().st_size >= 1_000_000:
    raise ValueError("GitHub takes a social preview only under 1 MB")
