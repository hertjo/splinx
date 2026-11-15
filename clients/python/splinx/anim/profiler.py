"""Frame-time profiling of animations, showing where the time of each frame goes.

When an export is slow, this module shows which part of a frame costs the time: building the drawing in Python,
talking to the engine, or rendering pixels. It is reached as ``a.profile()`` on an animation, as
``sx.profile("script.py")`` for a script, or from the command line as ``python -m splinx profile``.

    p = sx.Anim("wave", 300, 160, scene).profile(count=60)   # or sx.profile("wave.py", count=60)
    print(p)          # mean / p50 / p95 / max and the worst frames
    p.frames          # one dict per frame: frame, t, total, python, engine, raster (seconds), shapes, requests

Each frame is drawn on a headless engine of its own, one after another (as one export worker does), and its time is
split into **python** (the scene building its drawing), **engine** (the requests carrying it to the engine and the
engine running them: the round trips of the flush and of any call made while drawing) and **raster** (the engine
rendering the frame to pixels and encoding the PNG). ``shapes`` is the number of objects the frame leaves in the
document, ``requests`` its round trips. Nothing of this runs unless asked for: the exports themselves aren't timed.
"""
from __future__ import annotations

import os
import time

from .. import scratch
from ..client import Session

__all__ = ["profile", "Profile"]

_PARTS = ("total", "python", "engine", "raster")


class Profile:
    """Per-frame timings of an animation, as described in the module docs.

    ``str()`` gives the summary table."""

    def __init__(self, data: dict):
        self.data = data
        self.name = data.get("name", "")
        self.frames: list[dict] = data["frames"]
        self.setup: float = data.get("setup", 0.0)

    def stats(self, key: str) -> dict:
        vals = sorted(f[key] for f in self.frames)
        if not vals:
            return {"mean": 0, "p50": 0, "p95": 0, "max": 0}
        pick = lambda q: vals[min(len(vals) - 1, int(round(q * (len(vals) - 1))))]  # noqa: E731
        return {"mean": sum(vals) / len(vals), "p50": pick(0.5), "p95": pick(0.95), "max": vals[-1]}

    def worst(self, n: int = 8) -> list[dict]:
        return sorted(self.frames, key=lambda f: -f["total"])[:n]

    def table(self, worst: int = 8) -> str:
        d = self.data
        ms = lambda v: f"{v * 1000:.1f} ms"  # noqa: E731
        lines = [f"profile of {self.name}: {len(self.frames)} of {d.get('of', len(self.frames))} frames, "
                 f"{d.get('width', '?')}x{d.get('height', '?')} px (scale {d.get('scale', 1):g}); "
                 f"setup {self.setup:.2f} s"]
        head = f"{'':<6}{'total':>10}{'python':>10}{'engine':>10}{'raster':>10}{'shapes':>8}{'requests':>9}"
        lines += ["", head]
        st = {k: self.stats(k) for k in _PARTS + ("shapes", "requests")}
        for row in ("mean", "p50", "p95", "max"):
            lines.append(f"{row:<6}" + "".join(f"{ms(st[k][row]):>10}" for k in _PARTS)
                         + f"{st['shapes'][row]:>8.0f}{st['requests'][row]:>9.0f}")
        mean = st["total"]["mean"]
        if mean > 0:
            share = ", ".join(f"{k} {100 * st[k]['mean'] / mean:.0f}%" for k in _PARTS[1:])
            lines += ["", f"about {1 / mean:.1f} frames/s headless; {share}"]
        if worst and self.frames:
            lines += ["", "worst frames", f"{'frame':<6}{'time':>8}{'total':>10}{'python':>10}{'engine':>10}"
                      f"{'raster':>10}{'shapes':>8}{'requests':>9}"]
            for f in self.worst(worst):
                lines.append(f"{f['frame']:<6}{f['time']:>7.2f}s" + "".join(f"{ms(f[k]):>10}" for k in _PARTS)
                             + f"{f['shapes']:>8}{f['requests']:>9}")
        return "\n".join(lines)

    def __str__(self):
        return self.table()

    __repr__ = __str__


