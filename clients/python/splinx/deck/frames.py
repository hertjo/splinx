"""Frames for a deck made by ``sx.deck.new``, with content placed in the template's own frames.

Once a deck exists, these functions append slides to it: text and figures, sections, and animations rendered for
Beamer, each in a frame of the lecture template so that nothing of the theme is redrawn. They are what
``sx.deck.new(dir, slides=[…])`` calls for its slide list.

    sx.deck.add_animation("talk", "spiral.py", slide_title="Spirals")   # renders it with Anim.beamer, adds the frame
    sx.deck.add_frame("talk", "Why it works", body=["one point", "another"])

Each call appends one ``\\begin{frame}{title}`` to ``main.tex`` (before the closing, thanks and references slides),
so the header band, the logos, the fonts, the footer and the slide numbers are the theme's. ``sx.deck.new(dir,
slides=[…])`` takes the same specs as a list.
"""
from __future__ import annotations

import os
import re

__all__ = ["add_frame", "add_animation", "frame_tex"]

# main.tex keeps new frames above this line (sx.deck.new writes it); without it, above the first closing slide
MARKER = "% ---- new frames go above this line (sx.deck.add_frame / add_animation) ----"
_ENDINGS = (r"\closingslide", r"\IfFileExists{figs/intro-final.pdf}{\closingslide", r"\thanksslide",
            r"\begin{frame}{References}", r"\end{document}")
# an animation fills the frame below the header band without spilling into the footer
ANIM_SIZE = r"\linewidth,height=0.78\textheight,keepaspectratio"
# the same size for \includegraphics, whose options are key=value (\janim takes a bare width first)
FIGURE_SIZE = r"width=\linewidth,height=0.78\textheight,keepaspectratio"
SPEC_KEYS = ("title", "body", "figure", "animation", "base", "section", "notes")


def _tex(s) -> str:
    from .generator import _tex_escape
    return _tex_escape(s)


def _body(body) -> str:
    """Body text: a string as it is (LaTeX allowed), a list as an itemize."""
    if body is None or body == "" or body == []:
        return ""
    if isinstance(body, (list, tuple)):
        items = "\n".join(f"    \\item {_tex(b)}" for b in body)
        return "  \\begin{itemize}\n" + items + "\n  \\end{itemize}"
    from .generator import _cite_markers
    return "  " + _cite_markers(str(body).strip())


def frame_tex(title: str = "", body=None, figure: str | None = None, anim_tex: str | None = None,
              notes: str | None = None) -> str:
    """The LaTeX of one frame in the template, with its title in the header band.

    The title is followed by the body, a figure or an animation; an animation with a body stands beside it, as in
    the template's sample frame. ``notes`` (plain text) become the frame's speaker notes, a ``\\note``."""
    visual = None
    if anim_tex:
        visual = anim_tex
    elif figure:
        visual = rf"\includegraphics[{FIGURE_SIZE}]{{{figure}}}"
    text = _body(body)
    head = rf"\begin{{frame}}{{{_tex(title)}}}" if title else r"\begin{frame}"
    if visual and text:
        inner = (r"  \begin{columns}[c,onlytextwidth]" "\n"
                 r"    \begin{column}{0.40\textwidth}" "\n" + text.replace("\n", "\n    ") + "\n"
                 r"    \end{column}" "\n"
                 r"    \begin{column}{0.58\textwidth}" "\n"
                 r"      \centering" "\n      " + visual + "\n"
                 r"    \end{column}" "\n"
                 r"  \end{columns}")
    elif visual:
        inner = "  \\centering\n  " + visual
    else:
        inner = text
    from .notes import escape
    note = f"  \\note{{{escape(notes)}}}\n" if notes and notes.strip() else ""
    return head + "\n" + inner + "\n" + note + r"\end{frame}" + "\n"


def _insert(deck: str, tex: str) -> None:
    path = os.path.join(deck, "main.tex")
    if not os.path.isfile(path):
        raise FileNotFoundError(f"{deck} has no main.tex: make the deck with sx.deck.new first")
    src = open(path, encoding="utf-8").read()
    at = src.find(MARKER)
    if at < 0:
        ats = [i for i in (src.find("\n" + e) for e in _ENDINGS) if i >= 0]
        if not ats:
            raise ValueError(f"{path}: no \\end{{document}}")
        at = min(ats) + 1
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(src[:at] + tex + "\n" + src[at:])


def add_frame(deck: str, title: str = "", body=None, figure: str | None = None, section: str | None = None,
              notes: str | None = None) -> str:
    """Appends a frame of text or a figure to the deck's ``main.tex`` and returns the frame's LaTeX.

    ``title`` goes in the template's header, ``body`` (a string, LaTeX
    allowed, or a list of bullet points) and/or ``figure`` (a PDF / PNG path, relative to the deck). ``section``
    starts a section (the template's divider slide) first; ``notes`` are the frame's speaker notes (plain text)."""
    deck = os.path.abspath(os.path.expanduser(str(deck)))
    tex = (rf"\section{{{_tex(section)}}}" + "\n\n" if section else "") + frame_tex(title, body, figure, notes=notes)
    _insert(deck, tex)
    return tex


