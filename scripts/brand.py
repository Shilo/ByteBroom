# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0", "resvg-py==0.5.0"]
# ///
"""Rebuild the ByteBroom brand files with uv run scripts/brand.py. No fonts needed. See docs/brand.md."""

import re
from io import BytesIO
from pathlib import Path
from random import Random
from struct import pack

from PIL import Image
from resvg_py import svg_to_bytes

ROOT = Path(__file__).resolve().parents[1]
MASTERS = ROOT / "scripts" / "brand"
ICONS = ROOT / "src-tauri" / "icons"
PUBLIC = ROOT / "public"
BRAND = PUBLIC / "brand"
VIOLET, STRAW, WHITE = "#7457e8", "#ffbd66", "#ffffff"
# The colors of the name on light backgrounds: "Byte" in ink, "Broom" in violet. On dark ones: snow and lilac.
INK, SNOW, LILAC = "#1c1830", "#f3f1fa", "#b3a2fb"
NIGHT, PLUM = "#151419", "#4a37a0"
# Where the B is inside the icon: x, y, width, height.
B = (26, 8, 209, 240)
# What Windows shows at 100%, 125%, 150%, and 200%, and the big ones.
SIZES = (16, 20, 24, 30, 32, 36, 40, 48, 64, 256)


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


def draw(size):
    """The app icon as a PNG. The small drawings are sharp only at their own size and at twice that."""
    small = next((n for n in (16, 24) if size in (n, 2 * n)), None)
    path = MASTERS / f"icon-{small}.svg" if small else ICONS / "icon.svg"
    file = BytesIO()
    render(path.read_text(encoding="utf-8"), size).save(file, "PNG", optimize=True)
    return file.getvalue()


def ico(images):
    head, body = pack("<HHH", 0, 1, len(images)), b""
    for size, data in images.items():
        # 256 does not fit in a byte, so the format writes it as 0.
        head += pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), 6 + 16 * len(images) + len(body))
        body += data
    return head + body


def one_color(color):
    """The B in one color, with the broom cut out. In a mask, white stays and black goes."""
    mask = drawing.replace(WHITE, "#000000").replace(STRAW, "#000000").replace(VIOLET, WHITE)
    return (f'<mask id="broom" maskUnits="userSpaceOnUse" x="0" y="0" width="256" height="256">{mask}</mask>'
            f'<path fill="{color}" mask="url(#broom)" d="M0 0H256V256H0Z"/>')


def on_dark(art):
    body, box = art
    return body.replace(INK, SNOW).replace(VIOLET, LILAC), box


def pile():
    """The bytes that the broom pushes to the right, higher and higher. The same picture every time."""
    random = Random(8)
    size, step, floor = 46, 54, 560
    parts = []
    for column, height in enumerate((1, 2, 4, 5, 7, 8)):
        for row in range(height):
            x, y = 984 + column * step, floor - size - row * step
            color = random.choices((VIOLET, PLUM, LILAC), (6, 5, 2))[0]
            # The top one of each column is still falling into place.
            turn = random.uniform(-16, 16) if row and row == height - 1 else 0
            parts.append(f'<rect x="{x}" y="{y}" width="{size}" height="{size}" rx="9" fill="{color}"'
                         f' transform="rotate({turn:.0f} {x + size // 2} {y + size // 2})"/>')
    return "".join(parts)


BRAND.mkdir(parents=True, exist_ok=True)
source = (ICONS / "icon.svg").read_text(encoding="utf-8")
drawing, _ = read(ICONS / "icon.svg")
symbol = (drawing, B)

# The app icon. A browser tab shows the small drawing.
frames = {size: draw(size) for size in SIZES}
(ICONS / "icon.ico").write_bytes(ico(frames))
render(source, 512).save(ICONS / "icon.png", optimize=True)
render(source, 1024).save(BRAND / "icon.png", optimize=True)
write("icon", source)
# The left side of the first and the last page of the installer. It takes only BMP, in this size.
side = svg(164, 314, f'<rect width="164" height="314" fill="{NIGHT}"/>', place(symbol, 92, 36, 104)[0])
render(side, 164).convert("RGB").save(ICONS / "installer.bmp")
write("favicon", (MASTERS / "icon-16.svg").read_text(encoding="utf-8"))
small = {size: frames[size] for size in (16, 32, 48)}
for size, data in small.items():
    (BRAND / f"favicon-{size}.png").write_bytes(data)
(BRAND / "favicon.ico").write_bytes(ico(small))

# In a row, the icon is the first letter, so the name goes on without its own B, the first path. The y starts at 73.6.
name = read(MASTERS / "wordmark.svg")
body, (left, top, width, height) = name
rest = (body.split("/>", 1)[1], (73.6, top, left + width - 73.6, height))
for suffix, color, paint in (("", WHITE, on_dark), ("-light", INK, lambda art: art)):
    write(f"mark{suffix}", svg(256, 256, one_color(color)))
    write(f"horizontal{suffix}", svg(680, 148, place(symbol, 117, 8, 7)[0], place(paint(rest), 540, 132, 27)[0]))
    below, below_height = place(paint(name), 560, 0, 288)
    write(f"stacked{suffix}", svg(560, round(288 + below_height), place(symbol, 215, 172, 6)[0], below))

# Social preview: the name and the catchphrase in the space that is already free, and the broom at work.
# Only the broom of the icon, with a longer handle and the background between its bristles.
broom = re.sub(rf'<path [^>]*fill="{VIOLET}"/>', "", drawing).replace(VIOLET, NIGHT).replace("M116 52", "M116 -36")
preview = svg(1280, 640, f'<rect width="1280" height="640" fill="{NIGHT}"/>', pile(),
              f'<g transform="translate(636 166) rotate(-12 116 220) scale(1.8)">{broom}</g>',
              place(symbol, 104, 88, 186)[0], place(on_dark(rest), 462, 198, 206)[0],
              place(read(MASTERS / "og-tagline.svg"), 572, 88, 364)[0])
render(preview, 1280).convert("RGB").save(PUBLIC / "og.png", optimize=True)
if (PUBLIC / "og.png").stat().st_size >= 1_000_000:
    raise ValueError("GitHub takes a social preview only under 1 MB")
