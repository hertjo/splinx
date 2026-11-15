"""A deck palette from an organisation's brand colours, as found in its brand guidelines.

A few brand colours are enough: the first becomes the deck's primary role, the others its accents, and the missing
roles are filled with tones near the brand's own and checked for contrast. The result is a
:class:`~splinx.deck.palettes.DeckPalette` like any other, with a swatch card that cites where the colours come
from.

    p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="MIT", sources=["https://…/brand"], mode="light")
    p.card("mit-palette.png"); print(p.markdown()); p.to_json("mit-palette.json")

The first colour is the primary: it becomes the title, the frame-title text and the key-word colour (``main``), and
tints the header band, so the deck reads as the brand. The others become ``accent1``… in order.

Missing accents are filled with tones near the brand's own: hues analogous to a brand colour (within
$\\pm 30^\\circ$), tints and shades of it, and only when those cannot be told apart (an OKLab distance
$\\Delta E_{\\mathrm{OK}}$ below ``DISTINCT``) a wider analogous step, then a split-complementary hue; never a
greyish olive or brown. Neutrals (ink, muted, grid, a dark background) are tinted towards the primary's hue; a grey
among the brand colours sets the lightness of ``muted``.

Text roles must pass WCAG contrast (ink 7:1 on the background, title and main 4.5:1, header 4.5:1 on its band,
muted and accents 3:1): a colour that fails is made lighter or darker in OKLab with its hue kept (chroma only
shrinks to stay in sRGB); each change is in ``p.notes``. The result is deterministic: the same colours give the
same palette.
"""
from __future__ import annotations

import math

from .color import mix, normalize_hex, oklch, oklch_hex
from .palettes import DeckPalette, _band, _push

__all__ = ["brand_palette"]


DISTINCT = 0.10   # the least OKLab distance (ΔE_OK) between main and any accent, and between two accents


def _de(a: str, b: str) -> float:
    (L1, C1, h1), (L2, C2, h2) = oklch(a), oklch(b)
    da = C1 * math.cos(math.radians(h1)) - C2 * math.cos(math.radians(h2))
    db = C1 * math.sin(math.radians(h1)) - C2 * math.sin(math.radians(h2))
    return math.sqrt((L1 - L2) ** 2 + da * da + db * db)


def _muddy(c: str) -> bool:
    """Olive, khaki or brown: a yellow-to-yellow-green hue that is dark or greyish, or a dark orange."""
    L, C, h = oklch(c)
    return ((60 <= h <= 110 and (C < 0.12 or L < 0.66)) or (110 < h <= 135 and (C < 0.13 or L < 0.62))
            or (35 <= h < 60 and L < 0.52 and C < 0.16))


def _candidates(anchors: list, theme: str):
    """Fill tones (L, C, h) in order of preference: analogous to a brand hue (±30°), a tint and a shade of a brand
    colour, the analogous hues on the anchor's other lightness side, a wider analogous step (±45°), then
    split-complementary and only then anything else. Lightness stays in a band that reads as a colour on the
    slide and a step off the anchor's own; yellow-greens get full chroma (greyish ones are olive)."""
    lo, hi = (0.5, 0.62) if theme == "light" else (0.7, 0.8)
    clo, chi = (0.36, 0.66) if theme == "light" else (0.6, 0.86)

    def sides(L):                         # (preferred, other) fill lightness for an anchor of lightness L
        Lf = min(hi, max(lo, L))
        if abs(Lf - L) >= 0.07:
            return Lf, Lf + (0.1 if Lf < (lo + hi) / 2 else -0.1)
        up, down = L + 0.08, L - 0.08
        return (up, down) if up <= hi + 0.02 else (down, up)

    def tone(L, C, h, floor=0.08):
        h %= 360
        C = max(floor, min(0.15, C))
        return min(chi, max(clo, L)), (0.15 if 60 <= h <= 135 else C), h

    tint, shade = (0.14, -0.16) if theme == "light" else (0.14, -0.12)
    for step in (30, -30):
        for L, C, h in anchors:
            yield tone(sides(L)[0], C, h + step)
    for L, C, h in anchors:
        yield tone(L + tint, C, h, 0.06)
        yield tone(L + shade, C, h, 0.06)
    for step in (30, -30):
        for L, C, h in anchors:
            yield tone(sides(L)[1], C, h + step)
    for step in (45, -45):
        for L, C, h in anchors:
            for Lf in sides(L):
                yield tone(Lf, C, h + step)
    L, C, h = anchors[0]
    for step in (150, 210, 180, 120, 240):
        yield tone(sides(L)[0], C, h + step, 0.1)
    for d in range(0, 360, 15):
        yield tone(sides(L)[0], 0.13, h + d)


