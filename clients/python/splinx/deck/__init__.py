"""Slide decks: palettes, a Beamer theme, a deck generator and a build pipeline.

    from splinx import draw as sx
    p = sx.deck.palette(main="#B94700", theme="light")   # or "infer" from logos, or a name in sx.deck.PALETTES
    p.preview("palette.png"); p.check()
    sx.deck.use(p)                                       # figures drawn after match the deck

See the package README's "Decks" section.
"""
from .color import contrast, mix, oklch, oklch_hex
from .palettes import DEFAULT, PALETTES, DeckPalette, derive, infer, logo_colors, named, palette
from .theme_use import current, use

__all__ = ["palette", "DeckPalette", "PALETTES", "DEFAULT", "derive", "infer", "logo_colors", "named", "use",
           "current", "contrast", "mix", "oklch", "oklch_hex", "preview"]


def preview(p, path: str, title: str | None = None) -> str:
    """A printable swatch sheet of palette ``p`` (anything :func:`palette` takes) as PNG or PDF."""
    from .sheet import preview as _preview
    return _preview(p if isinstance(p, DeckPalette) else palette(p), path, title=title)
