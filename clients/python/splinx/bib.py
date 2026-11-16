"""Citations in figures: a bibliography, citations inside text and LaTeX labels, and a reference list.

    sx.bibliography("refs.bib", style="numeric")          # BibTeX or CSL-JSON; style numeric | apa | nature | ieee | …
    sx.text(f"Backbones by diffusion {sx.cite('watson2023')}.", 40, 220, 10)
    sx.tex(r"$p_\\theta(x)$ " + sx.cite("ho2020", "song2021"), 40, 250, 10)
    sx.references(40, 300, 440, size=8.5)                   # the works cited so far, as the style lists them

``sx.cite(*keys)`` returns a marker, ``{cite:key1,key2}``, that :func:`splinx.plaintext.text` and
:func:`splinx.draw.tex` replace with the label the style gives the citation: ``[1]``, ``[1–3]``,
``(Smith et al., 2021)`` or a raised number. Numbers follow the order the citations are first drawn (or
alphabetical, or a fixed order such as a LaTeX deck's ``.bbl``, so a figure numbers its citations as the deck
does). The drawing's document gets the bibliography too, so the figure opened in the app keeps its works, and
:func:`references` places a live reference list there.

Formatting is the engine's (``bib.format``: CSL styles, offline). Nothing is fetched from the network.
"""
from __future__ import annotations

import os
import re

__all__ = ["bibliography", "cite", "references", "citations", "resolve", "tex_resolve", "reset"]

MARKER = re.compile(r"\{cite:([^{}]+)\}")

_STATE: dict = {"text": None, "style": "numeric", "locale": "", "numbering": "appearance", "order": [], "groups": [],
                "cache": {}, "engine": None}


def _engine():
    """A headless engine of its own holding the bibliography (formatting only)."""
    s = _STATE.get("engine")
    if s is None or getattr(s, "closed", False):
        from .client import Session
        s = Session()
        s.sources = False
        s.ex("file.new", width=100, height=100)
        _STATE["engine"] = s
        if _STATE["text"]:
            _load(s)
    return s


def _load(s):
    s.ex("bib.import", text=_STATE["text"], replace=True)
    s.ex("bib.setStyle", style=_STATE["style"], locale=_STATE["locale"], numbering=_STATE["numbering"],
         order=_STATE["order"])


def _bbl_keys(path: str) -> list:
    """The citation keys of a LaTeX ``.bbl`` in the order its references are numbered."""
    with open(path, encoding="utf-8", errors="replace") as fh:
        src = fh.read()
    keys = []
    for m in re.finditer(r"\\bibitem\s*(?:\[(?:[^\[\]{}]|\{[^{}]*\})*\])?\s*\{([^}]+)\}", src):
        k = m.group(1).strip()
        if k and k not in keys:
            keys.append(k)
    return keys


def _to_drawing(required: bool):
    """Give the drawing's document the bibliography (once it has a document; ``required`` raises otherwise)."""
    from . import draw as _draw
    from .client import SplinxError
    ses = _draw.session()
    try:
        _load(ses)
    except SplinxError:
        if required:
            raise
    return ses


def bibliography(source, style: str = "numeric", locale: str = "", numbering: str = "appearance", order=None):
    """Use the works in ``source`` (a .bib or CSL-JSON file, or such text) for citations.

    ``style``: numeric (Vancouver) | apa | nature | ieee, or any bundled CSL style name. ``locale``: en-US, de-DE…
    (empty: the style's). ``numbering``: appearance (order of first citation) | alphabetical. ``order``: a fixed
    numbering order, a list of keys or a LaTeX ``.bbl`` file (``build/main.bbl``: the figure numbers its citations as
    the deck built from the same .bib does). Returns the citation keys."""
    text = str(source)
    if "\n" not in text and os.path.isfile(os.path.expanduser(text)):
        with open(os.path.expanduser(text), encoding="utf-8", errors="replace") as fh:
            text = fh.read()
    if numbering not in ("appearance", "alphabetical"):
        raise ValueError(f"numbering: appearance or alphabetical, not {numbering!r}")
    if isinstance(order, (str, os.PathLike)):
        order = _bbl_keys(os.path.expanduser(str(order)))
    _STATE.update(text=text, style=style, locale=locale, numbering=numbering, order=list(order or []), groups=[], cache={})
    s = _engine()
    _load(s)
    keys = [e["key"] for e in s.ex("bib.list")["entries"]]
    _to_drawing(required=False)
    return keys


