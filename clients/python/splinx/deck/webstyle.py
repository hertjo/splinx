"""The look of an HTML presentation taken from a deck, so that an animation presented alone matches its deck.

``Anim.web(slides=True, deck=…)`` presents an animation as slides in the browser; this module gives it the deck's
palette, title slide, header bar, slide numbers and logo, so that it looks like the Beamer deck it belongs to.

``deck`` can be:

* ``True``: the palette in use (``sx.deck.use``), else the default palette;
* a deck folder made by ``sx.deck.new`` (its ``deck.json``, ``palette.json`` and logos);
* a :class:`DeckPalette` or anything ``sx.deck.palette`` takes (a name, ``"infer"`` …);
* a dict: ``palette`` (as above), ``title``, ``subtitle``, ``presenter``, ``affiliation``, ``event``, ``date``,
  ``logo`` (a PNG, JPEG, SVG or PDF file, embedded; in the header), ``title_logo`` (on the title slide; default
  the logo), ``numbers`` (True: "k / N"; False), ``header`` (True: a header bar
  with each slide's label), ``title_slide`` (True when there is a title), ``footer`` (None: presenter • title •
  affiliation; False; text).
"""
from __future__ import annotations

import base64
import json
import os

from .palettes import DeckPalette, palette as _palette

__all__ = ["deck_style"]

_MIME = {".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".svg": "image/svg+xml",
         ".webp": "image/webp"}


def _data_url(path: str) -> str | None:
    path = os.path.expanduser(str(path))
    ext = os.path.splitext(path)[1].lower()
    if ext == ".pdf":
        png = _pdf_png(path)
        if png is None:
            return None
        path, ext = png, ".png"
    if ext not in _MIME or not os.path.exists(path):
        return None
    with open(path, "rb") as fh:
        return f"data:{_MIME[ext]};base64," + base64.b64encode(fh.read()).decode()


def _pdf_png(path):
    import shutil
    import subprocess
    import tempfile
    if not shutil.which("pdftocairo"):
        return None
    out = os.path.join(tempfile.mkdtemp(prefix="sx-logo-"), "logo")
    r = subprocess.run(["pdftocairo", "-png", "-singlefile", "-transp", "-r", "200", "-f", "1", "-l", "1", path, out],
                       capture_output=True)
    return out + ".png" if r.returncode == 0 and os.path.exists(out + ".png") else None


def _from_folder(folder: str) -> dict:
    with open(os.path.join(folder, "deck.json"), encoding="utf-8") as fh:
        cfg = json.load(fh)
    pal = DeckPalette.load(os.path.join(folder, cfg.get("palette", "palette.json")))
    logos = cfg.get("logos") or {}
    def where(lst):
        f = (lst or [None])[0]
        return None if not f else (f if os.path.isabs(f) else os.path.join(folder, f))
    logo = where(logos.get("header") or logos.get("footer") or logos.get("title"))
    title_logo = where(logos.get("title")) or logo
    return {"palette": pal, "title": cfg.get("title", ""), "subtitle": cfg.get("subtitle", ""),
            "presenter": cfg.get("presenter", ""), "affiliation": cfg.get("affiliation", ""),
            "event": cfg.get("event", ""), "date": cfg.get("date", ""), "logo": logo, "title_logo": title_logo,
            "numbers": cfg.get("slide_numbers", "n/N") != "none"}


def deck_style(deck) -> dict:
    """The settings the HTML player reads as ``A.deck``, worked out from ``deck`` as the module text describes."""
    from .theme_use import current
    if deck is True:
        spec = {"palette": current() or _palette()}
    elif isinstance(deck, dict):
        spec = dict(deck)
    elif isinstance(deck, (str, os.PathLike)) and os.path.isdir(os.path.expanduser(str(deck))):
        spec = _from_folder(os.path.expanduser(str(deck)))
    else:
        spec = {"palette": deck}
    p = spec.get("palette")
    if not isinstance(p, DeckPalette):
        p = current() if p is None and current() is not None else _palette(p)
    title = spec.get("title") or ""
    meta = " · ".join(str(x) for x in (spec.get("affiliation"), spec.get("event"), spec.get("date")) if x)
    footer = spec.get("footer")
    if footer is None:
        footer = " • ".join(str(x) for x in (spec.get("presenter"), title, spec.get("affiliation") or spec.get("event"))
                            if x)
    elif footer is False:
        footer = ""
    out = {"palette": {r: getattr(p, r) for r in ("bg", "ink", "muted", "hair", "main", "title", "accent", "band",
                                                   "header")},
           "theme": p.theme, "title": title, "subtitle": spec.get("subtitle") or "",
           "presenter": spec.get("presenter") or "", "meta": meta, "footer": str(footer),
           "numbers": bool(spec.get("numbers", True)), "header": bool(spec.get("header", True)),
           "title_slide": bool(spec.get("title_slide", bool(title)))}
    for key in ("logo", "title_logo"):
        if spec.get(key):
            url = _data_url(spec[key])
            if url:
                out[key] = url
    if "title_logo" not in out and "logo" in out:
        out["title_logo"] = out["logo"]
    return out
