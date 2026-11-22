"""A document's keyframe animation rendered natively: frames to a folder, or straight to a video.

The keys and expressions of an animated document (:mod:`splinx.anim.keys`) need no script to play back: the engine
evaluates each frame, renders it on several threads and writes it out. Nothing is redrawn from Python, so a long
animation renders as fast as its frames do:

    from splinx import draw as sx
    from splinx.anim import frames, keys

    with sx.doc("orbit", 320, 180):
        dot = sx.circle(160, 90, 8, fill="#3B5BDB")
        keys.expression(dot, "x", "100 * cos(tau * t / 4)")
        keys.expression(dot, "y", "50 * sin(tau * t / 4)")
        keys.settings(duration=4, loop=True)
        frames.export("orbit.mp4")                  # 120 frames at 2×, piped to ffmpeg

:func:`lottie` writes the same animation as Lottie JSON for web pages and apps. The engine commands are
``anim.renderFrames``, ``anim.export`` and ``anim.exportLottie``. A scene drawn by ``sx.Anim`` (a script of time)
exports with :meth:`Anim.mp4` instead.
"""
from __future__ import annotations

__all__ = ["render_frames", "export", "lottie", "soundtrack", "onion", "queue_add", "queue", "queue_remove", "queue_run", "queue_cancel",
           "render_presets", "save_render_preset"]


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _opts(**kw) -> dict:
    return {k: v for k, v in kw.items() if v is not None}


def render_frames(dir: str, format: str = "png", start: float | None = None, end: float | None = None,
                  fps: float | None = None, scale: float | None = None, artboard: int | None = None,
                  transparent: bool | None = None, threads: int | None = None, motion_blur: float | None = None,
                  blur_samples: int | None = None) -> dict:
    """Render the document's animation, one file per frame ``f-00001.png`` … in ``dir`` (``anim.renderFrames``).

    ``format`` is ``"png"`` or ``"ppm"`` (raw pixels, the fastest to write); ``start`` and ``end`` limit it to a
    stretch in seconds; ``fps`` and ``scale`` (pixels per point, 1) default to the animation's and the page's;
    ``transparent`` leaves out the white page (png only); ``threads`` caps the threads it renders on, each then on one
    core (without it, ``RAYON_NUM_THREADS`` caps them, else about half the cores render). A looping
    animation stops one frame before its end, which is the first frame again. A frame in which nothing changed is a
    copy of the one before, not drawn again. Returns ``{frames, drawn, dir, width, height, seconds, fps}``, where
    ``drawn`` counts the frames actually drawn and ``fps`` how many frames were written per second.

    ``motion_blur`` opens a shutter for that share of the time between frames (0.5 is a film camera's 180°): each
    frame averages one moment per pixel its fastest object travels while the shutter is open, at most
    ``blur_samples`` (16), and a frame in which nothing moves is drawn once. The result then also has ``renders``
    and ``blurSamples`` (the moments of each frame)."""
    return _session().ex("anim.renderFrames", **_opts(dir=dir, format=format, **{"from": start}, to=end, fps=fps,
                                                       scale=scale, artboard=artboard, transparent=transparent,
                                                       threads=threads, motionBlur=motion_blur,
                                                       blurSamples=blur_samples))


def export(path: str, start: float | None = None, end: float | None = None, fps: float | None = None,
           scale: float | None = None, crf: float | None = None, artboard: int | None = None,
           transparent: bool | None = None, motion_blur: float | None = None, blur_samples: int | None = None,
           audio: bool | str | None = None, threads: int | None = None) -> dict:
    """Render the document's animation into a video at ``path`` (``.mp4``, ``.webm``, ``.gif`` or ``.mov``) with
    ffmpeg (``anim.export``); the frames go to the encoder through a pipe, never through image files.

    ``scale`` is pixels per point (2: sharp on high-density screens); ``crf`` the encoder's quality, lower is better
    (18 for mp4, 30 for webm); ``transparent`` keeps the background clear (webm and mov). Frames in which nothing
    changed are sent again without being drawn. ``motion_blur``, ``blur_samples`` and ``threads`` as for
    :func:`render_frames` (capped threads also cap the encoder's).

    The video carries the document's sound, mixed as :func:`soundtrack` writes it: recorded narration, effects and
    music (in the app: its whole narration mix, the app's voices included). ``audio=False`` leaves the sound out; a file's path puts that sound
    under the video instead, its 0 s at the animation's 0 s. The sound is padded with silence or cut to the video's
    length; a GIF has none. Returns ``{path, frames, drawn, width, height, seconds, fps, audio}``, ``audio`` being
    ``{source, seconds}`` or None."""
    return _session().ex("anim.export", **_opts(path=path, **{"from": start}, to=end, fps=fps, scale=scale, crf=crf,
                                                 artboard=artboard, transparent=transparent, motionBlur=motion_blur,
                                                 blurSamples=blur_samples, audio=audio, threads=threads))


def soundtrack(path: str, start: float | None = None, end: float | None = None) -> dict:
    """Write the document's sound as one mix to ``path`` (a 48 kHz 32-bit float stereo WAV, ``anim.soundtrack``),
    mixed as the app mixes it: the narration's recorded lines (active takes, cleaned up, at their tempo, brought to
    the speech loudness), the sound effects, and the sounds on the Music track (looped as the bed, ducked under the
    voice); each at its place with its level, fades and envelope, the tracks' levels, the narration's loudness target
    and true-peak ceiling. It is the sound :func:`export` puts under the video. Lines without a recording are spoken
    by the app's voices only (counted in ``unvoiced``). Returns ``{path, seconds, lines, unvoiced, effects, music,
    loudness, peak}`` (LUFS, dBFS)."""
    return _session().ex("anim.soundtrack", **_opts(path=path, **{"from": start}, to=end))


