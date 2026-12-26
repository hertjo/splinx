"""Documents, frames, shapes, LaTeX labels and plots for drawing figures with Splinx.

This is the module most scripts start from, imported as ``sx``: it opens a document or an animation, draws shapes
and labels into it, and writes the PDF. The other blocks of the package (plots, geometry, animation, decks) build
on its primitives and its engine session, and many of their helpers are re-exported here.

The names follow the figure helpers this replaces (``doc``, ``frames``, ``single``, ``paint``, ``poly``,
``multi``, ``circle``, ``dots``, ``rect``, ``opacity``, ``tex``, ``texw``, ``arrow``, ``image``, ``cmap``,
``Plot``, ``legend``), so a figure script ports by changing its import. What changed underneath:

* every shape is one queued engine call carrying its own ``appearance`` (fill, stroke, width, dash, opacity): no
  selection, no paint state in the engine. ``paint(...)`` sets the Python-side default for the shapes that follow,
  and every primitive also takes ``fill=``, ``stroke=``, ``width=``, ``dash=``, ``cap=``, ``opacity=``;
* a whole frame goes to the engine as one batch, on a headless engine by default (no window, no frame waits);
* ``frames(..., workers=N)`` renders frames in N processes, each with its own engine.

Primitives return a :class:`~splinx.client.Pending`; ``opacity(handle, pct)`` sets the opacity of a shape that
hasn't been sent yet without another call.
"""
from __future__ import annotations

import base64
import hashlib
import io
import json
import multiprocessing as mp
import os
import subprocess
import time
from contextlib import contextmanager

import numpy as np

from . import check as _check
from . import scratch
from .help import help  # noqa: A004 - sx.help()
from .palette import Palette, style_profile
from .client import SplinxError, Pending, Session, _origin, find_cli
from .params import checkbox, color, param, slider
from . import tex as _tex
from .tex import render, xform

__all__ = [
    "OUT", "INK", "MUTED", "HAIR", "ink", "label_size", "type_scale", "glow_effect", "glow_effects", "effect", "SEQ", "DIV", "session", "use", "doc", "frames", "single", "paint", "style",
    "poly", "multi", "line", "polyline", "circle", "dot", "dots", "rect", "attach_to_path", "markers_along", "path_info", "opacity", "tex", "texw", "arrow", "image", "cmap", "Plot", "legend",
    "gradient", "check", "check_layout", "safe_areas", "interactive", "svg_scripts", "sheet", "QUIET", "INCREMENTAL", "quick", "help", "texbox", "tex_row", "Palette", "use_palette", "style_profile", "Anim", "profile",
    "Scene3D", "Camera", "camera_path", "orbit", "nice_ticks", "colorbar", "Broken", "splats", "live", "param",
    "slider", "checkbox", "color", "EASINGS", "ease", "squish", "Sequence", "sequence", "play", "wait", "add", "remove", "background", "inset", "sound", "voiceover", "audio_duration", "narrator", "speak", "pronounce", "effect_sound", "at_word",
    "Animate", "Transform", "morph", "capture", "Drawing", "lerp_color", "key", "FadeIn", "FadeOut", "Write",
    "MoveAlongPath", "Indicate", "MoveTo", "Create", "Uncreate", "Unwrite", "Grow", "GrowArrow", "SpinIn", "Shrink", "Rotate", "Scale", "PassingFlash", "Wiggle", "Flash", "Broadcast", "FocusOn", "Cycle", "Swap", "ChangeSpeed", "Type", "Value", "decimal", "PlotLine", "PlotArea", "Riemann", "Warp",
    "ApplyMatrix", "ApplyComplex", "Homotopy", "TracedPath", "Circumscribe", "CrossFade", "brace", "surround",
    "part", "vector_field", "underline", "cross", "backdrop", "Blink", "svg", "tikz", "TikzFigure", "tikz_examples", "export_tikz", "union", "intersection", "difference", "exclusion", "Flow", "Graph", "code", "matrix", "entry", "Table", "NumberLine", "polygon", "star", "ellipse", "arc", "sector", "annulus", "angle", "group", "shift", "scale", "rotate", "move_to", "next_to", "align_to", "to_edge", "arrange", "grid",
    "Wave", "Together", "Lagged", "Chain", "CameraMove", "camera", "view", "Camera3D",
    "bibliography", "cite", "references", "citations", "connect", "layout", "quick_settings", "raster_scale",
    "molecule", "Molecule", "read_xyz", "read_sdf", "read_pdb", "Unfold", "reaction", "Reaction", "curly", "Curly", "textbook", "Mechanism",
]

OUT = "figs"
QUIET = False  # True: no "wrote …" lines (layout reports still print)
INCREMENTAL = True  # skip frames whose drawing calls haven't changed since their PDF was written

# Quick previews (see :func:`quick`): the settings sx.quick() set (None: as $SPLINX_QUICK says; False: off).
_QUICK: dict | bool | None = None
QUICK_ENV = "SPLINX_QUICK"
QUICK_DEFAULT = {"stride": 3, "scale": 0.5}
# Pixels per pt of rasters drawn now relative to full (below 1 while a quick preview records).
_RASTER_SCALE = 1.0


def _quick_spec(v) -> dict | None:
    """``True`` / ``"1"`` (the defaults), a stride (``4``, ``"4"``), ``"stride=4,scale=0.5"``, a JSON object or a
    dict → ``{"stride", "scale"}``; ``False`` / ``""`` / ``"0"`` / None → None."""
    if v is None or v is False:
        return None
    if isinstance(v, str):
        t = v.strip().lower()
        if t in ("", "0", "false", "off", "no"):
            return None
        if t in ("1", "true", "on", "yes"):
            return dict(QUICK_DEFAULT)
        if t.startswith("{"):
            v = json.loads(t)
        elif "=" in t:
            v = dict(kv.split("=", 1) for kv in t.replace(";", ",").split(",") if kv.strip())
        else:
            v = {"stride": t}
    elif v is True:
        return dict(QUICK_DEFAULT)
    elif isinstance(v, (int, float)):
        v = {"stride": v}
    if not isinstance(v, dict):
        raise ValueError(f"quick: True, a stride or {{'stride', 'scale'}}, not {v!r}")
    out = dict(QUICK_DEFAULT)
    for k, val in v.items():
        k = str(k).strip()
        if k not in out:
            raise ValueError(f"quick: unknown option {k!r} (stride, scale)")
        out[k] = float(val)
    stride, scale = int(round(out["stride"])), out["scale"]
    if not 1 <= stride <= 100:
        raise ValueError(f"quick: stride is a whole number from 1 to 100, not {out['stride']}")
    if not 0.05 <= scale <= 1:
        raise ValueError(f"quick: scale is from 0.05 to 1, not {scale}")
    return {"stride": stride, "scale": float(scale)}


def quick(stride=True, scale: float | None = None) -> dict | None:
    """Switch quick previews on or off, for checking a layout fast.

    While on, :meth:`Anim.preview` records only every ``stride``-th frame (the timeline shows the whole duration,
    choppier, its spans labelled "quick"), rasters (domain colourings, the Riemann sphere, Scene3D images) are
    drawn at ``scale`` times their resolution, and the script's own exports (mp4(), gif(), web(), …) write
    nothing. Then run once without it for the real thing.

    ``sx.quick()`` (every 3rd frame, rasters at half resolution), ``sx.quick(4, scale=0.25)``, ``sx.quick(False)``
    (off, whatever the environment says). Without a call, ``$SPLINX_QUICK`` decides: ``1``, a stride (``4``) or
    ``stride=4,scale=0.5`` (the MCP ``script_run`` tool sets it for ``quick: true``). Returns the settings now."""
    global _QUICK
    if stride is False or stride is None:
        _QUICK = False
    else:
        spec = _quick_spec(True if stride is True else {"stride": stride})
        if scale is not None:
            spec = _quick_spec({**spec, "scale": scale})
        _QUICK = spec
    return quick_settings()


def quick_settings() -> dict | None:
    """The quick preview settings in force (``{"stride", "scale"}``), or None for full previews."""
    if _QUICK is False:
        return None
    if isinstance(_QUICK, dict):
        return dict(_QUICK)
    return _quick_spec(os.environ.get(QUICK_ENV))


def raster_scale() -> float:
    """The resolution of rasters drawn now, relative to full.

    It is 1, or the quick preview's ``scale`` while it records."""
    return _RASTER_SCALE
_STATS = {"drawn": 0, "skipped": 0}
_PALETTE: Palette | None = None


def use_palette(pal: Palette | None):
    """Make the SVGs written from now on follow a web page's light and dark theme through this palette.

    SVGs written by ``doc(..., svg=True)`` map the palette's colours to ``var(--c-<name>)`` and its ink to
    ``currentColor``."""
    global _PALETTE
    _PALETTE = pal
INK, MUTED, HAIR = "#1F1F1F", "#6B6878", "#D9D6E0"
# the same roles on a dark background
INK_DARK, MUTED_DARK, HAIR_DARK = "#ECEAF6", "#A9A6BD", "#3A3860"
SEQ = [(0, "#FFFFFF"), (0.35, "#C9C6FF"), (0.7, "#6B67EE"), (1, "#29377F")]  # paper, lilac, violet, navy
DIV = [(0, "#2F6690"), (0.5, "#F7F5F2"), (1, "#7A3EB1")]  # steel blue, paper, violet

_S: Session | None = None
_STYLE: dict = {"fill": None, "stroke": INK, "width": 1.0, "dash": None, "cap": "round"}


# ---------------------------------------------------------------- the engine
def session() -> Session:
    """Return this process's engine, made on first use.

    It is the desktop app when ``$SPLINX_PORT`` names its control port (the app's Script panel sets it), else a
    headless ``splinx-cli serve`` of its own."""
    global _S
    if _S is None or getattr(_S, "closed", False):
        # (A session closed by hand is replaced too: drawing into it would fail.)
        port = os.environ.get("SPLINX_PORT", "").strip()
        if port:
            try:
                number = int(port)
            except ValueError:
                raise SplinxError(f"SPLINX_PORT must be a port number, not {port!r}") from None
            _S = Session.connect(number)
        else:
            _S = Session()
    return _S


def live() -> bool:
    """Tell whether the script runs in live mode, drawing into an open document of the app.

    Live mode is ``$SPLINX_LIVE=1`` with ``$SPLINX_PORT``, as the app's Script panel runs scripts. In it :func:`doc`
    and :func:`single` draw into an open document of the app named after the figure, replacing what it holds,
    and leave it open, so running the script again updates the figure in place."""
    return os.environ.get("SPLINX_LIVE") == "1" and bool(os.environ.get("SPLINX_PORT", "").strip())


def _live_document(s: Session, name: str, W: float, H: float, clear: bool = True):
    """The index of the app's document ``name`` made ready to draw into again (everything on it deleted, its
    view kept; ``clear=False``: only made active), or a new one. A document of another size is replaced."""
    def ex(command, **params):
        r = s._send("engine.execute", {"command": command, "params": params})
        if not r.get("ok"):
            raise SplinxError(f"{command} {params} failed: {r.get('error')}")
        return r.get("result")

    for d in ex("document.list") or []:
        if d.get("name") != name or d.get("path"):
            continue
        same = abs((d.get("width") or 0) - W) < 1e-6 and abs((d.get("height") or 0) - H) < 1e-6
        if not same:
            ex("file.close", index=d["index"])
            break
        ex("document.activate", index=d["index"])
        if not clear:
            return d["index"]
        ex("select.all")
        # Nothing selected (an empty document): nothing to delete.
        r = s._send("engine.execute", {"command": "edit.clear", "params": {}})
        if not r.get("ok") and "select" not in str(r.get("error", "")).lower():
            raise SplinxError(f"edit.clear failed: {r.get('error')}")
        return d["index"]
    return ex("file.new", name=name, width=W, height=H, units="Points", backgroundContents="transparent")["index"]


def _live_target(s: Session, name: str, W: float, H: float) -> int | None:
    """The id of the app's document ``name`` (made active, as by :func:`_live_document` with ``clear=False``), for
    requests to name it with ``doc``: an animation recording into it keeps to it whichever tab is active."""
    index = _live_document(s, name, W, H, clear=False)
    r = s._send("engine.execute", {"command": "document.list", "params": {}})
    for d in (r.get("result") or []) if r.get("ok") else []:
        if d.get("index") == index:
            return d.get("doc")
    return None


def _document_open(s: Session, doc) -> bool:
    """Document ``doc`` (an id) is still open in the app."""
    r = s._send("engine.execute", {"command": "document.list", "params": {}})
    return any(d.get("doc") == doc for d in (r.get("result") or []) if r.get("ok"))


def use(s: Session):
    """Draw with ``s`` from now on (e.g. ``use(Session.connect(7980))`` to watch in the desktop app)."""
    global _S
    _S = s


# ---------------------------------------------------------------- documents
_ENGINE_STAMP = None


def _engine_stamp() -> str:
    """Changes when the package or the engine binary does, so cached frames are redrawn after an upgrade."""
    global _ENGINE_STAMP
    if _ENGINE_STAMP is None:
        from . import __version__
        try:
            cli = find_cli()
            _ENGINE_STAMP = f"{__version__}|{os.path.getmtime(cli)}"
        except (OSError, FileNotFoundError):
            _ENGINE_STAMP = __version__
    return _ENGINE_STAMP


