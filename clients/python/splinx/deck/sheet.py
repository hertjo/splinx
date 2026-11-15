"""A printable swatch sheet of a deck palette, with its roles, a miniature slide and the contrast checks.

Where the swatch card of :mod:`splinx.deck.card` is made for a quick look, the sheet is made for review and print:
it shows the roles with their hex values, the figure colours, the logo colours the palette was inferred from, a
miniature slide, and the contrast checks. It is written as PNG, or as PDF by the extension, with Pillow only."""
from __future__ import annotations

import os

from .color import contrast, hex_rgb

__all__ = ["preview"]


def _font(size: int, bold: bool = False):
    from PIL import ImageFont
    names = (["DejaVuSans-Bold.ttf", "Arial Bold.ttf", "arialbd.ttf", "Helvetica-Bold.ttf"] if bold
             else ["DejaVuSans.ttf", "Arial.ttf", "arial.ttf", "Helvetica.ttc"])
    for n in names:
        try:
            return ImageFont.truetype(n, size)
        except OSError:
            continue
    try:
        return ImageFont.load_default(size=size)
    except TypeError:  # Pillow < 10.1
        return ImageFont.load_default()


def _rgb(h):
    return tuple(int(round(c * 255)) for c in hex_rgb(h))


def _on(h):
    """Black or white, whichever reads better on h."""
    return "#000000" if contrast(h, "#000000") >= contrast(h, "#FFFFFF") else "#FFFFFF"


