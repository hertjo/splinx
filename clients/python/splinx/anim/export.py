"""Animations as a function of time, exported in several formats from one scene.

An :class:`Anim` wraps a scene, either a function that draws one moment or a timeline built with ``sx.play`` and
``sx.wait``, and renders it as PDF frames, videos, animated images, a web player or slides. The app's Script panel
and its Export button use the same class, so a script exports the same way from the app, the command line and the
MCP tools.

    a = sx.Anim("wave", 300, 160, scene=lambda t: sx.poly(curve(t), stroke="#0500b5", fill=None), duration=4, fps=30)
    a.frames()        # wave-1.pdf … wave-120.pdf (slides)
    a.mp4()           # wave.mp4, rendered by the engine (scale=2 by default)
    a.web()           # wave.html (+ wave.json): a canvas player, smooth at the display's frame rate
    a.preview()       # in the app's Script panel: every frame kept for its timeline (scrub, play, loop)
    a.stills(times=[0.5, 2, 3.5])   # a contact sheet of those moments, to check the animation at a glance

In export mode, when ``$SPLINX_EXPORT`` holds a JSON spec (the app's Export… button and the ``timeline_export`` MCP
tool run the Script panel's script that way), :meth:`Anim.preview` renders the export instead — ``{"format":
"mp4"|"gif"|"webp"|"frames"|"mov"|"webm", "width" or "scale", "fps", "bg": "document"|"transparent"|"#rrggbb",
"path", "name", "workers", "keep_background"}`` — and the script's own
``mp4()``/``gif()``/``webp()``/``frames()``/``web()`` calls write nothing, so exporting never means editing the
script. Progress goes to stdout as ``@@splinx-export {json}`` lines.

For transparent video, ``mov`` is ProRes 4444 with an alpha channel (yuva444p10le, for video editors), ``webm`` is
VP9 with alpha (yuva420p, for browsers); ``frames`` (or :meth:`Anim.pngs`) are RGBA PNGs. With ``bg="transparent"``
(their default) only the art is opaque; a backdrop from ``sx.background`` is left out too (``keep_background``: keep
it), so the video lays over other footage.  The headless stills spec ``{"format": "stills", "frames": [1, 120, 240]
(or "count": 12, spread evenly), "path": folder, "sheet": "sheet.png", "cols", "scale" (default 1)}`` renders only
the chosen frames as PNGs (into ``path``) and/or one contact sheet of them (``sheet``), without the app; ``python -m
splinx render script.py …`` runs a script that way, and ``$SPLINX_HEADLESS=1`` alone means a 12-frame sheet
``<OUT>/<name>-sheet.png``. ``{"format": "profile", "frames" or "count", "scale"}`` times the frames instead
(:mod:`splinx.anim.profiler`, ``python -m splinx profile``).

``scene(t)`` draws one moment with the ordinary :mod:`splinx.draw` primitives. Its argument $t$ runs over
$[0, 1)$ for a loop (``loop=True``, the default, so the last frame leads back into the first) or $[0, 1]$ otherwise.

The web export records the drawing calls instead of rendering pixels. Each *slot* (the n-th shape of a frame) is
either static (the same in every frame: stored once), interpolable (the same path structure in every frame, only
numbers change: stored as numbers per key frame, and the player interpolates between key frames, so playback is as
smooth as the display), or stepped (stored per frame). Fills, strokes, widths, dashes and opacity are kept.
"""
from __future__ import annotations

import json
import math
import multiprocessing as mp
import os
import re
import shutil
import subprocess
import threading
import time

import numpy as np

from .. import scratch
from ..client import Pending, Session, SplinxError

__all__ = ["Anim", "MAX_PREVIEW_FRAMES", "contact_sheet", "parse_frames"]

# The app's export of the Script panel's animation (see the module docs).
EXPORT_ENV = "SPLINX_EXPORT"
# Without $SPLINX_EXPORT: render a contact sheet of the animation instead of previewing it (no app needed).
HEADLESS_ENV = "SPLINX_HEADLESS"
FORMATS = ("mp4", "gif", "webp", "frames", "mov", "webm", "stills", "profile", "slides")
# Formats that keep an alpha channel (transparent unless a background colour is asked for).
ALPHA_FORMATS = ("webp", "frames", "mov", "webm")
# Progress lines the app reads.
PROGRESS_PREFIX = "@@splinx-export "
# An export is being rendered (workers report each frame).
_EXPORTING = False


def export_spec() -> dict | None:
    """Return the export the app asks for in ``$SPLINX_EXPORT``, or None outside export mode."""
    raw = os.environ.get(EXPORT_ENV, "").strip()
    if not raw:
        if os.environ.get(HEADLESS_ENV, "").strip() not in ("", "0"):
            return {"format": "stills", "count": 12, "sheet": True}
        return None
    try:
        spec = json.loads(raw)
    except ValueError:
        raise SplinxError(f"{EXPORT_ENV} must be a JSON object, not {raw[:80]!r}") from None
    if not isinstance(spec, dict):
        raise SplinxError(f"{EXPORT_ENV} must be a JSON object, not {raw[:80]!r}")
    return spec


def _progress(**kv):
    print(PROGRESS_PREFIX + json.dumps(kv), flush=True)

# Frames the app's timeline holds at most (the Script panel's limit: three minutes at 30 fps); an older app with a
# lower limit says so, and the preview takes that many.
MAX_PREVIEW_FRAMES = 5400

def _audio_clips(audio) -> list[dict]:
    """``Anim(audio=…)`` as clips ``{"path", "start", "volume", "offset", "text"}``."""
    if audio is None:
        return []
    items = [audio] if isinstance(audio, (str, os.PathLike, dict)) else list(audio)
    clips = []
    for a in items:
        c = {"path": a} if not isinstance(a, dict) else dict(a)
        unknown = set(c) - {"path", "start", "volume", "offset", "text"}
        if unknown:
            raise ValueError(f"audio: unknown keys {sorted(unknown)} (path, start, volume, offset, text)")
        clip = {"path": transitions._audio_file(c.get("path")), "start": float(c.get("start", 0.0)),
                "volume": float(c.get("volume", 1.0)), "offset": float(c.get("offset", 0.0)), "text": c.get("text")}
        if min(clip["start"], clip["volume"], clip["offset"]) < 0:
            raise ValueError(f"audio: start, volume and offset must be ≥ 0: {c}")
        clips.append(clip)
    return clips


# a caption line's length (characters) and lines per cue, as subtitles are usually set
CAPTION_LINE = 42


# captions: the shortest time a cue shows, and the gap kept before the next (seconds), as the app's
CAPTION_MIN = 1.0
CAPTION_GAP = 0.08
# words a cue would rather start with than end on
_STARTERS = {"and", "but", "or", "so", "because", "which", "that", "who", "when", "while", "where", "if", "then", "to",
             "of", "in", "on", "at", "for", "with", "from", "by", "into", "as", "until", "than", "the", "a", "an"}


def _core(w: str) -> str:
    return "".join(c for c in w if c.isalnum()).lower()


def _break_cost(words: list, i: int) -> float:
    """The cost of a break after word ``i``: none after a full stop, little after a comma, more before a
    conjunction or preposition, a lot inside a phrase, most after a lone article or preposition."""
    w = words[i]
    if w[-1:] in ".?!":
        return 0.0
    if w[-1:] in ",;:—–":
        return 0.5
    if _core(w) in _STARTERS:
        return 6.0
    nxt = _core(words[i + 1]) if i + 1 < len(words) else ""
    return 1.5 if nxt in _STARTERS else 4.0


def _len(words: list) -> int:
    return sum(len(w) for w in words) + max(0, len(words) - 1)


