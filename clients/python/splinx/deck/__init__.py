"""Slide decks with palettes, a Beamer theme, a deck generator and a build pipeline.

The ``splinx.deck`` pack turns figures and animations into a lecture deck: it chooses a colour palette (from one
colour, a brand or a set of logos), makes the drawing defaults follow it, writes a ready-to-build deck from the
lecture template, adds frames and animations to it, and builds the PDF, the handout and the web deck. The modules
below cover each of these steps.

    from splinx import draw as sx
    p = sx.deck.palette(main="#B94700", theme="light")   # or "infer" from logos, or a name in sx.deck.PALETTES
    p.preview("palette.png"); p.check()
    sx.deck.use(p)                                       # figures drawn after match the deck

A deck always starts from the lecture template (title slide, header band, logos, fonts, footer, slide numbers):

    sx.deck.new("talk", title="…", presenter="…", palette_json="palette.json",
                slides=[{"title": "Spirals", "animation": "spiral.py"}])     # or sx.deck.add_animation("talk", …)
    # python -m splinx deck build talk: the PDF, the handout, the web deck and the offline HTML

See the package README's "Decks" section.
"""
from .color import contrast, mix, oklch, oklch_hex
from .palettes import DEFAULT, PALETTES, DeckPalette, derive, infer, logo_colors, named, palette
from .theme_use import current, use
from .brand import brand_palette
from .generator import LANGUAGES, OPTIONS, new
from .builder import build
from .frames import add_animation, add_frame
from .notes import list_frames, move_frame, notes, set_notes

__all__ = ["palette", "DeckPalette", "PALETTES", "DEFAULT", "derive", "infer", "logo_colors", "named", "use",
           "current", "contrast", "mix", "oklch", "oklch_hex", "preview", "theme_file", "install_theme",
           "brand_palette", "new", "OPTIONS", "LANGUAGES", "build", "add_animation", "add_frame", "notes", "set_notes",
           "move_frame", "list_frames"]

THEME = "beamerthemesplinx.sty"


def theme_file() -> str:
    """The path of the Beamer theme (``beamerthemesplinx.sty``) inside the package."""
    import os
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "tex", THEME)


def install_theme(dir: str) -> str:
    """Copies the Beamer theme into a deck's folder, so that the deck builds without Splinx, and returns the copy."""
    import os
    import shutil
    os.makedirs(dir, exist_ok=True)
    dest = os.path.join(dir, THEME)
    shutil.copyfile(theme_file(), dest)
    return dest


def preview(p, path: str, title: str | None = None) -> str:
    """A printable swatch sheet of palette ``p`` (anything :func:`palette` takes) as PNG or PDF."""
    from .sheet import preview as _preview
    return _preview(p if isinstance(p, DeckPalette) else palette(p), path, title=title)
