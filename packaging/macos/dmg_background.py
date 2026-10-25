"""The DMG window's background: the Splinx mark and name on a light wash, and an arrow from the app to the
Applications folder. Writes `<out>.png` (1x) and `<out>@2x.png`; package.sh joins them into one TIFF for Retina.

Usage: python dmg_background.py <out-stem>   (needs Pillow)
Light on purpose: Finder writes the icons' names in black on top of it.
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFont

W, H = 660, 420  # the window's content size in points (dmg_settings.py)
APP, APPS = (165, 205), (495, 205)  # icon centres (dmg_settings.py)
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
    return img


if __name__ == "__main__":
    stem = sys.argv[1]
    render(1).save(f"{stem}.png")
    render(2).save(f"{stem}@2x.png")
