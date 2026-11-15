"""A finish pass on a frame's pixels with grading, a filmic tone curve, bloom, aberration, vignette and grain.

This module adds the touches a colourist and compositor would give a finished frame. The app applies the pass after
drawing, on the canvas at any zoom and in every export, so a video looks as the canvas does; lengths are in points.
It works with any figure or animation, and its settings can be animated with the values of :mod:`splinx.anim`.

    sx.finish("film")                                    # a preset, on every frame from now on
    sx.finish(bloom=0.8, bloom_radius=24, vignette=0.4)  # or the settings themselves
    glow = sx.Value(0.0); sx.finish("glow", bloom=glow)  # any setting an sx.Value (or a function): animated
    sx.play(glow.to(1.2), duration=2)

Called at the top of a script it becomes part of every frame (like ``sx.background``); called inside a drawing
function it sets this frame's finish. Grain moves every frame unless ``grain_seed`` is given. Settings:
exposure (stops), contrast, saturation, temperature, tint (−1…1), tone ("none" | "filmic"), bloom (0…1+),
bloom_threshold (0…1), bloom_radius (pt), aberration (pt), vignette, vignette_softness, grain (0…1), grain_size (pt),
grain_seed. ``artboard``: which one (0-based, or "all"). ``sx.finish(None)`` removes it.
"""
from __future__ import annotations

__all__ = ["finish", "FINISH_PRESETS"]

FINISH_PRESETS = {
    "film": dict(tone="filmic", contrast=0.12, grain=0.22, vignette=0.35),
    "glow": dict(tone="filmic", bloom=0.8, bloom_threshold=0.55, bloom_radius=22),
    "dream": dict(tone="filmic", bloom=1.1, bloom_threshold=0.45, bloom_radius=40, saturation=-0.1, temperature=0.1,
                  vignette=0.3),
    "noir": dict(tone="filmic", saturation=-1.0, contrast=0.35, grain=0.45, vignette=0.55),
    "teal_orange": dict(tone="filmic", temperature=0.15, tint=-0.05, contrast=0.2, saturation=0.15, vignette=0.25),
    "lens": dict(aberration=1.5, vignette=0.4, grain=0.15),
    "neutral": {},
}

_KEYS = ("exposure", "contrast", "saturation", "temperature", "tint", "tone", "bloom", "bloom_threshold", "bloom_radius",
         "aberration", "vignette", "vignette_softness", "grain", "grain_size", "grain_seed")


def _camel(k: str) -> str:
    head, *rest = k.split("_")
    return head + "".join(w.title() for w in rest)


def _send(settings: dict, artboard, reset: bool):
    """This frame's finish: the settings evaluated now (Values and functions read), sent to the app."""
    from . import draw as _draw
    from .anim.updaters import now
    params = {}
    for k, v in settings.items():
        v = v() if callable(v) else v
        params[_camel(k)] = v if isinstance(v, str) else (int(v) if k == "grain_seed" else float(v))
    if params.get("grain", 0) > 0 and "grainSeed" not in params:
        params["grainSeed"] = int(round(now() * 240)) % 2_000_003   # new grain every frame
    _draw.session().queue("artboard.finish", index=artboard, reset=reset, **params)


def finish(preset: str | None = "neutral", *, artboard=0, **settings):
    """Set the finish pass from a preset, with ``settings`` over it, or remove it with ``None``.

    The presets are ``FINISH_PRESETS``: film, glow, dream, noir, teal_orange, lens, neutral; the settings are listed
    in the module docs. Called at the top of a script it applies to every frame; in a drawing function, to this
    frame."""
    from . import draw as _draw
    from .anim import timeline as _tl
    if preset is not None and preset not in FINISH_PRESETS:
        raise ValueError(f"finish: no preset {preset!r} ({', '.join(FINISH_PRESETS)})")
    bad = [k for k in settings if k not in _KEYS]
    if bad:
        raise ValueError(f"finish: unknown setting(s) {bad} ({', '.join(_KEYS)})")
    merged = {} if preset is None else {**FINISH_PRESETS[preset], **settings}
    if _draw._DOC_SIZE is not None or _tl.drawing():
        return _send(merged, artboard, True)

    def finish_pass():
        _send(merged, artboard, True)
    finish_pass.__name__ = "finish"
    return _tl._DEFAULT.add(finish_pass, z=-1e9 + 1)