def lottie(path: str, start: float | None = None, end: float | None = None, fps: float | None = None,
           artboard: int | None = None) -> dict:
    """Write the document's animation as Lottie JSON at ``path`` (``anim.exportLottie``), for lottie-web, the
    LottieFiles players and the iOS and Android Lottie libraries: motion, opacity, colours, stroke widths, Trim Path
    and step and radial repeats as Lottie keys (expressions, parents and followed paths baked, checked frame by
    frame), clips as precompositions, type as outlines, the document camera as null layers, echo trails as delayed
    copies, particles frame by frame (left out with a warning when too many); whatever else changes shape is written
    frame by frame. Returns ``{path, bytes, layers, keyed, frameByFrame, precomps, echoes, particles, warnings,
    frames}``."""
    return _session().ex("anim.exportLottie", **_opts(path=path, **{"from": start}, to=end, fps=fps, artboard=artboard))


def onion(path: str, t: float = 0.0, before: int | None = None, after: int | None = None, step: int | None = None,
          tint: bool | None = None, fade: bool | None = None, scale: float | None = None,
          artboard: int | None = None) -> dict:
    """Onion skin as a picture (``anim.onion``): the frame at ``t`` written to ``path`` (.png) with ghosts of every
    moving object ``step`` frames apart (3), ``before`` of them before ``t`` and ``after`` after it (2 each), under
    it; tinted blue before and green after (``tint``), fainter with distance (``fade``). One still shows how far
    things move from frame to frame, so spacing and arcs can be checked without playing. Returns
    ``{path, width, height, ghosts}``."""
    return _session().ex("anim.onion", **_opts(path=path, t=t, before=before, after=after, step=step, tint=tint,
                                               fade=fade, scale=scale, artboard=artboard))


def queue_add(preset: str, path: str, start: float | None = None, end: float | None = None,
              artboard: int | None = None) -> dict:
    """Queue one output of the animation (``anim.queue.add``) from a render preset (:func:`render_presets`):
    ``"1080p"``, ``"4k"``, ``"vertical"`` (1080 × 1920), ``"square"``, ``"gif"``, ``"lottie"``, ``"pngAlpha"`` (a
    PNG sequence, ``path`` a folder), ``"webmAlpha"`` or a saved one. A preset with a box (all but ``"gif"`` and
    ``"lottie"``) renders exactly that size, the artboard fitted inside and the rest white (or transparent); the file
    extension follows the preset when ``path`` has none. Returns ``{id, preset, path, settings}``."""
    return _session().ex("anim.queue.add", **_opts(preset=preset, path=path, **{"from": start}, to=end, artboard=artboard))


def queue() -> dict:
    """The render queue (``anim.queue.list``): ``{items: [{id, preset, path, status, frame?, frames?, result?,
    error?}], running?}``; ``running`` while it renders in the background, the line rendering with its frame count."""
    return _session().ex("anim.queue.list")


def queue_remove(id: int | None = None, all: bool = False, done: bool = False) -> dict:
    """Take outputs off the render queue (``anim.queue.remove``): one by ``id``, ``all=True`` or the finished ones
    (``done=True``). Returns ``{removed, items}``."""
    return _session().ex("anim.queue.remove", **_opts(id=id, all=all or None, done=done or None))


def queue_run(background: bool = False) -> dict:
    """Render every waiting output of the queue in order (``anim.queue.run``); a failure is recorded and the rest
    still render. Returns ``{rendered, failed, seconds, items}``. With ``background=True`` the queue renders on a
    thread of its own and this returns at once (``{running, items}``): follow it with :func:`queue`, stop it with
    :func:`queue_cancel`."""
    return _session().ex("anim.queue.run", **({"background": True} if background else {}))


def queue_cancel() -> dict:
    """Stop the queue rendering in the background (``anim.queue.cancel``): the output being rendered is cancelled,
    the rest stay waiting. Returns ``{cancelled, items}``."""
    return _session().ex("anim.queue.cancel")


def render_presets() -> list:
    """The built-in and saved render presets (``anim.queue.presets``): ``[{name, about, format, width, height, fps,
    transparent, audio, builtin}]``."""
    return _session().ex("anim.queue.presets")["presets"]


def save_render_preset(name: str, format: str, width: int | None = None, height: int | None = None,
                       fps: float | None = None, transparent: bool | None = None, audio: bool | None = None,
                       crf: float | None = None, about: str | None = None) -> dict:
    """Save export settings as a render preset in the support folder (``anim.queue.savePreset``): ``format`` is
    ``"mp4"``, ``"webm"``, ``"mov"``, ``"gif"``, ``"lottie"`` or ``"png"``; ``width``/``height`` the box the artboard
    is fitted into (pixels). Returns ``{name, path}``."""
    return _session().ex("anim.queue.savePreset", **_opts(name=name, format=format, width=width, height=height, fps=fps,
                                                          transparent=transparent, audio=audio, crf=crf, about=about))
