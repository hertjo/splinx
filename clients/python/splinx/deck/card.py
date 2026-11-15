"""A compact swatch card of a deck palette, readable at chat size and drawn in the palette's own colours.

The card shows a rectangle per role with its name, hex and RGB values, the brand (or palette) name, and the
sources in small print, so a palette can be reviewed at a glance before a deck is built. It measures
$900 \\times 260$ units and is written as PNG (with Pillow) or as SVG (plain text, no dependencies)."""
from __future__ import annotations

import os
from xml.sax.saxutils import escape

from .color import contrast, hex_rgb

__all__ = ["card", "W", "H"]

W, H = 900, 260


def _on(h):
    return "#000000" if contrast(h, "#000000") >= contrast(h, "#FFFFFF") else "#FFFFFF"


def _rgb(h):
    return tuple(int(round(c * 255)) for c in hex_rgb(h))


def _layout(p) -> list:
    """The card as primitives: ("rect", x, y, w, h, fill, stroke) and ("text", x, y, s, size, fill, bold)."""
    ops = []
    ops.append(("rect", 0, 0, W, H, p.bg, None))
    title = p.brand or p.name or "Deck palette"
    ops.append(("text", 20, 34, title, 22, p.title, True))
    sub = f"{p.theme} deck palette"
    if p.brand_colors:
        sub += " · brand colours " + " ".join(p.brand_colors)
    ops.append(("text", 20, 56, sub, 12, p.muted, False))
    roles = p.card_roles()
    n = len(roles)
    gap, x0 = 6, 20
    sw = (W - 2 * x0 - gap * (n - 1)) / n
    y0, sh = 72, 132
    for i, (r, hx, _) in enumerate(roles):
        x = x0 + i * (sw + gap)
        edge = p.grid if contrast(hx, p.bg) < 1.3 else None
        ops.append(("rect", x, y0, sw, sh, hx, edge))
        fg = _on(hx)
        ops.append(("text", x + 6, y0 + 18, r, 12, fg, True))
        ops.append(("text", x + 6, y0 + sh - 26, hx, 11, fg, False))
        ops.append(("text", x + 6, y0 + sh - 10, ",".join(str(v) for v in _rgb(hx)), 10, fg, False))
    y = y0 + sh + 20
    if p.notes:
        ops.append(("text", 20, y, f"{len(p.notes)} colour{'s' if len(p.notes) != 1 else ''} adjusted for WCAG "
                    "contrast (lightness only, hue kept)", 10, p.muted, False))
        y += 14
    if p.sources:
        src = "Sources: " + "  ·  ".join(p.sources)
        if len(src) > 150:
            src = src[:147] + "…"
        ops.append(("text", 20, y, src, 10, p.muted, False))
    return ops


def _font(size, bold):
    from PIL import ImageFont
    for n in (["DejaVuSans-Bold.ttf", "Arial Bold.ttf", "arialbd.ttf"] if bold else ["DejaVuSans.ttf", "Arial.ttf", "arial.ttf"]):
        try:
            return ImageFont.truetype(n, size)
        except OSError:
            continue
    try:
        return ImageFont.load_default(size=size)
    except TypeError:
        return ImageFont.load_default()


def _png(ops, path, scale=2):
    from PIL import Image, ImageDraw
    im = Image.new("RGB", (W * scale, H * scale))
    d = ImageDraw.Draw(im)
    for op in ops:
        if op[0] == "rect":
            _, x, y, w, h, fill, stroke = op
            d.rectangle([x * scale, y * scale, (x + w) * scale - 1, (y + h) * scale - 1], fill=_rgb(fill),
                        outline=_rgb(stroke) if stroke else None, width=scale if stroke else 0)
        else:
            _, x, y, s, size, fill, bold = op
            f = _font(size * scale, bold)
            d.text((x * scale, y * scale), s, fill=_rgb(fill), font=f, anchor="ls")
    im.save(path)


def _svg(ops, path):
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" '
           'font-family="Helvetica, Arial, DejaVu Sans, sans-serif">']
    for op in ops:
        if op[0] == "rect":
            _, x, y, w, h, fill, stroke = op
            st = f' stroke="{stroke}" stroke-width="1"' if stroke else ""
            out.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="{fill}"{st}/>')
        else:
            _, x, y, s, size, fill, bold = op
            out.append(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}"'
                       f'{" font-weight=\"bold\"" if bold else ""}>{escape(s)}</text>')
    out.append("</svg>")
    with open(path, "w", encoding="utf-8") as fh:
        fh.write("\n".join(out) + "\n")


def card(p, path: str, fmt: str | None = None, scale: int = 2) -> str:
    """Writes the swatch card of palette ``p`` to ``path`` as PNG or SVG.

    ``fmt`` is ``"png"`` or ``"svg"`` (default from the extension). The card is $900 \\times 260$ units: an SVG of
    that size, or a PNG of ``scale`` pixels per unit (default 2, sharp on high-resolution screens)."""
    fmt = (fmt or os.path.splitext(path)[1].lstrip(".") or "png").lower()
    if fmt not in ("png", "svg"):
        raise ValueError(f'card: fmt must be "png" or "svg", not {fmt!r}')
    os.makedirs(os.path.dirname(os.path.abspath(path)) or ".", exist_ok=True)
    ops = _layout(p)
    if fmt == "svg":
        _svg(ops, path)
    else:
        _png(ops, path, max(1, int(scale)))
    return path
