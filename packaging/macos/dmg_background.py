"""The DMG window's background: the Splinx mark and name on a light wash, and an arrow from the app to the
Applications folder. Writes `<out>.png` (1x) and `<out>@2x.png`; package.sh joins them into one TIFF for Retina.

Usage: python dmg_background.py <out-stem>   (needs Pillow)
Light on purpose: Finder writes the icons' names in black on top of it.
"""
import math
import os
import sys

from PIL import Image, ImageDraw, ImageFont

W, H = 660, 440  # the window's content size in points (dmg_settings.py)
APP, APPS, GUIDE = (165, 195), (495, 195), (330, 325)  # icon centres (dmg_settings.py)
NAVY, INK, MUTED = (26, 22, 92), (28, 27, 41), (110, 106, 140)
HERE = os.path.dirname(os.path.abspath(__file__))
MARK = os.path.join(HERE, "..", "..", "assets", "app-icon", "splinx-mark-128.png")


def font(size, bold=False):
    for path, index in (("/System/Library/Fonts/SFNS.ttf", 0), ("/System/Library/Fonts/HelveticaNeue.ttc", 1 if bold else 0),
                        ("/System/Library/Fonts/Helvetica.ttc", 1 if bold else 0)):
        if os.path.exists(path):
            f = ImageFont.truetype(path, size, index=index)
            if path.endswith("SFNS.ttf"):
                try:
                    f.set_variation_by_name("Bold" if bold else "Regular")
                except Exception:
                    pass
            return f
    return ImageFont.load_default()


def hand(size):
    """A handwriting font for the note beside the guide (macOS ships these), else the regular one."""
    for path in ("/System/Library/Fonts/Noteworthy.ttc", "/System/Library/Fonts/Supplemental/Bradley Hand Bold.ttf",
                 "/System/Library/Fonts/MarkerFelt.ttc"):
        if os.path.exists(path):
            return ImageFont.truetype(path, size, index=1 if path.endswith("Noteworthy.ttc") else 0)
    return font(size, bold=True)


def curve(p0, p1, p2, n=40):
    """Points along the quadratic Bézier p0 → p2 bent towards p1."""
    return [((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0],
             (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1]) for t in (i / n for i in range(n + 1))]


def render(scale):
    w, h = W * scale, H * scale
    img = Image.new("RGB", (w, h))
    top, bottom = (252, 252, 255), (236, 234, 250)  # white to a pale lavender
    px = img.load()
    for y in range(h):
        t = y / (h - 1)
        c = tuple(round(a + (b - a) * t) for a, b in zip(top, bottom))
        for x in range(w):
            px[x, y] = c
    d = ImageDraw.Draw(img)
    # the mark and the name, centred at the top
    mark = Image.open(MARK).convert("RGBA").resize((40 * scale, 40 * scale), Image.LANCZOS)
    title = font(30 * scale, bold=True)
    tw = d.textlength("Splinx", font=title)
    gap = 12 * scale
    x0 = (w - (mark.width + gap + tw)) / 2
    img.paste(mark, (round(x0), 34 * scale), mark)
    d.text((x0 + mark.width + gap, 54 * scale), "Splinx", font=title, fill=INK, anchor="lm")
    d.text((w / 2, 92 * scale), "Drag Splinx onto Applications to install it.", font=font(13 * scale), fill=MUTED, anchor="mm")
    # the arrow between the two icons
    y = APP[1] * scale
    x1, x2 = (APP[0] + 78) * scale, (APPS[0] - 78) * scale
    d.line([(x1, y), (x2 - 14 * scale, y)], fill=NAVY, width=4 * scale)
    d.polygon([(x2, y), (x2 - 18 * scale, y - 10 * scale), (x2 - 18 * scale, y + 10 * scale)], fill=NAVY)
    # "Read me!" in handwriting, with a curved arrow to the guide
    gx, gy = GUIDE[0] * scale, GUIDE[1] * scale
    d.text((118 * scale, (GUIDE[1] + 30) * scale), "Read me!", font=hand(26 * scale), fill=NAVY, anchor="mm")
    tip = (gx - 64 * scale, gy - 6 * scale)
    pts = curve((150 * scale, gy + 12 * scale), (190 * scale, gy - 40 * scale), tip)
    (ax, ay), (bx, by) = pts[-4], pts[-1]
    ang = math.atan2(by - ay, bx - ax)
    ux, uy = math.cos(ang), math.sin(ang)
    # the line stops inside the head, and the head reaches a little past the curve's end, so no line shows at the tip
    line = [p for p in pts if (bx - p[0]) * ux + (by - p[1]) * uy > 8 * scale]
    d.line(line, fill=NAVY, width=3 * scale, joint="curve")
    hx, hy = bx + 3 * scale * ux, by + 3 * scale * uy
    head = [(hx, hy)] + [(hx - 16 * scale * math.cos(ang + s_), hy - 16 * scale * math.sin(ang + s_)) for s_ in (0.42, -0.42)]
    d.polygon(head, fill=NAVY)
    return img


if __name__ == "__main__":
    stem = sys.argv[1]
    render(1).save(f"{stem}.png")
    render(2).save(f"{stem}@2x.png")
