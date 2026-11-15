"""Running an animation script without the app, to render stills, contact sheets, profiles and exports.

This module is behind ``python -m splinx render``, ``profile``, ``export`` and ``slides``. It is how an agent or a
build checks chosen frames of an animation quickly, or writes a finished video or deck from the command line, with
the same script that runs in the app's Script panel.

    python -m splinx render script.py --frames 1,120,240 --out stills/      # chosen frames as PNGs
    python -m splinx render script.py --sheet sheet.png                     # a contact sheet of 12 frames
    python -m splinx render script.py --frames 1-240:20 --sheet s.png --out stills/ --scale 0.5
    python -m splinx profile script.py --count 60                          # where the frame time goes
    python -m splinx export script.py --format mov --out clip.mov           # ProRes 4444 with alpha (transparent)
    python -m splinx slides script.py --html --pdf --beamer deck/figs       # a presentation (sx.slide marks)

The script runs as it is, in a process of its own on a headless engine (``$SPLINX_PORT`` / ``$SPLINX_LIVE`` are
dropped, so it never draws into a running app): its ``Anim.preview()`` (which ``mp4()``, ``gif()``, ``frames()`` …
call first) renders the chosen frames instead, through the export mode of :mod:`splinx.anim.export`, and its own
exports write nothing.
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys

from .anim.export import EXPORT_ENV, HEADLESS_ENV, PROGRESS_PREFIX

__all__ = ["run_script", "main"]

# The variables that point a script at the app: never passed on.
_APP_ENV = ("SPLINX_PORT", "SPLINX_LIVE", EXPORT_ENV, HEADLESS_ENV)


def run_script(script: str, spec: dict, args: list | None = None, echo: bool = True) -> dict:
    """Run ``script`` with ``args`` headless in export mode ``spec`` and return the export's ``done`` report.

    The script's own output is echoed (``echo``), the progress lines are not."""
    script = os.path.abspath(os.path.expanduser(script))
    if not os.path.isfile(script):
        raise SystemExit(f"splinx: no script {script}")
    env = {k: v for k, v in os.environ.items() if k not in _APP_ENV}
    env[EXPORT_ENV] = json.dumps(spec)
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    env["PYTHONPATH"] = here + (os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else "")
    proc = subprocess.Popen([sys.executable, script, *(args or [])], stdout=subprocess.PIPE, text=True, env=env)
    done = None
    for line in proc.stdout:
        if line.startswith(PROGRESS_PREFIX):
            msg = json.loads(line[len(PROGRESS_PREFIX):])
            done = msg.get("done", done)
        elif echo:
            sys.stdout.write(line)
    if proc.wait():
        raise SystemExit(f"splinx: {os.path.basename(script)} failed (exit {proc.returncode})")
    if done is None:
        raise SystemExit(f"splinx: {os.path.basename(script)} rendered nothing: it needs an sx.Anim that calls "
                         ".preview() or an export (mp4, gif, webp, frames, web)"
                         + (f" named {spec['name']!r}" if spec.get("name") else ""))
    return done


def _common(p):
    p.add_argument("script", help="the animation script (run as it is)")
    p.add_argument("--frames", help='frames, 1-based: "1,120,240", "1-240:30" (every 30th), "last"')
    p.add_argument("--count", type=int, help="this many frames spread evenly (render: 12 by default; profile: all)")
    p.add_argument("--scale", type=float, help="pixels per point (default 1)")
    p.add_argument("--width", type=float, help="the frames' width in pixels (instead of --scale)")
    p.add_argument("--fps", type=float, help="frame rate (default the animation's)")
    p.add_argument("--name", help="the sx.Anim to render when the script has several (default the first)")
    p.add_argument("--args", nargs=argparse.REMAINDER, default=[], help="arguments for the script")


def _spec(a, fmt: str) -> dict:
    spec = {"format": fmt}
    for key in ("frames", "count", "scale", "width", "fps", "name"):
        if getattr(a, key, None) is not None:
            spec[key] = getattr(a, key)
    return spec