def preview(p, path: str, title: str | None = None, scale: float = 1.0) -> str:
    """Draws the swatch sheet of palette ``p`` to ``path`` (``.png`` or ``.pdf``) and returns the path."""
    from PIL import Image, ImageDraw

    s = scale
    W, H = int(1600 * s), int(1000 * s)
    im = Image.new("RGB", (W, H), "#FFFFFF")
    d = ImageDraw.Draw(im)
    f_t, f_h, f_b, f_s = _font(int(34 * s), True), _font(int(20 * s), True), _font(int(18 * s)), _font(int(15 * s))
    m = int(50 * s)
    d.text((m, int(36 * s)), title or f"Deck palette: {p.name or p.source}", fill="#111111", font=f_t)
    d.text((m, int(84 * s)), f"{p.theme} theme · source: {p.source}" + (f" · {len(p.notes)} contrast adjustment"
           f"{'s' if len(p.notes) != 1 else ''}" if p.notes else ""), fill="#555555", font=f_b)

    # roles
    roles = ["bg", "ink", "muted", "hair", "main", "title", "accent", "band", "header"]
    y = int(130 * s)
    sw, sh, gap = int(160 * s), int(110 * s), int(10 * s)
    d.text((m, y), "Roles", fill="#111111", font=f_h)
    y += int(32 * s)
    for i, r in enumerate(roles):
        x = m + i * (sw + gap)
        c = getattr(p, r)
        d.rectangle([x, y, x + sw, y + sh], fill=_rgb(c), outline="#BBBBBB")
        d.text((x + 10 * s, y + 10 * s), r, fill=_on(c), font=f_h)
        d.text((x + 10 * s, y + sh - 30 * s), c, fill=_on(c), font=f_b)
    y += sh + int(30 * s)

    # figure colours and logo swatches
    d.text((m, y), "Figure series", fill="#111111", font=f_h)
    if p.swatches:
        d.text((m + int(800 * s), y), "Logo colours (weight)", fill="#111111", font=f_h)
    y += int(32 * s)
    fw = int(90 * s)
    for i, c in enumerate(p.figure[:8]):
        x = m + i * (fw + gap)
        d.rectangle([x, y, x + fw, y + int(70 * s)], fill=_rgb(c), outline="#BBBBBB")
        d.text((x + 6 * s, y + int(76 * s)), c, fill="#333333", font=f_s)
    for i, (c, wt) in enumerate(p.swatches[:7]):
        x = m + int(800 * s) + i * (fw + gap)
        d.rectangle([x, y, x + fw, y + int(70 * s)], fill=_rgb(c), outline="#BBBBBB")
        d.text((x + 6 * s, y + int(76 * s)), c, fill="#333333", font=f_s)
        d.text((x + 6 * s, y + int(96 * s)), f"{wt:.0%}", fill="#777777", font=f_s)
    y += int(130 * s)

    # a miniature slide
    sx0, sy0, swd, sht = m, y, int(720 * s), int(405 * s)
    d.text((sx0, sy0), "Slide", fill="#111111", font=f_h)
    sy0 += int(32 * s)
    d.rectangle([sx0, sy0, sx0 + swd, sy0 + sht], fill=_rgb(p.bg), outline="#BBBBBB")
    d.rectangle([sx0, sy0, sx0 + swd, sy0 + int(58 * s)], fill=_rgb(p.band))
    d.text((sx0 + 24 * s, sy0 + 15 * s), "A frame title", fill=_rgb(p.header), font=_font(int(26 * s)))
    lead = "Body text in ink, with a "
    d.text((sx0 + 24 * s, sy0 + 80 * s), lead, fill=_rgb(p.ink), font=f_b)
    d.text((sx0 + 24 * s + d.textlength(lead, font=f_b), sy0 + 80 * s), "key word", fill=_rgb(p.main),
           font=_font(int(18 * s), True))
    d.rectangle([sx0 + 24 * s, sy0 + 116 * s, sx0 + 32 * s, sy0 + 124 * s], fill=_rgb(p.main))
    d.text((sx0 + 42 * s, sy0 + 110 * s), "a bullet point", fill=_rgb(p.ink), font=f_b)
    # theorem card: tinted body, title bar, coloured rule on the left
    cx, cy, cw, ch = sx0 + 24 * s, sy0 + 150 * s, 330 * s, 120 * s
    from .color import mix
    d.rectangle([cx, cy, cx + cw, cy + ch], fill=_rgb(mix(p.main, p.bg, 0.05)))
    d.rectangle([cx, cy, cx + cw, cy + 30 * s], fill=_rgb(mix(p.main, p.bg, 0.14)))
    d.rectangle([cx, cy, cx + 5 * s, cy + ch], fill=_rgb(p.main))
    d.text((cx + 14 * s, cy + 6 * s), "Theorem 1 (a name)", fill=_rgb(p.title), font=_font(int(16 * s), True))
    d.text((cx + 14 * s, cy + 46 * s), "The statement, in ink.", fill=_rgb(p.ink), font=f_s)
    # definition card in the accent
    cx2 = cx + cw + 20 * s
    d.rectangle([cx2, cy, cx2 + cw - 20 * s, cy + ch], fill=_rgb(mix(p.accent, p.bg, 0.06)))
    d.rectangle([cx2, cy, cx2 + cw - 20 * s, cy + 30 * s], fill=_rgb(mix(p.accent, p.bg, 0.16)))
    d.rectangle([cx2, cy, cx2 + 5 * s, cy + ch], fill=_rgb(p.accent))
    d.text((cx2 + 14 * s, cy + 6 * s), "Definition 2", fill=_rgb(p.title), font=_font(int(16 * s), True))
    d.text((cx2 + 14 * s, cy + 46 * s), "Words being defined.", fill=_rgb(p.ink), font=f_s)
    d.line([sx0 + 24 * s, sy0 + sht - 40 * s, sx0 + swd - 24 * s, sy0 + sht - 40 * s], fill=_rgb(p.hair), width=max(1, int(s)))
    d.text((sx0 + 24 * s, sy0 + sht - 30 * s), "Presenter  •  Short title  •  Venue", fill=_rgb(p.muted), font=f_s)
    d.text((sx0 + swd - 70 * s, sy0 + sht - 30 * s), "3 / 24", fill=_rgb(p.muted), font=f_s)

    # contrast checks
    tx = sx0 + swd + int(50 * s)
    d.text((tx, y), "Contrast (WCAG 2)", fill="#111111", font=f_h)
    ty = y + int(40 * s)
    for c in p.check():
        a, b = c["pair"].split(" on ")
        d.rectangle([tx, ty, tx + 70 * s, ty + 34 * s], fill=_rgb(getattr(p, b)), outline="#BBBBBB")
        d.text((tx + 10 * s, ty + 6 * s), "Aa", fill=_rgb(getattr(p, a)), font=f_h)
        mark = "pass" if c["ok"] else "LOW"
        d.text((tx + 84 * s, ty + 7 * s), f"{c['pair']:<18} {c['ratio']:>5.2f} : 1  (≥ {c['needed']:g})  {mark}",
               fill="#111111" if c["ok"] else "#B00020", font=f_b)
        ty += int(46 * s)
    for n in p.notes[:4]:
        d.text((tx, ty), n, fill="#555555", font=f_s)
        ty += int(22 * s)

    os.makedirs(os.path.dirname(os.path.abspath(path)) or ".", exist_ok=True)
    if path.lower().endswith(".pdf"):
        im.save(path, "PDF", resolution=150.0 * s)
    else:
        im.save(path)
    return path
