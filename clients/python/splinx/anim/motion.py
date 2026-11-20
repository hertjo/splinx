"""The motion check: what an animation does between frames that no single frame shows.

The layout check (:mod:`splinx.check`) judges each frame on its own. Flicker is a property of consecutive frames,
so it needs its own check. Each frame is drawn once without the engine (a dry run, as for planned callouts), and
every label the layout record sees is followed from frame to frame by its text:

* a label that jumps away and comes back within half a second **hops**: it was placed afresh in each frame, or a
  value it depends on rattles across a threshold;
* a label that vanishes for a few frames and reappears where it was **blinks**.

Neither is motion the scene meant. :func:`check_motion` returns short messages in the layout check's style, each
with the frames it concerns; ``Anim.check_motion()`` is the same as a method, and the app's timeline review
(``check_animation``) reports them with the layout issues. The app also compares the recorded frames' pixels and
reports a frame that shows something for one frame only.
"""
from __future__ import annotations

import math

import numpy as np

__all__ = ["check_motion", "label_tracks", "object_issues"]


# ---------------------------------------------------------------- objects: labels followed from frame to frame
def label_tracks(frames: list) -> dict:
    """Follow labels over frames. ``frames``: per frame a list of ``(text, x, y)`` (a label's centre). Returns
    ``{text: [(x, y) or None per frame]}``; a text drawn several times in a frame is followed by its nearest
    position, as ``text``, ``text #2`` …"""
    tracks: dict = {}
    for k, items in enumerate(frames):
        by: dict = {}
        for text, x, y in items:
            by.setdefault(text, []).append((x, y))
        for text, pts in by.items():
            for j, p in enumerate(sorted(pts, key=lambda q: _near(tracks, text, k, q))):
                key = text if j == 0 else f"{text} #{j + 1}"
                tracks.setdefault(key, [None] * len(frames))[k] = p
    return tracks


def _near(tracks, text, k, q):
    tr = tracks.get(text)
    if not tr or k == 0 or tr[k - 1] is None:
        return 0.0
    return math.hypot(q[0] - tr[k - 1][0], q[1] - tr[k - 1][1])


def object_issues(frames: list, fps: float, window: float = 0.5, blink: float = 0.25) -> dict:
    """Hops and blinks of the labels in ``frames`` (as for :func:`label_tracks`): ``{frame index: [messages]}``."""
    out: dict = {}
    R = max(2, int(round(window * fps)))
    B = max(1, int(round(blink * fps)))
    for text, tr in label_tracks(frames).items():
        steps = [math.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(tr, tr[1:]) if a is not None and b is not None]
        typical = float(np.median(steps)) if steps else 0.0
        jump = max(8.0, 4.0 * typical)
        # a jump: a step far from the label's own steady motion (the step before it)
        jumps = []
        v = (0.0, 0.0)                     # the label's last steady step (a jump doesn't change it)
        for k in range(1, len(tr)):
            a, b = tr[k - 1], tr[k]
            if a is None or b is None:
                v = (0.0, 0.0)
                continue
            d = (b[0] - a[0] - v[0], b[1] - a[1] - v[1])
            if math.hypot(*d) > jump:
                jumps.append((k, d))
            else:
                v = (b[0] - a[0], b[1] - a[1])
        # a hop: a jump undone by an opposite jump soon after
        used = set()
        for i, (k, d) in enumerate(jumps):
            if k in used:
                continue
            for k2, d2 in jumps[i + 1:]:
                if k2 - k > R:
                    break
                n1, n2 = math.hypot(*d), math.hypot(*d2)
                if d[0] * d2[0] + d[1] * d2[1] < -0.6 * n1 * n2 and 0.5 < n2 / n1 < 2.0:
                    out.setdefault(k, []).append(
                        f"hop: label '{_short(text)}' jumps {n1:.0f} pt and back within {(k2 - k + 1) / fps:.2f} s")
                    used.add(k2)
                    break
        # a blink: gone for a few frames, back where it was heading
        k = 1
        while k < len(tr):
            a, b = tr[k - 1], tr[k]
            if a is not None and b is None:
                for j in range(k + 1, min(len(tr), k + B + 1)):
                    if tr[j] is not None:
                        c = tr[j]
                        if math.hypot(c[0] - a[0], c[1] - a[1]) <= 6.0 + typical * (j - k + 1):
                            out.setdefault(k, []).append(
                                f"blink: label '{_short(text)}' vanishes for {j - k} frame(s) and comes back")
                        k = j
                        break
            k += 1
    return out


def _short(s: str, n: int = 28) -> str:
    s = " ".join(str(s).split())
    return s if len(s) <= n else s[: n - 1] + "…"


# ---------------------------------------------------------------- the check
def check_motion(anim, fps: float | None = None) -> list[str]:
    """Check an animation's labels for hops and blinks (see the module docs) and return the messages, each ending
    with the frames it concerns (counted from 1 at the animation's fps, or ``fps``). Every frame is drawn once
    without the engine, so the check takes seconds, not a render."""
    from .. import check as _check
    from .. import draw
    from . import labels as _labels
    fps = float(fps or anim.fps)
    n = max(2, int(round(anim.duration * fps)))
    rec: list = []
    anim.plan_labels()
    saved = draw._S
    draw._S = _labels._DrySession()
    try:
        for k in range(1, n + 1):
            _check.begin(anim.W, anim.H)
            anim.draw_frame(anim.t(k, n))
            rec.append(texts_of(_check.items()))
    finally:
        draw._S = saved
    return report(object_issues(rec, fps), base=1)


def texts_of(items) -> list:
    """The labels in a frame's layout record, as ``(text, x, y)`` (their centres)."""
    return [(it.label, (it.box[0] + it.box[2]) / 2, (it.box[1] + it.box[3]) / 2)
            for it in items if it.kind == "text" and it.label]


def report(issues: dict, base: int = 1) -> list[str]:
    """``{frame index: [messages]}`` as one line per distinct message with its frames (counted from ``base``)."""
    from .. import draw
    msgs: dict = {}
    for k, ms in sorted(issues.items()):
        for m in ms:
            msgs.setdefault(m, []).append(k + base)
    return [f"{m} [frame{'s' if len(ks) > 1 else ''} {draw._ranges(ks)}]" for m, ks in msgs.items()]