def _render(a):
    if not a.out and not a.sheet:
        a.sheet = os.path.splitext(os.path.basename(a.script))[0] + "-sheet.png"
    spec = _spec(a, "stills")
    spec["workers"] = a.workers
    if a.out:
        spec["path"] = os.path.abspath(os.path.expanduser(a.out))
    if a.sheet:
        spec["sheet"] = os.path.abspath(os.path.expanduser(a.sheet))
    if a.cols:
        spec["cols"] = a.cols
    if a.bg:
        spec["bg"] = a.bg
    done = run_script(a.script, spec, a.args)
    ks = done["frames"]
    print(f"rendered frames {', '.join(map(str, ks))} of {done['of']} ({done['width']}×{done['height']} px)")
    if done.get("files"):
        print(f"  stills: {os.path.dirname(done['files'][0])}/ ({len(done['files'])} PNGs)")
    if done.get("sheet"):
        print(f"  sheet:  {done['sheet']}")


def _export(a):
    spec = _spec(a, a.format)
    spec["workers"] = a.workers
    if a.out:
        spec["path"] = os.path.abspath(os.path.expanduser(a.out))
    if a.bg:
        spec["bg"] = a.bg
    if a.keep_background:
        spec["keep_background"] = True
    done = run_script(a.script, spec, a.args)
    print(f"wrote {done['path']} ({done['frames']} frames, {done['width']}×{done['height']} px, {done['fps']} fps)")


def _slides(a):
    if not (a.html or a.pdf or a.beamer):
        a.html = a.pdf = True
    spec = {"format": "slides", "dir": os.path.abspath(os.path.expanduser(a.out or "."))}
    for key in ("html", "pdf"):
        v = getattr(a, key)
        if v:
            spec[key] = True if v is True else os.path.abspath(os.path.expanduser(v))
    if a.beamer:
        spec["beamer"] = os.path.abspath(os.path.expanduser(a.beamer))
        spec["tex_dir"] = a.tex_dir
    for key in ("base", "overlays", "width", "fps", "name", "workers"):
        if getattr(a, key, None) is not None:
            spec[key] = getattr(a, key)
    if getattr(a, "deck", None):
        spec["deck"] = os.path.abspath(os.path.expanduser(a.deck)) if os.path.isdir(os.path.expanduser(a.deck)) else a.deck
    if a.height:
        spec["height"] = True if a.height == "textheight" else a.height
    if a.no_stops:
        spec["stops"] = False
    done = run_script(a.script, spec, a.args)
    print(f"{done['name']}: {len(done['slides'])} slides, {done['duration']:g} s")
    for i, sl in enumerate(done["slides"], 1):
        print(f"  {i:>2}. {sl['label']}  {sl['start']:g}-{sl['end']:g} s" + ("  (loops)" if sl["loop"] else ""))
    if done.get("html"):
        print(f"  html:   {done['html']}  (→ / Space next, ← back, F full screen, ?slide=k)")
    if done.get("pdf"):
        print(f"  pdf:    {done['pdf']}")
    if done.get("beamer"):
        b = done["beamer"]
        print(f"  beamer: {b['dir']} ({b['frames']} frames), {b['tex']}")
        print(f"          {b['janim']}")


def _profile(a):
    from .anim.profiler import Profile
    spec = _spec(a, "profile")
    if a.no_raster:
        spec["raster"] = False
    prof = Profile(run_script(a.script, spec, a.args)["profile"])
    print(prof.table(a.worst))
    if a.json:
        with open(os.path.expanduser(a.json), "w") as fh:
            json.dump(prof.data, fh, indent=1)
        print(f"\nper-frame timings: {a.json}")


