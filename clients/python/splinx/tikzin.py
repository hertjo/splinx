"""TikZ figures, compiled with LaTeX and placed as editable art that keeps its code.

Use this to bring an existing TikZ figure (a diagram, a pgfplots plot, a commutative diagram) into a figure as it
is. The engine's ``file.importTikz`` compiles the code with tectonic (cached by its source) and places the figure as
one group at its natural size, 1 TikZ pt to 1 pt: fills, strokes, dashes, line widths, colours, opacity, arrow
tips, clipping and shadings come through. Plain labels come in as editable type in LaTeX's own font and size, maths
as live equations (``labels="outlines"`` keeps every glyph as a path). It runs where the drawing goes: the desktop
app (which compiles in the background) or the package's headless engine.

The group keeps its source, so the figure can be changed later and is compiled again in place, keeping its
position, transform and stacking order::

    fig = sx.tikz(r"\\begin{tikzpicture} \\draw[->] (0,0) -- (2,1); \\end{tikzpicture}", 20, 20, w=160)
    fig.code = r"\\begin{tikzpicture} \\draw[->, red] (0,0) -- (3,1); \\end{tikzpicture}"   # updated in place
    sx.tikz(other_code, replace=fig)                                                    # the same, another way
"""
from __future__ import annotations

from . import draw as _draw

__all__ = ["tikz", "TikzFigure", "tikz_examples"]


def _figure_id(replace):
    if replace is None:
        return None
    if isinstance(replace, int):
        return replace
    rid = getattr(replace, "id", None)
    if rid is None:
        raise TypeError("replace must be a TikzFigure, a placed object or an object id")
    return rid


class TikzFigure:
    """A placed TikZ figure. ``.id`` is its group, ``.result`` the engine's answer (``{id, ids, width, height,
    bounds, paths, labels, warnings}``, sent when first read). Setting ``.code`` or ``.preamble``, or calling
    :meth:`update`, compiles the figure again in place (one undo step each)."""

    def __init__(self, pending, code: str, preamble: str | None, labels: str | None):
        self._pending, self._code, self._preamble, self._labels = pending, code, preamble or "", labels

    @property
    def result(self):
        return self._pending.result

    @property
    def id(self):
        return self._pending.id

    @property
    def code(self) -> str:
        return self._code

    @code.setter
    def code(self, code: str):
        self.update(code=code)

    @property
    def preamble(self) -> str:
        return self._preamble

    @preamble.setter
    def preamble(self, preamble: str):
        self.update(preamble=preamble)

    def update(self, code: str | None = None, preamble: str | None = None, labels: str | None = None,
               anchor: str = "center", w: float | None = None, scale: float | None = None) -> "TikzFigure":
        """Compile new ``code`` (and/or ``preamble``, ``labels``) and put it where the figure is: its centre (or its
        top-left corner with ``anchor="topLeft"``) stays, and so do its transform, layer and stacking order. ``w`` or
        ``scale`` resize it. Returns the figure."""
        fid = self.id
        if fid is None:
            raise RuntimeError("the figure was not placed")
        self._code = code if code is not None else self._code
        self._preamble = preamble if preamble is not None else self._preamble
        self._labels = labels if labels is not None else self._labels
        params: dict = {"code": self._code, "replace": fid, "anchor": anchor}
        if self._preamble:
            params["preamble"] = self._preamble
        if self._labels:
            params["labels"] = self._labels
        if w is not None:
            params["width"] = float(w)
        if scale is not None:
            params["scale"] = float(scale)
        self._pending = _draw.session().queue("file.importTikz", **params)
        return self

    def __repr__(self):
        return f"<TikzFigure {self._pending!r}>"


def tikz(code: str, x: float = 0.0, y: float = 0.0, w: float | None = None, preamble: str | None = None,
         libraries=None, scale: float | None = None, name: str | None = None, labels: str | None = None,
         replace=None) -> TikzFigure:
    """Place a TikZ figure with its top-left corner at ``(x, y)`` and return it as a :class:`TikzFigure`.

    ``code`` is a ``tikzpicture`` (or ``tikzcd``, ``circuitikz``) environment, bare TikZ commands (``\\draw …;``, put
    in a picture), or a whole LaTeX document (used as it is). Short of a whole document it is wrapped in a standalone
    document with amsmath, amssymb, the common TikZ libraries, and pgfplots, tikz-cd or circuitikz when the code uses
    them; ``preamble`` adds lines before ``\\begin{document}`` (packages, macros) and ``libraries`` more TikZ
    libraries. ``w`` scales the figure to that width (aspect kept), ``scale`` by a factor; neither: its natural size.
    ``labels`` is ``"text"`` (the default: editable type and live equations) or ``"outlines"``.

    ``replace`` (a :class:`TikzFigure`, or a figure's id) compiles ``code`` in place of that figure instead: ``x`` and
    ``y`` are ignored and the figure keeps its centre, transform and stacking order.

    A LaTeX error raises :class:`splinx.SplinxError` naming the line of ``code``."""
    fid = _figure_id(replace)
    if fid is not None:
        params: dict = {"code": code, "replace": fid}
    else:
        params = {"code": code, "at": [x, y], "anchor": "topLeft"}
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
    if labels:
        params["labels"] = labels
    pending = _draw.session().queue("file.importTikz", **params)
    if isinstance(replace, TikzFigure):
        replace._pending, replace._code, replace._preamble = pending, code, preamble or ""
        return replace
    return TikzFigure(pending, code, preamble, labels)


def tikz_examples() -> dict:
    """The starting points of File › Import TikZ… › Examples: ``{id: code}`` (``"transformer"``, ``"function"``,
    ``"pgfplots"``, ``"tikzcd"``, ``"flowchart"``, ``"network"``, ``"cube"``, ``"circuit"``)."""
    return {e["id"]: e["code"] for e in _draw.session().ex("tikz.examples")}