def _fill_accents(primary: str, have: list, theme: str, bg: str, n: int = 3) -> list:
    """``have`` plus accents filled near the brand's own hues until there are ``n``. Each fill is pushed to 3:1
    on ``bg`` first, must not be muddy (olive, brown) and must stand ``DISTINCT`` apart from the main colour and
    the accents so far; the first candidate (see :func:`_candidates`) that does is taken."""
    anchors = [t for i, t in enumerate(oklch(c) for c in [primary] + have) if t[1] >= (0.03 if i == 0 else 0.05)]
    if not anchors:                       # an all-grey brand: a calm blue as the one hue
        anchors = [(0.55, 0.12, 255.0)]
    out = list(have)
    taken = [primary] + [_push(c, bg, 3.0, [], "") for c in have]
    for L, C, h in _candidates(anchors, theme):
        if len(out) >= n:
            break
        c = _push(oklch_hex(L, C, h), bg, 3.0, [], "")
        if _muddy(c) or min(_de(c, t) for t in taken) < DISTINCT:
            continue
        out.append(c)
        taken.append(c)
    return out[:n]


def brand_palette(colors, name: str = "", sources=(), mode: str = "light", fix: bool = True) -> DeckPalette:
    """A full deck palette from a few brand colours, the primary first.

    ``colors`` are hex strings. ``name`` is the organisation, shown on the card; ``sources`` say where the
    colours come from (URLs, cited on the card and in :meth:`DeckPalette.markdown`); ``mode`` is ``"light"``
    (white slides) or ``"dark"``. The module text describes how the roles are filled."""
    if isinstance(colors, str):
        colors = [c for c in colors.replace(";", ",").split(",") if c.strip()]
    cols = [normalize_hex(c) for c in colors]
    if not cols:
        raise ValueError("brand_palette: give at least one brand colour")
    if mode not in ("light", "dark"):
        raise ValueError(f'brand_palette: mode must be "light" or "dark", not {mode!r}')
    primary = cols[0]
    L, C, h = oklch(primary)
    notes: list = []
    greys = [oklch(c)[0] for c in cols[1:] if oklch(c)[1] < 0.03 and 0.3 < oklch(c)[0] < 0.9]
    if mode == "light":
        bg = "#FFFFFF"
        nh = h
        ink = oklch_hex(0.23, min(0.014, C), nh)
        muted = oklch_hex(min(0.55, max(0.45, greys[0])) if greys else 0.53, min(0.02, C), nh)
        grid = oklch_hex(0.885, min(0.012, C), nh)
    else:
        bg = oklch_hex(0.17, max(0.0, min(0.035, 0.3 * C)), h)
        nh = h
        ink = oklch_hex(0.94, min(0.025, C), nh)
        muted = oklch_hex(min(0.8, max(0.7, greys[0])) if greys else 0.72, min(0.05, 0.5 * C), nh)
        grid = oklch_hex(0.30, min(0.05, 0.5 * C), nh)
    accents = _fill_accents(_push(primary, bg, 4.5, [], "") if fix else primary, cols[1:4], mode, bg)
    title = main = header = primary
    if fix:
        ink = _push(ink, bg, 7.0, notes, "ink")
        main = _push(primary, bg, 4.5, notes, "primary (title, main)")
        title = main
        muted = _push(muted, bg, 3.0, notes, "muted")
        accents = [_push(a, bg, 3.0, notes, f"accent{i}") for i, a in enumerate(accents, 1)]
    band = _band(main, bg, mode)
    header = main
    if fix:
        header = _push(header, band, 4.5, notes, "header")
    figure = [main] + accents + [mix(main, bg, 0.55)]
    return DeckPalette(bg=bg, ink=ink, muted=muted, hair=grid, main=main, title=title, accent=accents[0], band=band,
                       header=header, figure=figure, theme=mode, name=name or "brand", source="brand", notes=notes,
                       accents=accents, grid=grid, brand=name, sources=[str(u) for u in sources or []],
                       brand_colors=cols)