def profile_anim(anim, frames=None, count: int | None = None, scale: float = 1.0, fps=None, raster: bool = True) -> Profile:
    """Time frames of an animation at ``scale`` and return a :class:`Profile`.

    The frames timed are ``frames`` (numbers or text such as "1-240:10"), else ``count`` spread evenly, else every
    frame. ``raster=False`` skips rendering pixels, so only the python and engine parts are timed."""
    from . import export
    from .. import draw
    fps = fps or anim.fps
    n = anim.n_frames(fps)
    spec = {"frames": frames} if frames is not None else {"count": count or n}
    ks = export._pick_frames(spec, n)
    t0 = time.perf_counter()
    anim._prepare()
    saved, fast = draw._S, draw._FAST_PNG
    s = draw._S = Session()
    draw._FAST_PNG = True  # as the frames are made for real (preview, video)
    raw = s._send
    cur = {"engine": 0.0, "raster": 0.0}

    def timed(method, params):  # this session's requests only, while profiling
        t = time.perf_counter()
        try:
            return raw(method, params)
        finally:
            cur["raster" if method == "ui.render" else "engine"] += time.perf_counter() - t

    def untimed(command, **params):
        r = raw("engine.execute", {"command": command, "params": params})
        return r.get("result") or {}

    out = []
    try:
        raw("engine.execute", {"command": "document.list", "params": {}})  # the engine is up
        setup = time.perf_counter() - t0
        with scratch.tempdir() as tmp:
            for k in ks:
                index = untimed("file.new", name=f"{anim.name}-{k}", width=anim.W, height=anim.H, units="Points",
                                backgroundContents="transparent")["index"]
                draw._check.begin(anim.W, anim.H)
                cur["engine"] = cur["raster"] = 0.0
                req0 = s.requests
                s._send = timed
                start = time.perf_counter()
                try:
                    anim.scene(anim.t(k, n))
                    s.flush()
                    built = time.perf_counter()
                    if raster:
                        s.call("ui.render", {"path": os.path.join(tmp, "f.png"), "scale": scale, "transparent": True})
                    end = time.perf_counter()
                finally:
                    s._send = raw
                requests = s.requests - req0
                objects = untimed("document.info").get("objects") or {}
                untimed("file.close", index=index)
                engine_build = cur["engine"]
                out.append({"frame": k, "time": round(anim.duration * anim.t(k, n), 4), "total": end - start,
                            "python": built - start - engine_build, "engine": engine_build + (end - built - cur["raster"]),
                            "raster": cur["raster"], "shapes": int(sum(v for v in objects.values() if isinstance(v, (int, float)))),
                            "requests": requests})
    finally:
        try:
            s.close()
        finally:
            draw._S, draw._FAST_PNG = saved, fast
    import math
    return Profile({"name": anim.name, "frames": out, "of": n, "fps": fps, "scale": scale, "setup": setup,
                    "width": int(math.ceil(anim.W * scale)), "height": int(math.ceil(anim.H * scale))})


def profile(target, frames=None, count: int | None = None, scale: float = 1.0, fps=None, raster: bool = True,
            name: str | None = None, args: list | None = None) -> Profile:
    """Time an animation's frames and return a :class:`Profile`.

    ``target`` is an :class:`~splinx.anim.export.Anim`, or the path of a script, which is run as it is, headless,
    by ``python -m splinx profile`` (``name`` picks its Anim, ``args`` its arguments). See the module docs for what
    the columns mean."""
    if hasattr(target, "scene") and hasattr(target, "n_frames"):
        return profile_anim(target, frames, count, scale, fps, raster)
    from ..headless import run_script
    spec = {"format": "profile", "scale": scale, "raster": raster}
    for key, v in (("frames", frames), ("count", count), ("fps", fps), ("name", name)):
        if v is not None:
            spec[key] = v
    return Profile(run_script(str(target), spec, args)["profile"])