def cite(*keys) -> str:
    """A citation of ``keys`` to put in :func:`splinx.plaintext.text` or :func:`splinx.draw.tex` strings."""
    flat = []
    for k in keys:
        flat += [p.strip() for p in (k if isinstance(k, (list, tuple)) else str(k).split(",")) if p.strip()]
    if not flat:
        raise ValueError("sx.cite needs at least one citation key")
    return "{cite:" + ",".join(flat) + "}"


def citations() -> list:
    """The works cited so far, in the order they were first cited."""
    out = []
    for g in _STATE["groups"]:
        for k in g:
            if k not in out:
                out.append(k)
    return out


def _label(keys: tuple):
    """(label, raised) of a citation of ``keys``, numbered among the citations drawn so far."""
    if _STATE["text"] is None:
        raise RuntimeError("call sx.bibliography(...) before citing")
    groups = _STATE["groups"]
    if keys not in groups:
        groups.append(keys)
    sig = tuple(groups)
    hit = _STATE["cache"].get(sig)
    if hit is None:
        r = _engine().ex("bib.format", citations=[list(g) for g in groups])
        hit = [(c["text"], bool(c["superscript"])) for c in r["citations"]]
        _STATE["cache"] = {sig: hit}
    return hit[groups.index(keys)]


def _keys(m) -> tuple:
    return tuple(k.strip() for k in m.group(1).split(",") if k.strip())


def resolve(s: str):
    """``s`` with its citation markers set: a list of (text, raised) pieces, in order."""
    pieces, at = [], 0
    for m in MARKER.finditer(s):
        if m.start() > at:
            pieces.append((s[at:m.start()], False))
        pieces.append(_label(_keys(m)))
        at = m.end()
    if at < len(s):
        pieces.append((s[at:], False))
    return pieces


def _tex_escape(s: str) -> str:
    for a, b in (("\\", r"\textbackslash{}"), ("&", r"\&"), ("%", r"\%"), ("#", r"\#"), ("_", r"\_"),
                 ("{", r"\{"), ("}", r"\}"), ("–", "--"), ("—", "---")):
        s = s.replace(a, b)
    return s


def _in_math(s: str, i: int) -> bool:
    """Is position ``i`` of LaTeX ``s`` inside $…$?"""
    return s[:i].replace(r"\$", "").count("$") % 2 == 1


def tex_resolve(s: str) -> str:
    """``s`` (LaTeX) with its citation markers as LaTeX: the label as text (``\\text`` in maths), raised with
    ``\\textsuperscript`` for superscript styles."""
    if "{cite:" not in s:
        return s
    res, at = "", 0
    for m in MARKER.finditer(s):
        res += s[at:m.start()]
        label, raised = _label(_keys(m))
        t = _tex_escape(label)
        if raised:
            res += r"\textsuperscript{" + t + "}"
        else:
            res += r"\text{" + t + "}" if _in_math(s, m.start()) else t
        at = m.end()
    return res + s[at:]


def references(x, y, w, style: str | None = None, size: float = 9.0, font: str | None = None, color=None,
               all: bool = False):  # noqa: A002 - the engine's parameter
    """Place the reference list at ``(x, y)`` (top left), ``w`` wide: the works cited so far (every work with
    ``all``), formatted in the bibliography's style (or ``style``). It is a live text frame in the drawing's
    document, which keeps it up to date there. Returns the pending call (``.id`` is the frame's)."""
    if _STATE["text"] is None:
        raise RuntimeError("call sx.bibliography(...) before placing references")
    ses = _to_drawing(required=True)
    if style:
        ses.queue("bib.setStyle", style=style)
    p = {"x": x, "y": y, "width": w, "size": size, "keys": citations(), "all": bool(all)}
    if font:
        p["font"] = font
    if color:
        p["color"] = color
    return ses.queue("bib.insertList", **p)


def reset():
    """Forget the citations drawn so far (numbering starts again)."""
    _STATE["groups"] = []
    _STATE["cache"] = {}
