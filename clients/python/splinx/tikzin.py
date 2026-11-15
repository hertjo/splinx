"""TikZ figures, compiled with LaTeX and placed as editable art.

Use this to bring an existing TikZ figure (a diagram, a pgfplots plot, a commutative diagram) into a figure as it
is. The engine's ``file.importTikz`` compiles the code with tectonic (cached by its source) and places the figure as
one group of paths at its natural size, 1 TikZ pt to 1 pt: fills, strokes, dashes, line widths, colours, opacity,
arrow tips, clipping and shadings come through, text as glyph outlines. It runs where the drawing goes: the desktop
app (which compiles in the background) or the package's headless engine.

    fig = sx.tikz(r"\\begin{tikzpicture} \\draw[->] (0,0) -- (2,1); \\end{tikzpicture}", 20, 20, w=160)
"""
from __future__ import annotations

from . import draw as _draw

__all__ = ["tikz"]


def tikz(code: str, x: float = 0.0, y: float = 0.0, w: float | None = None, preamble: str | None = None,
         libraries=None, scale: float | None = None, name: str | None = None):
    """Place a TikZ figure with its top-left corner at ``(x, y)`` and return the placed group's :class:`Pending`.

    ``code`` is a ``tikzpicture`` (or ``tikzcd``) environment, bare TikZ commands (``\\draw …;``, put in a
    picture), or a whole LaTeX document (used as it is). Short of a whole document it is wrapped in a standalone
    document with amsmath, amssymb, the common TikZ libraries, and pgfplots or tikz-cd when the code uses them;
    ``preamble`` adds lines before ``\\begin{document}`` (packages, macros) and ``libraries`` more TikZ libraries.
    ``w`` scales the figure to that width (aspect kept), ``scale`` by a factor; neither: its natural size.

    The result's ``.result`` (sent when first read) is ``{id, ids, width, height, bounds, paths, warnings}``;
    ``.id`` is the group's id. A LaTeX error raises :class:`splinx.SplinxError` naming the line of ``code``."""
    params: dict = {"code": code, "at": [x, y], "anchor": "topLeft"}
    if preamble:
        params["preamble"] = preamble
    if libraries:
        params["libraries"] = list(libraries) if not isinstance(libraries, str) else [libraries]
    if w is not None:
        params["width"] = float(w)
    if scale is not None:
        params["scale"] = float(scale)
    if name:
        params["name"] = name
    return _draw.session().queue("file.importTikz", **params)
