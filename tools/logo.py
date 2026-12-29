from math import atan2, cos, hypot, pi, sin
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ORANGE, ROUND, EYE = "#d9501c", 3.5, (42, 21)
CORNERS = [(32, 55), (9, 12), (32, 25), (44, 14), (55, 20), (46, 25)]
CHEST = [(46, 25), (46, 40), (40, 50), (32, 55)]


def normal(a, b):
    length = hypot(b[0] - a[0], b[1] - a[1])
    return ((b[1] - a[1]) / length * ROUND, (a[0] - b[0]) / length * ROUND)


def crossing(a, b, c, d):
    (ux, uy), (vx, vy) = (b[0] - a[0], b[1] - a[1]), (d[0] - c[0], d[1] - c[1])
    way = ((c[0] - a[0]) * vy - (c[1] - a[1]) * vx) / (ux * vy - uy * vx)
    return (a[0] + ux * way, a[1] + uy * way)


def shifted(a, b):
    x, y = normal(a, b)
    return (a[0] + x, a[1] + y), (b[0] + x, b[1] + y)


def outline():
    sides = [shifted(a, b) for a, b in zip(CORNERS, CORNERS[1:])]
    chest = [shifted(a, b) for a, b in zip(CHEST, CHEST[1:])]
    chest = [chest[0][0], crossing(*chest[0], *chest[1]), crossing(*chest[1], *chest[2]), chest[2][1]]
    armpit = crossing(*sides[4], chest[0], chest[1])
    dent = crossing(*sides[1], *sides[2])
    return [
        ("M", sides[0][0]), ("L", sides[0][1]), ("A", CORNERS[1], sides[1][0]), ("L", dent), ("L", sides[2][1]),
        ("A", CORNERS[3], sides[3][0]), ("L", sides[3][1]), ("A", CORNERS[4], sides[4][0]), ("L", armpit),
        ("C", chest[1], chest[2], chest[3]), ("A", CORNERS[0], sides[0][0]),
    ]


def number(value):
    return f"{value:.2f}".rstrip("0").rstrip(".")


def path(eye):
    pair = lambda spot: f"{number(spot[0])} {number(spot[1])}"
    parts = []
    for step in outline():
        if step[0] == "A":
            parts.append(f"A{ROUND} {ROUND} 0 0 1 {pair(step[2])}")
        else:
            parts.append(step[0] + " ".join(pair(spot) for spot in step[1:]))
    (x, y), wide = EYE, number(eye * 2)
    return "".join(parts) + f"zM{number(x - eye)} {y}a{eye} {eye} 0 1 0 {wide} 0 {eye} {eye} 0 1 0-{wide} 0z"


def spots():
    found = []
    for step in outline():
        if step[0] == "A":
            (x, y), start, end = step[1], found[-1], step[2]
            first, last = (atan2(spot[1] - y, spot[0] - x) for spot in (start, end))
            last += 2 * pi if last < first else 0
            found += [(x + ROUND * cos(first + (last - first) * i / 40), y + ROUND * sin(first + (last - first) * i / 40)) for i in range(41)]
        elif step[0] == "C":
            a, (b, c, d) = found[-1], step[1:]
            curve = lambda t, i: (1 - t) ** 3 * a[i] + 3 * (1 - t) ** 2 * t * b[i] + 3 * (1 - t) * t * t * c[i] + t ** 3 * d[i]
            found += [(curve(i / 60, 0), curve(i / 60, 1)) for i in range(1, 61)]
        else:
            found.append(step[1])
    return found


def picture(size, front, back=None, share=1.0):
    big = max(size * 4, 512) if size < 1024 else 4096
    scale = big * share / 64
    edge = (big - 64 * scale) / 2
    place = lambda spot: (edge + spot[0] * scale, edge + spot[1] * scale)
    mask = Image.new("L", (big, big), 0)
    pen = ImageDraw.Draw(mask)
    pen.polygon([place(spot) for spot in spots()], fill=255)
    eye = 2.6 if size >= 48 else 3.4
    pen.ellipse((*place((EYE[0] - eye, EYE[1] - eye)), *place((EYE[0] + eye, EYE[1] + eye))), fill=0)
    mask = mask.resize((size, size), Image.LANCZOS)
    if back:
        return Image.composite(Image.new("RGB", (size, size), front), Image.new("RGB", (size, size), back), mask)
    image = Image.new("RGBA", (size, size), front)
    image.putalpha(mask)
    return image


def write(place, color, eye, more=""):
    text = f'<svg {more}xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path fill-rule="evenodd" d="{path(eye)}" fill="{color}"/></svg>\n'
    (ROOT / place).write_text(text, newline="\n")


sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
pictures = [picture(size, ORANGE) for size in sizes]
pictures[-1].save(ROOT / "crates/app/assets/vibebird.ico", append_images=pictures[:-1], sizes=[(size, size) for size in sizes])
write("docs/logo.svg", ORANGE, 2.6)
write("crates/app/assets/icons/logo.svg", "#000", 3.2)
phone = ROOT / "iphone/App/Assets.xcassets"
write(phone / "logo.imageset/logo.svg", "#000", 2.6, 'width="24" height="24" ')
for name, front, back in [("hell", "#ffffff", ORANGE), ("dunkel", "#ff7a45", "#181a1d"), ("farbig", "#ebebeb", "#000000")]:
    picture(1024, front, back, 0.7).save(phone / f"AppIcon.appiconset/{name}.png", optimize=True)
picture(512, "#ffffff", ORANGE, 0.7).save(ROOT / "docs/bilder/iphone-symbol.png", optimize=True)