def main(argv: list | None = None):
    """Run the command line of ``python -m splinx`` with ``argv`` (default the process's arguments)."""
    ap = argparse.ArgumentParser(prog="python -m splinx", description="Splinx scripts without the app")
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("render", help="render chosen frames of an animation script as PNGs and/or a contact sheet")
    _common(r)
    r.add_argument("--out", help="folder for the stills (<name>-00120.png …)")
    r.add_argument("--sheet", help="contact sheet PNG (default <script>-sheet.png when --out isn't given)")
    r.add_argument("--cols", type=int, help="contact sheet columns (default about square)")
    r.add_argument("--bg", help='background: "#rrggbb", "transparent" (default white)')
    r.add_argument("--workers", type=int, default=min(4, os.cpu_count() or 1), help="engines rendering in parallel")
    r.set_defaults(fn=_render)
    e = sub.add_parser("export", help="export an animation script: mp4, gif, webp, PNG frames, or with alpha mov / webm")
    _common(e)
    e.add_argument("--format", default="mp4", choices=["mp4", "gif", "webp", "frames", "mov", "webm"],
                   help="mov: ProRes 4444 with alpha; webm: VP9 with alpha; frames: RGBA PNGs")
    e.add_argument("--out", help="the file (frames: the folder); default <OUT>/<name>.<format>")
    e.add_argument("--bg", help='"transparent" (default for mov / webm), "document" (white) or "#rrggbb"')
    e.add_argument("--keep-background", action="store_true", help="keep sx.background backdrops in a transparent export")
    e.add_argument("--workers", type=int, default=min(4, os.cpu_count() or 1), help="engines rendering in parallel")
    e.set_defaults(fn=_export)
    sl = sub.add_parser("slides", help="a presentation of an animation script's slides (sx.slide): HTML, a PDF of "
                        "the held frames, frames and the \\janim call for a Beamer deck")
    sl.add_argument("script", help="the animation script (run as it is)")
    sl.add_argument("--html", nargs="?", const=True, help="the HTML presentation (default <out>/<name>.html)")
    sl.add_argument("--pdf", nargs="?", const=True, help="one PDF, a page per slide (default <out>/<name>-keyframes.pdf)")
    sl.add_argument("--beamer", metavar="DIR", help="the deck's figure folder: DIR/<base>-1.pdf …, <base>-slides.tex")
    sl.add_argument("--base", help="file name of the Beamer frames (default the animation's name)")
    sl.add_argument("--tex-dir", help="the folder as the deck names it in \\janim (default DIR's last part)")
    sl.add_argument("--overlays", choices=["boundaries", "slides"], help="key frames: slide boundaries (default) or "
                    "slide ends (overlay k = slide k)")
    sl.add_argument("--width", help="\\janim's width (default \\linewidth)")
    sl.add_argument("--height", help="fit by height with \\janimh: a TeX length, or textheight")
    sl.add_argument("--no-stops", action="store_true", help="no stops= (where a deck's web build pauses)")
    sl.add_argument("--fps", type=float, help="frame rate of the Beamer frames (default the animation's)")
    sl.add_argument("--deck", help="style the HTML like a deck: a deck folder (sx.deck.new) or a palette name")
    sl.add_argument("--out", help="folder for the default HTML and PDF paths (default here)")
    sl.add_argument("--name", help="the sx.Anim to present when the script has several (default the first)")
    sl.add_argument("--workers", type=int, default=min(4, os.cpu_count() or 1), help="engines drawing frames in parallel")
    sl.add_argument("--args", nargs=argparse.REMAINDER, default=[], help="arguments for the script")
    sl.set_defaults(fn=_slides)
    p = sub.add_parser("profile", help="time an animation script's frames: python / engine / raster, shapes, worst frames")
    _common(p)
    p.add_argument("--worst", type=int, default=8, help="how many of the slowest frames to list")
    p.add_argument("--json", help="write every frame's timings here")
    p.add_argument("--no-raster", action="store_true", help="don't render pixels (time python and engine only)")
    p.set_defaults(fn=_profile)
    from .deck.cli import add_parser as _deck_parser
    _deck_parser(sub)
    a = ap.parse_args(argv)
    a.fn(a)


if __name__ == "__main__":
    main()
