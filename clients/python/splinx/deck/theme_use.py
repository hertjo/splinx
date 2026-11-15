"""A deck palette put to use, so that the figures and animations drawn afterwards match the deck.

``sx.deck.use(palette)`` is the link between a deck and the drawings made for it, so that colours need not be
passed by hand.

It sets the drawing defaults (``sx.INK``, ``sx.MUTED``, ``sx.HAIR`` and the default stroke, the defaults of the
primitives and plot methods that take a colour), the math pack's colour roles (``sm.math_theme``: background, ink,
soft, sky from main, violet from accent, lilac from title, grid and axes) and the palette that themed SVGs map to
CSS variables. It returns a handle: ``with sx.deck.use(p): …`` restores the previous look on leaving, and
``handle.restore()`` does it by hand. ``sx.deck.current()`` is the palette in use (None before any).
"""
from __future__ import annotations

import inspect

from .color import mix
from .palettes import DeckPalette, palette as _palette

__all__ = ["use", "current"]

_CURRENT: list = [None]


def current() -> DeckPalette | None:
    """The deck palette in use, or None before any has been set with :func:`use`."""
    return _CURRENT[0]


def _swap_defaults(owner, old: dict, new: dict, log: list):
    """Replace default argument values equal to an old colour by the new one in the functions of ``owner``."""
    for name, fn in list(vars(owner).items()):
        f = fn.__func__ if isinstance(fn, (staticmethod, classmethod)) else fn
        if inspect.isclass(f) and f.__module__ == getattr(owner, "__name__", None):
            _swap_defaults(f, old, new, log)
            continue
        if not inspect.isfunction(f):
            continue
        if f.__defaults__:
            vals = list(f.__defaults__)
            changed = False
            for i, v in enumerate(vals):
                if isinstance(v, str) and v in old:
                    vals[i] = new[old[v]]
                    changed = True
            if changed:
                log.append((f, "__defaults__", f.__defaults__))
                f.__defaults__ = tuple(vals)
        if f.__kwdefaults__:
            kw = dict(f.__kwdefaults__)
            changed = False
            for k, v in kw.items():
                if isinstance(v, str) and v in old:
                    kw[k] = new[old[v]]
                    changed = True
            if changed:
                log.append((f, "__kwdefaults__", dict(f.__kwdefaults__)))
                f.__kwdefaults__ = kw


class _Handle:
    def __init__(self, pal, undo):
        self.palette = pal
        self._undo = undo

    def restore(self):
        for fn in reversed(self._undo):
            fn()
        self._undo = []

    def __enter__(self):
        return self.palette

    def __exit__(self, *exc):
        self.restore()
        return False


def use(p=None, **kw) -> _Handle:
    """Makes the drawing defaults follow deck palette ``p``, and returns a handle that restores the previous look.

    ``p`` is a :class:`DeckPalette`, or anything :func:`sx.deck.palette` takes, with its keyword arguments."""
    from .. import draw
    from ..math import theme as mtheme

    pal = p if isinstance(p, DeckPalette) and not kw else _palette(p, **kw)
    undo = []
    prev = _CURRENT[0]
    _CURRENT[0] = pal
    undo.append(lambda: _CURRENT.__setitem__(0, prev))

    # drawing defaults: module constants, the default stroke, and default arguments that name them
    old = {"INK": draw.INK, "MUTED": draw.MUTED, "HAIR": draw.HAIR}
    new = {"INK": pal.ink, "MUTED": pal.muted, "HAIR": pal.hair}
    by_value = {v: k for k, v in old.items()}
    log: list = []
    _swap_defaults(draw, by_value, new, log)

    def back_defaults(log=log):
        for f, attr, val in log:
            setattr(f, attr, val)
    undo.append(back_defaults)
    for k, v in new.items():
        setattr(draw, k, v)
    stroke = draw._STYLE.get("stroke")
    if stroke == old["INK"]:
        draw._STYLE["stroke"] = pal.ink
    undo.append(lambda old=old, stroke=stroke: ([setattr(draw, k, v) for k, v in old.items()],
                                                draw._STYLE.__setitem__("stroke", stroke)))

    # the math pack's roles
    before = mtheme.math_theme()
    fig = pal.figure + [pal.main] * 5
    mtheme.math_theme(bg=pal.bg, ink=pal.ink, soft=pal.muted, sky=pal.main, violet=pal.accent, lilac=pal.title,
                      deep=fig[3] if len(pal.figure) > 3 else pal.accent, grid=mix(pal.hair, pal.bg, 0.6),
                      major=pal.hair, axis=pal.muted, ghost=mix(pal.muted, pal.bg, 0.25), pos=pal.main,
                      neg=pal.accent, i=pal.main, j=pal.accent, k=pal.title, eigen=pal.main,
                      panel=mix(pal.band, pal.bg, 0.5))
    mtheme._LUTS.clear()
    undo.append(lambda before=before: (mtheme.math_theme(before), mtheme._LUTS.clear()))

    # themed SVG output
    prev_pal = draw._PALETTE
    draw.use_palette(pal.as_palette())
    undo.append(lambda prev_pal=prev_pal: draw.use_palette(prev_pal))
    return _Handle(pal, undo)