def _key(W, H, queue) -> str:
    calls = [p.params for p in queue]
    blob = json.dumps([_engine_stamp(), W, H, calls], sort_keys=True, default=str, separators=(",", ":"))
    return hashlib.sha1(blob.encode()).hexdigest()


def _stamp_path(folder: str, name: str) -> str:
    return os.path.join(folder, ".splinx", f"{name}.sha1")


# (W, H) of the figure doc() is drawing, else None; the background sx.background gave it (or the frame being drawn)
_DOC_SIZE: tuple[float, float] | None = None
_BG: str | None = None


def type_scale() -> float:
    """Return how much default label and tick sizes grow on the canvas being drawn.

    The factor is 1 on a figure up to 300 pt on its short side (a paper's) and grows in proportion beyond it (a
    960 by 540 video: 1.8), so labels read at the canvas's own size. Sizes given explicitly are kept as given."""
    c = _check._canvas
    return max(1.0, min(c) / 300.0) if c else 1.0


def label_size(size: float | None = None, base: float = 6.5) -> float:
    """Return the default size of axis numbers, axis names and legend labels.

    It is ``size`` when given, else ``base`` pt (6.5 for axis numbers) grown by :func:`type_scale`."""
    return base * type_scale() if size is None else size


def _dark(color: str | None) -> bool:
    """Whether ``color`` (a hex) is dark enough that ink on it should be light."""
    if not color or not color.startswith("#") or len(color) < 7:
        return False
    r, g, b = (int(color[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b < 0.45


def ink(col: str | None = None) -> tuple[str, str, str]:
    """Return the ink, muted and hairline colours for axes and labels.

    The ink is ``col`` if given, else :data:`INK` and its kin, or their light versions on a dark
    :func:`background`."""
    ink_, muted, hair = (INK_DARK, MUTED_DARK, HAIR_DARK) if _dark(_BG) else (INK, MUTED, HAIR)
    return (col, col, hair) if col else (ink_, muted, hair)


def _static_background(color: str) -> Pending:
    """A backdrop of ``color`` over the whole figure being drawn, under everything in it (whenever it is called):
    :func:`background` in a still figure. Not a layout item, so the check doesn't report what stands on it."""
    global _BG
    W, H = _DOC_SIZE
    _BG = color
    s = session()
    p = s.queue("shape.rectangle", x=0, y=0, width=W, height=H, radius=0, appearance=_look(fill=color, stroke=None))
    if s.prelude is not None:  # nothing sent yet: it goes first
        s._queue.insert(0, s._queue.pop())
    else:  # part of the figure is already drawn: put it behind
        s.ex("select.set", ids=[p.id])
        s.ex("object.arrange.sendToBack")
        s.ex("select.none")
    return p


@contextmanager
def doc(name: str, W: float, H: float, out: str | None = None, incremental: bool | None = None, svg: bool = False,
        _reuse: bool = True):
    """Open a document of ``W`` by ``H`` pt whose PDF is written to ``<out>/<name>.pdf`` on exit.

    ``out`` defaults to :data:`OUT`.

    The engine document is created only when something is sent. With ``incremental`` (default
    :data:`INCREMENTAL`), a frame whose drawing calls hash the same as when its PDF was last written is not sent
    at all (frames that place images or read results back are always drawn).
    ``svg=True`` also writes ``<name>.svg`` (themed through :func:`use_palette` when a palette is set).
    In :func:`live` mode it draws into the app's document ``name`` (reused, its contents replaced) and leaves it
    open; the PDF is written all the same.
    """
    global _DOC_SIZE, _BG
    s = session()
    _check.begin(W, H)
    outer, _DOC_SIZE = _DOC_SIZE, (W, H)
    outer_bg, _BG = _BG, None
    folder = out or OUT
    path = os.path.join(folder, f"{name}.pdf")
    keep = _reuse and live()
    state = {"index": None}

    def create():
        if keep:
            state["index"] = _live_document(s, name, W, H)
            return
        r = s._send("engine.execute", {"command": "file.new", "params": {
            "name": name, "width": W, "height": H, "units": "Points", "backgroundContents": "transparent"}})
        if not r.get("ok"):
            raise SplinxError(f"file.new {name} failed: {r.get('error')}")
        state["index"] = r["result"]["index"]

    s.prelude = create
    try:
        yield
        # Live: always drawn (the app's document was emptied for it).
        inc = (INCREMENTAL if incremental is None else incremental) and not keep
        key = _key(W, H, s._queue) if inc and state["index"] is None else None
        if key and svg:
            key += f"|svg|{sorted(_PALETTE._colors.items()) if _PALETTE else None}"
        stamp = _stamp_path(folder, name)
        done = os.path.exists(path) and (not svg or os.path.exists(os.path.join(folder, f"{name}.svg")))
        if key and done and os.path.exists(stamp) and open(stamp).read() == key:
            s._queue.clear()
            _STATS["skipped"] += 1
        else:
            s._run_prelude()
            s.flush()
            data = s.ex("document.export", format="pdf")
            os.makedirs(folder, exist_ok=True)
            with open(path, "wb") as fh:
                fh.write(base64.b64decode(data["dataBase64"]))
            if svg:
                text = base64.b64decode(s.ex("document.export", format="svg")["dataBase64"]).decode()
                if _PALETTE is not None:
                    text = _PALETTE.themed_svg(text)
                with open(os.path.join(folder, f"{name}.svg"), "w") as fh:
                    fh.write(text)
            if key:
                os.makedirs(os.path.dirname(stamp), exist_ok=True)
                with open(stamp, "w") as fh:
                    fh.write(key)
            _STATS["drawn"] += 1
    finally:
        _DOC_SIZE, _BG = outer, outer_bg
        s.prelude = None
        s._queue.clear()
        if state["index"] is not None and keep:
            # The figure stays open in the app, without a selection showing on it, and without unsaved changes:
            # the script and the PDF keep it (quitting doesn't ask about it, Data Recovery keeps no copy).
            s._send("engine.execute", {"command": "select.none", "params": {}})
            s._send("engine.execute", {"command": "document.markSaved", "params": {}})
        elif state["index"] is not None:
            s.ex("file.close", index=state["index"])


def check(scale: float = 1.0, min_pt: float = 4.5, lines: bool = True, engine: bool = False) -> list[str]:
    """Layout messages for the document being drawn (see :mod:`splinx.check`); call it inside ``draw``.

    ``engine=True`` has the engine check the document's objects instead (:func:`check_layout`)."""
    return _check.report(scale=scale, min_pt=min_pt, lines=lines, engine=engine)


def check_layout(ids=None, artboard: int | None = None, min_pt: float = 4.5, scale: float = 1.0) -> list[dict]:
    """Check the layout of the open document in the engine (View › Check Layout) and return its issues.

    It looks at the document's objects, however they were drawn (by this script, by hand in the app, by engine
    commands), with labels measured by their glyphs and lines by their curves. Text this library draws as glyph
    outlines (:func:`tex` outside the app's Script panel, :func:`splinx.plaintext.text`) is tagged with its text, so it
    counts as a label too. Each issue is ``{"kind", "message",
    "ids", "bounds", "lines"?}``; the kinds are those of :func:`check` (overlap, off-canvas, crossed, covered, tiny,
    empty). ``ids``: only issues involving these objects; ``artboard``: only objects on that artboard; ``min_pt``:
    the smallest label size as shown at ``scale``. An object whose Attributes note or name holds ``lint-ok`` is left
    out. ``[check.format_issue(i) for i in issues]`` gives :func:`check`'s messages."""
    return _check.engine_issues(session(), ids=ids, artboard=artboard, min_pt=min_pt, scale=scale)


def _check_opts(check) -> dict | None:
    if not check:
        return None
    return dict(check) if isinstance(check, dict) else {}


def _print_issues(name: str, by_frame: dict):
    """One line per distinct message, with the frames it occurs in."""
    msgs: dict[str, list] = {}
    for k, ms in sorted(by_frame.items()):
        for m in ms:
            msgs.setdefault(m, []).append(k)
    if not msgs:
        print(f"check {name}: clean", flush=True)
        return
    print(f"check {name}: {len(msgs)} issue{'s' if len(msgs) > 1 else ''}", flush=True)
    for m, ks in msgs.items():
        where = "" if ks == [None] else f"[frame{'s' if len(ks) > 1 else ''} {_ranges(ks)}] "
        print(f"  {where}{m}", flush=True)


def _ranges(ks) -> str:
    ks = sorted(k for k in ks if k is not None)
    out, i = [], 0
    while i < len(ks):
        j = i
        while j + 1 < len(ks) and ks[j + 1] == ks[j] + 1:
            j += 1
        out.append(str(ks[i]) if i == j else f"{ks[i]}-{ks[j]}")
        i = j + 1
    return ",".join(out)


def single(name: str, W: float, H: float, draw, out: str | None = None, check=False):
    """Draw one figure with ``draw()`` and write it as a PDF.

    ``check=True`` (or a dict of :func:`check` options) prints a layout report."""
    t = time.time()
    opts = _check_opts(check)
    issues = {}
    before = dict(_STATS)
    with doc(name, W, H, out):
        draw()
        if opts is not None:
            issues[None] = _check.report(**opts)
    if not QUIET:
        same = _STATS["skipped"] > before["skipped"]
        print(f"wrote {name} ({'unchanged' if same else f'{time.time() - t:.1f}s'})", flush=True)
    if opts is not None:
        _print_issues(name, issues)
    return issues.get(None)


_JOB = None  # (name, W, H, draw, out) of the running frames(): forked workers inherit it, so draw is never pickled


def _frames_worker(ks):
    """Draw frames ``ks`` with an engine of their own, closed afterwards. The session drawn with before comes back:
    none in the main process (the next figure starts a fresh engine), the parent's in a forked worker."""
    global _S
    saved, _S = _S, None  # a fresh engine in this process
    try:
        return _frames_inline(ks)
    finally:
        try:
            if _S is not None:
                _S.close()
        finally:
            _S = saved


def _frames_inline(ks):
    name, W, H, draw, out, opts = _JOB
    issues = {}
    before = dict(_STATS)
    for k in ks:
        # Frames never stay open in the app (live mode keeps single figures only).
        with doc(f"{name}-{k}", W, H, out, _reuse=False):
            draw(k)
            if opts is not None:
                issues[k] = _check.report(**opts)
    return issues, _STATS["drawn"] - before["drawn"], _STATS["skipped"] - before["skipped"]


def frames(name: str, n: int, W: float, H: float, draw, out: str | None = None, workers: int = 1, check=False):
    """Draw an animation as numbered PDFs, ``<name>-1.pdf`` to ``<name>-n.pdf``.

    ``draw(k)`` draws frame ``k`` (1-based) from scratch.

    ``workers`` above 1 renders the frames in that many processes (forked, so ``draw`` may be a closure), each with
    its own engine.
    ``check=True`` (or a dict of :func:`check` options) prints one line per distinct layout issue with the frames it
    occurs in, and returns ``{frame: [messages]}``.
    """
    global _JOB
    t = time.time()
    opts = _check_opts(check)
    _JOB = (name, W, H, draw, out, opts)
    issues: dict = {}
    drawn = skipped = 0
    try:
        if workers <= 1 or n <= 1:
            issues, drawn, skipped = _frames_worker(range(1, n + 1)) if _S is None else _frames_inline(range(1, n + 1))
        else:
            workers = min(workers, n)
            chunks = [list(range(1 + i, n + 1, workers)) for i in range(workers)]
            ctx = mp.get_context("fork")
            with ctx.Pool(workers) as pool:
                for part, d, sk in pool.map(_frames_worker, chunks):
                    issues.update(part)
                    drawn += d
                    skipped += sk
    finally:
        _JOB = None
    if not QUIET:
        parts = [f"{drawn} drawn"] + ([f"{skipped} unchanged"] if skipped else [])
        parts += [f"{time.time() - t:.1f}s"] + ([f"{workers} workers"] if workers > 1 else [])
        print(f"wrote {name}: {n} frames ({', '.join(parts)})", flush=True)
    if opts is not None:
        _print_issues(name, issues)
        return issues
    return None


# ---------------------------------------------------------------- contact sheets
def sheet(name: str, frames=None, out: str | None = None, dpi: int = 60, cols: int | None = None, path: str | None = None) -> str:
    """Write one small PNG of chosen frames of an animation, each tile labelled with its frame number.

    The frames are read from ``<out>/<name>-k.pdf`` (or ``<name>.pdf``); this is a cheap way to look at an
    animation. ``frames``: frame numbers (negative counts from the end; default first, middle, last). Returns the
    PNG's path (default ``<out>/<name>-sheet.png``)."""
    from PIL import Image, ImageDraw

    folder = out or OUT
    have = {}
    for f in os.listdir(folder):
        if f.startswith(name + "-") and f.endswith(".pdf") and f[len(name) + 1:-4].isdigit():
            have[int(f[len(name) + 1:-4])] = os.path.join(folder, f)
    if not have and os.path.exists(os.path.join(folder, f"{name}.pdf")):
        have = {1: os.path.join(folder, f"{name}.pdf")}
    if not have:
        raise FileNotFoundError(f"no {name}-*.pdf or {name}.pdf in {folder}")
    ks = sorted(have)
    if frames is None:
        frames = [ks[0], ks[len(ks) // 2], ks[-1]]
    pick = []
    for k in frames:
        k = ks[k] if k < 0 else k
        if k in have and k not in pick:
            pick.append(k)
    tiles = []
    with scratch.tempdir() as tmp:
        for k in pick:
            stem = os.path.join(tmp, str(k))
            try:
                subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", have[k], stem], check=True, capture_output=True)
            except FileNotFoundError:
                raise RuntimeError("sheet() needs pdftoppm (poppler)") from None
            art = Image.open(stem + ".png").convert("RGB")
            im = Image.new("RGB", (art.width, art.height + 14), (238, 238, 238))
            im.paste(art, (0, 14))
            ImageDraw.Draw(im).text((4, 1), f"frame {k}", fill=(150, 0, 0))
            tiles.append(im)
    cols = cols or min(len(tiles), 3)
    rows = (len(tiles) + cols - 1) // cols
    tw, th = max(t.width for t in tiles), max(t.height for t in tiles)
    canvas = Image.new("RGB", (cols * tw + (cols - 1) * 4, rows * th + (rows - 1) * 4), (255, 255, 255))
    for i, t in enumerate(tiles):
        canvas.paste(t, ((i % cols) * (tw + 4), (i // cols) * (th + 4)))
    path = path or os.path.join(folder, f"{name}-sheet.png")
    canvas.save(path)
    if not QUIET:
        print(f"sheet {name}: frames {', '.join(map(str, pick))} -> {path}", flush=True)
    return path


# ---------------------------------------------------------------- appearance
def paint(fill=None, stroke=None, weight=1.0, dash=None, cap="round"):
    """Set the look of the shapes drawn next (Python-side; the engine keeps no paint state)."""
    _STYLE.update(fill=fill, stroke=stroke, width=weight, dash=dash, cap=cap)


@contextmanager
def style(**kw):
    """Change the default look of shapes for the duration of a ``with`` block.

    For example ``with style(stroke=BLUE, width=2): ...``."""
    saved = dict(_STYLE)
    _STYLE.update(kw)
    try:
        yield
    finally:
        _STYLE.clear()
        _STYLE.update(saved)


def _look(fill=..., stroke=..., width=..., dash=..., cap=..., opacity=None, glow=None, shadow=None, blur=None,
          effects=None) -> dict:
    st = dict(_STYLE)
    for k, v in (("fill", fill), ("stroke", stroke), ("width", width), ("dash", dash), ("cap", cap)):
        if v is not ...:
            st[k] = v
    ap = {"fill": st["fill"] or None, "stroke": st["stroke"] or None}
    if st["stroke"]:
        ap.update(width=st["width"], cap=st["cap"], join="round", dash=st["dash"])
    if opacity is not None:
        ap["opacity"] = opacity
    fx = [effect(e) for e in (effects or [])] + _effects(glow, shadow, blur, ap)
    if fx:
        ap["effects"] = fx
    return ap


def effect(spec, **params) -> dict:
    """Build a live effect for a shape's ``effects=[…]``.

    ``sx.effect("distort.roughen", size=4)`` is the same as ``("distort.roughen", {"size": 4})``; a bare id such as
    ``"stylize.feather"`` or a dict ``{"effect": …, "params": {…}}`` works too. Any id the app
    lists (``effect.list``: roughen, zig-zag, pucker & bloat, twist, tweak, warps such as ``warp.flag`` and
    ``warp.arc``, scribble, round corners, feather, glows, shadows, blur…); missing params take the effect's
    defaults. Geometry effects (distort, warp) come before ``glow``, ``shadow`` and ``blur`` on the same shape."""
    if isinstance(spec, dict):
        e = {"effect": spec["effect"], "params": {**spec.get("params", {}), **params}}
    elif isinstance(spec, (tuple, list)):
        e = {"effect": spec[0], "params": {**(spec[1] if len(spec) > 1 else {}), **params}}
    elif isinstance(spec, str):
        e = {"effect": spec, "params": dict(params)}
    else:
        raise TypeError(f"an effect is an id, (id, params) or {{effect, params}}, not {type(spec).__name__}")
    if not isinstance(e["effect"], str) or not isinstance(e["params"], dict):
        raise TypeError(f"an effect needs a string id and a params dict: {spec!r}")
    return e


def svg_filter(name: str = "Soft Blur", xml: str | None = None, scale: float | None = None,
               origin: tuple[float, float] | None = None) -> dict:
    """Build an SVG filter effect (Effect › SVG Filters) for a shape's ``effects=[…]``.

    ``name`` is one of the default filters (``"Drop Shadow"``, ``"Glow"``, ``"Neon"``, ``"Bevel"``, ``"Emboss"``,
    ``"Rough Edges"``, ``"Ripple"``, ``"Grain"``, ``"Sepia"``…; :func:`svg_filters` lists them) or a filter the
    document holds. ``xml`` gives the code instead: one SVG ``<filter>`` element, whose primitives run on the
    shape's pixels. ``scale`` is how many points one unit of the filter is (1), so ``scale=2`` doubles every
    blur, offset and radius; ``origin`` is where the filter's user space starts, in points."""
    params: dict = {"name": name}
    if xml is not None:
        params["xml"] = xml
    if scale is not None:
        params["scale"] = float(scale)
    if origin is not None:
        params["origin"] = [float(origin[0]), float(origin[1])]
    return {"effect": "svg.filter", "params": params}


def safe_areas(index: int = 0, action: float = 90, title: float = 80) -> dict:
    """The video safe areas of artboard ``index`` (View › Rulers › Show Video Rulers; ``artboard.safeAreas``).

    Each area is the artboard scaled about its centre to ``action`` or ``title`` per cent of its width and height:
    keep what must be seen inside ``"action"`` and text inside ``"title"``. Returns ``{"frame", "action", "title":
    (x, y, width, height), "center": (x, y), "aspect": width / height}`` in points, e.g. for a 1920 × 1080 frame
    ``title`` is ``(192, 108, 1536, 864)``."""
    r = session().ex("artboard.safeAreas", index=index, action=action, title=title)
    box = lambda b: (b["x"], b["y"], b["width"], b["height"])  # noqa: E731
    return {"frame": box(r["frame"]), "action": box(r["action"]), "title": box(r["title"]),
            "center": tuple(r["center"]), "aspect": r["aspect"]}


def interactive(obj, title: str | None = None, replace: bool = False, **events):
    """Give a drawn object JavaScript event handlers and an SVG ``<title>`` for SVG output (Window › Document › SVG Interactivity).

    ``events`` are SVG event attributes and their code, e.g. ``onclick="show('A')"``, ``onmouseover="…"`` (the
    ``on`` may be left off: ``click=…``); ``None`` or ``""`` removes one. ``title`` is the tooltip a browser shows
    and a screen reader reads. ``replace`` drops the events not named here. The SVG export writes them on a ``<g>``
    round the object (``svg.setInteractivity``). Returns the pending call."""
    oid = obj.id if hasattr(obj, "id") else int(obj)
    p: dict = {"ids": [oid], "events": {k: ("" if v is None else str(v)) for k, v in events.items()}}
    if title is not None:
        p["title"] = title
    if replace:
        p["replace"] = True
    return session().queue("svg.setInteractivity", **p)


def svg_scripts(*urls: str):
    """Link JavaScript files to the document's SVG output, in order (``<script xlink:href>``; ``svg.setScripts``);
    no arguments unlink them all."""
    return session().queue("svg.setScripts", scripts=list(urls))


def svg_filters() -> list[dict]:
    """The SVG filters Effect › SVG Filters lists for the document: ``[{name, xml, default, inDocument}, …]``."""
    return session().ex("svgFilter.list")["filters"]


def _effects(glow, shadow, blur, ap) -> list:
    """The live effects of a shape's ``glow``, ``shadow`` and ``blur`` options (see :func:`glow_effect`)."""
    fx = []
    if shadow:
        o = shadow if isinstance(shadow, dict) else {}
        k = type_scale()
        fx.append({"effect": "stylize.dropShadow", "params": {
            "x": o.get("x", 2.0 * k), "y": o.get("y", 3.0 * k), "blur": o.get("blur", 4.0 * k),
            "opacity": o.get("opacity", 45), "color": o.get("color", "#000000"), "mode": o.get("mode", "multiply")}})
    if glow:
        fx += glow_effects(glow, ap)
    if blur:
        fx.append({"effect": "blur.gaussian", "params": {"radius": float(blur)}})
    return fx


def glow_effects(glow=True, ap: dict | None = None) -> list:
    """Return the outer glow that ``glow=`` gives a shape, as live effects.

    It is a tight bright halo and a wide soft one, both in the shape's colour, which reads as light rather than
    haze. ``glow`` is ``True`` (its own colour: the stroke, else the
    fill), a colour ``"#rrggbb"``, a size in pt (the wide halo's), or ``{"color", "size", "opacity", "mode"}``. The
    size grows with the line width and the canvas (:func:`type_scale`); on a dark :func:`background` the glow adds
    light (``screen``), on a light one it blends normally (``screen`` vanishes on white)."""
    ap = ap or {}
    o = glow if isinstance(glow, dict) else {}
    color = glow if isinstance(glow, str) else o.get("color")
    if not color:
        for k in ("stroke", "fill"):
            c = ap.get(k)
            if isinstance(c, str) and c.startswith("#"):
                color = c
                break
    width = float(ap.get("width") or 1.0)
    size = float(glow) if isinstance(glow, (int, float)) and not isinstance(glow, bool) else o.get("size")
    if size is None:
        size = 4.0 * type_scale() + 3.0 * width
    opacity = float(o.get("opacity", 100))
    mode = o.get("mode", "screen" if _dark(_BG) else "normal")
    color = color or ink()[0]
    core = {"effect": "stylize.outerGlow", "params": {"color": color, "blur": max(1.0, 0.25 * size + 0.6 * width),
                                                      "opacity": opacity, "mode": mode}}
    halo = {"effect": "stylize.outerGlow", "params": {"color": color, "blur": float(size), "opacity": opacity,
                                                      "mode": mode}}
    return [core, halo]


def glow_effect(glow=True, ap: dict | None = None) -> dict:
    """The wide halo of :func:`glow_effects` (one effect, for an appearance that takes a single one)."""
    return glow_effects(glow, ap)[1]


def opacity(handle: Pending | None, pct: float):
    """Set a shape's opacity, from 0 to 100.

    This is free while the shape is still queued, and one call after it was sent."""
    if handle is None:
        return
    if not handle.done:
        handle.params["params"].setdefault("appearance", {})["opacity"] = pct
    elif handle.id is not None:
        session().queue("transparency.set", ids=[handle.id], opacity=pct)


# ---------------------------------------------------------------- primitives
def _d(P, closed=False) -> str:
    P = np.asarray(P, float)
    if P.ndim != 2 or P.shape[1] != 2:
        return "M" + " L".join(f"{a:.2f},{b:.2f}" for a, b in P) + (" Z" if closed else "")
    # one %-format over all the numbers (the same text as a format per point, about 3x faster)
    return "M" + (("%.2f,%.2f L" * len(P)) % tuple(P.ravel().tolist()))[:-2] + (" Z" if closed else "")


def _record_paths(paths, ap, closed=False):
    """Record polylines ``paths`` (float arrays n×2) drawn with look ``ap`` for the layout check."""
    if len(paths) == 1:
        pts = paths[0]
    else:
        pts = np.concatenate(paths)
    lo, hi = pts.min(0), pts.max(0)
    stroked = bool(ap.get("stroke"))
    w = (ap.get("width") or 0) / 2 if stroked else 0
    box = (lo[0] - w, lo[1] - w, hi[0] + w, hi[1] + w)
    pieces = [np.concatenate([P, P[:1]]) if closed else P for P in paths] if stroked else []
    _check.add(_check.Item("line" if stroked and not ap.get("fill") else "shape", box, _origin(), pieces=pieces))


def poly(P, closed=False, **look) -> Pending | None:
    """Draw a path through the points ``P``, an array of shape ``(n, 2)``, closed when ``closed`` is set.

    The look comes from :func:`paint` and the keywords ``fill=``, ``stroke=``, ``width=``, ``dash=``, ``cap=`` and
    ``opacity=``. Fewer than two points draw nothing and return None."""
    if len(P) < 2:
        return None
    P = np.asarray(P, float)
    ap = _look(**look)
    _record_paths([P], ap, closed)
    return session().queue("path.create", d=_d(P, closed), closed=closed, appearance=ap)


def _finite_pieces(P):
    """The runs of finite points of a polyline ``P`` (n×2): a NaN or an infinite point ends a run."""
    good = np.isfinite(P).all(1) if P.ndim == 2 else np.zeros(len(P), bool)
    if good.all():
        return [P]
    cuts = np.flatnonzero(np.diff(np.r_[0, good.astype(int), 0]))
    return [P[a:b] for a, b in zip(cuts[::2], cuts[1::2])]


def multi(paths, closed=False, **look) -> Pending | None:
    """Draw several paths as one compound path with a single look.

    Each path is an array of shape ``(n, 2)``; a path is split where a point is not finite (NaN or infinite),
    and pieces of fewer than two points are skipped."""
    paths = [q for P in paths if len(P) > 1 for q in _finite_pieces(np.asarray(P, float)) if len(q) > 1]
    if paths:
        ap = _look(**look)
        _record_paths(paths, ap)
        return session().queue("path.create", d=" ".join(_d(P, closed) for P in paths), closed=closed, appearance=ap)
    return None


def _stroke_alias(look: dict) -> dict:
    """``color=`` / ``col=`` as the stroke of a line (the names other libraries use)."""
    for k in ("color", "col"):
        if k in look:
            look.setdefault("stroke", look.pop(k))
    return look


def line(x1, y1, x2=None, y2=None, **look) -> Pending | None:
    """Draw a straight segment between two points.

    Call it as ``line(x1, y1, x2, y2)`` or ``line((x1, y1), (x2, y2))``; the look is as for :func:`poly`
    (stroke=, width=, dash=, cap=, opacity=; ``color=`` is the stroke)."""
    P = [(x1, y1), (x2, y2)] if x2 is not None else [x1, y1]
    return poly(P, **_stroke_alias(look))


def polyline(P, **look) -> Pending | None:
    """Draw an open polyline through the points ``P``, an array of shape ``(n, 2)``.

    It is :func:`poly` without closing; ``color=`` is the stroke."""
    return poly(P, False, **_stroke_alias(look))


def dot(x, y, r=1.6, col=INK, opacity=None, color=None, fill=None, stroke=None, width=1.0):
    """One filled dot (:func:`dots` for many); ``fill`` / ``color`` name its colour as other shapes do, ``stroke`` adds
    an outline."""
    dots([(x, y)], r, fill or color or col, opacity)
    if stroke:
        circle(x, y, r, fill=None, stroke=stroke, width=width, opacity=opacity)


def circle(x, y, r, **look) -> Pending:
    """Draw a circle of radius ``r`` about ``(x, y)``; the look as for :func:`poly`."""
    _check.add(_check.Item("shape", (x - r, y - r, x + r, y + r), _origin()))
    return session().queue("shape.ellipse", x=x - r, y=y - r, width=2 * r, height=2 * r, appearance=_look(**look))


_CHECK_DOTS = 5000   # dots() records up to this many dots one by one for the layout check
_DOT = ("M%.2f,%.2f C%.2f,%.2f %.2f,%.2f %.2f,%.2f C%.2f,%.2f %.2f,%.2f %.2f,%.2f "
        "C%.2f,%.2f %.2f,%.2f %.2f,%.2f C%.2f,%.2f %.2f,%.2f %.2f,%.2f Z")


def dots(P, r=1.6, col=INK, opacity=None):
    """Many filled dots as compound paths of 400 (fast)."""
    P = np.asarray(P, float)
    if not len(P):
        return
    k = 0.5523 * r
    x, y = P[:, 0], P[:, 1]
    # the 26 numbers of each dot's four curves, formatted together (the text of one format per number)
    cols = np.stack([x + r, y, x + r, y + k, x + k, y + r, x, y + r, x - k, y + r, x - r, y + k, x - r, y,
                     x - r, y - k, x - k, y - r, x, y - r, x + k, y - r, x + r, y - k, x + r, y], 1)
    segs = [_DOT % tuple(row) for row in cols.tolist()]
    ap = {"fill": col, "stroke": None}
    if opacity is not None:
        ap["opacity"] = opacity
    # for the layout check each dot is its own shape, so a label among the dots is judged by the dots it touches,
    # not by the box round all of them; a very large scatter is one box
    origin = _origin()
    if len(P) <= _CHECK_DOTS:
        for a, b in zip(x.tolist(), y.tolist()):
            _check.add(_check.Item("shape", (a - r, b - r, a + r, b + r), origin))
    else:
        _check.add(_check.Item("shape", (x.min() - r, y.min() - r, x.max() + r, y.max() + r), origin))
    for i in range(0, len(segs), 400):
        session().queue("path.create", d=" ".join(segs[i:i + 400]), closed=True, appearance=ap)


def rect(x, y, w, h, radius=0, **look) -> Pending:
    """Draw a rectangle with top-left corner ``(x, y)``, size ``w`` by ``h`` and corner ``radius``.

    The look is as for :func:`poly`."""
    _check.add(_check.Item("shape", (x, y, x + w, y + h), _origin()))
    return session().queue("shape.rectangle", x=x, y=y, width=w, height=h, radius=radius, appearance=_look(**look))


def _oid(x):
    """An object id from a Pending handle, a dict with an ``id`` or an int."""
    if isinstance(x, Pending):
        x = x.id
    if isinstance(x, dict):
        x = x.get("id")
    if not isinstance(x, int):
        raise SplinxError(f"an object (a shape handle or its id), not {x!r}")
    return x


def connect(a, b, route="straight", label=None, arrow="end", color=None, width=None, dash=None, at=None,
            from_side=None, to_side=None, gap=None, label_size=None) -> Pending:
    """A connector from object ``a`` to ``b`` (shape handles or ids) that stays joined when either moves.

    ``route``: "straight" | "elbow" (round the objects in the way) | "curved". ``label``: text kept on it (at ``at``,
    0 to 1 along it; ½), the line broken round it. ``arrow``: "end" | "start" | "both" | "none". ``from_side`` /
    ``to_side``: "auto" (facing each other) | "top" | "right" | "bottom" | "left" | "center". Connectors are app
    objects: they follow live edits (and :func:`layout`) in the app and in headless runs alike."""
    p = {"from": _oid(a), "to": _oid(b), "route": route, "arrow": arrow}
    for k, v in (("label", label), ("labelAt", at), ("color", color), ("width", width), ("dash", dash),
                 ("fromSide", from_side), ("toSide", to_side), ("gap", gap), ("labelSize", label_size)):
        if v is not None:
            p[k] = v
    return session().queue("connector.create", **p)


def layout(objects=None, kind="layered", direction="down", gap=40, layer_gap=60) -> Pending:
    """Lay out objects by the connectors between them; the connectors and labels follow.

    ``objects`` are handles or ids (default: every object a connector joins); their top-left corner is kept.
    ``kind``: "layered" (pipelines, flowcharts,
    dependency graphs) | "tree" | "force" (networks). ``direction``: "down" | "right" | "up" | "left"."""
    p = {"kind": kind, "direction": direction, "gap": gap, "layerGap": layer_gap}
    if objects is not None:
        p["ids"] = [_oid(o) for o in objects]
    return session().queue("diagram.layout", **p)


def attach_to_path(path, objects, spacing=None, start=None, offset=None, align=None, rotate=None, pivot=None,
                   positions=None, fractions=False) -> Pending:
    """Attach ``objects`` (handles or ids) to ``path`` as an Objects on Path group: each object's reference point
    sits on the path, turned to its tangent, and editing the path carries them along.

    ``spacing``: pt between neighbours along the path, or None to spread them evenly (the last at the end of an
    open path). ``start``: pt from the first anchor to the first object. ``offset``: pt along the normal, + to the
    left of the direction of travel. ``align``: rotate with the path (True). ``rotate``: extra degrees
    counter-clockwise. ``pivot``: 0–8 reference point, row by row from the top left (4, the centre).
    ``positions``: an arc length per object (pt, or 0–1 of the length with ``fractions=True``), which overrides
    the spacing. Returns the group's handle; its result also gives the path's ``length``."""
    p = {"path": _oid(path), "ids": [_oid(o) for o in objects]}
    for k, v in (("spacing", spacing), ("start", start), ("offset", offset), ("align", align), ("rotate", rotate),
                 ("pivot", pivot)):
        if v is not None:
            p[k] = v
    h = session().queue("object.onPath.attach", **p)
    if positions is not None:
        session().queue("object.onPath.place", id=h.id, positions=list(positions), fractions=bool(fractions))
    return h


def _marker_shape(shape, size, color, width):
    """One marker drawn about the origin, its x axis the direction of travel."""
    s = float(size)
    if shape == "arrow":
        return poly([(-0.6 * s, -0.45 * s), (0.6 * s, 0.0), (-0.6 * s, 0.45 * s)], closed=True, fill=color, stroke=None)
    if shape == "chevron":
        return poly([(-0.4 * s, -0.5 * s), (0.3 * s, 0.0), (-0.4 * s, 0.5 * s)], fill=None, stroke=color, width=width)
    if shape == "tick":
        return poly([(0.0, -0.5 * s), (0.0, 0.5 * s)], fill=None, stroke=color, width=width)
    if shape == "dot":
        return circle(0.0, 0.0, 0.5 * s, fill=color, stroke=None)
    raise SplinxError(f"marker shape {shape!r}: arrow, chevron, tick or dot")


def markers_along(path, n=None, positions=None, fractions=False, shape="arrow", size=6.0, color=INK, width=1.0,
                  offset=None, rotate=None, spacing=None, start=None) -> Pending:
    """Place markers along ``path`` (a handle or id) as one Objects on Path group, spaced by arc length.

    Give ``n`` to spread that many evenly (the first on the first anchor, the last at the end of an open path;
    ``spacing`` and ``start`` in pt set the gap and where they begin), or ``positions``: an arc length per marker
    in pt, or 0–1 of the path's length with ``fractions=True``. ``shape``: "arrow" (filled, pointing along the
    path), "chevron", "tick" (across the path) or "dot"; ``size`` in pt. Arrowheads on field lines, ticks along
    an arc, dots at equal distances: the markers stay on the path when it is edited."""
    if positions is None and not n:
        raise SplinxError("pass n (how many markers) or positions (arc lengths)")
    count = len(positions) if positions is not None else int(n)
    marks = [_marker_shape(shape, size, color, width) for _ in range(count)]
    return attach_to_path(path, marks, spacing=spacing, start=start, offset=offset, rotate=rotate,
                          positions=positions, fractions=fractions)


def path_info(group) -> dict:
    """The settings of an Objects on Path group and where each object sits: ``{length, closed, spacing, start,
    offset, align, rotate, pivot, members: [{id, at, own}]}`` (``at``: arc length in pt)."""
    return session().ex("object.onPath.info", id=_oid(group))


_LABEL_GROUPS = iter(range(1, 1 << 62))


def _label_tag(text: str, size: float, pieces: bool = False) -> dict:
    """The ``label`` tag for a ``path.create`` that draws text as glyph outlines: ``{"text", "size"}``, so the
    engine's layout check (:func:`check_layout`) measures the path as a label, by its glyph contours. ``pieces``:
    the label is drawn as several paths (one per colour); they get a shared group so they never overlap each other."""
    tag = {"text": str(text), "size": round(float(size), 3)}
    if pieces:
        tag["group"] = next(_LABEL_GROUPS)
    return tag


def texbox(s, size) -> dict:
    """Return the box that ``tex(s, …, size)`` will occupy, so a label can be measured before it is placed.

    The box is ``{"w", "h", "ascent", "descent"}`` in pt (ascent: top to baseline)."""
    t = render(s, 10.0)
    sc = size / 10.0
    return {"w": t["width"] * sc, "h": t["height"] * sc, "ascent": t["baseline"] * sc, "descent": (t["height"] - t["baseline"]) * sc}


def tex(s, x, y, size, color=INK, anchor="left", bg=None, valign="baseline", maxw=None, min_size=None,
        colors=None, opacity=None) -> float:
    """Draw a LaTeX label at ``(x, y)`` and return its width.

    ``anchor``: left | center | right of the label at x. ``valign``: baseline (default) | top | middle | bottom of
    the label at y. ``maxw``: shrink the label to fit this width, down to ``min_size`` (default 60 % of ``size``).
    ``bg``: a backing rectangle in that colour. ``colors={"x": "#0500b5"}``: every occurrence of those LaTeX parts
    in its colour (a part is also a tag for morphs and :func:`splinx.annotate.part`). In :func:`live` mode the label
    is a live equation in the app (one colour: with ``colors`` it is drawn as outlines): it keeps its LaTeX source,
    and double-clicking it edits it there. ``opacity`` (0–100) fades it (a faded label is drawn as outlines).
    """
    fade = {} if opacity is None or opacity >= 100 else {"opacity": max(0.0, float(opacity))}
    if "{cite:" in s:
        from .bib import tex_resolve
        s = tex_resolve(s)
    ses = session()
    capturing = getattr(ses, "kind", "") == "capture"
    parts = [(p, p) for p in (colors or {})]
    # captured for a transition with match= hints: those parts tagged, so their glyphs pair up
    src = ses.hinted(s, parts) if capturing else (_tex.tag_parts(s, parts) if parts else s)
    if capturing and "\\cancel{" in src:
        # captured for a transition: \cancel{…} marks what the transition strikes out (it draws the strikes)
        src = _tex.strip_cancel(src)
    t = render(src, 10.0)
    hint_parts = {f"match{k}": p for k, (p, _) in enumerate(getattr(ses, "hints", []) or [])}

    def ink(tag):
        if not colors or tag is None:
            return color
        return colors.get(tag) or colors.get(hint_parts.get(tag), color)
    if maxw and t["width"] * size / 10.0 > maxw:
        size = max(min_size if min_size is not None else 0.6 * size, maxw / t["width"] * 10.0)
    sc = size / 10.0
    w = t["width"] * sc
    tx = {"left": x, "center": x - w / 2, "right": x - w}[anchor]
    h = t["height"] * sc
    top = {"baseline": y - t["baseline"] * sc, "top": y, "middle": y - h / 2, "bottom": y - h}[valign]
    if bg:
        rect(tx - 1.5, top - 1.0, w + 3, t["height"] * sc + 2.0, fill=bg, stroke=None)
    _check.add(_check.Item("text", (tx, top, tx + w, top + t["height"] * sc), _origin(), label=s, size=size,
                           backed=bool(bg)))
    if capturing:
        # Captured for a transition: one shape per glyph, with what identifies it (see splinx.morph).
        group = ses.next_group()
        for i, ((dd, _), g) in enumerate(zip(t["paths"], t["glyphs"])):
            ses.queue("path.create", d=xform(dd, sc, 0, 0, sc, tx, top), closed=True,
                      appearance={"fill": ink(g["tag"]), "stroke": None, **fade},
                      _meta={"glyph": g["id"], "tag": g["tag"], "group": group, "index": i, "size": size, "tex": s})
        return w
    if colors:
        by: dict = {}
        for (dd, _), g in zip(t["paths"], t["glyphs"]):
            by.setdefault(ink(g["tag"]), []).append(xform(dd, sc, 0, 0, sc, tx, top))
        tag = _label_tag(_tex.strip_morphid(s), size, pieces=len(by) > 1)
        for col, ds in by.items():
            session().queue("path.create", d=" ".join(ds), closed=True, appearance={"fill": col, "stroke": None, **fade},
                            label=tag)
        return w
    # The app's live equations accept 0.5–2000 pt; a label animated outside that range (e.g. shrinking away) is drawn as
    # plain outlines instead, so a transition never fails on a momentarily tiny label.
    if live() and 0.5 <= size <= 2000 and not fade:
        # In the app the label stays editable: a live equation keeping its source (double-click it to edit). The
        # outlines typeset here go along, so the app doesn't typeset them again.
        outlines = {"d": " ".join(dd for dd, _ in t["paths"]), "width": t["width"], "height": t["height"],
                    "baseline": t["baseline"]}
        session().queue("equation.create", latex=_tex.strip_morphid(s), x=x, y=y, size=size, color=color, anchor=anchor, valign=valign,
                        preamble=_tex.PREAMBLE, outlines=outlines)
        return w
    d = " ".join(xform(dd, sc, 0, 0, sc, tx, top) for dd, _ in t["paths"])
    if d:
        session().queue("path.create", d=d, closed=True, appearance={"fill": color, "stroke": None, **fade},
                        label=_label_tag(_tex.strip_morphid(s), size))
    return w


def texw(s, size) -> float:
    """The width of ``tex(s, …, size)`` in points."""
    if "{cite:" in s:
        from .bib import tex_resolve
        s = tex_resolve(s)
    return render(s, 10.0)["width"] * size / 10.0


def tex_row(labels, x, y, size, gap=6.0, color=INK, **kw) -> float:
    """Labels left to right from x, ``gap`` pt apart, measured so they never touch; returns the x after the last."""
    for lab in labels:
        x += tex(lab, x, y, size, color, **kw) + gap
    return x - gap if labels else x


def arrow(a, b, col=INK, w=0.9, head=4.5, dash=None, both=False, bend=0.0, tip="triangle", glow=None, opacity=None):
    """Draw an arrow from ``a`` to ``b``.

    ``both`` puts a head on each end, ``bend`` curves the shaft into a circular arc
    turning that many degrees (positive: it bulges to the left of the direction of travel), ``tip`` is
    ``"triangle"``, ``"stealth"``, ``"dot"`` or ``"bar"``. ``glow``: an outer glow in its colour (see
    :func:`glow_effect`). ``opacity`` (0–100) fades it."""
    if both or bend or tip != "triangle":
        from .geo.shapes import fancy_arrow
        return fancy_arrow(a, b, col, w, head, both=both, bend=bend, tip=tip, dash=dash, opacity=opacity)
    a, b = np.asarray(a, float), np.asarray(b, float)
    L = np.linalg.norm(b - a)
    if L < 1e-6:
        return
    d = (b - a) / L
    n = np.array([-d[1], d[0]])
    poly([a, b - d * head * 0.6], stroke=col, width=w, dash=dash, fill=None, glow=glow, opacity=opacity)
    poly([b, b - d * head + n * head * 0.42, b - d * head - n * head * 0.42], True, fill=col, stroke=None, glow=glow,
         opacity=opacity)


# While an animation records into the app's timeline: the images placed so far (a digest of their pixels → the
# file.place that sent them), so an image drawn again in a later frame is placed by its key, its data not sent again.
_IMAGES: dict | None = None
# While an animation's frames are made (preview, video, stills, profile): images are compressed for speed (zlib
# level 1, lossless all the same) — a raster redrawn every frame costs a few ms instead of tens.
_FAST_PNG = False


def image(arr, x, y, w, h, name="img", smooth=False, opacity=None, _digest=None):
    """Place an RGB(A) uint8 array as a raster stretched to fill the box (x, y, w, h). By default it is
    nearest-neighbour upsampled first, so its pixels stay crisp squares; ``smooth=True`` sends it as it is and the
    renderer blends between pixels (a smooth field — a domain colouring, a density — at a fraction of the cost).
    ``opacity`` (0–100) fades the whole image. Transitions (FadeIn, Transform, …) capture images too: they move
    with their box and fade by opacity, the pixels sent once. One queued request, the opacity in it (an app from
    before ``file.place`` took ``opacity`` gets a ``transparency.set`` after it, in the same batch); returns its
    :class:`Pending`."""
    arr = np.ascontiguousarray(arr)
    _check.add(_check.Item("image", (x, y, x + w, y + h), _origin()))
    s = session()
    op = None if opacity is None or opacity >= 100 else max(0.0, float(opacity))
    place = getattr(s, "place_array", None)
    if place is not None:  # a recording (Anim.web) or a capture (transitions): the pixels as they are, no request
        return place(arr, x, y, w, h, smooth, opacity=op, digest=_digest, name=name)
    params = {"name": f"{name}.png", "rect": [x, y, w, h], "stretch": True, "link": False}
    known = _place_opacity(s) if op is not None else None
    if op is not None and known is not False:
        params["opacity"] = round(op, 2)
    keys, digest, p = _IMAGES, None, None
    if keys is not None:
        digest = _digest or _image_digest(arr, smooth)
        prev = keys.get(digest)
        key = prev.result.get("image") if prev is not None and prev.done and isinstance(prev.result, dict) else None
        if key:
            p = s.queue("file.place", image=key, **params)
    if p is None:
        p = s.queue("file.place", dataBase64=base64.b64encode(_png(arr, smooth)).decode(), **params)
        if keys is not None:
            keys[digest] = p
    if op is not None and known is not True:
        # Not known yet whether the app's file.place sets the opacity (its result echoes it when it does): it
        # selects what it placed, so the opacity also goes to it this way, in the same batch.
        s.queue("transparency.set", opacity=round(op, 2))
        if known is None:
            s._place_opacity_probe = p
    return p


def _place_opacity(s):
    """Whether the app's ``file.place`` takes ``opacity`` (True / False), from the first faded image's result; None
    until that is known."""
    known = getattr(s, "_place_opacity", None)
    if known is not None:
        return known
    probe = getattr(s, "_place_opacity_probe", None)
    if probe is None or not probe.done:
        return None
    known = isinstance(probe.result, dict) and "opacity" in probe.result
    s._place_opacity, s._place_opacity_probe = known, None
    return known


def _image_digest(arr, smooth=False) -> bytes:
    """What identifies an image's pixels (shape, type, smoothing and bytes): equal digests, the same image."""
    arr = np.ascontiguousarray(arr)
    hb = hashlib.blake2b(f"{arr.shape}{arr.dtype.str}{bool(smooth)}".encode(), digest_size=16)
    hb.update(memoryview(arr).cast("B"))
    return hb.digest()


def _png(arr, smooth=False) -> bytes:
    from PIL import Image

    k = 1 if smooth else max(1, int(np.ceil(1200 / max(arr.shape[:2]))))
    im = Image.fromarray(arr)
    if k > 1:
        im = im.resize((arr.shape[1] * k, arr.shape[0] * k), Image.NEAREST)
    buf = io.BytesIO()
    if _FAST_PNG:
        im.save(buf, "PNG", compress_level=1)
    else:
        im.save(buf, "PNG")
    return buf.getvalue()


GRADIENT_KINDS = ("linear", "radial", "conic", "diamond")
GRADIENT_METHODS = ("classic", "perceptual", "hue-clockwise", "hue-counterclockwise")
GRADIENT_SPREADS = ("pad", "repeat", "reflect")


def gradient(stops, kind: str = "linear", angle: float | None = None, start=None, end=None, center=None,
             radius: float | None = None, aspect: float | None = None, method: str | None = None,
             spread: str | None = None, repeats: int | None = None, mirror: bool = False) -> dict:
    r"""Build a gradient paint for ``fill=`` or ``stroke=`` of any shape.

    ``stops`` are colours spread evenly from 0 to 1, ``(offset, colour)`` pairs, or dicts with ``offset``,
    ``color`` and optionally ``opacity`` and ``midpoint``. ``kind`` is "linear", "radial", "conic" (the stops sweep
    once around the centre, clockwise on the page from the vector) or "diamond" (they run from the centre out to a
    square whose half-diagonal is the vector).

    Placement: ``start`` and ``end`` (document coordinates), or for the centred kinds ``center`` and ``radius``
    with ``angle`` (degrees, counter-clockwise from the right) giving the vector's direction; with neither, the
    gradient fits the shape's box at ``angle``. ``aspect`` (%) stretches the extent across the vector, and
    ``mirror=True`` turns a conic's sweep counter-clockwise, the way angles run in mathematics.

    ``method`` mixes the colours between stops: "classic" (display RGB), "perceptual" (OKLab), "hue-clockwise" or
    "hue-counterclockwise" (around the hue wheel, the hue falling or rising). ``spread`` is "pad", "repeat" or
    "reflect", with ``repeats`` runs of the stops along the vector (around the turn, for a conic).

        sx.circle(100, 100, 60, fill=sx.gradient(["#ff0000", "#00ff00", "#0000ff", "#ff0000"], kind="conic",
                                                 method="hue-counterclockwise"))"""
    if kind not in GRADIENT_KINDS:
        raise ValueError(f"kind must be one of {GRADIENT_KINDS}, not {kind!r}")
    if method is not None and method not in GRADIENT_METHODS:
        raise ValueError(f"method must be one of {GRADIENT_METHODS}, not {method!r}")
    if spread is not None and spread not in GRADIENT_SPREADS:
        raise ValueError(f"spread must be one of {GRADIENT_SPREADS}, not {spread!r}")
    stops = list(stops)
    if len(stops) < 2:
        raise ValueError("a gradient needs at least two stops")
    out = []
    for k, s in enumerate(stops):
        if isinstance(s, dict):
            out.append(dict(s))
        elif isinstance(s, (tuple, list)) and len(s) == 2 and not isinstance(s[0], str):
            out.append({"offset": float(s[0]), "color": s[1]})
        else:
            out.append({"offset": k / (len(stops) - 1), "color": s})
    g: dict = {"kind": kind, "stops": out}
    if angle is not None:
        g["angle"] = float(angle)
    if center is not None:
        if radius is None:
            raise ValueError("center needs a radius")
        a = np.radians(angle or 0.0)
        cx, cy = map(float, center)
        start, end = (cx, cy), (cx + radius * np.cos(a), cy - radius * np.sin(a))
    if (start is None) != (end is None):
        raise ValueError("give both start and end, or neither")
    if start is not None:
        g["start"], g["end"] = [float(start[0]), float(start[1])], [float(end[0]), float(end[1])]
    if aspect is not None or mirror:
        if start is None and mirror:
            raise ValueError("mirror needs a placement (center and radius, or start and end)")
        a = 100.0 if aspect is None else float(aspect)
        g["aspect"] = -abs(a) if mirror else a
    if method is not None:
        g["method"] = method
    if spread is not None:
        g["spread"] = spread
    if repeats is not None:
        g["repeats"] = int(repeats)
    return {"gradient": g}


def cmap(vals, lo, hi, stops):
    r"""Map values to uint8 RGB colours through a piecewise-linear colour map.

    Each value is scaled to $t = (v - \mathrm{lo}) / (\mathrm{hi} - \mathrm{lo})$, clipped to $[0, 1]$, and
    coloured between the ``stops = [(t, '#rrggbb'), …]``."""
    t = np.clip((np.asarray(vals, float) - lo) / (hi - lo), 0, 1)
    ts = np.array([s for s, _ in stops])
    cs = np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for _, c in stops], float)
    return np.stack([np.interp(t, ts, cs[:, i]) for i in range(3)], -1).astype(np.uint8)


# ---------------------------------------------------------------- plots
def _clip(P, x0, y0, x1, y1):
    """Split a polyline into pieces inside the box [x0, x1] × [y0, y1] (Liang–Barsky, every segment at once)."""
    P = np.asarray(P, float)
    if len(P) < 2:
        return []
    a, d = P[:-1], P[1:] - P[:-1]
    t0, t1 = np.zeros(len(a)), np.ones(len(a))
    ok = np.ones(len(a), bool)
    with np.errstate(all="ignore"):
        for p, q in ((-d[:, 0], a[:, 0] - x0), (d[:, 0], x1 - a[:, 0]), (-d[:, 1], a[:, 1] - y0), (d[:, 1], y1 - a[:, 1])):
            flat = np.abs(p) < 1e-12
            ok &= ~(flat & (q < 0))
            r = q / np.where(flat, 1.0, p)
            lo, hi = ~flat & (p < 0), ~flat & ~(p < 0)
            t0 = np.where(lo & (r > t0), r, t0)  # max(t0, r), as Python's max treats NaN
            t1 = np.where(hi & (r < t1), r, t1)
    valid = ok & ~(t0 > t1)
    if not valid.any():
        return []
    A, B = a + t0[:, None] * d, a + t1[:, None] * d
    gap = np.sqrt(((B[:-1] - A[1:]) ** 2).sum(1))
    # a segment continues the piece before it unless that one ended inside the box or doesn't meet it
    cont = np.zeros(len(a), bool)
    cont[1:] = valid[1:] & valid[:-1] & ~(t1[:-1] < 1) & ~(gap > 1e-6)
    starts = np.flatnonzero(valid & ~cont)
    breaks = np.flatnonzero(~cont)
    nxt = np.searchsorted(breaks, starts, side="right")
    ends = np.where(nxt < len(breaks), breaks[np.minimum(nxt, len(breaks) - 1)], len(a))
    return [np.concatenate([A[s:s + 1], B[s:e]]) for s, e in zip(starts.tolist(), ends.tolist())]


# Scatter plots with more dots than this are drawn as one image (Plot.dots).
RASTER_DOTS = 50_000


def _decimate_columns(P, x0, res):
    """A dense polyline (n×2, pt) thinned to what shows at ``res`` pixels per pt: in each pixel column its first,
    last, lowest and highest points, in their order. Left as it is when its x doesn't increase (a parametric curve)
    or when it has no more points than columns."""
    P = np.asarray(P, float)
    n = len(P)
    if n < 64:
        return P
    x = P[:, 0]
    good = np.isfinite(P).all(1)
    if not good.all() or np.any(np.diff(x) < 0):
        return P
    cols = np.floor((x - x0) * res).astype(np.int64)
    starts = np.flatnonzero(np.r_[True, cols[1:] != cols[:-1]])
    if len(starts) * 4 >= n:
        return P
    ends = np.r_[starts[1:], n]
    y = P[:, 1]
    keep = np.zeros(n, bool)
    keep[starts] = True
    keep[ends - 1] = True
    # the lowest and highest point of each column: per-run argmin/argmax by sorting (run, y)
    run = np.repeat(np.arange(len(starts)), ends - starts)
    order = np.lexsort((y, run))
    first = np.r_[0, np.cumsum(ends - starts)[:-1]]
    keep[order[first]] = True
    keep[order[first + (ends - starts) - 1]] = True
    return P[keep]


def _splat_dots(P, r, col, res, opacity, box):
    """Dots of radius ``r`` (pt) at points ``P`` (pt) drawn into an RGBA image of the box ``(x, y, w, h)`` at
    ``res`` pixels per pt: each dot's coverage of the pixels it touches (from a 4 × 4 table of sub-pixel offsets,
    8 × 8 samples per pixel) added up, then made ink: opaque dots cover up to full, translucent ones (``opacity``
    0–100) build up as 1 − (1 − a)^coverage, so dense regions read darker."""
    x0, y0, w, h = box
    # big dots at a high resolution touch many pixels each: keep their radius to about 6 pixels
    res = max(0.5, min(float(res), 6.0 / max(r, 1e-6)))
    W, H = max(1, int(np.ceil(w * res))), max(1, int(np.ceil(h * res)))
    px, py = (P[:, 0] - x0) * res, (P[:, 1] - y0) * res
    R = r * res
    k = int(np.ceil(R + 1))
    ix, iy = np.floor(px).astype(np.int64), np.floor(py).astype(np.int64)
    fx = np.clip(((px - ix) * 4).astype(np.int64), 0, 3)
    fy = np.clip(((py - iy) * 4).astype(np.int64), 0, 3)
    phase = fy * 4 + fx
    # coverage of pixel (dx, dy) by a disc centred at the middle of sub-pixel cell (phx, phy), 8×8 samples
    s = (np.arange(8) + 0.5) / 8
    offs = range(-k, k + 1)
    table = np.zeros((2 * k + 1, 2 * k + 1, 16))
    for phy in range(4):
        for phx in range(4):
            cx, cy = (phx + 0.5) / 4, (phy + 0.5) / 4
            for j, dy in enumerate(offs):
                for i, dx in enumerate(offs):
                    sx, sy = np.meshgrid(dx + s - cx, dy + s - cy)
                    table[j, i, phy * 4 + phx] = np.mean(sx * sx + sy * sy <= R * R)
    acc = np.zeros(W * H, np.float64)
    for j, dy in enumerate(offs):
        for i, dx in enumerate(offs):
            c = table[j, i][phase]
            if not c.any():
                continue
            qx, qy = ix + dx, iy + dy
            m = (c > 0) & (qx >= 0) & (qx < W) & (qy >= 0) & (qy < H)
            acc += np.bincount(qy[m] * W + qx[m], weights=c[m], minlength=W * H)
    a = None if opacity is None else max(0.0, min(float(opacity), 100.0)) / 100
    alpha = np.clip(acc, 0, 1) if a is None or a >= 0.999 else 1 - (1 - a) ** acc
    rgb = np.array([int(col[i:i + 2], 16) for i in (1, 3, 5)], np.uint8) if isinstance(col, str) else np.asarray(col, np.uint8)[:3]
    out = np.empty((H, W, 4), np.uint8)
    out[..., :3] = rgb
    out[..., 3] = np.round(alpha.reshape(H, W) * 255).astype(np.uint8)
    return out


class Plot:
    r"""A data window drawn in a box of the page, with $y$ pointing up.

    The window $[x_a, x_b] \times [y_a, y_b]$ fills the box ``(x0, y0, w, h)``."""

    def __init__(self, x0, y0, w, h, xlim, ylim):
        self.x0, self.y0, self.w, self.h = x0, y0, w, h
        self.xa, self.xb = xlim
        self.ya, self.yb = ylim

    def X(self, x):
        return self.x0 + (np.asarray(x, float) - self.xa) / (self.xb - self.xa) * self.w

    def Y(self, y):
        return self.y0 + self.h - (np.asarray(y, float) - self.ya) / (self.yb - self.ya) * self.h

    def P(self, xs, ys):
        return np.c_[self.X(xs), self.Y(ys)]

    def frame(self, xt=(), yt=(), xl=None, yl=None, grid=True, size=None, box=False, yl_side="top", col=None):
        """Axes on the left and bottom; ticks given as (value, label), or "auto" for :func:`nice_ticks`. ``grid``:
        True, "x" or "y" (lines at those ticks only), or False. ``col``: the axes' and labels' colour (default dark
        ink, light on a dark :func:`background`). ``size``: the numbers' size (default :func:`label_size`: 6.5 pt on a
        paper figure, larger on a bigger canvas); the axis names are 1 pt larger."""
        INK, MUTED, HAIR = ink(col)
        size = label_size(size)
        if isinstance(xt, str):
            from .plot.charts import nice_ticks
            xt = nice_ticks(self.xa, self.xb)
        if isinstance(yt, str):
            from .plot.charts import nice_ticks
            yt = nice_ticks(self.ya, self.yb)
        x0, y0, w, h = self.x0, self.y0, self.w, self.h
        gx, gy = (xt if grid in (True, "x") else []), (yt if grid in (True, "y") else [])
        if gx or gy:
            multi([[[self.X(a), y0], [self.X(a), y0 + h]] for a, _ in gx] +
                  [[[x0, self.Y(b)], [x0 + w, self.Y(b)]] for b, _ in gy], stroke=HAIR, width=0.4, fill=None)
        if box:
            poly([[x0, y0], [x0 + w, y0], [x0 + w, y0 + h], [x0, y0 + h]], True, stroke=INK, width=0.6, fill=None)
        else:
            poly([[x0, y0], [x0, y0 + h], [x0 + w, y0 + h]], stroke=INK, width=0.6, fill=None)
        for a, lab in xt:
            if lab:
                tex(lab, self.X(a), y0 + h + size + 3, size, MUTED, "center")
        for b, lab in yt:
            if lab:
                tex(lab, x0 - 3.5, self.Y(b) + size * 0.33, size, MUTED, "right")
        if xl:
            tex(xl, x0 + w + 4, y0 + h + 2.5, size + 1, INK, "left")
        if yl:
            if yl_side == "top":
                tex(yl, x0 + 3, y0 - 3, size + 1, INK, "left")
            else:
                tex(yl, x0 - 4, y0 + 3, size + 1, INK, "right")

    def line(self, xs, ys, col=INK, w=1.0, dash=None, clip=True, decimate=True, glow=None):
        """The polyline through ``(xs, ys)``. A dense one (more samples than the plot has device pixels across, xs
        increasing) is thinned first, ``decimate``: in each pixel column only its first, last, lowest and highest
        samples stay, which draws the same picture from a few thousand points instead of millions. ``glow``: an
        outer glow in its colour (see :func:`glow_effect`)."""
        P = self.P(xs, ys)
        if decimate:
            P = _decimate_columns(P, self.x0, 8.0 * max(raster_scale(), 0.25))
        good = np.isfinite(P).all(1)
        pieces, cur = [], []
        for p, g in zip(P, good):
            if g:
                cur.append(p)
            elif cur:
                pieces.append(np.array(cur))
                cur = []
        if cur:
            pieces.append(np.array(cur))
        if clip:
            pieces = [q for p in pieces if len(p) > 1
                      for q in _clip(p, self.x0 - 0.01, self.y0 - 0.01, self.x0 + self.w + 0.01, self.y0 + self.h + 0.01)]
        return multi(pieces, stroke=col, width=w, dash=dash, fill=None, glow=glow)

    def lines(self, segs, col=INK, w=0.6, dash=None):
        pieces = []
        for xs, ys in segs:
            pieces += _clip(self.P(xs, ys), self.x0, self.y0, self.x0 + self.w, self.y0 + self.h)
        return multi(pieces, stroke=col, width=w, dash=dash, fill=None)

    def steps(self, xe, vals, col=INK, w=1.0, fill=None, fill_op=None):
        """Draw a piecewise-constant function on the cells ``[xe[j], xe[j+1]]``."""
        xs = np.repeat(xe, 2)[1:-1]
        ys = np.repeat(vals, 2)
        if fill:
            base = max(self.ya, 0) if self.ya <= 0 <= self.yb else self.ya
            P = np.r_[self.P(xs, ys), [[self.X(xs[-1]), self.Y(base)], [self.X(xs[0]), self.Y(base)]]]
            poly(P, True, fill=fill, stroke=None, opacity=fill_op)
        return self.line(xs, ys, col, w)

    def area(self, xs, ylo, yhi, col, op=None):
        P = np.r_[self.P(xs, yhi), self.P(xs[::-1], ylo[::-1])]
        return poly(P, True, fill=col, stroke=None, opacity=op)

    def dots(self, xs, ys, r=1.5, col=INK, raster=None, res=4.0, opacity=None):
        """Filled dots of radius ``r`` (pt) at ``(xs, ys)``. Up to 50,000 they are vector shapes; more (or
        ``raster=True``) are drawn into one image over the plot at ``res`` pixels per pt, anti-aliased, overlapping
        dots building up like ink (``opacity`` 0–100 shows density): a million points then cost what a picture
        costs to draw, save and export. ``raster=False`` keeps them vector."""
        P = self.P(xs, ys)
        inside = ((P[:, 0] >= self.x0 - 0.1) & (P[:, 0] <= self.x0 + self.w + 0.1)
                  & (P[:, 1] >= self.y0 - 0.1) & (P[:, 1] <= self.y0 + self.h + 0.1))
        P = P[inside]
        if raster or (raster is None and len(P) > RASTER_DOTS):
            rgba = _splat_dots(P, r, col, res * raster_scale(), opacity, (self.x0, self.y0, self.w, self.h))
            return image(rgba, self.x0, self.y0, self.w, self.h, "dots", smooth=True)
        dots(P, r, col, opacity=opacity)

    def heat(self, arr, lo, hi, stops=SEQ, name="heat"):
        """``arr[i, j]`` with i along y (bottom row first), j along x, filling the whole window."""
        image(cmap(np.asarray(arr)[::-1], lo, hi, stops), self.x0, self.y0, self.w, self.h, name)

    def text(self, s, x, y, size=None, col=INK, anchor="left", dx=0, dy=0, bg=None):
        return tex(s, float(self.X(x)) + dx, float(self.Y(y)) + dy, label_size(size, 7.0), col, anchor, bg)

    def plane(self, dx=1.0, dy=1.0, col="#9AA0B5", w=0.6, axes="#1F1F1F", density=60):
        """Draw grid lines every ``dx`` and ``dy`` over the window, each a polyline a warp can bend.

        The axes through 0 are drawn in ``axes``; each line has ``density`` points (see
        :class:`splinx.transitions.Warp`)."""
        xs = np.arange(np.ceil(self.xa / dx) * dx, self.xb + 1e-9, dx)
        ys = np.arange(np.ceil(self.ya / dy) * dy, self.yb + 1e-9, dy)
        t = np.linspace(0, 1, density)
        lines, zero = [], []
        for x in xs:
            seg = self.P(np.full(density, x), self.ya + (self.yb - self.ya) * t)
            (zero if abs(x) < 1e-9 else lines).append(seg)
        for y in ys:
            seg = self.P(self.xa + (self.xb - self.xa) * t, np.full(density, y))
            (zero if abs(y) < 1e-9 else lines).append(seg)
        multi(lines, stroke=col, width=w, fill=None)
        if zero and axes:
            multi(zero, stroke=axes, width=w * 1.6, fill=None)

    def streamlines(self, f, density=1.0, col="#3B5BDB", w=0.8, opacity=None):
        """Draw evenly spaced stream lines of a planar vector field.

        ``f(x, y)`` returns ``(u, v)``, numpy arrays in and out; see :func:`splinx.flows.streamlines`."""
        from .physics.flows import streamlines
        return multi(streamlines(self, f, density), stroke=col, width=w, opacity=opacity)

    def complex_plane(self, dx=1.0, dy=1.0, labels=True, size=None, **kw):
        r"""Draw :meth:`plane` with the axes labelled as the complex plane.

        The real axis is labelled $1, 2, \ldots$ and the imaginary one $i, 2i, \ldots$ (``labels=False``: no
        labels)."""
        size = label_size(size)
        self.plane(dx, dy, **kw)
        if not labels:
            return
        def lab(v, imag):
            k = round(v / (dy if imag else dx))
            if k == 0:
                return None
            n = f"{v:g}"
            if imag:
                n = {"1": "", "-1": "-"}.get(n, n) + "i"
            return f"${n}$"
        xs = np.arange(np.ceil(self.xa / dx) * dx, self.xb + 1e-9, dx)
        ys = np.arange(np.ceil(self.ya / dy) * dy, self.yb + 1e-9, dy)
        if self.ya <= 0 <= self.yb:
            for x in xs:
                s = lab(x, False)
                if s:
                    tex(s, float(self.X(x)), float(self.Y(0)) + size + 2, size, MUTED, anchor="center")
        if self.xa <= 0 <= self.xb:
            for y in ys:
                s = lab(y, True)
                if s:
                    tex(s, float(self.X(0)) - 3, float(self.Y(y)) + size * 0.35, size, MUTED, anchor="right")

    def polar(self, rings=4, spokes=12, rmax=None, col="#9AA0B5", w=0.6, labels=False, size=None):
        """Draw a polar grid about the data origin (see :func:`splinx.axes.polar`)."""
        from .plot.axes import polar
        return polar(self, rings, spokes, rmax, col, w, labels, size)

    def implicit(self, f, level=0.0, col=INK, w=1.2, n=160, dash=None):
        r"""Draw a level curve of ``f`` by marching squares.

        The curve is $f(x, y) = \mathrm{level}$ (``f`` takes numpy arrays), traced on an $n \times n$ grid."""
        from .plot.axes import implicit
        return implicit(self, f, level, col, w, n, dash)

    def riemann(self, f, a, b, n, rule="left", col="#0500b5", op=35, edge=None, w=0.5, key=None):
        """Draw the ``n`` rectangles of a Riemann sum of ``f`` over $[a, b]$ and return the sum.

        Heights are taken at the ``rule`` point of each cell
        (``"left"``, ``"mid"`` or ``"right"``), filled ``col`` at ``op`` % with edges in ``edge`` (default
        ``col``). ``key(i)``: a morph key for rectangle ``i`` (see :func:`splinx.morph.key`)."""
        from .anim.morphs import key as _key
        xs = np.linspace(a, b, n + 1)
        t = {"left": 0.0, "mid": 0.5, "right": 1.0}[rule]
        total = 0.0
        for i in range(n):
            x0, x1 = xs[i], xs[i + 1]
            h = float(f(x0 + t * (x1 - x0)))
            total += h * (x1 - x0)
            lo, hi = sorted((0.0, h))
            lo, hi = max(lo, min(self.ya, self.yb)), min(hi, max(self.ya, self.yb))
            left, right = float(self.X(x0)), float(self.X(x1))
            top, bot = float(self.Y(hi)), float(self.Y(lo))
            P = [[left, top], [right, top], [right, bot], [left, bot]]
            if bot - top <= 1e-9:
                if key is not None:
                    # an empty cell still has its rectangle (flat, no edge), so a morph can grow it
                    with _key(key(i)):
                        poly(P, True, fill=col, stroke=None, opacity=op)
                continue
            if key is None:
                poly(P, True, fill=col, stroke=edge or col, width=w, opacity=op)
            else:
                with _key(key(i)):
                    poly(P, True, fill=col, stroke=edge or col, width=w, opacity=op)
        return total

    def bars(self, xs, ys, width=0.8, col=INK, base=0.0, labels=True, fmt="{:g}", size=6.0, group=(0, 1), opacity=None):
        """Draw bars from ``base`` to each value, with value labels.

        Each bar stands at its x (data units, ``width`` wide); labels go above (below for
        negative bars; inside, in white, when there's no room). ``group=(i, n)``: bar ``i`` of ``n`` side by side per x.
        ``fmt``: a format string (typeset as math) or a function of the value returning LaTeX; ``labels=False``
        for none. Bars are clipped to the window; a value outside it gets no label (see :class:`Broken`)."""
        i, n = group
        xs, ys = np.atleast_1d(np.asarray(xs, float)), np.atleast_1d(np.asarray(ys, float))
        bw = width / n
        lo_y, hi_y = min(self.ya, self.yb), max(self.ya, self.yb)
        for x, y in zip(xs + (i - (n - 1) / 2) * bw, ys):
            if not np.isfinite(y):
                continue
            a, b = sorted((float(np.clip(base, lo_y, hi_y)), float(np.clip(y, lo_y, hi_y))))
            left = max(float(self.X(x - bw / 2)), self.x0)
            right = min(float(self.X(x + bw / 2)), self.x0 + self.w)
            if right <= left:
                continue
            top, bot = float(self.Y(b)), float(self.Y(a))
            if bot - top > 1e-6:
                rect(left, top, right - left, bot - top, fill=col, stroke=None, opacity=opacity)
            if not labels or not lo_y <= y <= hi_y:
                continue
            lab = fmt(y) if callable(fmt) else f"${fmt.format(y)}$"
            box = texbox(lab, size)
            cx, up = (left + right) / 2, y >= base
            yy = float(self.Y(y))
            if up and yy - 2 - box["h"] >= self.y0 - 0.5:
                tex(lab, cx, yy - 2, size, INK, "center", valign="bottom")
            elif not up and yy + 2 + box["h"] <= self.y0 + self.h + 0.5:
                tex(lab, cx, yy + 2, size, INK, "center", valign="top")
            else:
                tex(lab, cx, yy + 2 if up else yy - 2, size, "#FFFFFF", "center", valign="top" if up else "bottom")

    def quiver(self, X, Y, U, V, col=INK, w=0.6, scale=None, head=3.0, min_len=0.6, compress=None, cap=None,
               colors=None, opacity=None) -> float:
        r"""Draw arrows ``(U, V)`` at ``(X, Y)``, all in data units, and return the scale used.

        ``scale`` (pt per data unit of the vector) defaults to the value that makes the longest arrow about 0.9
        times the arrow spacing; it is returned so other frames can reuse it. Arrows shorter than ``min_len`` pt
        are left out. Two engine calls in total (shafts, heads), per colour. ``compress="tanh"`` draws an arrow of
        length $\ell$ pt as $c \tanh(\ell / c)$ long, with $c$ = ``cap``; ``colors=[…]`` splits them by length into
        colour classes (see :func:`splinx.plot.fields.quiver`)."""
        from .plot.fields import quiver
        return quiver(self, X, Y, U, V, col, w, scale, head, min_len, compress, cap, colors, opacity)

    def cells(self, M, lo, hi, stops=SEQ, fmt=None, size=6.0, gap=0.0):
        """Draw a heat map of vector cells filling the window.

        ``M[i, j]`` has ``i`` along y (bottom row first). ``fmt``
        (a format string or function, as in :meth:`bars`) writes each value in its cell, in white on dark
        cells; a function returning ``""`` or ``None`` leaves that cell blank. ``gap``: pt of white space between cells. Unlike :meth:`heat` it stays vector."""
        M = np.atleast_2d(np.asarray(M, float))
        rows, cols = M.shape
        C = cmap(M, lo, hi, stops)
        cw, ch = self.w / cols, self.h / rows
        for i in range(rows):
            for j in range(cols):
                if not np.isfinite(M[i, j]):
                    continue
                x, y = self.x0 + j * cw, self.y0 + (rows - 1 - i) * ch
                r, g, b = (int(v) for v in C[i, j])
                rect(x + gap / 2, y + gap / 2, cw - gap, ch - gap, fill=f"#{r:02X}{g:02X}{b:02X}", stroke=None)
                if fmt:
                    lab = fmt(M[i, j]) if callable(fmt) else f"${fmt.format(M[i, j])}$"
                    if not lab:
                        continue  # fmt returned "" or None: this cell stays blank
                    dark = 0.2126 * r + 0.7152 * g + 0.0722 * b < 140
                    tex(lab, x + cw / 2, y + ch / 2, size, "#FFFFFF" if dark else INK, "center", valign="middle",
                        maxw=cw - 2)


def legend(items, x, y, size=None, gap=None, row=False, gap_x=None) -> tuple:
    """Draw a legend and return its width and height in pt.

    ``items = [(label, colour, kind)]`` with kind ``line | dash | dot | step | box``.

    Drawn downwards ``gap`` pt apart, or with ``row=True`` left to right, each item placed after the measured
    width of the previous label plus ``gap_x``. ``size`` defaults to
    :func:`label_size` (6.5 pt on a paper figure, larger on a bigger canvas); the keys, ``gap`` (11) and ``gap_x``
    (10) grow with it.
    """
    size = label_size(size)
    k = size / 6.5
    gap = 11 * k if gap is None else gap
    gap_x = 10 * k if gap_x is None else gap_x
    xx, yy, width = x, y, 0.0
    for lab, col, kind in items:
        if kind in ("line", "dash", "step"):
            poly([[xx, yy - 2.2 * k], [xx + 13 * k, yy - 2.2 * k]], stroke=col, width=(1.2 if kind != "dash" else 0.9) * k,
                 dash=[2.5 * k, 2 * k] if kind == "dash" else None, fill=None)
        elif kind == "dot":
            dots([[xx + 6.5 * k, yy - 2.2 * k]], 1.8 * k, col)
        elif kind == "box":
            rect(xx + 2 * k, yy - 6 * k, 9 * k, 7.5 * k, fill=col, stroke=None)
        w = 17 * k + tex(lab, xx + 17 * k, yy, size, ink()[0])
        if row:
            xx += w + gap_x
            width = xx - gap_x - x
        else:
            yy += gap
            width = max(width, w)
    height = size * 1.2 if row else gap * max(len(items) - 1, 0) + size * 1.2
    return width, height


# ---------------------------------------------------------------- the packs, loaded when first used
# Every pack's names are sx.<name> too, but its module is imported only when one of them is first used, so
# ``from splinx import draw as sx`` stays quick (the packs: splinx.anim, .plot, .geo, .three, .cs, .physics,
# .chem, .math); ``sx.chem`` etc. is the pack itself.
_PACK_NAMES = {
    ".anim.export": ('Anim',),
    ".anim.profiler": ('Profile', 'profile',),
    ".three.scene": ('Camera', 'Scene3D', 'camera_path', 'orbit',),
    ".plot.charts": ('Broken', 'colorbar', 'nice_ticks',),
    ".three.gaussians": ('splats',),
    ".three.iso": ('Grid', 'Mesh', 'isosurface',),
    ".three.axes3d": ('ThreeDAxes',),
    ".three.video": ('render_video', 'turntable',),
    ".three.gltf": ('import_scene', 'ImportedScene'),
    ".three.live": ('Solid', 'extrude', 'revolve', 'inflate', 'model', 'solids', 'splat_scene', 'checker', 'decal', 'Detail', 'detail', 'obj_text', 'export_3d', 'plane', 'material_presets',
                    'expand_wireframes', 'MATERIALS', 'LIGHTS', 'BEVELS', 'UNWRAPS', 'ISLANDS', 'WIRE_EDGES', 'WIRE_HIDDEN',),
    ".anim.timeline": ('EASINGS', 'Animation', 'ValueTo', 'camera_matrix', 'Animate', 'Camera3D', 'CameraMove', 'Chain', 'FadeIn', 'FadeOut', 'Indicate',
                       'Lagged', 'MoveAlongPath', 'MoveTo', 'Sequence', 'Together', 'Transform', 'Wave', 'Write',
                       'add', 'camera', 'ease', 'play', 'remove', 'sequence', 'view', 'wait', 'slide', 'next_slide', 'Value', 'decimal',
                       'PlotLine', 'PlotArea', 'Riemann', 'Warp', 'ApplyMatrix', 'ApplyComplex', 'Homotopy',
                       'TracedPath', 'Circumscribe', 'CrossFade', 'squish', 'background', 'inset', 'Create', 'sound', 'voiceover', 'audio_duration', 'narrator', 'speak', 'pronounce', 'effect_sound',
                       'at_word', 'Spoken',
                       'Uncreate', 'Unwrite', 'Grow', 'GrowArrow', 'SpinIn', 'Shrink', 'Rotate', 'Scale',
                       'PassingFlash', 'Wiggle', 'Flash', 'Broadcast', 'FocusOn', 'Cycle', 'Swap', 'ChangeSpeed',
                       'Type', 'Blink', 'TransformMatchingTex', 'TransformMatchingShapes',
                       'ValueTracker',),
    ".anim.updaters": ('Updated', 'updated', 'now', 'always_redraw',),
    ".anim.equations": ('EquationSteps', 'match_equations',),
    ".compute_cache": ('cached',),
    ".look": ('finish', 'FINISH_PRESETS',),
    ".diagram.core": ('Penrose',),
    ".diagram.lang": ('penrose', 'PenroseError',),
    ".anim.lift": ('lift', 'dissolve',),
    ".anim.insets": ('Inset', 'clip_polygon',),
    ".anim.labels": ('LabelPlan', 'callout', 'keep_clear', 'label_plan', 'plan_labels',),
    ".anim.motion": ('check_motion', 'label_tracks', 'object_issues',),
    ".annotate": ('backdrop', 'brace', 'Brace', 'BraceBetweenPoints', 'cross', 'link', 'part', 'surround', 'underline',),
    ".plaintext": ('text', 'textbox', 'textw', 'fonts', 'add_font',),
    ".bib": ('bibliography', 'cite', 'references', 'citations',),
    ".plot.axes": ('NumberLine',),
    ".plot.tables": ('Table', 'entry', 'matrix',),
    ".plot.fields": ('iso_bands', 'iso_band_paths', 'mesh_band_paths', 'quiver',),
    ".cs.codeblock": ('code',),
    ".cs.graphs": ('Graph',),
    ".physics.flows": ('Flow', 'vector_field',),
    ".physics.sim": ('Particles', 'Cloth', 'Gas', 'NBody', 'DoublePendulum', 'Boids', 'Liquid2D',),
    ".chem.sources": ('molecule',),
    ".chem.unfold": ('Unfold',),
    ".chem.placed": ('Drawing2D',),
    ".chem.reactions": ('Reaction', 'reaction',),
    ".chem.mechanism": ('Curly', 'curly',),
    ".chem.textbooks": ('Mechanism', 'textbook',),
    ".chem.world": ('Eye', 'World', 'eye_path',),
    ".chem.react3d": ('Reaction3D', 'reaction3d',),
    ".chem.trajectories": ('Trajectory', 'trajectory',),
    ".chem.proteins": ('Protein', 'protein',),
    ".chem.folding": ('Folding', 'fold',),
    ".chem.dynamics": ('MD', 'md',),
    ".chem.foldplots": ('contact_map', 'fold_landscape', 'fold_series',),
    ".chem.structures": ('Molecule', 'read_pdb', 'read_sdf', 'read_xyz',),
    ".geo.booleans": ('difference', 'exclusion', 'intersection', 'union', 'Boolean', 'Union', 'Intersection',
                      'Difference', 'Exclusion',),
    ".svgin": ('svg',),
    ".tikzin": ('tikz', 'TikzFigure', 'tikz_examples', 'export_tikz'),
    ".geo.shapes": ('angle', 'annulus', 'arc', 'ellipse', 'polygon', 'sector', 'star', 'equal_ticks', 'parallel_marks',),
    ".geo.tangents": ('tangent_circles', 'common_tangents', 'crossings', 'trim_at_crossings', 'path_data', 'BiTangent',),
    ".layout": ('align_to', 'arrange', 'grid', 'group', 'move_to', 'next_to', 'rotate', 'scale', 'shift', 'to_edge',),
    ".anim.morphs": ('Drawing', 'Item', 'Morph', 'capture', 'key', 'lerp_color', 'morph', 'parse_path', 'partial', 'path_d',
                     'resample',),
    ".math.theme": ('Theme', 'math_theme', 'phase_colors', 'density_lut', 'density_colors',),
    ".math.sampling": ('clip_polyline', 'clip_segments', 'sample_function',),
    ".math.calculus": ('fplot', 'derivative', 'Tangent', 'EpsilonDelta', 'epsilon_delta', 'taylor_coeffs',
                       'convergence_radius', 'TaylorSeries', 'integrate', 'Accumulation', 'darboux', 'Darboux',),
    ".math.series": ('PowerSeriesDisc', 'PartialSums', 'GeometricSquares',),
    ".math.multivar": ('level_sets', 'level_colors', 'gradient', 'gradient_field', 'flow_paths', 'GradientFlow',
                       'planar', 'surface_with_levels',),
    ".math.linalg": ('LinearMap', 'LinearPlane', 'MatrixPath', 'Eigen2', 'eigen2', 'EigenProbe', 'MatVec',
                     'ChangeOfBasis',),
    ".math.space3d": ('LinearSpace3D',),
    ".math.matrices": ('Matrix',),
    ".math.matops": ('Determinant', 'MatMul',),
    ".math.factor": ('EigenDecomposition', 'Factorization', 'SVD',),
    ".math.conformal": ('ConformalGrid', 'ApplyConformal', 'power_path', 'critical_points', 'cderiv',),
    ".math.domain": ('domain_color', 'domain_rgb', 'domain_color_vector', 'phase_sectors', 'phase_net', 'colouring',
                     'phase_wheel', 'phase_wheel_stops',),
    ".math.sphere": ('stereo', 'stereo_inv', 'RiemannSphere', 'LiftToSphere', 'SphereMap', 'MobiusFlow', 'mobius',),
    ".math.contour": ('contour_integral', 'residue', 'winding_number', 'circle_contour', 'ellipse_contour',
                      'ContourIntegral',),
    ".math.dynamics": ('complex_window', 'zoom_width', 'escape_time', 'fractal_rgb', 'fractal', 'logistic',
                       'bifurcation_rgb', 'bifurcation', 'Cobweb', 'SYSTEMS', 'trajectories', 'attractor_trails', 'ODEParticles', 'IFS',
                       'ifs',),
    ".math.phase": ('FixedPoint', 'classify', 'jacobian2', 'fixed_points', 'nullclines', 'separatrices',
                    'phase_portrait', 'fixed_point_mark',),
    ".math.number": ('primes', 'is_prime', 'ulam', 'sacks', 'polar_spiral', 'times_table', 'zeta',
                     'riemann_siegel_theta', 'hardy_z', 'zeta_zeros', 'gaussian_primes', 'euclid_squares',),
    ".math.construct": ('Construction',),
    ".math.proof": ('Proof',),
    ".math.symmetry": ('Dihedral', 'cayley_graph', 'PLATONIC', 'rotation_axes', 'rotate_about', 'draw_polyhedron',
                       'WALLPAPER', 'wallpaper',),
    ".math.curves": ('SpaceCurve', 'frenet_arrows', 'osculating_circle', 'evolute', 'involute', 'geodesic',),
    ".math.mesh": ('load_mesh', 'stanford_bunny', 'face_normals', 'vertex_normals', 'angle_defect', 'vertex_areas',
                   'gaussian_curvature', 'mean_curvature', 'principal_curvatures', 'principal_directions',
                   'euler_characteristic', 'gauss_bonnet', 'developability', 'developable_flow', 'smooth_values', 'segment_mesh', 'flatten_patch',
                   'patch_stretch', 'Papercraft', 'papercraft', 'Unfolding', 'unfold', 'Unroll', 'unroll', 'smoothing_flow', 'match_shape', 'curvature_colors',
                   'draw_mesh',),
    # splinx.math.prob (a subpackage of math)
    ".math.prob._rng": ('substream', 'brownian_table',),
    ".math.prob.measures": ('Cloud', 'GMM',),
    ".math.prob.bands": ('density', 'density_levels', 'density_raster', 'particles', 'trails',),
    ".math.prob.ot": ('OTPlan', 'assignment', 'cost_matrix', 'ot_exact', 'sinkhorn', 'wasserstein', 'wp_1d',
                      'w2_gaussian', 'brenier_gaussian', 'gaussian_geodesic', 'c_transform', 'sqrtm_psd',),
    ".math.prob.otviz": ('CouplingLines', 'McCann', 'mass_classes', 'CouplingMatrix', 'SinkhornAnneal',
                         'KantorovichPotentials', 'QuantileView', 'GaussianBrenier', 'ellipse_points',),
    ".math.prob.graphs": ('TransportGraph', 'grid_graph', 'complete_graph', 'path_graph', 'knn_graph', 'beckmann',
                          'divergence',
                          'BeckmannResult',),
    ".math.prob.fluxes": ('BeckmannFlow', 'MassPackets',),
    ".math.prob.simplex": ('Ternary', 'Dirichlet', 'simplex_mesh', 'simplex_lattice', 'barycentric', 'View3',
                           'Tetrahedron', 'ProductSimplex', 'fisher_rao', 'fisher_rao_geodesic', 'hellinger', 'sqrt_lift',),
    ".math.prob.dbtm": ('HierarchicalCode', 'DBTMField', 'CoarseToFine', 'CommitmentPlot',),
    ".math.prob.sde": ('integrate', 'Schedule',),
    ".math.prob.catdiff": ('WrightFisher', 'DirichletPath', 'CategoricalCTMC',),
    ".math.prob.diffusion": ('Diffusion', 'ForwardNoising', 'ReverseSDE', 'ProbabilityFlow', 'ScoreField',
                             'DensityEvolution', 'mode_masses',),
    ".math.prob.flowmatch": ('FlowMatching', 'cond_path', 'ot_pairs', 'RectifiedFlow', 'kernel_velocity',
                             'straightness', 'path_energy', 'flow_paths_ode', 'FlowPaths',),
    ".math.prob.bridge": ('brownian_bridge', 'SchrodingerBridge', 'I2SBToy', 'path_length',),
    # splinx.math.manifold (a subpackage of math)
    ".math.manifold.forms": ('signed_area', 'jacobian', 'jacobian_det', 'curl2', 'oriented_parallelogram',
                             'SignedFan', 'covector_strokes', 'FormTiles', 'PullbackGrid', 'circulation',
                             'CirculationSquare',),
    ".math.manifold.bump": ('flat_exp', 'smooth_step', 'radial_bump', 'standard_bump', 'PartitionOfUnity',
                            'StackedBumps', 'BumpBuild',),
    ".math.manifold.charts": ('Chart', 'Atlas', 'stereographic', 'angle_chart', 'ChartPair', 'chart_grid_3d',
                              'IntegralBars',),
    ".math.manifold.surfaces": ('ParamSurface', 'tissot', 'blend_metrics', 'metric_ellipse',),
    ".math.manifold.stokes": ('CellCirculation', 'oriented_boundary', 'ColumnCollapse', 'Planimeter',
                              'line_integral',),
    ".math.manifold.flows": ('flow_map', 'flow_paths2', 'FormTransport', 'divergence2',),
    ".math.manifold.homotopy": ('SweptRibbon', 'ray_potential', 'CubeLemma', 'loop_integral',),
    ".math.manifold.gauss": ('gauss_curvature', 'total_curvature', 'normal_patch', 'angle_defects',
                             'euler_characteristic',),
    ".math.manifold.degree": ('circle_degree', 'preimages', 'SignedPreimages',),
    ".math.manifold.moser": ('MoserFlow', 'MoserView',),
    ".math.manifold.cohomology": ('Diagram', 'DiagramToken', 'FibreIntegral',),
}
_PACKS = ("anim", "plot", "geo", "three", "cs", "physics", "chem", "math", "deck")
_LAZY = {name: module for module, names in _PACK_NAMES.items() for name in names}


def __getattr__(name):
    module = _LAZY.get(name)
    if module is None and name in _PACKS:
        module = "." + name
    if module is None:
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    import importlib
    mod = importlib.import_module(module, __package__)
    value = mod if module == "." + name else getattr(mod, name)
    globals()[name] = value  # found directly from now on
    return value


def __dir__():
    return sorted(set(globals()) | set(_LAZY) | set(_PACKS))
