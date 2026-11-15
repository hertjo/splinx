"""Ray-traced animation, rendering a video of a 3D scene that changes over time.

Use it for a turntable, a pour, a light moving across a still life: anything where the live solids of
:mod:`splinx.three.live` are rendered with the ray tracer frame by frame. The frames are rendered in parallel,
encoded as an MP4 and, inside the app, handed to the Timeline for playback.

``render_video(frame, W, H, seconds, fps)`` renders every frame to the end, each in a headless engine of its own
(``workers`` at once), and encodes them as an MP4. Run from the app's Script panel, the finished frames go into the
panel's Timeline too: play, pause, loop and scrub through them at full quality, instantly, without rendering again.
``turntable(build, …)`` turns the scene once round.

``frame(t)`` draws the scene at time ``t`` (0 at the start; 1 at the end, or, looping, where it starts again), e.g.
``sx.solids(…, render="raytraced", spin=360 * t)``. Frames render with the same samples per pixel and the
same noise pattern, so a still part of the scene doesn't shimmer from frame to frame.
"""
from __future__ import annotations

import math
import os
import shutil
import subprocess

from .. import draw
from ..anim.export import Anim
from .. import scratch

__all__ = ["render_video", "turntable"]


def render_video(frame, W: float, H: float, seconds: float = 4.0, fps: int = 24, *, path: str | None = None,
                 scale: float = 1.0, workers: int = 4, name: str = "raytraced", loop: bool = True,
                 bg: str = "#ffffff", crf: int = 18, keep: str | None = None) -> str:
    """Render a scene function frame by frame and encode the frames as an MP4 video.

    ``frame(t)`` draws a ``W`` by ``H`` pt scene; it is rendered for ``seconds`` at ``fps`` to an MP4 at ``scale`` pixels per point,
    ``workers`` frames at a time; in the app's Script panel the finished frames also fill its Timeline. With ``keep``,
    the frames (transparent PNGs ``f-00001.png`` …) are also kept in that folder. Returns the MP4's path (default
    ``<OUT>/<name>.mp4``)."""
    if not shutil.which("ffmpeg"):
        raise RuntimeError("render_video needs ffmpeg")
    anim = Anim(name, W, H, scene=frame, duration=seconds, fps=fps, loop=loop)
    n = anim.n_frames()
    path = path or os.path.join(draw.OUT, f"{name}.mp4")
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    with scratch.tempdir() as tmp:
        # every frame ray traced to the end, by headless engines (never the app's documents)
        anim._prepare()
        anim._render(n, scale, tmp, workers)
        files = [os.path.join(tmp, f"f-{k:05d}.png") for k in range(1, n + 1)]
        if keep:
            os.makedirs(keep, exist_ok=True)
            for f in files:
                shutil.copy(f, keep)
        if draw.live():
            _timeline(name, W, H, seconds, fps, loop, files)
        w = int(math.ceil(W * scale)) // 2 * 2
        h = int(math.ceil(H * scale)) // 2 * 2
        cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", f"color=c={bg}:s={w}x{h}:r={fps}",
               "-framerate", str(fps), "-i", os.path.join(tmp, "f-%05d.png"),
               "-filter_complex", f"[1:v]scale={w}:{h}[fg];[0:v][fg]overlay=shortest=1,format=yuv420p",
               "-c:v", "libx264", "-crf", str(crf), "-preset", "slow", "-movflags", "+faststart", path]
        subprocess.run(cmd, check=True)
    if not draw.QUIET:
        print(f"wrote {path} ({n} frames, {fps} fps, ray traced)", flush=True)
    return path


def _timeline(name, W, H, seconds, fps, loop, files):
    """The finished frames into the app's Timeline, as images: scrubbing shows them as rendered."""
    import numpy as np
    from PIL import Image

    n = len(files)
    pixels = [np.asarray(Image.open(f).convert("RGBA")) for f in files]

    def show(t):
        k = min(n - 1, max(0, round(t * n if loop else t * (n - 1))))
        draw.image(pixels[k], 0, 0, W, H, name=f"{name}-{k + 1}", smooth=True)

    Anim(name, W, H, scene=show, duration=seconds, fps=fps, loop=loop).preview(n)


def turntable(build, W: float, H: float, seconds: float = 6.0, degrees: float = 360.0, **kw) -> str:
    """Render a turntable video, the scene turning once about its own vertical axis.

    ``build(angle)`` draws the scene spun ``angle`` degrees about its own vertical axis (pass it on
    as ``spin=angle``: the camera's tilt stays as it is), from 0 to ``degrees`` over ``seconds``, looping when it goes
    all the way round. Other options as :func:`render_video`."""
    kw.setdefault("loop", abs(degrees % 360.0) < 1e-9)
    kw.setdefault("name", "turntable")
    return render_video(lambda t: build(degrees * t), W, H, seconds, **kw)