def _base(anim, base: str | None) -> str:
    if base:
        return base
    name = getattr(anim, "name", None) or os.path.splitext(os.path.basename(str(anim)))[0]
    return re.sub(r"[^A-Za-z0-9_-]+", "-", str(name)).strip("-") or "anim"


def render_animation(deck: str, anim, base: str | None = None, fps: float | None = None, workers: int = 2,
                     size: str = ANIM_SIZE) -> dict:
    """Renders an animation into the deck's ``figs/`` folder for Beamer, and returns its manifest.

    ``anim`` is an ``sx.Anim``, or the path of a script that makes one (for example the Script panel's preview
    script); ``Anim.beamer`` writes ``figs/<base>-1.pdf …`` and ``figs/<base>-slides.tex``
    with the ``\\janim`` line (one overlay per ``sx.slide``). Returns the manifest (``janim``, ``frames`` …)."""
    deck = os.path.abspath(os.path.expanduser(str(deck)))
    figs = os.path.join(deck, "figs")
    base = _base(anim, base)
    if isinstance(anim, (str, os.PathLike)):
        from ..headless import run_script
        spec = {"format": "slides", "dir": figs, "beamer": figs, "tex_dir": "figs", "base": base,
                "overlays": "slides", "workers": workers}
        if fps:
            spec["fps"] = fps
        done = run_script(str(anim), spec, echo=False)
        import json
        with open(os.path.join(figs, f"{base}.slides.json")) as fh:
            m = json.load(fh)
        m.setdefault("janim", (done.get("beamer") or {}).get("janim"))
        # the script's export mode reads "width" as pixels: the size goes into the .tex afterwards
        if size != r"\linewidth":
            tex = os.path.join(figs, f"{base}-slides.tex")
            src = open(tex, encoding="utf-8").read().replace(r"\janim[\linewidth]", rf"\janim[{size}]")
            with open(tex, "w", encoding="utf-8") as fh:
                fh.write(src)
            m["janim"] = str(m.get("janim") or "").replace(r"\janim[\linewidth]", rf"\janim[{size}]")
        return m
    return anim.beamer(figs, base, width=size, fps=fps, tex_dir="figs", overlays="slides", workers=workers)


def add_animation(deck: str, anim, slide_title: str = "", body=None, base: str | None = None,
                  fps: float | None = None, workers: int = 2, section: str | None = None,
                  notes: str | None = None) -> dict:
    """Renders an animation into the deck and appends a frame that shows it.

    ``anim`` (an ``sx.Anim`` or the path of its script) is rendered with ``Anim.beamer`` into the deck's ``figs/``,
    and a frame for it is appended to ``main.tex``, with ``slide_title`` in the template's header band, the animation
    (``\\input{figs/<base>-slides}``: each ``sx.slide`` is a click in the PDF, a video in the web deck) filling the
    frame, or beside ``body`` when given. Draw the animation with the deck's palette (``sx.deck.use(
    "<deck>/palette.json")``) and without its own title, then build the deck with
    ``python -m splinx deck build <deck>``. ``notes`` are the frame's speaker notes. Returns a dict with ``base``,
    ``frames``, ``janim`` and ``tex``."""
    deck = os.path.abspath(os.path.expanduser(str(deck)))
    m = render_animation(deck, anim, base=base, fps=fps, workers=workers)
    b = _base(anim, base)
    tex = (rf"\section{{{_tex(section)}}}" + "\n\n" if section else "") + frame_tex(
        slide_title, body, anim_tex=rf"\input{{figs/{b}-slides}}", notes=notes)
    _insert(deck, tex)
    return {"base": b, "frames": m.get("frames"), "janim": m.get("janim"), "tex": tex}


def add_slides(deck: str, slides) -> list:
    """Appends a frame for each spec in ``slides``.

    A spec is a string (a frame title) or a dict with ``title`` and any of ``body``,
    ``figure``, ``animation`` (an ``sx.Anim`` or a script path; ``base`` names its files), ``section``."""
    done = []
    for i, s in enumerate(slides or [], 1):
        if isinstance(s, str):
            s = {"title": s}
        if not isinstance(s, dict):
            raise TypeError(f"slides[{i}]: a title or a dict with title / body / figure / animation, not {s!r}")
        unknown = set(s) - set(SPEC_KEYS)
        if unknown:
            raise TypeError(f"slides[{i}]: unknown keys {sorted(unknown)}; use {', '.join(SPEC_KEYS)}")
        if s.get("animation") is not None:
            done.append(add_animation(deck, s["animation"], s.get("title", ""), body=s.get("body"),
                                      base=s.get("base"), section=s.get("section"), notes=s.get("notes")))
        else:
            done.append({"tex": add_frame(deck, s.get("title", ""), body=s.get("body"), figure=s.get("figure"),
                                          section=s.get("section"), notes=s.get("notes"))})
    return done