def _two_lines(words: list, width: int = CAPTION_LINE):
    """``words`` as one or two balanced lines of at most ``width`` characters, and the shape's cost (None: they
    don't fit two lines)."""
    if not words:
        return "", 0.0
    n = _len(words)
    if n <= width and (n <= width * 3 // 4 or len(words) < 4):
        return " ".join(words), 0.0
    best = (" ".join(words), 0.3) if n <= width else None
    for k in range(1, len(words)):
        a, b = _len(words[:k]), _len(words[k:])
        if a > width or b > width:
            continue
        cost = (abs(a - b) / width + (0.2 if a > b + 6 else 0.0)) * 3.0 + _break_cost(words, k - 1) * 0.35
        if best is None or cost < best[1]:
            best = (" ".join(words[:k]) + "\n" + " ".join(words[k:]), cost)
    return best


def _cues(text: str, start: float, end: float, words: list | None = None) -> list[dict]:
    """``text`` spoken from ``start`` to ``end`` as cues of one or two lines of at most :data:`CAPTION_LINE`
    characters, cut at phrase breaks (the app's rule: a dynamic programme over the gaps between words, each cue
    costing a constant plus its break's cost plus how unevenly its lines balance).

    With ``words`` (the same words, ``[{"start", "end"}]``) a cue shows from its first word's start to its last
    word's end; without, the cues share the time by their characters. A cue shows for at least
    :data:`CAPTION_MIN` where the gap after it allows."""
    ws = text.split()
    n = len(ws)
    if not n:
        return []
    timed = words if words and len(words) == n else None
    best, frm, lines = [math.inf] * (n + 1), [0] * (n + 1), [None] * (n + 1)
    best[0] = 0.0
    for j in range(1, n + 1):
        for i in range(j - 1, -1, -1):
            if _len(ws[i:j]) > 2 * CAPTION_LINE + 1:
                break
            got = _two_lines(ws[i:j])
            if got is None:
                continue
            brk = 0.0 if j == n else _break_cost(ws, j - 1)
            brief = 1.5 if timed and timed[j - 1]["end"] - timed[i]["start"] < 0.7 else 0.0
            c = best[i] + 2.0 + brk + got[1] + brief
            if c < best[j]:
                best[j], frm[j], lines[j] = c, i, got[0]
        if not math.isfinite(best[j]):
            best[j], frm[j], lines[j] = best[j - 1] + 10.0, j - 1, ws[j - 1]
    cuts, j = [], n
    while j > 0:
        cuts.append((frm[j], j, lines[j]))
        j = frm[j]
    cuts.reverse()
    total = sum(len(t.replace("\n", "")) for _, _, t in cuts) or 1
    out, t = [], start
    for i, j, txt in cuts:
        if timed:
            a, b = float(timed[i]["start"]), float(timed[j - 1]["end"])
            cw = [{"text": ws[k], "start": float(timed[k]["start"]), "end": float(timed[k]["end"])} for k in range(i, j)]
        else:
            d = (end - start) * len(txt.replace("\n", "")) / total
            a, b, t, cw = t, t + d, t + d, []
        out.append({"start": a, "end": b, "text": txt, "words": cw})
    for k, c in enumerate(out):
        limit = out[k + 1]["start"] - CAPTION_GAP if k + 1 < len(out) else end + 1.0
        if c["end"] - c["start"] < CAPTION_MIN:
            c["end"] = min(c["start"] + CAPTION_MIN, max(limit, c["end"]))
        if c["end"] > limit:
            c["end"] = max(limit, c["start"] + 0.05)
    return out


def _captions_text(cues: list[dict], fmt: str, words: bool = False) -> str:
    """Cues as SubRip (``srt``) or WebVTT (``vtt``); with ``words``, WebVTT carries each word's start as an inline
    cue timestamp (``<00:00:01.250>``), for players that highlight or reveal words as they are spoken."""
    def stamp(sec):
        ms = max(0, round(sec * 1000))
        h, ms = divmod(ms, 3_600_000)
        m, ms = divmod(ms, 60_000)
        s_, ms = divmod(ms, 1000)
        return f"{h:02d}:{m:02d}:{s_:02d}{',' if fmt == 'srt' else '.'}{ms:03d}"
    def body(c):
        ws = c.get("words") or []
        if not (words and fmt == "vtt" and len(ws) == len(c["text"].split())):
            return c["text"]
        k, lines = 0, []
        for line in c["text"].split("\n"):
            parts = []
            for w in line.split():
                parts.append((f"<{stamp(ws[k]['start'])}>" if k else "") + w)
                k += 1
            lines.append(" ".join(parts))
        return "\n".join(lines)
    blocks = [f"{i}\n{stamp(c['start'])} --> {stamp(c['end'])}\n{body(c)}\n" if fmt == "srt"
              else f"{stamp(c['start'])} --> {stamp(c['end'])}\n{body(c)}\n" for i, c in enumerate(cues, 1)]
    return ("WEBVTT\n\n" if fmt == "vtt" else "") + "\n".join(blocks)


def _caption_style(captions):
    """``Anim(captions=…)`` as the burned-in style, or None (not drawn on the frames)."""
    if not captions:
        return None
    style = {"size": None, "color": "#FFFFFF", "plate": "#000000", "margin": None}
    if isinstance(captions, dict):
        unknown = set(captions) - set(style)
        if unknown:
            raise ValueError(f"captions: unknown keys {sorted(unknown)} (size, color, plate, margin)")
        style.update(captions)
    if style["plate"] is True:   # the default plate
        style["plate"] = "#000000"
    elif style["plate"] is False:
        style["plate"] = None    # captions without a plate
    return style


def _draw_caption(text: str, W: float, H: float, style: dict):
    """A caption burned into the frame: centred near the bottom on a translucent plate."""
    from .. import plaintext
    size = style["size"] or max(10.0, 0.042 * H)
    margin = style["margin"] if style["margin"] is not None else 0.06 * H
    lines = text.split("\n")
    lead = 1.25 * size
    pad = 0.35 * size
    w = max(plaintext.textw(line, size) for line in lines) + 2 * pad
    h = lead * (len(lines) - 1) + 1.2 * size + 2 * pad * 0.8
    x, y = (W - w) / 2, H - margin - h
    if style["plate"]:
        draw.rect(x, y, w, h, radius=0.25 * size, fill=style["plate"], stroke=None, opacity=55)
    for i, line in enumerate(lines):  # each line centred
        plaintext.text(line, W / 2, y + pad * 0.8 + 0.95 * size + i * lead, size, style["color"], anchor="center")


# caption languages as MP4 and WebM tag them (ISO 639-2)
_LANGUAGES = {"en": "eng", "de": "deu", "fr": "fra", "es": "spa", "it": "ita", "pt": "por", "nl": "nld", "ja": "jpn",
              "zh": "zho", "ko": "kor", "ru": "rus", "pl": "pol", "sv": "swe", "da": "dan", "fi": "fin", "nb": "nob",
              "tr": "tur", "ar": "ara", "hi": "hin"}

# roll-up: lines in view, and the seconds the newest takes to slide up (as the app's canvas preview)
ROLL_LINES = 2
ROLL_SLIDE = 0.18


# the shortest music clip looped as a bed (seconds), as the app's tracks
BED_MIN = 8.0


def _bed(clips: list[dict], music: dict, seconds: float, anim_end: float) -> list[dict]:
    """The music bed through the holds, as the app plays it: the last music clip (at least :data:`BED_MIN` long,
    lasting to within a second of the animation's end) looped with an equal-power crossfade while the video
    (``seconds``, holds included; ``anim_end``: the animation's end without them) runs past it; a bed still playing at the end fades out over ``fadeOut`` and stops."""
    out = [dict(c) for c in clips]
    beds = [c for c in out if c.get("kind") == "music"]
    if beds and music.get("loop"):
        c = max(beds, key=lambda b: b["end"])
        length = c["end"] - c["start"]
        cf = max(0.0, min(music.get("crossfade", 2.0), length / 3))
        if c["end"] < seconds - 0.05 and length >= BED_MIN and length - cf > 0.5 and c["end"] >= anim_end - 1.0:
            c["fade_out"] = cf
            start, n = c["end"] - cf, 0
            while start < seconds and n < 200:
                out.append({**c, "start": start, "end": start + length, "fade_in": cf, "fade_out": cf})
                start += length - cf
                n += 1
            out[-1]["fade_out"] = 0.0
    for c in out:
        if c.get("kind") == "music" and c["end"] > seconds + 1e-6 and c["start"] < seconds:
            c["end"], c["cut"] = seconds, True
            c["fade_out"] = max(0.0, min(music.get("fadeOut", 3.0), seconds - c["start"]))
    return sorted((c for c in out if c["start"] < seconds), key=lambda c: c["start"])


# ffmpeg's threads per run ($SPLINX_FFMPEG_THREADS): exports run beside the engine's own render workers, and an
# encoder left to itself takes every core
def _ffmpeg_threads() -> int:
    try:
        n = int(os.environ.get("SPLINX_FFMPEG_THREADS", ""))
    except ValueError:
        n = 0
    return n if n > 0 else max(1, min(4, (os.cpu_count() or 2) // 2))


FFMPEG_THREADS = _ffmpeg_threads()


def _atempo(k: float) -> str:
    """ffmpeg's filter for a tempo of ``k`` (each atempo stage takes 0.5 to 2)."""
    parts = []
    while k > 2.0:
        parts.append("atempo=2")
        k /= 2.0
    while k < 0.5:
        parts.append("atempo=0.5")
        k /= 0.5
    parts.append(f"atempo={k:.6f}")
    return ",".join(parts)


def _cue_lines(c: dict) -> list[list[tuple[str, float]]]:
    """A cue's lines as ``[(word, start)]``: the cue's word timing, else its time shared by the words' characters."""
    words = c.get("words") or []
    n = len(c["text"].split())
    total = sum(len(w) + 1 for w in c["text"].split()) or 1
    out, k, acc = [], 0, 0
    for line in c["text"].split("\n"):
        row = []
        for w in line.split():
            if len(words) == n:
                a = float(words[k]["start"])
            else:
                a = c["start"] + (c["end"] - c["start"]) * acc / total
                acc += len(w) + 1
            row.append((w, a))
            k += 1
        out.append(row)
    return out


def _caption_shown(cues: list[dict], sec: float, style: dict):
    """What the app's caption style shows at ``sec``: lines of ``(word, colour or None)`` (None: its room kept, not
    drawn) and how far the block has slid (roll-up). Pop-on shows the cue whole (with ``highlight == "word"``: the
    word being spoken in the highlight colour, those to come dimmed); paint-on its words as they are spoken; roll-up
    the last lines begun, words appearing as spoken."""
    text, hi, dim = style["color"], style["highlightColor"], style["dimColor"]
    mode = style.get("mode", "popOn")
    if mode in ("popOn", "paintOn"):
        cue = next((c for c in cues if c["start"] <= sec < c["end"]), None)
        if cue is None:
            return [], 0.0
        lines = _cue_lines(cue)
        flat = [a for row in lines for _, a in row]
        cur = max((i for i, a in enumerate(flat) if a <= sec), default=None)
        out, k = [], 0
        for row in lines:
            r = []
            for w, a in row:
                if mode == "paintOn":
                    col = text if a <= sec else None
                elif style.get("highlight") == "word":
                    col = hi if k == cur else (text if cur is not None and k < cur else dim)
                else:
                    col = text
                r.append((w, col))
                k += 1
            out.append(r)
        return out, 0.0
    begun, last_end = [], float("-inf")
    for c in (c for c in cues if c["start"] <= sec):
        if c["start"] > last_end + 1.0:
            begun = []
        last_end = max(last_end, c["end"])
        begun += [(row[0][1], row) for row in _cue_lines(c) if row and row[0][1] <= sec]
    if not begun or sec > last_end + 1.0:
        return [], 0.0
    slide = min(1.0, max(0.0, (sec - begun[-1][0]) / ROLL_SLIDE))
    lines = [[(w, text if a <= sec else None) for w, a in row] for _, row in begun[-ROLL_LINES:]]
    return lines, (1.0 - slide if len(begun) > 1 else 0.0)


def _draw_styled_caption(cues: list[dict], sec: float, W: float, H: float, style: dict):
    """The captions at ``sec`` burned in with the app's caption style (``narration.caption.style``): its display
    mode, placement (lower third: left-aligned; subtitle: centred), word highlight, font, size (share of the
    height), plate and position (share of the height, the block's middle)."""
    from .. import plaintext
    lines, slide = _caption_shown(cues, sec, style)
    if not lines:
        return
    size = max(6.0, float(style.get("size", 0.042)) * H)
    font = style.get("font") or None
    lead = 1.25 * size
    space = plaintext.textw(" ", size, font=font) if font else plaintext.textw(" ", size)
    tw = (lambda w: plaintext.textw(w, size, font=font)) if font else (lambda w: plaintext.textw(w, size))
    widths = [[tw(w) for w, _ in row] for row in lines]
    row_w = [sum(ws) + space * max(0, len(ws) - 1) for ws in widths]
    block_w, block_h = max(row_w), lead * (len(lines) - 1) + 1.15 * size
    pad_x, pad_y = 0.55 * size, 0.32 * size
    cy = float(style.get("position", 0.86)) * H
    top = min(max(cy - block_h / 2, pad_y), max(H - block_h - pad_y, 0))
    lower = style.get("placement") == "lowerThird"
    left = 0.06 * W if lower else (W - block_w) / 2
    if style.get("plate", True):
        draw.rect(left - pad_x, top - pad_y, block_w + 2 * pad_x, block_h + 2 * pad_y, radius=0.3 * size,
                  fill=style.get("plateColor", "#0e1230"), stroke=None, opacity=78)
    for i, row in enumerate(lines):
        y = top + i * lead + slide * lead + 0.92 * size
        x = left if lower else (W - row_w[i]) / 2
        for (w, col), ww in zip(row, widths[i]):
            if col is not None:
                if font:
                    plaintext.text(w, x, y, size, col, font=font)
                else:
                    plaintext.text(w, x, y, size, col)
            x += ww + space


def _dim(hex_color: str, k: float = 0.55) -> str:
    """``hex_color`` towards black (the words of a word-highlighted cue still to come)."""
    h = hex_color.lstrip("#")
    try:
        r, g, b = (int(h[i:i + 2], 16) for i in (0, 2, 4))
    except ValueError:
        return hex_color
    return "#%02x%02x%02x" % (round(r * k), round(g * k), round(b * k))


_NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")


def _ellipse_d(x, y, w, h):
    rx, ry = w / 2, h / 2
    cx, cy = x + rx, y + ry
    kx, ky = 0.5523 * rx, 0.5523 * ry
    return (f"M{cx + rx:.2f},{cy:.2f} C{cx + rx:.2f},{cy + ky:.2f} {cx + kx:.2f},{cy + ry:.2f} {cx:.2f},{cy + ry:.2f} "
            f"C{cx - kx:.2f},{cy + ry:.2f} {cx - rx:.2f},{cy + ky:.2f} {cx - rx:.2f},{cy:.2f} "
            f"C{cx - rx:.2f},{cy - ky:.2f} {cx - kx:.2f},{cy - ry:.2f} {cx:.2f},{cy - ry:.2f} "
            f"C{cx + kx:.2f},{cy - ry:.2f} {cx + rx:.2f},{cy - ky:.2f} {cx + rx:.2f},{cy:.2f} Z")


def _rect_d(x, y, w, h, r=0):
    r = max(0.0, min(r or 0, w / 2, h / 2))
    if r <= 0:
        return f"M{x:.2f},{y:.2f} L{x + w:.2f},{y:.2f} L{x + w:.2f},{y + h:.2f} L{x:.2f},{y + h:.2f} Z"
    k = 0.5523 * r
    return (f"M{x + r:.2f},{y:.2f} L{x + w - r:.2f},{y:.2f} C{x + w - r + k:.2f},{y:.2f} {x + w:.2f},{y + r - k:.2f} {x + w:.2f},{y + r:.2f} "
            f"L{x + w:.2f},{y + h - r:.2f} C{x + w:.2f},{y + h - r + k:.2f} {x + w - r + k:.2f},{y + h:.2f} {x + w - r:.2f},{y + h:.2f} "
            f"L{x + r:.2f},{y + h:.2f} C{x + r - k:.2f},{y + h:.2f} {x:.2f},{y + h - r + k:.2f} {x:.2f},{y + h - r:.2f} "
            f"L{x:.2f},{y + r:.2f} C{x:.2f},{y + r - k:.2f} {x + r - k:.2f},{y:.2f} {x + r:.2f},{y:.2f} Z")


class _Recorder:
    """Stands in for a Session while a scene runs: keeps each shape as a path and its look, and each raster image
    (``sx.image``) by reference into :attr:`images` (each distinct image once, as a PNG)."""

    kind = "recorder"

    def __init__(self):
        self.ops: list[dict] = []
        self._queue: list = []
        self.prelude = None
        self.requests = 0
        self.images: list[bytes] = []  # PNG bytes, by index
        self.smooth: list[bool] = []
        self._image_keys: dict = {}

    def _done(self):
        h = Pending(self, "engine.execute", {}, "?")
        h.done = True
        h._result = {"id": len(self.ops)}
        return h

    def _image(self, key, png: bytes, smooth: bool) -> int:
        i = self._image_keys.get(key)
        if i is None:
            i = self._image_keys[key] = len(self.images)
            self.images.append(png)
            self.smooth.append(smooth)
        return i

    def place_array(self, arr, x, y, w, h, smooth=False, opacity=None, digest=None, name=None):
        """``sx.image`` while recording: the array at its own size (the player scales it, crisp or smooth)."""
        import hashlib
        hb = hashlib.blake2b(f"{arr.shape}{arr.dtype.str}".encode(), digest_size=16)
        hb.update(memoryview(arr).cast("B"))
        key = hb.digest()
        png = None if key in self._image_keys else _png_bytes(arr)
        i = self._image(key, png, bool(smooth))
        op = {"img": i, "r": [round(float(v), 2) for v in (x, y, w, h)]}
        if opacity is not None and opacity < 100:
            op["op"] = round(float(opacity), 2)
        self.ops.append(op)
        return self._done()

    def queue(self, command, **p):
        ap = p.get("appearance") or {}
        if command == "path.create":
            d = p.get("d")
        elif command == "shape.ellipse":
            d = _ellipse_d(p["x"], p["y"], p["width"], p["height"])
        elif command == "shape.rectangle":
            d = _rect_d(p["x"], p["y"], p["width"], p["height"], p.get("radius", 0))
        elif command in ("transparency.set", "artboard.finish"):   # the web player draws no finish pass
            d = None
        elif command == "file.place" and p.get("dataBase64") and p.get("rect"):
            import base64
            import hashlib
            png = base64.b64decode(p["dataBase64"])
            i = self._image(hashlib.blake2b(png, digest_size=16).digest(), png, True)
            self.ops.append({"img": i, "r": [round(float(v), 2) for v in p["rect"]]})
            return self._done()
        else:
            raise NotImplementedError(f"Anim.web() can't record `{command}` (such commands need frames()/mp4())")
        if d:
            self.ops.append({"d": d, "fill": ap.get("fill"), "stroke": ap.get("stroke"), "w": ap.get("width", 1.0) if ap.get("stroke") else 0,
                             "dash": ap.get("dash"), "cap": ap.get("cap", "butt"), "op": ap.get("opacity", 100)})
        return self._done()

    def ex(self, command, **p):
        raise NotImplementedError(f"Anim.web() can't record `{command}` (it needs frames()/mp4())")

    def call(self, method, params=None):
        raise NotImplementedError(f"Anim.web() can't record `{method}`")

    def flush(self):
        pass

    def _run_prelude(self):
        pass


def _quick_segments(segments, duration: float, quick: dict, full: int, n: int) -> list:
    """The timeline's spans for a quick preview: each labelled as quick (the whole animation one span when the
    scene has none), so the timeline shows it isn't the real recording."""
    tag = f"quick preview: {n}/{full} frames, rasters {quick['scale']:g}x"
    if not segments:
        return [{"label": tag, "start": 0.0, "end": duration}]
    return [{**sg, "label": ("quick · " + str(sg.get("label") or ""))[:80]} for sg in segments]


def _png_bytes(arr) -> bytes:
    """An RGB(A) uint8 array as PNG bytes, at its own size."""
    import io

    from PIL import Image
    a = np.asarray(arr)
    if a.dtype != np.uint8:
        a = np.clip(a, 0, 255).astype(np.uint8)
    buf = io.BytesIO()
    Image.fromarray(a).save(buf, format="PNG", compress_level=6)
    return buf.getvalue()


def _fit_images(images: list, cap: float) -> tuple[list, int]:
    """The PNGs halved in size, largest first, until they add up to at most ``cap`` bytes (or are all tiny);
    returns them and how many were shrunk."""
    import io

    from PIL import Image
    images = list(images)
    shrunk = set()
    while sum(len(b) for b in images) > cap:
        order = sorted(range(len(images)), key=lambda i: -len(images[i]))
        changed = False
        for i in order:
            im = Image.open(io.BytesIO(images[i]))
            if max(im.size) <= 24:
                continue
            im = im.resize((max(1, im.width // 2), max(1, im.height // 2)), Image.LANCZOS)
            buf = io.BytesIO()
            im.save(buf, format="PNG", compress_level=9)
            images[i] = buf.getvalue()
            shrunk.add(i)
            changed = True
            if sum(len(b) for b in images) <= cap:
                break
        if not changed:
            break
    return images, len(shrunk)


def _slide_marks(slides) -> list | None:
    """``Anim(slides=…)`` as (seconds, label, loop) marks, in time order (None: not given)."""
    if slides is None:
        return None
    marks = []
    for s in slides:
        if isinstance(s, dict):
            at, label, loop = s.get("at", s.get("start")), s.get("label"), bool(s.get("loop", False))
        else:
            at, label, loop = s, None, False
        if isinstance(at, bool) or not isinstance(at, (int, float)) or not math.isfinite(at) or at < 0:
            raise ValueError(f"a slide starts at a number of seconds ≥ 0, not {at!r}")
        marks.append((float(at), label, loop))
    return sorted(marks, key=lambda m: m[0])


def _split(d: str):
    """Path data → (template with {} for numbers, numbers)."""
    nums = [float(x) for x in _NUM.findall(d)]
    return _NUM.sub("{}", d), nums


class Anim:
    """An animation of a scene, which draws one moment for each time, ready to preview and export.

    ``scene`` is a function ``scene(t)``, or a :class:`~splinx.transitions.Sequence` (default: the
    sequence ``sx.play`` / ``sx.wait`` build); then ``duration`` defaults to the sequence's and ``loop`` to False.
    Otherwise ``duration`` defaults to 4 s and ``loop`` to True.

    ``slides`` says where slides begin, for a scene that isn't a sequence (a sequence marks them with ``sx.slide``),
    as seconds, or ``{"at": seconds, "label", "loop"}`` each.

    ``audio`` is a soundtrack under the whole animation (a file's path, or ``{"path", "start", "volume", "offset"}``
    each of several), mixed with the sequence's ``sx.sound`` and ``sx.voiceover`` clips into the audio track of
    MP4, MOV and WebM exports (see :attr:`sounds`).

    ``captions`` draws the voiceovers' text (see :attr:`captions`) on the frames, at the bottom, while each is
    spoken (``True``; or a dict of ``size``, ``color``, ``plate``, ``margin``). Without it, MP4, MOV and WebM exports
    carry the captions as a subtitle track a player can turn on instead; burned in, they get no track, which would
    show them twice. Either way :meth:`srt` / :meth:`vtt` write them.

    ``motion_blur`` is the shutter, as a share of the time between frames (0.5 is a film camera's 180° shutter).
    Exported frames (video, GIF, PNG frames) average ``blur_samples`` moments over it, so fast moves smear as on
    film. The app's timeline shows the frames sharp (it keeps one moment per frame)."""

    def __new__(cls, *args, persistent: bool = False, **kw):
        """``persistent=True`` gives a :class:`splinx.anim.persist.Scene` instead: the scene built once as a
        document of keyframes, its plays written as keys (see :mod:`splinx.anim.persist`)."""
        if persistent:
            from .persist import Scene
            return Scene(*args, **{k: v for k, v in kw.items() if k in ("fps", "out")})
        return super().__new__(cls)

    def __init__(self, name: str, W: float, H: float, scene=None, duration: float | None = None, fps: int = 30,
                 out: str | None = None, loop: bool | None = None, slides: list | None = None, audio=None,
                 captions=False, motion_blur: float = 0.0, blur_samples: int = 8):
        if scene is None:
            scene = transitions.sequence()
        seq = isinstance(scene, transitions.Sequence)
        self.name, self.W, self.H, self.scene = name, W, H, scene
        self._duration, self.fps, self.out = duration, fps, out
        self.loop = (not seq) if loop is None else loop
        self._marks = _slide_marks(slides)
        self._audio = _audio_clips(audio)
        self._narration: list[dict] = []  # lines from the app's Narration panel (see narrate)
        self._tracks: dict = {}  # the app's track levels: {"narration"|"sound"|"music": {"db", "mute"}}
        self._burn = _caption_style(captions)
        self._cues: list[dict] | None = None  # the app's captions as its timeline shows them (see narrate)
        self._styled: dict | None = None  # the app's caption style, when they are burned in that way
        self._music: dict | None = None  # the app's music bed: {"loop", "crossfade", "fadeOut"}
        self._held = 0.0  # seconds of the app's holds (the animation's own end is that much before the video's)
        self._mixdown: str | None = None  # the app's own mix of everything heard (see narrate)
        self._chapters: list[dict] | None = None  # the app's chapters (see narrate); none: the slides'
        self._language = "eng"  # the captions' language (ISO 639-2, as MP4 and WebM tag it)
        self._previewed = False
        self._label_plan = None      # where its labels sit over the whole timeline (see splinx.anim.labels)
        self._labels_planned = False
        if not (0.0 <= float(motion_blur) <= 1.0):
            raise ValueError(f"motion_blur: the shutter as a share of a frame's time, 0 to 1 (not {motion_blur})")
        self.motion_blur, self.blur_samples = float(motion_blur), max(2, min(int(blur_samples), 64))

    @property
    def duration(self) -> float:
        if self._duration is not None:
            return self._duration
        return self.scene.duration if isinstance(self.scene, transitions.Sequence) else 4.0

    @duration.setter
    def duration(self, value):
        self._duration = value

    @property
    def sounds(self) -> list[dict]:
        """Every sound the exports mix: the ``audio`` soundtrack, the sequence's sound and voiceover clips, and the
        lines of the app's Narration panel (see :meth:`narrate`).

        Each is ``{"path", "start", "end", "volume", "offset", "text", "kind", "tempo"}`` (seconds); ``kind`` is
        ``"voice"``, ``"sound"`` or ``"music"`` (the soundtrack), ``tempo`` how many times as fast the clip plays."""
        own = self.scene.sounds if isinstance(self.scene, transitions.Sequence) else []
        clips = [{"kind": "music", **c, "end": c["start"] + max(0.0, transitions.audio_duration(c["path"]) - c["offset"])}
                 for c in self._audio]
        lines = [{**c, "end": c["start"] + max(0.0, transitions.audio_duration(c["path"]) - c["offset"]) / c["tempo"]}
                 for c in self._narration]
        return sorted([{"tempo": 1.0, **c} for c in clips + own + lines], key=lambda c: c["start"])

    def narrate(self, narration: dict) -> "Anim":
        """Add the narration of the app's Narration panel: ``{"clips": [{"path", "start", "text", "volume", "tempo"}],
        "holds": [{"segment", "occurrence", "seconds"}], "tracks": {"narration"|"sound"|"music": {"db", "mute"}}}``.

        The clips are its lines' sounds at their places (output seconds), ``tempo`` a line sped up to fit its segment
        (pitch kept); the holds hold segments' last frames longer so the animation waits for the narration (see
        :meth:`~splinx.transitions.Sequence.set_holds`); the tracks' levels and mutes apply to every sound of their
        kind. ``music``: ``{"loop", "crossfade", "fadeOut"}`` loops the bed through the holds with an equal-power
        crossfade (or not) and fades it out at the end. ``captions``: ``{"cues": [{"start", "end", "text", "words"}],
        "style": {...}, "mode": "track"|"burn"|"none"}`` the captions as the app's timeline shows them, as a subtitle
        track, burned in with the caption style (pop-on, roll-up or paint-on; word highlight), or left out. The app's
        exports call this with the panel's narration, so a video carries it and its captions."""
        if not isinstance(narration, dict):
            raise SplinxError(f"narration must be an object, not {type(narration).__name__}")
        clips = []
        for c in narration.get("clips") or []:
            tempo = float(c.get("tempo", 1.0))
            if not (0.25 <= tempo <= 4.0):
                raise SplinxError(f"narration: tempo must be from 0.25 to 4, not {tempo}")
            clip = {"path": transitions._audio_file(c.get("path")), "start": float(c.get("start", 0.0)),
                    "volume": float(c.get("volume", 1.0)), "offset": 0.0, "text": c.get("text"), "kind": "voice",
                    "tempo": tempo}
            if clip["start"] < 0 or clip["volume"] < 0:
                raise SplinxError(f"narration: start and volume must be ≥ 0: {c}")
            clips.append(clip)
        self._narration = clips
        if narration.get("holds") and isinstance(self.scene, transitions.Sequence):
            self.scene.set_holds(narration["holds"])
            self._held = sum(max(0.0, float(h.get("seconds", 0.0))) for h in narration["holds"] if isinstance(h, dict))
        tracks = narration.get("tracks") or {}
        self._tracks = {k: tracks[k] for k in ("narration", "sound", "music") if isinstance(tracks.get(k), dict)}
        if narration.get("mixdown"):
            self._mixdown = str(narration["mixdown"])
        if isinstance(narration.get("chapters"), list):
            self._chapters = [{"start": float(c["start"]), "title": str(c.get("title") or "")}
                              for c in narration["chapters"] if isinstance(c, dict) and "start" in c]
        lang = (narration.get("captions") or {}).get("language") if isinstance(narration.get("captions"), dict) else None
        if lang:
            code = str(lang).lower()
            # ISO 639-2 for MP4 and WebM: known two-letter codes mapped, three-letter ones kept, else "und"
            self._language = _LANGUAGES.get(code, code if len(code) == 3 and code.isalpha() else "und")
        music = narration.get("music")
        if isinstance(music, dict):
            self._music = {"loop": bool(music.get("loop", True)), "crossfade": max(0.0, float(music.get("crossfade", 2.0))),
                           "fadeOut": max(0.0, float(music.get("fadeOut", 3.0)))}
        caps = narration.get("captions")
        if isinstance(caps, dict):
            cues = [{"start": float(c["start"]), "end": float(c["end"]), "text": str(c["text"]), "words": c.get("words") or []}
                    for c in caps.get("cues") or [] if isinstance(c, dict) and "start" in c and "end" in c and "text" in c]
            self._cues = cues
            how = caps.get("mode", "track")
            if how == "burn":
                st = dict(caps.get("style") or {})
                st.setdefault("color", "#f4f5fb")
                st.setdefault("highlightColor", "#7c8cff")
                st["dimColor"] = _dim(st["color"])
                self._styled = st
                self._burn = self._burn or {"size": None, "color": st["color"], "plate": None, "margin": None}
            elif how == "none":
                self._cues = []
                self._burn = None
        return self

    def _track_gain(self, kind: str) -> float:
        """The gain the app's track level gives sounds of ``kind`` (0 when the track is muted)."""
        t = self._tracks.get({"voice": "narration", "sound": "sound", "music": "music"}.get(kind, "sound")) or {}
        if t.get("mute"):
            return 0.0
        return 10 ** (float(t.get("db", 0.0)) / 20)

    def _with_audio(self, video: str, seconds: float, codec: list[str]):
        """Mix :attr:`sounds` into ``video`` (its picture copied as is) as an audio track ``seconds`` long.

        The engine mixes them (``anim.mixSounds``) as the app mixes narration: voiceovers brought to one speech loudness
        (-18 LUFS), music ducked under them, the whole at -16 LUFS under a -1 dBTP ceiling. An export from the app
        brings its own mix (``mixdown``: ducking, envelopes, cleaned takes, effects and the
        loudness target, exactly as heard): that file is the audio track."""
        if self._mixdown:
            for _ in range(600):  # the app renders it in the background: at most a minute
                if os.path.exists(self._mixdown):
                    break
                time.sleep(0.1)
            if os.path.exists(self._mixdown):
                root, ext = os.path.splitext(video)
                mixed = f"{root}.mixing{ext}"
                try:
                    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-threads", str(FFMPEG_THREADS), "-i", video,
                                    "-i", self._mixdown, "-map", "0:v", "-map", "1:a", "-c:v", "copy", *codec, "-t",
                                    f"{seconds:.6f}", mixed], check=True)
                    os.replace(mixed, video)
                finally:
                    for f in (mixed, self._mixdown):
                        if os.path.exists(f):
                            os.remove(f)
                return
        sounds = [c for c in self.sounds if self._track_gain(c.get("kind", "sound")) > 0]
        clips = [c for c in sounds if c["start"] < seconds]
        late = len(sounds) - len(clips)
        if late and not draw.QUIET:
            print(f"{late} sound(s) start after the animation's end ({seconds:g} s) and are left out", flush=True)
        if not clips:
            return
        root, ext = os.path.splitext(video)
        mixed, track = f"{root}.mixing{ext}", f"{root}.soundtrack.wav"
        clips = _bed(clips, self._music, seconds, seconds - self._held) if self._music else clips
        stretched: list[str] = []
        try:
            # the engine mixes the clips as the app mixes narration: voices at one speech loudness, the music ducked
            # under the voice, the whole at -16 LUFS under a -1 dBTP ceiling (one WAV, not a filter graph of one
            # input per clip)
            spec = []
            for c in clips:
                path, offset, k = c["path"], c["offset"], c.get("tempo", 1.0) or 1.0
                if abs(k - 1.0) > 1e-9:  # a line fitted to its segment: stretched without changing its pitch
                    path = f"{root}.tempo{len(stretched)}.wav"
                    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-threads", str(FFMPEG_THREADS), "-ss",
                                    f"{offset:.6f}", "-i", c["path"], "-af", _atempo(k), "-ar", "48000", "-ac", "2",
                                    path], check=True)
                    stretched.append(path)
                    offset = 0.0
                kind = c.get("kind", "sound")
                spec.append({"path": path, "start": c["start"], "offset": offset, "end": c.get("end", seconds),
                             "volume": c["volume"] * self._track_gain(kind),
                             "track": {"voice": "narration", "music": "music"}.get(kind, "sound"),
                             "fadeIn": c.get("fade_in") or 0.0, "fadeOut": c.get("fade_out") or 0.0})
            draw.session().ex("anim.mixSounds", path=track, seconds=seconds, clips=spec)
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-threads", str(FFMPEG_THREADS), "-i", video, "-i",
                            track, "-map", "0:v", "-map", "1:a", "-c:v", "copy", *codec, "-t", f"{seconds:.6f}", mixed],
                           check=True)
            os.replace(mixed, video)
        finally:
            for f in (mixed, track, *stretched):
                if os.path.exists(f):
                    os.remove(f)

    @property
    def captions(self) -> list[dict]:
        """The timed text of what the voiceovers say, as cues ``[{"start", "end", "text", "words"}]`` in seconds
        (``words``: ``[{"text", "start", "end"}]`` when the voice's word timing is known).

        Each line is cut at phrase breaks into cues of one or two lines of at most 42 characters, timed by the voice's
        word timing (or, without it, by their share of the line's length).
        An export from the app carries the captions as its timeline shows them (flowed from the word timing at phrase
        breaks, hand edits included): those are used as they are, each with its ``words``' timestamps."""
        if self._cues is not None:
            return [dict(c) for c in self._cues]
        from . import speech
        cues = []
        for c in self.sounds:
            if c.get("text"):
                # the voice's word timing (exact for the neural voice), in the export's seconds
                k = c.get("tempo", 1.0) or 1.0
                ws = [{"start": c["start"] + (w["start"] - c.get("offset", 0.0)) / k,
                       "end": c["start"] + (w["end"] - c.get("offset", 0.0)) / k} for w in speech.words(c["path"])]
                cues += _cues(c["text"], c["start"], c["end"], ws)
        return cues

    def srt(self, path: str | None = None) -> str:
        """Write :attr:`captions` as SubRip (``<out>/<name>.srt`` by default) and return the path."""
        return self._write_captions(path, "srt")

    def vtt(self, path: str | None = None, words: bool = False) -> str:
        """Write :attr:`captions` as WebVTT (``<out>/<name>.vtt`` by default) and return the path; ``words``: each
        word's start as an inline cue timestamp (word-level timing)."""
        return self._write_captions(path, "vtt", words)

    def _write_captions(self, path, fmt, words=False):
        path = path or os.path.join(self._folder(), f"{self.name}.{fmt}")
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(_captions_text(self.captions, fmt, words))
        return path

    def draw_frame(self, t: float, caption_t: float | None = None):
        r"""Draw the moment ``t`` of the animation, with $t \in [0, 1]$.

        This draws its scene, and the caption spoken then when ``captions`` burns them in (or the one spoken at
        ``caption_t``: a motion-blurred frame keeps its frame's caption in every moment it averages, so a caption
        never smears into the next). Planned callouts read their place at ``caption_t`` too: within one blurred
        frame a label moves with its anchor but keeps one side, so it never shows two places at once."""
        from . import labels as _labels
        _labels._TIME[0] = (t if caption_t is None else caption_t) * self.duration
        _labels._PLAN[0] = self._label_plan
        self.scene(t)
        if self._styled is not None:
            sec = (t if caption_t is None else caption_t) * self.duration
            _draw_styled_caption(self._cues or [], sec, self.W, self.H, self._styled)
        elif self._burn is not None:
            sec = (t if caption_t is None else caption_t) * self.duration
            for c in self.captions:
                if c["start"] <= sec < c["end"]:
                    _draw_caption(c["text"], self.W, self.H, self._burn)
                    break

    def _with_captions(self, video: str, seconds: float, codec: str):
        """Add :attr:`captions` to ``video`` as a subtitle track (unless they are drawn on the frames)."""
        cues = [c for c in self.captions if c["start"] < seconds]
        if not cues or self._burn is not None:
            return
        root, ext = os.path.splitext(video)
        subs, captioned = f"{root}.captions.srt", f"{root}.captioning{ext}"
        try:
            with open(subs, "w", encoding="utf-8") as f:
                f.write(_captions_text(cues, "srt"))
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", video, "-i", subs, "-map", "0", "-map", "1",
                            "-c", "copy", "-c:s", codec, "-metadata:s:s:0", f"language={self._language}",
                            "-metadata:s:s:0", "title=Captions", "-map_chapters", "0", captioned], check=True)
            os.replace(captioned, video)
        finally:
            for f in (subs, captioned):
                if os.path.exists(f):
                    os.remove(f)

    def chapters(self, seconds: float | None = None) -> list[dict]:
        """The video's chapters, ``[{"start", "end", "title"}]`` in seconds: the app's (named in its Narration
        panel, or its scenes), else the slides' when there are two or more, else none."""
        seconds = self.duration if seconds is None else seconds
        marks = self._chapters
        if marks is None:
            sl = self.slides
            marks = [{"start": s["start"], "title": s["label"]} for s in sl] if len(sl) >= 2 else []
        marks = sorted((m for m in marks if 0 <= m["start"] < seconds), key=lambda m: m["start"])
        out = []
        for i, m in enumerate(marks):
            end = marks[i + 1]["start"] if i + 1 < len(marks) else seconds
            if end - m["start"] >= 0.5:
                out.append({"start": m["start"], "end": end, "title": m["title"] or f"Chapter {i + 1}"})
        if out:
            out[0]["start"] = 0.0
        return out

    def _with_chapters(self, video: str, seconds: float):
        """Add :meth:`chapters` to ``video`` as chapter metadata (MP4, MOV and WebM players list them), and write them
        next to it as a WebVTT chapters file (``<video>.chapters.vtt``) for web players."""
        ch = self.chapters(seconds)
        if not ch:
            return
        root, ext = os.path.splitext(video)
        meta, out = f"{root}.chapters.txt", f"{root}.chaptering{ext}"
        esc = lambda t: re.sub(r"([=;#\\\n])", r"\\\1", t)  # noqa: E731
        try:
            with open(meta, "w", encoding="utf-8") as f:
                f.write(";FFMETADATA1\n")
                for c in ch:
                    f.write(f"[CHAPTER]\nTIMEBASE=1/1000\nSTART={round(c['start'] * 1000)}\nEND={round(c['end'] * 1000)}\n"
                            f"title={esc(c['title'])}\n")
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", video, "-f", "ffmetadata", "-i", meta, "-map", "0",
                            "-map_metadata", "1", "-map_chapters", "1", "-c", "copy", out], check=True)
            os.replace(out, video)
        finally:
            for f in (meta, out):
                if os.path.exists(f):
                    os.remove(f)
        with open(f"{root}.chapters.vtt", "w", encoding="utf-8") as f:
            f.write(_captions_text([{"start": c["start"], "end": c["end"], "text": c["title"]} for c in ch], "vtt"))

    def _silent_note(self, fmt: str):
        if self.sounds and not draw.QUIET:
            print(f"{fmt} has no sound: the animation's sounds go into MP4, MOV and WebM exports", flush=True)

    def _prepare(self):
        prep = getattr(self.scene, "prepare", None)
        if prep is not None:
            prep(self.W, self.H)
        self.plan_labels()

    def check_motion(self, fps: float | None = None) -> list[str]:
        """Labels that hop or blink between frames (see :mod:`splinx.anim.motion`), as the layout check's messages
        with their frames: every frame is drawn once without the engine."""
        from .motion import check_motion
        return check_motion(self, fps)

    def plan_labels(self, force: bool = False):
        """Plan where the animation's labels (:func:`splinx.anim.labels.callout`) sit over its whole timeline, once,
        before frames are drawn (exports and the preview call this): every frame then reads its labels' places from
        the plan, so a label never hops between frames and every render worker draws the same. Returns the plan
        (None without labels)."""
        if self._labels_planned and not force:
            return self._label_plan
        from . import labels as _labels
        self._labels_planned = True
        if os.environ.get("SPLINX_LABEL_PLAN", "1") == "0":
            self._label_plan = None
            return None
        self._label_plan = _labels.plan_labels(self)
        return self._label_plan

    def slides_at(self, n: int | None = None) -> list[dict]:
        """Return the slides (see :attr:`slides`) with frames counted for ``n`` frames.

        ``n`` defaults to the duration times the frame rate."""
        n = n or self.n_frames()
        dur = self.duration
        if self._marks is not None:
            return transitions._slides_from_marks(self._marks, dur, n, self.loop)
        if isinstance(self.scene, transitions.Sequence):
            return self.scene.slide_list(n, self.loop)
        return []

    @property
    def slides(self) -> list[dict]:
        """The slides of the animation, empty when none are marked.

        Each is ``{"label", "start", "end", "start_frame", "hold_frame", "loop"}``, in seconds and in frames
        counted from 1, of as many frames as the duration times the frame rate."""
        return self.slides_at()

    def _deck(self, n: int | None = None) -> list[dict]:
        """The slides, or the whole animation as one slide when none are marked."""
        n = n or self.n_frames()
        return self.slides_at(n) or transitions._slide_frames(
            [{"label": self.name, "start": 0.0, "end": round(self.duration, 6), "loop": self.loop}], n,
            self.duration, self.loop)

    def n_frames(self, fps=None) -> int:
        return max(2, int(round(self.duration * (fps or self.fps))))

    def t(self, k: int, n: int) -> float:
        """Return the time of frame ``k`` of ``n``, counted from 1."""
        return (k - 1) / n if self.loop else (k - 1) / (n - 1)

    def _folder(self):
        return self.out or draw.OUT

    # ---------------------------------------------------------------- the app's timeline
    def preview(self, n: int | None = None) -> int | None:
        """Draw every frame into the app's timeline so it can be scrubbed and played, in live mode only.

        In :func:`splinx.draw.live` mode (the app's Script panel), every frame is drawn into the app's document
        ``name`` so the panel's timeline can scrub through them instantly (play, pause, loop) without running the
        script again. Returns the number of frames (by default the duration times the frame rate, at most
        :data:`MAX_PREVIEW_FRAMES`).
        Outside live mode, or with an app that has no timeline, it does nothing and returns None.

        :meth:`frames`, :meth:`mp4` and :meth:`web` call it first in live mode, so an animation script shows its
        timeline whichever export it makes.
        """
        spec = export_spec()
        if spec is not None:
            # Export mode: the animation shown in the app's timeline (by name) is exported; others do nothing.
            if not self._previewed and spec.get("name") in (None, "", self.name) and spec.get("narration"):
                self.narrate(spec["narration"])
            if not self._previewed and spec.get("name") in (None, "", self.name):
                self._previewed = True
                self.export(spec)
            self._previewed = True
            return None
        if not draw.live():
            return None
        n = int(n or min(self.n_frames(), MAX_PREVIEW_FRAMES))
        if not 1 <= n <= MAX_PREVIEW_FRAMES:
            raise ValueError(f"preview: 1 to {MAX_PREVIEW_FRAMES} frames, not {n}")
        quick = draw.quick_settings()
        self._prepare()
        s = draw.session()
        s.flush()
        # The recording is bound to this document: every request of it names the document (``doc``), so the user
        # switching tabs, or another script opening a document, doesn't send frames elsewhere.
        doc = draw._live_target(s, self.name, self.W, self.H)
        with s.target(doc if doc is not None else s.doc):
            return self._record(s, n, doc, quick)

    def _record(self, s, n: int, doc, quick: dict | None = None) -> int | None:
        def ex(command, **params):
            return s._send("engine.execute", s._targeted({"command": command, "params": params}))

        full = n
        if quick:
            # every stride-th moment over the same duration: the timeline plays in real time, choppier
            n = min(n, max(2, math.ceil(n / quick["stride"])))
        fps = n / self.duration if self.duration > 0 else self.fps
        params = {"name": self.name, "frames": n, "fps": fps, "duration": self.duration, "loop": self.loop}
        if isinstance(self.scene, transitions.Sequence):
            # the sequence's plays and waits, for the timeline to show as labelled spans
            params["segments"] = [{**seg, **({"line": ln} if ln else {})}
                                  for seg, ln in zip(self.scene.segments, self.scene.segment_lines())]
        try:
            # its narration, sounds and music, for the app to play with the frames and show as tracks
            from . import speech
            sounds = [{**{k: c.get(k) for k in ("path", "start", "end", "volume", "offset", "text", "kind", "line", "voice", "rate")
                          if k in c},
                       "words": speech.words(c["path"]) if c.get("kind") == "voice" else []}
                      for c in self.sounds]
            if sounds:  # a silent animation sends none
                params["sounds"] = sounds
        except (RuntimeError, ValueError, OSError):
            pass  # no ffprobe to measure them: the timeline plays silent
        if quick:
            params["quick"] = {**quick, "full_frames": full}
            params["segments"] = _quick_segments(params.get("segments"), self.duration, quick, full, n)
        slides = self.slides_at(n)
        if slides:
            # where the presentation stops (an app without Present mode ignores them)
            params["slides"] = slides
        r = ex("script.timeline.begin", **params)
        limit = re.search(r"frames must be 1 to (\d+)", str(r.get("error") or "")) if not r.get("ok") else None
        if limit and int(limit.group(1)) < n:
            # an older app holds fewer frames: the same duration in as many as it takes
            n = int(limit.group(1))
            params.update(frames=n, fps=n / self.duration if self.duration > 0 else self.fps)
            if slides:
                params["slides"] = self.slides_at(n)
            r = ex("script.timeline.begin", **params)
        self._previewed = True
        if not (r.get("ok") and (r.get("result") or {}).get("rerecording")):
            # A first recording (or an app that doesn't keep showing the last one while recording again): the
            # document is emptied to draw into.
            if ex("select.all").get("ok"):
                ex("edit.clear")
        if not r.get("ok"):
            # An app without the timeline (or a headless engine): the script runs on all the same.
            return None
        # Each frame is one batch. The app empties the page at the start of the next frame's batch, so the canvas
        # goes straight from one frame to the next (an older app empties it after each frame instead, showing an
        # empty page in between).
        clears = bool((r.get("result") or {}).get("clears"))
        # The frames go into one document: an image drawn again is placed by its key, not sent again.
        draw._IMAGES = {}
        fast = draw._FAST_PNG
        draw._FAST_PNG = True
        draw._RASTER_SCALE = quick["scale"] if quick else 1.0
        k = 0
        issues: dict = {}
        texts: list = []
        report = None
        try:
            for k in range(1, n + 1):
                draw._check.begin(self.W, self.H)
                if clears and k > 1:
                    s.queue("script.timeline.clear")
                self.draw_frame(self.t(k, n))
                issues[k] = _frame_check()
                texts.append(_frame_texts())
                if clears:
                    s.queue("script.timeline.frame", frame=k)
                else:
                    s.queue("script.timeline.frame", frame=k, clear=k < n)
                s.flush()
            for j, ms in _motion_issues(texts, n / max(self.duration, 1e-9)).items():   # hops and blinks
                issues.setdefault(j + 1, []).extend(ms)
            report = _check_report(issues)
        except SplinxError as e:
            if doc is not None and not draw._document_open(s, doc):
                raise SplinxError(f"preview of {self.name!r} stopped at frame {k} of {n}: its document was closed "
                                  "during recording") from e
            raise
        finally:
            draw._IMAGES = None
            draw._FAST_PNG = fast
            draw._RASTER_SCALE = 1.0
            s._queue.clear()
            if report is None:
                ex("script.timeline.end")
            else:
                ex("script.timeline.end", check=report)
            ex("select.none")
            ex("document.markSaved")
        if quick:
            print(f"quick preview of {self.name!r}: {n} of {full} frames (every {quick['stride']}), rasters at "
                  f"{quick['scale']:g}x; the script's own exports skipped. Run without quick for the full timeline.",
                  flush=True)
        return n

    def _auto_preview(self):
        if (draw.live() or export_spec() is not None) and not self._previewed:
            self.preview()

    def _skip(self) -> bool:
        """Export mode, outside the export itself, or a quick preview in the app: the script's own exports write
        nothing."""
        if _EXPORTING:
            return False
        if export_spec() is None and not (draw.live() and draw.quick_settings()):
            return False
        self._auto_preview()
        return True

    # ---------------------------------------------------------------- the app's export
    def export(self, spec: dict) -> str:
        """Render the export ``spec`` asks for in export mode (see the module docs) and report it on stdout."""
        global _EXPORTING
        fmt = str(spec.get("format") or "mp4").lower()
        if fmt not in FORMATS:
            raise SplinxError(f"export format must be {', '.join(FORMATS[:-1])} or {FORMATS[-1]}, not {fmt!r}")
        fps = spec.get("fps")
        fps = self.fps if fps is None else fps
        if isinstance(fps, bool) or not isinstance(fps, (int, float)) or not 0 < fps <= 240:
            raise SplinxError(f"export fps must be a number from 1 to 240, not {fps!r}")
        fps = int(round(fps)) if abs(fps - round(fps)) < 1e-9 else fps
        if spec.get("width"):
            scale = float(spec["width"]) / self.W
        else:
            scale = spec.get("scale")
            scale = float((1.0 if fmt in ("gif", "stills", "profile") else 2.0) if scale is None else scale)
        if not 0 < scale <= 64:
            raise SplinxError(f"export scale must be above 0 and at most 64, not {scale}")
        if fmt == "slides":
            return self._export_slides(spec)
        if fmt == "profile":
            prof = self.profile(spec.get("frames"), spec.get("count"), scale, fps, spec.get("raster", True))
            _progress(done={"format": fmt, "profile": prof.data})
            return ""
        bg = spec.get("bg")
        if bg in (None, "") and fmt in ("mov", "webm"):
            bg = "transparent"  # what these formats are for
        transparent = bg == "transparent"
        if bg in (None, "", "document") or (transparent and fmt in ("mp4", "gif")):
            bg = "#ffffff"  # the artboard's white (MP4 and GIF have no transparency)
        elif transparent:
            bg = None
        keep_bg = bool(spec.get("keep_background", bg is not None))
        workers = int(spec.get("workers") or min(4, os.cpu_count() or 1))
        ext = {"mp4": ".mp4", "gif": ".gif", "webp": ".webp", "frames": "-frames", "mov": ".mov", "webm": ".webm",
               "stills": "-stills"}[fmt]
        path = spec.get("path")
        if fmt != "stills" or path or not spec.get("sheet"):
            path = os.path.expanduser(str(path or os.path.join(self._folder(), self.name + ext)))
        n = self.n_frames(fps)
        ks = _pick_frames(spec, n) if fmt == "stills" else None
        w, h = int(math.ceil(self.W * scale)), int(math.ceil(self.H * scale))
        if fmt in ("mp4", "mov", "webm"):
            w, h = w // 2 * 2, h // 2 * 2
        _progress(total=len(ks) if ks else n, name=self.name, format=fmt, width=w, height=h, fps=fps, path=path)
        _EXPORTING = True
        try:
            if fmt == "stills":
                with _backdrops(keep_bg):
                    files, sheet = self._stills(ks, n, path, spec.get("sheet"), scale, workers, bg, spec.get("cols"))
                _progress(done={"path": path, "format": fmt, "frames": ks, "of": n, "fps": fps, "width": w,
                                "height": h, "duration": self.duration, "files": files, "sheet": sheet})
                return sheet or path
            if fmt == "mp4":
                out = self.mp4(path, fps=fps, scale=scale, bg=bg, workers=workers)
            elif fmt == "mov":
                out = self.mov(path, fps=fps, scale=scale, bg=bg, workers=workers, keep_background=keep_bg)
            elif fmt == "webm":
                out = self.webm(path, fps=fps, scale=scale, bg=bg, workers=workers, keep_background=keep_bg)
            elif fmt == "gif":
                out = self.gif(path, fps=fps, scale=scale, bg=bg, workers=workers)
            elif fmt == "webp":
                with _backdrops(keep_bg):
                    out = self.webp(path, fps=fps, scale=scale, bg=bg, workers=workers)
            else:
                with _backdrops(keep_bg):
                    out = self._png_frames(path, fps, scale, workers, bg)
        finally:
            _EXPORTING = False
        size = sum(os.path.getsize(os.path.join(out, f)) for f in os.listdir(out)) if os.path.isdir(out) else os.path.getsize(out)
        _progress(done={"path": out, "format": fmt, "frames": n, "fps": fps, "width": w, "height": h,
                        "duration": self.duration, "size": size})
        return out

    def _export_slides(self, spec: dict) -> str:
        """Export mode ``{"format": "slides", "html": path | true, "pdf": path | true, "beamer": dir, "dir": folder
        for the defaults, "base", "overlays", "height", "width", "fps", "stops", "workers"}``: the presentation
        outputs asked for (``python -m splinx slides``)."""
        global _EXPORTING
        folder = os.path.expanduser(str(spec.get("dir") or self._folder()))
        done: dict = {"format": "slides", "name": self.name, "duration": self.duration,
                      "slides": [{k: sl[k] for k in ("label", "start", "end", "hold_frame", "loop")} for sl in self._deck()]}
        _progress(total=1, name=self.name, format="slides")
        _EXPORTING = True
        try:
            def where(v, default):
                return os.path.expanduser(str(v)) if isinstance(v, str) and v else os.path.join(folder, default)
            if spec.get("html"):
                done["html"] = self.web(where(spec["html"], f"{self.name}.html"), slides=True, deck=spec.get("deck"))
            if spec.get("pdf"):
                done["pdf"] = self.keyframes(where(spec["pdf"], f"{self.name}-keyframes.pdf"))
            if spec.get("beamer"):
                fps = spec.get("fps")
                m = self.beamer(os.path.expanduser(str(spec["beamer"])), spec.get("base"),
                                width=spec.get("width") or r"\linewidth", fps=fps, height=spec.get("height") or False,
                                overlays=spec.get("overlays") or "boundaries", stops=spec.get("stops", True),
                                tex_dir=spec.get("tex_dir"), workers=int(spec.get("workers") or 1))
                done["beamer"] = {"dir": os.path.expanduser(str(spec["beamer"])), "janim": m["janim"],
                                  "frames": m["frames"], "tex": os.path.join(os.path.expanduser(str(spec["beamer"])),
                                                                             f"{spec.get('base') or self.name}-slides.tex")}
        finally:
            _EXPORTING = False
        _progress(done=done)
        return done.get("html") or done.get("pdf") or ""

    def stills(self, times=None, frames=None, sheet=True, folder: str | None = None, fps=None, scale: float = 1.0,
               cols: int | None = None, bg: str | None = "#ffffff", workers: int = 1) -> dict:
        """Render chosen moments as a contact sheet (and/or single PNGs), to check an animation at a glance.

        ``times``: seconds (each snaps to the nearest frame at ``fps``, default the animation's), or ``frames``:
        frame numbers counted from 1 (a list, or text such as "1,60-90:10,last"); neither: 12 spread evenly.
        ``sheet``: a path, True for ``<OUT>/<name>-sheet.png``, or False; ``folder``: also write each frame as
        ``<folder>/<name>-00120.png``. ``bg``: None keeps transparency. Returns ``{"sheet", "files", "frames",
        "times"}`` (the frames' own times). Writes nothing in export mode, like the other exports."""
        fps = fps or self.fps
        n = self.n_frames(fps)
        if times is not None:
            span = n if self.loop else n - 1
            ks = [min(n, max(1, 1 + round(float(t) / self.duration * span))) for t in times]
            ks = list(dict.fromkeys(ks))
        else:
            ks = _pick_frames({"frames": frames}, n)
        out = {"sheet": None, "files": [], "frames": ks, "times": [self.duration * self.t(k, n) for k in ks]}
        if self._skip():
            return out
        if not sheet and not folder:
            raise SplinxError("stills: give a sheet path (or True) or a folder, or both")
        self._auto_preview()
        with _backdrops(bg is not None):
            out["files"], out["sheet"] = self._stills(ks, n, folder, sheet, scale, workers, bg, cols)
        return out

    def _stills(self, ks: list, n: int, folder: str | None, sheet, scale: float, workers: int, bg, cols=None):
        """Frames ``ks`` of n as ``<folder>/<name>-00120.png`` … (when ``folder``) and/or one contact sheet of
        them (``sheet``: a path, or True for ``<OUT>/<name>-sheet.png``). Returns (files, sheet path or None)."""
        from PIL import Image
        self._prepare()
        files, ims = [], []
        with scratch.tempdir() as tmp:
            self._render(n, scale, tmp, workers, ks)
            for k in ks:
                im = Image.open(os.path.join(tmp, f"f-{k:05d}.png")).convert("RGBA")
                if bg is not None:
                    back = Image.new("RGBA", im.size, bg)
                    back.alpha_composite(im)
                    im = back
                ims.append(im)
                if folder:
                    os.makedirs(folder, exist_ok=True)
                    files.append(os.path.join(folder, f"{self.name}-{k:05d}.png"))
                    im.save(files[-1])
        if sheet:
            sheet = os.path.join(self._folder(), f"{self.name}-sheet.png") if sheet is True else os.path.expanduser(str(sheet))
            labels = [f"{k}  {self.duration * self.t(k, n):.2f} s" for k in ks]
            contact_sheet(ims, labels, cols).save(sheet)
        return files, (sheet or None)

    def _png_frames(self, folder: str, fps, scale: float, workers: int, bg) -> str:
        """Every frame as ``<folder>/<name>-00001.png`` … (transparent unless ``bg``)."""
        from PIL import Image
        self._prepare()
        os.makedirs(folder, exist_ok=True)
        n = self.n_frames(fps)
        with scratch.tempdir() as tmp:
            self._render(n, scale, tmp, workers)
            for k in range(1, n + 1):
                src, dst = os.path.join(tmp, f"f-{k:05d}.png"), os.path.join(folder, f"{self.name}-{k:05d}.png")
                if bg is None:
                    shutil.move(src, dst)
                else:
                    im = Image.open(src).convert("RGBA")
                    back = Image.new("RGBA", im.size, bg)
                    back.alpha_composite(im)
                    back.save(dst)
        return folder

    # ---------------------------------------------------------------- timing
    def profile(self, frames=None, count: int | None = None, scale: float = 1.0, fps=None, raster: bool = True):
        """Time the animation's frames, split into python, engine and raster time, with each frame's shape count.

        The frames are ``frames``, or ``count`` spread evenly, by default every frame. Returns a :class:`~splinx.anim.profiler.Profile` (``print(p)``)."""
        from .profiler import profile_anim
        return profile_anim(self, frames, count, scale, fps, raster)

    # ---------------------------------------------------------------- PDFs
    def frames(self, n: int | None = None, workers: int = 1, check=False):
        """Write the frames as PDFs ``<name>-1.pdf`` to ``<name>-n.pdf``, via :func:`splinx.draw.frames`.

        ``n`` defaults to the duration times the frame rate."""
        if self._skip():
            return []
        self._auto_preview()
        self._prepare()
        n = n or self.n_frames()
        return draw.frames(self.name, n, self.W, self.H, lambda k: self.draw_frame(self.t(k, n)), self.out, workers, check)

    # ---------------------------------------------------------------- slides
    def _slide_times(self, which) -> list[tuple[str, float]]:
        """(label, seconds) of each moment ``keyframes`` shows: every slide's end (a looping slide: the middle
        of its loop, as it ends where it began) or start, or the given seconds."""
        if isinstance(which, str):
            if which not in ("ends", "starts"):
                raise ValueError(f'which must be "ends", "starts" or a list of seconds, not {which!r}')
            if which == "starts":
                return [(sl["label"], float(sl["start"])) for sl in self._deck()]
            return [(sl["label"], (sl["start"] + sl["end"]) / 2 if sl["loop"] else float(sl["end"])) for sl in self._deck()]
        out = []
        for x in which:
            if isinstance(x, bool) or not isinstance(x, (int, float)) or not 0 <= x <= self.duration + 1e-9:
                raise ValueError(f"keyframes: moments are seconds from 0 to {self.duration:g}, not {x!r}")
            out.append((f"{x:g} s", float(x)))
        if not out:
            raise ValueError("keyframes: no moments given")
        return out

    def _at(self, sec: float) -> float:
        """The scene's t for ``sec`` seconds in."""
        return min(1.0, max(0.0, sec / self.duration)) if self.duration > 0 else 0.0

    def keyframes(self, path: str | None = None, which="ends", per_slide: bool = False):
        """Write the slides as one PDF, with a page (an artboard) per slide showing the moment it holds.

        ``which`` is ``"ends"`` (the default: each slide's last frame, as a talk shows it), ``"starts"``, or a list of seconds. Without
        marked slides, the end of the animation. Written to ``path`` (default ``<OUT>/<name>-keyframes.pdf``);
        returns it. ``per_slide=True`` (also the fallback if the multi-page document can't be made) writes
        ``<name>-slide-1.pdf …`` instead and returns their paths."""
        if self._skip():
            return ""
        self._auto_preview()
        self._prepare()
        times = self._slide_times(which)
        folder = self._folder()
        if not per_slide:
            path = os.path.expanduser(path or os.path.join(folder, f"{self.name}-keyframes.pdf"))
            os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
            try:
                data = self._pages([t for _, t in times])
            except SplinxError as e:
                if not draw.QUIET:
                    print(f"keyframes: one PDF failed ({e}); writing a PDF per slide", flush=True)
            else:
                with open(path, "wb") as fh:
                    fh.write(data)
                if not draw.QUIET:
                    print(f"wrote {path} ({len(times)} pages)", flush=True)
                return path
        paths = []
        for i, (_, sec) in enumerate(times, 1):
            draw.single(f"{self.name}-slide-{i}", self.W, self.H, lambda sec=sec: self.draw_frame(self._at(sec)), folder)
            paths.append(os.path.join(folder, f"{self.name}-slide-{i}.pdf"))
        return paths

    def beamer(self, dir: str, base: str | None = None, width: str = r"\linewidth", fps: float | None = None,
               height=False, overlays: str = "boundaries", stops: bool = True, tex_dir: str | None = None,
               workers: int = 1) -> dict:
        r"""Write the frames, slide data and TeX call for a Beamer deck's ``\janim`` macro.

        The files are ``<dir>/<base>-1.pdf … <base>-n.pdf`` (every frame at
        ``fps``, default the animation's), ``<dir>/<base>.slides.json`` (the slides and frame numbers) and
        ``<dir>/<base>-slides.tex``, the call to put in a frame (``\input{figs/<base>-slides}``)::

            \janim[\linewidth]{figs/base}{n}{30 stops=…}{1,…,n}

        The key frames are the slide boundaries (``overlays="boundaries"``: overlay 1 is frame 1, overlay
        $k + 1$ the end of slide $k$) or the slides' ends (``"slides"``: overlay $k$ is slide $k$); the .tex has
        the other as a comment. A looping slide's overlay shows the middle of its loop (it ends where it began).
        ``stops`` adds ``stops=`` (the ends of all but the last slide) to the fps argument, which a deck's web
        build reads to pause there. ``height`` fits by height (``\janimh``; True for ``\textheight`` or a TeX
        length). ``tex_dir`` is the folder as the deck names it (default the last part of
        ``dir``, e.g. ``figs``). Returns the manifest."""
        if self._skip():
            return {}
        self._auto_preview()
        base = base or self.name
        if not base or any(c in base for c in "/\\ {}%#"):
            raise ValueError(f"beamer: base must be a plain file name (no spaces, slashes or braces), not {base!r}")
        if overlays not in ("boundaries", "slides"):
            raise ValueError(f'beamer: overlays must be "boundaries" or "slides", not {overlays!r}')
        fps = fps or self.fps
        n = self.n_frames(fps)
        deck = self._deck(n)
        dir = os.path.expanduser(dir)
        os.makedirs(dir, exist_ok=True)
        self._prepare()
        draw.frames(base, n, self.W, self.H, lambda k: self.draw_frame(self.t(k, n)), dir, workers)
        holds = [sl["hold_frame"] for sl in deck]
        holds[-1] = n
        ends = sorted(set(holds))
        # what each slide's overlay shows: its last frame; a looping slide's, the middle of its loop (it ends where
        # it began); the list ends with frame n all the same (the handout's)
        shows = sorted(set((sl["start_frame"] + sl["hold_frame"] + 1) // 2 if sl["loop"] else h
                           for sl, h in zip(deck, holds)) | {n})
        keys = {"boundaries": sorted(set([1] + shows)), "slides": shows}
        prefix = f"{tex_dir if tex_dir is not None else os.path.basename(os.path.normpath(dir))}/{base}".lstrip("/")
        rate = f"{fps:g}"
        if stops and len(ends) > 1:
            rate += " stops=" + ",".join(map(str, ends[:-1]))
        if height:
            macro, size = r"\janimh", (r"\textheight" if height is True else str(height))
        else:
            macro, size = r"\janim", width

        def call(ks):
            return f"{macro}[{size}]{{{prefix}}}{{{n}}}{{{rate}}}{{{','.join(map(str, ks))}}}"

        other = "slides" if overlays == "boundaries" else "boundaries"
        lines = [f"% {prefix}: {n} frames at {fps:g} fps, {len(deck)} slide{'s' if len(deck) != 1 else ''} (Splinx: "
                 f"{self.name}); \\input this file inside a frame.",
                 *[f"%   {i}. {' '.join(str(sl['label']).split())}: frames {sl['start_frame']}-{sl['hold_frame']}"
                   + (" (loops)" if sl["loop"] else "") for i, sl in enumerate(deck, 1)],
                 "% " + ("overlay 1 = frame 1, overlay k + 1 = the end of slide k" if overlays == "boundaries"
                         else "overlay k = the end of slide k"),
                 call(keys[overlays]) + "%",
                 "% " + ("overlay k = slide k:" if other == "slides" else "with frame 1 first:"),
                 "% " + call(keys[other]) + "%"]
        tex = os.path.join(dir, f"{base}-slides.tex")
        with open(tex, "w") as fh:
            fh.write("\n".join(lines) + "\n")
        manifest = {"base": prefix, "frames": n, "fps": fps, "width": self.W, "height": self.H,
                    "duration": self.duration, "keyframes": keys[overlays], "overlays": overlays,
                    "stops": ends[:-1], "janim": call(keys[overlays]), "variant": call(keys[other]), "slides": deck}
        with open(os.path.join(dir, f"{base}.slides.json"), "w") as fh:
            json.dump(manifest, fh, indent=1)
        if not draw.QUIET:
            print(f"wrote {tex}: {manifest['janim']}", flush=True)
        return manifest

    def _pages(self, secs: list) -> bytes:
        """A PDF with a page per moment: one document with an artboard each, in a headless engine of its own (the
        app's documents are never touched). Each moment is drawn on the first artboard and everything drawn so
        far moved one artboard down, last moment first, so the drawing code needs no offsets."""
        import base64
        saved = draw._S
        s = draw._S = Session()
        try:
            n = len(secs)
            s.ex("file.new", name=f"{self.name}-keyframes", width=self.W, height=self.H, units="Points",
                 backgroundContents="transparent", artboards=n,
                 artboardLayout={"layout": "column", "spacing": max(40.0, 0.25 * self.H)})
            boards = s.ex("document.inspect")["artboards"]
            step = boards[1]["y"] - boards[0]["y"] if n > 1 else 0.0
            for i in range(n - 1, -1, -1):
                draw._check.begin(self.W, self.H)
                self.draw_frame(self._at(secs[i]))
                s.flush()
                if i > 0:
                    s.ex("select.all")
                    try:
                        s.ex("object.move", dx=0, dy=step)
                    except SplinxError:
                        pass  # nothing drawn yet (an empty last moment): nothing to move
            s.ex("select.none")
            return base64.b64decode(s.ex("document.export", format="pdf")["dataBase64"])
        finally:
            try:
                s.close()
            finally:
                draw._S = saved

    # ---------------------------------------------------------------- video
    def _render(self, n: int, scale: float, tmp: str, workers: int, ks: list | None = None):
        """Render frames ``ks`` (default 1..n) of n with the engine into ``tmp/f-00001.png`` … (transparent)."""
        global _MP4_JOB
        _MP4_JOB = (self, n, scale, tmp)
        ks = list(range(1, n + 1)) if ks is None else list(ks)
        workers = max(1, min(workers, len(ks)))
        try:
            if workers <= 1:
                _mp4_worker(ks)
            else:
                chunks = [ks[i::workers] for i in range(workers)]
                with mp.get_context("fork").Pool(workers, initializer=_watch_parent, initargs=(os.getpid(),)) as pool:
                    pool.map(_mp4_worker, chunks)
        finally:
            _MP4_JOB = None

    def mp4(self, path: str | None = None, fps: int | None = None, scale: float = 2.0, bg: str = "#ffffff",
            workers: int = 1, crf: int = 18) -> str:
        """Render every frame with the engine and encode an H.264 MP4.

        Frames are ``scale`` times the size in pt, in pixels."""
        if self._skip():
            return ""
        if not shutil.which("ffmpeg"):
            raise RuntimeError("mp4() needs ffmpeg")
        bg = bg or "#ffffff"
        self._auto_preview()
        self._prepare()
        fps = fps or self.fps
        n = self.n_frames(fps)
        path = path or os.path.join(self._folder(), f"{self.name}.mp4")
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        with scratch.tempdir() as tmp:
            self._render(n, scale, tmp, workers)
            w = int(math.ceil(self.W * scale)) // 2 * 2
            h = int(math.ceil(self.H * scale)) // 2 * 2
            cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", f"color=c={bg}:s={w}x{h}:r={fps}",
                   "-framerate", str(fps), "-i", os.path.join(tmp, "f-%05d.png"),
                   "-filter_complex", f"[1:v]scale={w}:{h}[fg];[0:v][fg]overlay=shortest=1,format=yuv420p",
                   "-c:v", "libx264", "-crf", str(crf), "-preset", "slow", "-movflags", "+faststart",
                   "-threads", str(FFMPEG_THREADS), path]
            subprocess.run(cmd, check=True)
        self._with_audio(path, n / fps, ["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"])
        self._with_captions(path, n / fps, "mov_text")
        self._with_chapters(path, n / fps)
        if not draw.QUIET:
            print(f"wrote {path} ({n} frames, {fps} fps)", flush=True)
        return path

    def _frames_rgba(self, fps, scale, workers, bg):
        """Render the frames and yield them as Pillow images over ``bg``."""
        from PIL import Image
        n = self.n_frames(fps)
        with scratch.tempdir() as tmp:
            self._render(n, scale, tmp, workers)
            for k in range(1, n + 1):
                im = Image.open(os.path.join(tmp, f"f-{k:05d}.png")).convert("RGBA")
                if bg is not None:
                    back = Image.new("RGBA", im.size, bg)
                    back.alpha_composite(im)
                    im = back
                yield im

    def gif(self, path: str | None = None, fps: int | None = None, scale: float = 1.0, bg: str = "#ffffff",
            workers: int = 1, colors: int = 128) -> str:
        """Render every frame with the engine and write an animated GIF.

        Written with Pillow, with one palette of ``colors`` for all frames so colours don't flicker; it loops when
        the animation does."""
        if self._skip():
            return ""
        self._silent_note("GIF")
        self._auto_preview()
        self._prepare()
        fps = fps or self.fps
        path = path or os.path.join(self._folder(), f"{self.name}.gif")
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        frames = [im.convert("RGB") for im in self._frames_rgba(fps, scale, workers, bg)]
        # one palette from frames spread over the animation
        from PIL import Image
        picks = frames[:: max(1, len(frames) // 8)]
        strip = Image.new("RGB", (picks[0].width, picks[0].height * len(picks)))
        for i, im in enumerate(picks):
            strip.paste(im, (0, i * im.height))
        pal = strip.quantize(colors=max(2, min(256, colors)), method=Image.Quantize.MEDIANCUT)
        q = [im.quantize(palette=pal, dither=Image.Dither.NONE) for im in frames]
        extra = {"loop": 0} if self.loop else {}  # no loop key: played once
        q[0].save(path, save_all=True, append_images=q[1:], duration=round(1000 / fps), optimize=True, disposal=1, **extra)
        if not draw.QUIET:
            print(f"wrote {path} ({len(q)} frames, {fps} fps)", flush=True)
        return path

    def webp(self, path: str | None = None, fps: int | None = None, scale: float = 2.0, bg: str = "#ffffff",
             workers: int = 1, quality: int = 80, lossless: bool = False) -> str:
        """Render every frame with the engine and write an animated WebP with Pillow.

        ``quality`` runs from 0 to 100 (lossy), or set ``lossless``. It loops when the animation does."""
        if self._skip():
            return ""
        self._silent_note("WebP")
        self._auto_preview()
        self._prepare()
        fps = fps or self.fps
        path = path or os.path.join(self._folder(), f"{self.name}.webp")
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        frames = list(self._frames_rgba(fps, scale, workers, bg))
        frames[0].save(path, save_all=True, append_images=frames[1:], duration=round(1000 / fps),
                       loop=0 if self.loop else 1, quality=quality, lossless=lossless, method=4)
        if not draw.QUIET:
            print(f"wrote {path} ({len(frames)} frames, {fps} fps)", flush=True)
        return path

    # ---------------------------------------------------------------- with an alpha channel
    def pngs(self, folder: str | None = None, fps: int | None = None, scale: float = 2.0, bg: str | None = None,
             workers: int = 1, keep_background: bool | None = None) -> str:
        """Write every frame as an RGBA PNG ``<folder>/<name>-00001.png`` and so on.

        The default folder is ``<OUT>/<name>-frames``. Frames are transparent unless ``bg`` is given; without ``bg``, ``sx.background`` backdrops are left out (``keep_background``)."""
        if self._skip():
            return ""
        self._auto_preview()
        folder = folder or os.path.join(self._folder(), f"{self.name}-frames")
        with _backdrops(bg is not None if keep_background is None else keep_background):
            out = self._png_frames(folder, fps or self.fps, scale, workers, bg)
        if not draw.QUIET:
            print(f"wrote {out}/ ({self.n_frames(fps or self.fps)} PNGs)", flush=True)
        return out

    def mov(self, path: str | None = None, fps: int | None = None, scale: float = 2.0, bg: str | None = None,
            workers: int = 1, keep_background: bool | None = None, profile: str = "4444") -> str:
        """Write a ProRes 4444 QuickTime movie with an alpha channel, for laying the animation over footage.

        The pixel format is ``yuva444p10le`` (``profile="4444xq"`` for the higher rate), transparent unless ``bg``
        is given, for laying the animation over footage in a video editor. Without
        ``bg``, ``sx.background`` backdrops are left out (``keep_background=True`` keeps them)."""
        if profile not in ("4444", "4444xq"):
            raise ValueError(f'mov profile must be "4444" or "4444xq", not {profile!r}')
        args = ["-c:v", "prores_ks", "-profile:v", profile, "-pix_fmt", "yuva444p10le", "-alpha_bits", "16",
                "-vendor", "apl0"]
        return self._alpha_video("mov", args, path, fps, scale, bg, workers, keep_background)

    def webm(self, path: str | None = None, fps: int | None = None, scale: float = 2.0, bg: str | None = None,
             workers: int = 1, keep_background: bool | None = None, crf: int = 30) -> str:
        """Write a VP9 WebM with an alpha channel, which plays transparent in browsers.

        The pixel format is ``yuva420p``, transparent unless ``bg`` is given; ``crf`` runs from 0 to 63 (lower is
        better). Backdrops are handled as in :meth:`mov`."""
        args = ["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-b:v", "0", "-crf", str(int(crf)), "-auto-alt-ref",
                "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4"]
        return self._alpha_video("webm", args, path, fps, scale, bg, workers, keep_background)

    def _alpha_video(self, ext, codec_args, path, fps, scale, bg, workers, keep_background) -> str:
        if self._skip():
            return ""
        if not shutil.which("ffmpeg"):
            raise RuntimeError(f"{ext}() needs ffmpeg")
        self._auto_preview()
        self._prepare()
        fps = fps or self.fps
        n = self.n_frames(fps)
        path = path or os.path.join(self._folder(), f"{self.name}.{ext}")
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        w = int(math.ceil(self.W * scale)) // 2 * 2
        h = int(math.ceil(self.H * scale)) // 2 * 2
        keep = bg is not None if keep_background is None else keep_background
        with scratch.tempdir() as tmp:
            with _backdrops(keep):
                self._render(n, scale, tmp, workers)
            src = ["-framerate", str(fps), "-i", os.path.join(tmp, "f-%05d.png")]
            if bg is None:
                cmd = ["ffmpeg", "-y", "-loglevel", "error", *src, "-vf", f"scale={w}:{h},format=rgba"]
            else:
                cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", f"color=c={bg}:s={w}x{h}:r={fps}", *src,
                       "-filter_complex", f"[1:v]scale={w}:{h}[fg];[0:v][fg]overlay=shortest=1,format=rgba"]
            subprocess.run([*cmd, *codec_args, "-r", str(fps), "-threads", str(FFMPEG_THREADS), path], check=True)
        self._with_audio(path, n / fps, ["-c:a", "libopus", "-b:a", "160k"] if ext == "webm" else ["-c:a", "aac", "-b:a", "192k"])
        self._with_captions(path, n / fps, "webvtt" if ext == "webm" else "mov_text")
        self._with_chapters(path, n / fps)
        if not draw.QUIET:
            print(f"wrote {path} ({n} frames, {fps} fps{'' if bg or keep else ', transparent'})", flush=True)
        return path

    # ---------------------------------------------------------------- web
    def record(self, n: int) -> list[list[dict]]:
        """Record the drawing calls of ``n`` key frames as path operations and image operations.

        An image operation is ``{"img": index, "r": [x, y, w, h]}``."""
        return self._record_web(n)[0]

    def _record_web(self, n: int):
        """(frames of ops, the recorder holding their images)."""
        self._prepare()
        rec = _Recorder()
        saved = draw._S
        draw._S = rec
        frames = []
        try:
            for k in range(1, n + 1):
                rec.ops = []
                draw._check.begin(self.W, self.H)
                self.draw_frame(self.t(k, n))
                frames.append(rec.ops)
        finally:
            draw._S = saved
        return frames, rec

    def web(self, path: str | None = None, keyframes: int | None = None, lerp: bool = True, bg: str | None = None,
            title: str | None = None, slides: bool = False, max_images_mb: float = 40.0, deck=None) -> str:
        """Write a standalone HTML canvas player (and its JSON) for the animation, working offline.

        ``keyframes`` (by default the duration times the frame rate) is how many moments are recorded; with ``lerp`` the player
        interpolates the numbers of slots whose path structure stays the same, so even few key frames play
        smoothly. Static shapes are stored once. Raster images (``sx.image``: a domain colouring, a density) are
        embedded as PNG data, each distinct image once; when they add up to more than ``max_images_mb`` the
        largest are halved in size until they fit.

        ``slides=True`` makes a presentation of the slides (``sx.slide``; with none marked, the whole animation is
        one). Each slide plays on the right arrow key, Space, PageDown or a click and holds its last frame (a
        ``loop`` slide repeats); the left arrow key and PageUp jump back to the end of the slide before, Home to the start, End to the last slide, a number then
        Enter to that slide; F full screen, B blanks the screen. Progress dots below; ``name.html?slide=3`` opens
        on slide 3 (held).

        ``deck`` (with ``slides=True``) styles the presentation like its Beamer deck (:mod:`splinx.deck.webstyle`):
        ``True`` (the palette in use), a deck folder from ``sx.deck.new``, a palette, or a dict with ``palette``,
        ``title``, ``subtitle``, ``presenter``, ``affiliation``, ``event``, ``date``, ``logo``, ``numbers``,
        ``header``, ``footer``: a title slide first, a header bar in the palette's band colour with each slide's
        label and the logo, the footer and "k / N", on the palette's background. This is a quick stand-alone
        player for one animation, drawn by the player itself; it is not the deck. For a talk, make the deck with
        ``sx.deck.new`` (or add the animation with ``sx.deck.add_animation``) and build it with ``python -m splinx
        deck build DIR``: its HTML shows the template's real pages (title slide, header, logos, fonts, footer).
        """
        if self._skip():
            return ""
        self._auto_preview()
        n = keyframes or self.n_frames()
        frames, rec = self._record_web(n)
        data = {"W": self.W, "H": self.H, "fps": self.fps, "n": n, "duration": self.duration, "loop": self.loop,
                "bg": bg}
        runs = _runs(frames, lerp)
        if len(runs) == 1:
            data["slots"] = runs[0]["slots"]
        elif len(runs) <= max(1, n // 2):
            data["runs"] = runs  # the shapes change between runs of key frames: each run its own slots
        else:
            data["frames"] = frames  # they change nearly every frame: whole frames (stepped)
        images, shrunk = _fit_images(rec.images, max_images_mb * 1e6)
        if images:
            import base64
            data["images"] = ["data:image/png;base64," + base64.b64encode(b).decode() for b in images]
            data["smooth"] = rec.smooth
        if slides:
            data["slides"] = [{k: sl[k] for k in ("label", "start", "end", "loop")} for sl in self._deck(n)]
            if deck is not None and deck is not False:
                from ..deck.webstyle import deck_style
                data["deck"] = deck_style(deck)
                if bg is None:
                    data["bg"] = data["deck"]["palette"]["bg"]
                title = title or data["deck"]["title"] or None
        path = path or os.path.join(self._folder(), f"{self.name}.html")
        os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
        js = json.dumps(data, separators=(",", ":"))
        with open(os.path.splitext(path)[0] + ".json", "w") as fh:
            fh.write(js)
        with open(path, "w") as fh:
            fh.write(_PLAYER.replace("__TITLE__", _html_text(title or self.name)).replace("__DATA__", js.replace("</", "<\\/")))
        if not draw.QUIET:
            slots = [sl for r in runs for sl in r["slots"]] if "frames" not in data else []
            kinds = {"static": sum("d" in s or "img" in s for s in slots),
                     "interpolated": sum("tmpl" in s or "rs" in s for s in slots),
                     "stepped": sum("ds" in s or "imgs" in s for s in slots)} if slots else {"stepped frames": n}
            extra = f"; {len(images)} image{'s' if len(images) != 1 else ''}" if images else ""
            extra += f" ({shrunk} shrunk to fit {max_images_mb:g} MB)" if shrunk else ""
            extra += f"; {len(data['slides'])} slides" if slides else ""
            print(f"wrote {path} ({n} key frames; " + ", ".join(f"{v} {k}" for k, v in kinds.items()) + extra + ")",
                  flush=True)
        return path


def _html_text(s: str) -> str:
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


_LOOK = ("fill", "stroke", "w", "dash", "cap", "op")


def _slot(seq: list, lerp: bool) -> dict:
    """One slot (the i-th op of each frame of a run, all paths or all images) stored as compactly as it plays."""
    slot: dict = {}
    if "img" in seq[0]:
        ims = [o["img"] for o in seq]
        if all(i == ims[0] for i in ims):
            slot["img"] = ims[0]
        else:
            slot["imgs"] = ims
        rs = [o["r"] for o in seq]
        if all(r == rs[0] for r in rs):
            slot["r"] = rs[0]
        else:
            slot["rs"] = rs  # interpolated
        ops = [o.get("op", 100) for o in seq]
        if any(v != 100 for v in ops):
            if all(v == ops[0] for v in ops):
                slot["op"] = ops[0]
            else:
                slot["alpha"] = ops  # interpolated
        return slot
    looks = [{k: o[k] for k in _LOOK} for o in seq]
    if all(lk == looks[0] for lk in looks):
        slot["look"] = looks[0]
    elif all({k: v for k, v in lk.items() if k != "op"} == {k: v for k, v in looks[0].items() if k != "op"} for lk in looks):
        slot["look"] = looks[0]
        slot["alpha"] = [lk["op"] for lk in looks]  # only the opacity changes: interpolated
    else:
        slot["looks"] = looks
    if all(o["d"] == seq[0]["d"] for o in seq):
        slot["d"] = seq[0]["d"]
    else:
        parts = [_split(o["d"]) for o in seq]
        if lerp and all(p[0] == parts[0][0] for p in parts):
            slot["tmpl"] = parts[0][0].split("{}")
            slot["nums"] = [[round(x, 2) for x in p[1]] for p in parts]
        else:
            slot["ds"] = [o["d"] for o in seq]
    return slot


def _runs(frames: list, lerp: bool) -> list[dict]:
    """Key frames grouped into runs that draw the same kinds of ops in the same order: ``[{"a", "b", "slots"}]``
    (first and last key frame, 0-based; each slot's per-frame lists count from ``a``)."""
    sig = [tuple("img" in o for o in f) for f in frames]
    runs, a = [], 0
    for k in range(1, len(frames) + 1):
        if k == len(frames) or sig[k] != sig[a]:
            part = frames[a:k]
            runs.append({"a": a, "b": k - 1, "slots": [_slot([f[i] for f in part], lerp) for i in range(len(sig[a]))]})
            a = k
    return runs


_MP4_JOB = None


class _backdrops:
    """``with _backdrops(keep):`` — while rendering a transparent export, ``sx.background`` backdrops draw nothing
    (``keep=False``). Forked render workers inherit the setting."""

    def __init__(self, keep: bool):
        self.keep = keep

    def __enter__(self):
        self.saved = transitions.SKIP_BACKGROUND
        transitions.SKIP_BACKGROUND = not self.keep

    def __exit__(self, *exc):
        transitions.SKIP_BACKGROUND = self.saved


def _pick_frames(spec: dict, n: int) -> list:
    """The frames (1-based, of n) a stills spec asks for: ``frames`` (a list, or text such as "1,60-90:10,last"),
    else ``count`` frames spread evenly from the first to the last (default 12)."""
    raw = spec.get("frames")
    if raw is None:
        count = spec.get("count") or 12
        if isinstance(count, bool) or not isinstance(count, int) or count < 1:
            raise SplinxError(f"stills count must be a positive whole number, not {count!r}")
        count = min(count, n)
        return sorted({1 + round(i * (n - 1) / max(1, count - 1)) for i in range(count)})
    ks = parse_frames(raw, n) if isinstance(raw, str) else list(raw)
    bad = [k for k in ks if isinstance(k, bool) or not isinstance(k, int) or not 1 <= k <= n]
    if bad or not ks:
        raise SplinxError(f"stills frames must be whole numbers from 1 to {n} (the animation's frames), not {bad or raw!r}")
    return list(dict.fromkeys(ks))


def parse_frames(text: str, n: int) -> list:
    """Parse a frame selection such as "1,120,240", "1-240:30" (every 30th), "last" or "-1" into frame numbers.

    The numbers count from 1, of ``n`` frames; "-1" is the last."""
    out = []
    for part in str(text).replace(" ", "").split(","):
        if not part:
            continue
        try:
            if part == "last":
                out.append(n)
            elif part.lstrip("-").isdigit() and part.startswith("-"):
                out.append(n + 1 + int(part))
            elif "-" in part:
                rng, _, step = part.partition(":")
                a, _, b = rng.partition("-")
                a, b = int(a), (n if b == "last" else int(b))
                out.extend(range(a, b + 1, int(step or 1)))
            else:
                out.append(int(part))
        except ValueError:
            raise SplinxError(f"frames: {part!r} isn't a frame number, a range a-b[:step] or 'last'") from None
    return out


def contact_sheet(images: list, labels: list | None = None, cols: int | None = None, pad: int = 12,
                  bg: str = "#F7F5F2", ink: str = "#6B6878"):
    """Arrange images in a grid with each label under its image, as one Pillow image.

    ``cols`` defaults to a roughly square grid."""
    from PIL import Image, ImageDraw, ImageFont
    if not images:
        raise ValueError("contact_sheet: no images")
    cols = int(cols or math.ceil(math.sqrt(len(images) * images[0].height / images[0].width)))
    cols = max(1, min(cols, len(images)))
    rows = math.ceil(len(images) / cols)
    cw, ch = max(im.width for im in images), max(im.height for im in images)
    try:
        font = ImageFont.load_default(size=max(11, min(28, ch // 18)))
    except TypeError:  # Pillow < 10.1
        font = ImageFont.load_default()
    lh = (font.getbbox("0123456789 s")[3] + 8) if labels else 0
    sheet = Image.new("RGB", (pad + cols * (cw + pad), pad + rows * (ch + lh + pad)), bg)
    pen = ImageDraw.Draw(sheet)
    for i, im in enumerate(images):
        x, y = pad + (i % cols) * (cw + pad), pad + (i // cols) * (ch + lh + pad)
        sheet.paste(im, (x, y), im if im.mode == "RGBA" else None)
        if labels:
            pen.text((x, y + ch + 4), str(labels[i]), fill=ink, font=font)
    return sheet


def _frame_check() -> list:
    """The layout check's messages for the frame just drawn (none when the check can't run)."""
    try:
        return draw._check.report()
    except Exception:  # the check is advice: it never stops a recording
        return []


def _frame_texts() -> list:
    """The labels of the frame just drawn, for the motion check (none when the check can't run)."""
    try:
        from .motion import texts_of
        return texts_of(draw._check.items())
    except Exception:
        return []


def _motion_issues(texts: list, fps: float) -> dict:
    """Labels that hop or blink over the recorded frames (see splinx.anim.motion); advice, never an error."""
    try:
        from .motion import object_issues
        return object_issues(texts, fps)
    except Exception:
        return {}


def _check_report(issues: dict) -> dict:
    """``{frame: [messages]}`` → ``{"issues": [{"message", "frames": "3-5,9"}], "clean"}`` for the app's timeline
    (``check_animation`` reads it): each distinct message once, with the frames it occurs in."""
    msgs: dict = {}
    for k, ms in sorted(issues.items()):
        for m in ms:
            msgs.setdefault(m, []).append(k)
    out = [{"message": m, "frames": draw._ranges(ks)} for m, ks in msgs.items()]
    return {"issues": out[:200], "more": max(0, len(out) - 200), "clean": not out}


def _watch_parent(parent: int):
    """A render worker ends when the script that started it does. A script killed outright (the Script panel's
    Stop, a terminal's kill) gets no chance to end its pool, whose workers would render on, orphaned; each one
    watches its parent and, once it is gone, closes its engine and exits."""
    def watch():
        while os.getppid() == parent:
            time.sleep(0.5)
        proc = getattr(draw._S, "_proc", None)
        if proc is not None:
            proc.kill()
        os._exit(1)

    threading.Thread(target=watch, daemon=True, name="splinx-watch-parent").start()


def _blurred_frame(anim, s, k: int, n: int, scale: float, path: str):
    """Frame ``k`` with motion blur: ``anim.blur_samples`` moments over the shutter (ending at the frame's own time)
    drawn and rendered, averaged in premultiplied colour, written to ``path``."""
    import base64
    import io

    from PIL import Image
    t = anim.t(k, n)
    dt = 1.0 / n if anim.loop else 1.0 / max(n - 1, 1)
    m = anim.blur_samples
    acc = None
    for j in range(m):
        tj = t - anim.motion_blur * dt * (1.0 - (j + 0.5) / m)
        tj = tj % 1.0 if anim.loop else max(0.0, tj)
        r = s.ex("file.new", name=f"{anim.name}-{k}-{j}", width=anim.W, height=anim.H, units="Points", backgroundContents="transparent")
        draw._check.begin(anim.W, anim.H)
        anim.draw_frame(tj, caption_t=t)
        s.flush()
        png = base64.b64decode(s.call("ui.render", {"scale": scale, "transparent": True})["pngBase64"])
        s.ex("file.close", index=r["index"])
        a = np.asarray(Image.open(io.BytesIO(png)).convert("RGBA"), np.float32)
        pre = np.concatenate([a[..., :3] * a[..., 3:4] / 255.0, a[..., 3:4]], -1)
        acc = pre if acc is None else acc + pre
    acc /= m
    alpha = acc[..., 3:4]
    rgb = np.where(alpha > 0, acc[..., :3] * 255.0 / np.maximum(alpha, 1e-6), 0)
    out = np.concatenate([np.clip(rgb, 0, 255), np.clip(alpha, 0, 255)], -1).round().astype(np.uint8)
    Image.fromarray(out, "RGBA").save(path, compress_level=1)


def _mp4_worker(ks):
    anim, n, scale, tmp = _MP4_JOB
    # Frames are rendered by a headless engine of their own, also when the script draws in the app: the app's
    # documents are never used (or flooded) for them, and parallel workers can't close each other's.
    saved, fast = draw._S, draw._FAST_PNG
    s = draw._S = Session()
    draw._FAST_PNG = True
    try:
        for k in ks:
            path = os.path.join(tmp, f"f-{k:05d}.png")
            if anim.motion_blur > 0:
                _blurred_frame(anim, s, k, n, scale, path)
            else:
                r = s.ex("file.new", name=f"{anim.name}-{k}", width=anim.W, height=anim.H, units="Points", backgroundContents="transparent")
                draw._check.begin(anim.W, anim.H)
                anim.draw_frame(anim.t(k, n))
                s.flush()
                s.call("ui.render", {"path": path, "scale": scale, "transparent": True})
                s.ex("file.close", index=r["index"])
            if _EXPORTING:
                _progress(frame=k)
    finally:
        try:
            s.close()
        finally:
            draw._S, draw._FAST_PNG = saved, fast


# A dependency-free canvas player: crisp at any size (redraws at devicePixelRatio), smooth (interpolates between
# key frames where the path structure allows), pauses when off screen; with slides, a presentation (keys, dots).
_PLAYER = r"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>__TITLE__</title>
<style>html,body{margin:0;height:100%}body{display:grid;place-items:center}canvas{width:min(100vw,100%);max-height:100vh}
body.deck{background:#111;overflow:hidden;cursor:pointer;user-select:none}body.deck canvas{max-width:none;max-height:none}
#blank{position:fixed;inset:0;background:#000;display:none;z-index:3}
#bar{position:fixed;left:50%;bottom:10px;transform:translateX(-50%);display:flex;gap:9px;align-items:center;
padding:6px 12px;border-radius:14px;background:#0009;font:13px system-ui,sans-serif;color:#ddd;z-index:2;transition:opacity .5s}
#bar.idle{opacity:0}
#bar button{width:10px;height:10px;border-radius:50%;border:0;padding:0;background:#4a4a4a;cursor:pointer}
#bar button.seen{background:#8a8a8a}#bar button.on{background:#f2f2f2;transform:scale(1.25)}
#bar span{margin-left:6px}
#num{position:fixed;top:12px;right:16px;font:600 22px system-ui,sans-serif;color:#eee;background:#000a;padding:4px 10px;
border-radius:6px;display:none;z-index:4}
body.styled{background:var(--page)}
#sl{position:relative;background:var(--bg);overflow:hidden;box-shadow:0 20px 50px -20px #0008}
#sl canvas{position:absolute}
#sl .hd{position:absolute;left:0;right:0;top:0;height:14.2%;background:var(--band)}
#sl .hd span{position:absolute;left:5.9%;right:16%;top:50%;transform:translateY(-50%);color:var(--header);
font:italic 400 calc(var(--u)*5.6)/1.1 Palatino,"Palatino Linotype","Book Antiqua","TeX Gyre Pagella",Georgia,serif;
white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#sl .hd img,#tt img{position:absolute}
#sl .hd img{right:4.7%;height:48%;top:26%}
#sl .ft{position:absolute;left:7.8%;right:7.8%;bottom:4.2%;display:flex;justify-content:space-between;color:var(--muted);
font:calc(var(--u)*2.1) Palatino,"Palatino Linotype",Georgia,serif}
#sl .ft i{color:var(--main);font-style:normal}
#tt{position:absolute;inset:0;background:var(--bg);color:var(--ink);font-family:Palatino,"Palatino Linotype","Book Antiqua",
"TeX Gyre Pagella",Georgia,serif;display:none;z-index:1}
#tt img{left:7.8%;top:10%;height:12.8%}
#tt .rule{position:absolute;left:7.8%;top:27.2%;width:7.5%;height:.8%;background:var(--main)}
#tt .tx{position:absolute;left:7.8%;right:7.8%;top:35%}
#tt h1{margin:0;color:var(--title);font-size:calc(var(--u)*8.6);line-height:1.12;font-weight:700}
#tt h2{margin:calc(var(--u)*2.4) 0 0;color:var(--main);font-size:calc(var(--u)*4.6);font-style:italic;font-weight:400}
#tt p{margin:calc(var(--u)*4) 0 0;font-size:calc(var(--u)*3.9);font-weight:700}
#tt small{display:block;margin-top:calc(var(--u)*.8);color:var(--muted);font-size:calc(var(--u)*3.4)}</style>
</head><body><canvas id="c"></canvas>
<script>
const A = __DATA__;
const cv = document.getElementById("c"), ctx = cv.getContext("2d");
const Q = new URLSearchParams(location.search);
// ?t=0.25 shows that moment (0..1) and stops: a poster, or a deterministic check
const fixed = Q.get("t");
const S = fixed === null && A.slides && A.slides.length ? A.slides : null;
let dirty = true;
const IM = (A.images || []).map(src => { const im = new Image();
  im.onload = () => { dirty = true; if (fixed !== null) requestAnimationFrame(frame); }; im.src = src; return im; });
cv.style.aspectRatio = A.W + " / " + A.H;
const D = A.deck && A.slides && A.slides.length && fixed === null ? A.deck : null;
let box = null;
function layout() { if (!S) return;
  if (D && box) {   // the deck's 16:9 slide, the animation fitted between its header bar and footer
    const k = Math.min(innerWidth / 16, innerHeight / 9) * 0.96, bw = 16 * k, bh = 9 * k;
    box.style.width = bw + "px"; box.style.height = bh + "px"; box.style.setProperty("--u", bh / 100 + "px");
    const top = D.header ? 0.17 * bh : 0.05 * bh, bot = 0.12 * bh, aw = bw * 0.9, ah = bh - top - bot;
    const s = Math.min(aw / A.W, ah / A.H), w = Math.floor(A.W * s), h = Math.floor(A.H * s);
    cv.style.width = w + "px"; cv.style.height = h + "px";
    cv.style.left = (bw - w) / 2 + "px"; cv.style.top = top + (ah - h) / 2 + "px"; return; }
  const k = Math.min(innerWidth / A.W, innerHeight / A.H);
  cv.style.width = Math.floor(A.W * k) + "px"; cv.style.height = Math.floor(A.H * k) + "px"; }
function fit() { layout(); const r = cv.getBoundingClientRect(), d = Math.min(devicePixelRatio || 1, 3);
  cv.width = Math.max(2, Math.round(r.width * d)); cv.height = Math.max(2, Math.round(r.width * d * A.H / A.W)); dirty = true; }
new ResizeObserver(() => { fit(); if (fixed !== null) requestAnimationFrame(frame); }).observe(cv); fit();
addEventListener("resize", fit);
function paint(o, d, alpha) {
  const p = new Path2D(d);
  ctx.globalAlpha = (alpha == null ? (o.op == null ? 100 : o.op) : alpha) / 100;
  if (o.fill) { ctx.fillStyle = o.fill; ctx.fill(p); }
  if (o.stroke && o.w > 0) { ctx.strokeStyle = o.stroke; ctx.lineWidth = o.w; ctx.lineCap = o.cap || "butt";
    ctx.lineJoin = "round"; ctx.setLineDash(o.dash || []); ctx.stroke(p); }
}
function picture(i, r, a) { const im = IM[i]; if (!im || !im.complete || !im.naturalWidth) return;
  ctx.globalAlpha = (a == null ? 100 : a) / 100; ctx.imageSmoothingEnabled = !!(A.smooth && A.smooth[i]); ctx.drawImage(im, r[0], r[1], r[2], r[3]); }
function lerpD(t, a, b, u) { let s = t[0]; for (let i = 0; i < a.length; i++) s += (a[i] + (b[i] - a[i]) * u).toFixed(2) + t[i + 1]; return s; }
const lerpA = (a, b, u) => a.map((x, k) => x + (b[k] - x) * u);
function slots(L, i, j, u) {
  for (const s of L) {
    if (s.img != null || s.imgs) { picture(s.img != null ? s.img : s.imgs[i], s.r || lerpA(s.rs[i], s.rs[j], u),
      s.alpha ? s.alpha[i] + (s.alpha[j] - s.alpha[i]) * u : s.op); continue; }
    const look = s.look || s.looks[i];
    const alpha = s.alpha ? s.alpha[i] + (s.alpha[j] - s.alpha[i]) * u : null;
    const d = s.d || (s.tmpl ? lerpD(s.tmpl, s.nums[i], s.nums[j], u) : s.ds[i]);
    paint(look, d, alpha);
  }
}
let run = 0;
// pos: a key frame position, 0 .. n - 1 (fractional)
function draw(pos) {
  const n = A.n, i = Math.max(0, Math.min(n - 1, Math.floor(pos))), u = pos - i;
  const j = A.loop ? (i + 1) % n : Math.min(i + 1, n - 1);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  if (A.bg) { ctx.fillStyle = A.bg; ctx.fillRect(0, 0, cv.width, cv.height); }
  else if (S) { ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, cv.width, cv.height); } else ctx.clearRect(0, 0, cv.width, cv.height);
  ctx.setTransform(cv.width / A.W, 0, 0, cv.height / A.H, 0, 0);
  if (A.frames) { for (const o of A.frames[i]) { if (o.img != null) picture(o.img, o.r, o.op); else paint(o, o.d); } return; }
  if (A.slots) return slots(A.slots, i, j, u);
  const R = A.runs;
  if (!(R[run].a <= i && i <= R[run].b)) run = Math.max(0, R.findIndex(r => r.a <= i && i <= r.b));
  const r = R[run], jj = j >= r.a && j <= r.b ? j : i;
  slots(r.slots, i - r.a, jj - r.a, jj === i ? 0 : u);
}
const posOf = sec => A.loop ? ((sec / A.duration * A.n) % A.n + A.n) % A.n : Math.max(0, Math.min(A.n - 1, sec / A.duration * (A.n - 1)));
let visible = true;
new IntersectionObserver(([e]) => { visible = e.isIntersecting; }).observe(cv);
// ---- slides: each plays on a click and holds its end (a loop slide repeats its span)
let k = 0, phase = "held", t0 = 0, p0 = 0, typed = "";
const seen = new Set();
function sec(now) {
  if (phase !== "playing") return p0;
  const s = S[k]; let t = p0 + (now - t0) / 1000;
  if (t >= s.end) {
    if (s.loop && s.end > s.start) t = s.start + (t - s.start) % (s.end - s.start);
    else { t = s.end; phase = "held"; p0 = t; }
  }
  return t;
}
// how: "play" from its start, "hold" at its end (a loop slide plays on), "ready" at its start, waiting for a click
function go(i, how) {
  k = Math.max(0, Math.min(S.length - 1, i)); const s = S[k];
  if (how === "ready") { phase = "ready"; p0 = s.start; }
  else if (how === "hold" && !s.loop) { phase = "held"; p0 = s.end; }
  else { phase = "playing"; p0 = s.start; t0 = performance.now(); }
  seen.add(k); dirty = true; bar();
  try { history.replaceState(null, "", "?slide=" + (k + 1)); } catch (e) { /* file:// in some browsers */ }
}
let titled = false;
const tt = document.createElement("div"), hdText = document.createElement("span"), ftL = document.createElement("span"),
  ftR = document.createElement("span");
function showTitle(on) { titled = on; tt.style.display = on ? "block" : "none"; if (on) { phase = "ready"; p0 = S[0].start; k = 0; dirty = true; bar(); } }
function next() {
  if (titled) { showTitle(false); go(0, "play"); return; }
  if (phase === "ready") go(k, "play");
  else if (phase === "playing" && !S[k].loop) { phase = "held"; p0 = S[k].end; dirty = true; }
  else if (k < S.length - 1) go(k + 1, "play");
}
function back() { if (k > 0) go(k - 1, "hold"); else if (D && D.title_slide && phase === "ready" && !titled) showTitle(true); else go(0, "ready"); }
const blank = document.createElement("div"), num = document.createElement("div"), dots = document.createElement("div");
let idle = 0;
function bar() {
  dots.querySelectorAll("button").forEach((b, i) => { b.className = i === k ? "on" : seen.has(i) ? "seen" : ""; });
  dots.lastChild.textContent = (k + 1) + " / " + S.length;
  if (D) { hdText.textContent = S[k].label; ftR.textContent = D.numbers ? (titled ? "" : (k + 1) + " / " + S.length) : ""; }
  wake();
}
function wake() { dots.classList.remove("idle"); clearTimeout(idle); idle = setTimeout(() => dots.classList.add("idle"), 2500); }
function full() { if (document.fullscreenElement) document.exitFullscreen(); else document.documentElement.requestFullscreen().catch(() => {}); }
if (S && D) {   // styled like the Beamer deck: palette, header bar with the slide's label and logo, footer, title slide
  const P = D.palette, root = document.documentElement.style;
  for (const r in P) root.setProperty("--" + r, P[r]);
  root.setProperty("--page", D.theme === "dark" ? "#000" : "#e9e8ee");
  box = document.createElement("div"); box.id = "sl"; cv.replaceWith(box); box.appendChild(cv);
  const esc = t => String(t).replace(/[&<>]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]);
  if (D.header) { const hd = document.createElement("div"); hd.className = "hd"; hd.appendChild(hdText);
    if (D.logo) { const im = document.createElement("img"); im.src = D.logo; im.alt = ""; hd.appendChild(im); }
    box.appendChild(hd); }
  const ft = document.createElement("div"); ft.className = "ft";
  ftL.innerHTML = esc(D.footer).split(" • ").join(" <i>&bull;</i> "); ft.append(ftL, ftR); box.appendChild(ft);
  tt.id = "tt";
  tt.innerHTML = (D.title_logo ? '<img alt="" src="' + D.title_logo + '">' : "") + '<div class="rule"></div><div class="tx"><h1>' + esc(D.title) +
    "</h1>" + (D.subtitle ? "<h2>" + esc(D.subtitle) + "</h2>" : "") + (D.presenter ? "<p>" + esc(D.presenter) + "</p>" : "") +
    (D.meta ? "<small>" + esc(D.meta) + "</small>" : "") + "</div>";
  box.appendChild(tt);
  tt.addEventListener("click", next);
  addEventListener("resize", layout);
}
if (S) {
  document.body.className = D ? "deck styled" : "deck"; layout();
  blank.id = "blank"; num.id = "num"; dots.id = "bar";
  S.forEach((s, i) => { const b = document.createElement("button"); b.title = (i + 1) + ". " + s.label; b.setAttribute("aria-label", b.title);
    b.onclick = e => { e.stopPropagation(); go(i, "hold"); }; dots.appendChild(b); });
  dots.appendChild(document.createElement("span"));
  document.body.append(blank, num, dots);
  cv.addEventListener("click", next);
  cv.addEventListener("contextmenu", e => { e.preventDefault(); back(); });
  addEventListener("mousemove", wake);
  addEventListener("keydown", e => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const key = e.key;
    if (/^[0-9]$/.test(key)) { typed = (typed + key).slice(-4); num.textContent = typed; num.style.display = "block"; return; }
    if (typed && (key === "Enter" || key === "Escape" || key === "Backspace")) {
      if (key === "Enter" && +typed > 0) go(+typed - 1, "hold");
      typed = key === "Backspace" ? typed.slice(0, -1) : ""; num.textContent = typed; num.style.display = typed ? "block" : "none";
      e.preventDefault(); return; }
    if (["ArrowRight", "ArrowDown", " ", "PageDown", "Enter", "n", "N"].includes(key)) next();
    else if (["ArrowLeft", "ArrowUp", "PageUp", "Backspace", "p", "P"].includes(key)) back();
    else if (key === "Home") go(0, "ready");
    else if (key === "End") go(S.length - 1, "hold");
    else if (key === "f" || key === "F") full();
    else if (key === "b" || key === "B" || key === ".") blank.style.display = blank.style.display === "block" ? "none" : "block";
    else return;
    e.preventDefault();
  });
  const want = parseInt(Q.get("slide"), 10);
  if (want > 0) go(want - 1, "hold"); else if (D && D.title_slide) showTitle(true); else go(0, "play");
  window.deck = { next, back, go, get slide() { return k + 1; }, get phase() { return phase; }, get count() { return S.length; },
    get title() { return titled; } };
}
function frame(now) {
  if (fixed === null) requestAnimationFrame(frame);
  if (fixed !== null) { const tt = Math.max(0, Math.min(1, +fixed)); draw(A.loop ? tt * A.n % A.n : tt * (A.n - 1)); return; }
  if (S) { if (phase !== "playing" && !dirty) return; dirty = false; draw(posOf(sec(now))); return; }
  if (!visible) return;
  const n = A.n;
  draw(A.loop ? ((now / 1000) / A.duration * n) % n : Math.min(n - 1, ((now / 1000) % (A.duration + 1)) / A.duration * (n - 1)));
}
requestAnimationFrame(frame);
</script></body></html>
"""


# Last: draw imports this module at its end, so either can be imported first.
from .. import draw  # noqa: E402
from . import timeline as transitions  # noqa: E402
