"""A deck palette from an organisation's brand colours (as found in its brand guidelines).

    p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="MIT", sources=["https://…/brand"], mode="light")
    p.card("mit-palette.png"); print(p.markdown()); p.to_json("mit-palette.json")

The first colour is the primary: it becomes the title, the frame-title text and the key-word colour (``main``), and
tints the header band, so the deck reads as the brand. The others become ``accent1``… in order; missing accents are
filled in OKLCh at the hues farthest from the ones already there, with the primary's lightness and chroma. Neutrals
(ink, muted, grid, a dark background) are tinted towards the primary's hue. Text roles must pass WCAG contrast (ink
7:1 on the background, title and main 4.5:1, header 4.5:1 on its band, muted and accents 3:1): a colour that fails
is made lighter or darker in OKLab with its hue kept (chroma only shrinks to stay in sRGB); each change is in
``p.notes``. Deterministic: the same colours give the same palette.
"""
from __future__ import annotations

from .color import mix, normalize_hex, oklch, oklch_hex
from .palettes import DeckPalette, _band, _push

__all__ = ["brand_palette"]


def _gap(a: float, b: float) -> float:
    d = abs(a - b) % 360
    return min(d, 360 - d)


def _fill_accents(primary: str, have: list, theme: str, n: int = 3) -> list:
    L, C, h = oklch(primary)
    Lf = min(0.62, max(0.5, L)) if theme == "light" else max(0.7, min(0.8, L))
    Cf = max(0.06, min(0.14, C))
    hues = [oklch(c)[2] for c in [primary] + have if oklch(c)[1] >= 0.03]
    out = list(have)
    while len(out) < n:
        # the candidate hue (every 5°) farthest from the hues already used; ties go to the smaller offset
        best = max(range(0, 360, 5), key=lambda d: (min(_gap((h + d) % 360, x) for x in hues) if hues else 180, -d))
        hh = (h + best) % 360
        c = oklch_hex(Lf, Cf, hh)
        out.append(c)
        hues.append(hh)
    return out[:n]


def brand_palette(colors, name: str = "", sources=(), mode: str = "light", fix: bool = True) -> DeckPalette:
    """A full deck palette from a few brand colours (``colors``: hex strings, primary first). ``name``: the
    organisation, shown on the card; ``sources``: where the colours come from (URLs, cited on the card and in
    :meth:`DeckPalette.markdown`); ``mode``: ``"light"`` (white slides) or ``"dark"``. See the module doc."""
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
    if mode == "light":
        bg = "#FFFFFF"
        nh = h
        ink = oklch_hex(0.23, min(0.014, C), nh)
        muted = oklch_hex(0.53, min(0.02, C), nh)
        grid = oklch_hex(0.885, min(0.012, C), nh)
    else:
        bg = oklch_hex(0.17, max(0.0, min(0.035, 0.3 * C)), h)
        nh = h
        ink = oklch_hex(0.94, min(0.025, C), nh)
        muted = oklch_hex(0.72, min(0.05, 0.5 * C), nh)
        grid = oklch_hex(0.30, min(0.05, 0.5 * C), nh)
    accents = _fill_accents(primary, cols[1:4], mode)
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
