"""The deck build, which makes the PDF, the handout, the web deck and its offline HTML from a deck's folder.

A deck written by ``sx.deck.new`` is built here, from Python with ``sx.deck.build`` or from the command line with
``python -m splinx deck build DIR``. Each output is made only when its tools are present, and the slides and videos
of the web deck are cached by content, so a rebuild redraws only what changed.

    sx.deck.build("talk")                         # everything deck.json asks for, into talk/build/
    sx.deck.build("talk", only="pdf")             # pdf | handout | notes | web | animated
    python -m splinx deck build talk [--only pdf] [--workers 2] [--animated-pdf] [--max-mb 90]

* **PDF** ``build/<slug>.pdf``: ``main.tex`` compiled with tectonic (one page per overlay; the theme writes
  ``main.pagemap``, "page frame anim" per page).
* **Handout** ``build/<slug>-handout.pdf``: a copy of main.tex with Beamer's ``handout`` option (one page per
  frame, animations at their last frame).
* **Notes** ``build/<slug>-notes.pdf`` (only when asked: ``only="notes"`` or ``"notes": true`` in ``deck.json``):
  the handout with each frame's speaker notes (its ``\\note``) on a page after it (Beamer's ``show notes``).
* **Web deck** ``build/web/``: ``main-web.tex`` defines ``\\webdensemode`` (every ``\\janim`` shows all its frames),
  then every static page becomes a vector SVG (``pdftocairo``) and every animation one MP4 (``ffmpeg``: dense
  animations at their ``\\animfps`` rate, sparse ones held 0.65 s with 0.2 s cross-fades; 2160 px high by default),
  with ``manifest.json`` (title, venue, date, per page: src, frame, anim, video, stops, autoplay) and ``cover.png``.
  Slides and videos are cached by the content fingerprint of their pages (``tmp/webcache``), so a rebuild only
  redraws what changed.
* **Offline HTML** ``build/<slug>.html``: the whole web deck in one file (:mod:`splinx.deck.offline`), under 90 MB.
* **Animated PDF** (``animated_pdf=True``) ``build/<slug>-animated.pdf``: the presentation PDF with each
  animation timed to play on a click in full-screen readers (Acrobat, Skim, Okular, pdfpc).

Needs tectonic (or latexmk with XeLaTeX); the web deck also needs poppler (pdftocairo, pdftoppm), ffmpeg and
pikepdf. A missing tool skips that output with a message instead of failing the rest.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys

__all__ = ["build", "main", "animate_pdf", "variant"]

OUT_FPS = 30


def _say(quiet, *a):
    if not quiet:
        print(*a, file=sys.stderr, flush=True)


def variant(deck: str, main: str, kind: str) -> str:
    """Writes a handout or web variant of the deck's LaTeX next to ``main`` and returns its file name.

    The variant is ``<job>-handout.tex`` (Beamer's handout option), ``<job>-notes.tex`` (the handout with the
    speaker notes on pages of their own), ``<job>-web.tex`` (``\\webdensemode`` before the preamble) or
    ``<job>-web-handout.tex``."""
    job = main[:-4]
    with open(os.path.join(deck, main), encoding="utf-8") as fh:
        src = fh.read()
    if "handout" in kind or kind == "notes":
        src, n = re.subn(r"\\documentclass\[([^\]]*)\]\{beamer\}",
                         lambda m: "\\documentclass[" + m.group(1) + ",handout]{beamer}", src, count=1)
        if not n:
            src = src.replace("\\documentclass{beamer}", "\\documentclass[handout]{beamer}", 1)
    if kind == "notes":
        src = re.sub(r"(\\documentclass[^\n]*\{beamer\}[^\n]*\n)", lambda m: m.group(1) + "\\setbeameroption{show notes}\n",
                     src, count=1)
    if "web" in kind:
        first, rest = src.split("\n", 1)
        src = first + "\n\\def\\webdensemode{}\n" + rest
    name = f"{job}-{kind}.tex"
    with open(os.path.join(deck, name), "w", encoding="utf-8") as fh:
        fh.write(src)
    return name


def _compile(deck: str, tex: str, quiet: bool) -> str:
    """Compile ``tex`` in ``deck``; returns the PDF's path (raises RuntimeError with the log's tail on failure)."""
    if shutil.which("tectonic"):
        cmd = ["tectonic", "-X", "compile", "--keep-intermediates", tex]
    elif shutil.which("latexmk"):
        cmd = ["latexmk", "-xelatex", "-interaction=nonstopmode", tex]
    else:
        raise RuntimeError("no TeX engine: install tectonic (https://tectonic-typesetting.github.io) or latexmk")
    _say(quiet, f"compiling {tex}")
    r = subprocess.run(cmd, cwd=deck, capture_output=True, text=True)
    if r.returncode != 0:
        tail = "\n".join((r.stdout + r.stderr).strip().splitlines()[-25:])
        raise RuntimeError(f"{tex} failed to compile:\n{tail}")
    return os.path.join(deck, tex[:-4] + ".pdf")


def _read_pagemap(path):
    pages = []
    with open(path) as fh:
        for line in fh:
            parts = line.split()
            if len(parts) == 3:
                pages.append({"page": int(parts[0]), "frame": int(parts[1]), "anim": parts[2] == "1"})
    return pages


def _read_anim(path):
    fps_of, stops_of, loop_of = {}, {}, set()
    if os.path.exists(path):
        with open(path) as fh:
            for line in fh:
                parts = line.split()
                if len(parts) < 2:
                    continue
                try:
                    fr, fps = int(parts[0]), float(parts[1])
                except ValueError:
                    continue
                fps_of[fr] = fps
                if "loop" in parts[2:]:      # "\animfps{30 loop}": plays on arrival and loops
                    loop_of.add(fr)
                for w in parts[2:]:          # "\animfps{20 stops=40,80}": the viewer pauses there
                    if w.startswith("stops="):
                        stops_of[fr] = [int(n) for n in w[6:].split(",") if n]
    return fps_of, stops_of, loop_of


def _page_size(pdf):
    import pikepdf
    with pikepdf.open(pdf) as doc:
        box = [float(x) for x in doc.pages[0].mediabox]
    return box[2] - box[0], box[3] - box[1]


def web(deck: str, pdf: str, job: str, out: str, cfg: dict, workers: int = 4, video_height: int = 2160,
        quiet: bool = False) -> dict:
    """Makes the web deck of a compiled web PDF in ``out`` and returns its manifest.

    The PDF's ``.pagemap`` and ``.anim`` files must lie next to it, named after ``job``."""
    import numpy as np
    from concurrent.futures import ThreadPoolExecutor
    from PIL import Image

    from . import webcache

    pages = _read_pagemap(os.path.join(deck, job + ".pagemap"))
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    w_pt, h_pt = _page_size(pdf)
    aspect = w_pt / h_pt
    VH = int(video_height) // 2 * 2
    VW = int(round(VH * aspect / 2)) * 2
    cache = os.path.join(deck, "tmp", "webcache")
    fp = webcache.Fingerprints(pdf)
    stats = {"svg": [0, 0], "video": [0, 0]}
    ends = {}
    for pg in pages:
        if pg["anim"]:
            e = ends.setdefault(pg["frame"], [pg["page"], pg["page"]])
            e[1] = pg["page"]
    keep = {p for e in ends.values() for p in e}
    for pg in pages:               # vector SVGs of the static pages; an animation keeps its first and last page
        if pg["anim"] and pg["page"] not in keep:
            continue
        name = f"slide-{pg['page']:03d}.svg"
        k = webcache.key(webcache.SVG_VERSION, fp.page(pg["page"]))
        if webcache.fetch(cache, k, ".svg", os.path.join(out, name)):
            stats["svg"][0] += 1
        else:
            subprocess.run(["pdftocairo", "-svg", "-f", str(pg["page"]), "-l", str(pg["page"]), pdf,
                            os.path.join(out, name)], check=True)
            webcache.store(cache, k, ".svg", os.path.join(out, name))
            stats["svg"][1] += 1
        pg["src"] = name
    for pg in pages:
        if "src" not in pg:
            pg["src"] = f"slide-{ends[pg['frame']][0]:03d}.svg"
    fps_of, stops_of, loop_of = _read_anim(os.path.join(deck, job + ".anim"))
    groups = {}
    for pg in pages:
        if pg["anim"]:
            groups.setdefault(pg["frame"], []).append(pg)
    tmpdir = os.path.join(deck, "tmp", "webanim")
    os.makedirs(tmpdir, exist_ok=True)

    def raster_range(pages_):
        # one pdftoppm run per range of consecutive pages (the PDF is parsed once), written as uncompressed PPM:
        # skipping the PNG encode and decode makes a 4K frame about 3x faster, with identical pixels
        if any(b - a != 1 for a, b in zip(pages_, pages_[1:])):
            return [im for p in pages_ for im in raster_range([p])]
        stem = f"r{pages_[0]:05d}"
        subprocess.run(["pdftoppm", "-scale-to-x", str(VW), "-scale-to-y", str(VH), "-forcenum", "-sep", "_",
                        "-f", str(pages_[0]), "-l", str(pages_[-1]), pdf, os.path.join(tmpdir, stem)], check=True)
        made = {int(f.rsplit("_", 1)[1][:-4]): f for f in os.listdir(tmpdir)
                if f.startswith(stem + "_") and f.endswith(".ppm")}
        ims = []
        for p in pages_:
            path = os.path.join(tmpdir, made[p])
            ims.append(np.asarray(Image.open(path).convert("RGB")))
            os.remove(path)
        return ims

    def raster(page):
        return raster_range([page])[0]

    for fr, grp in groups.items():
        fps = fps_of.get(fr)
        if fr in stops_of and fps:
            for pg in grp:
                pg["stops"] = [round((n - 1) * max(1, round(OUT_FPS / fps)) / OUT_FPS, 3) for n in stops_of[fr]]
        name = f"anim-{fr:03d}.mp4"
        loop = fr in loop_of
        if loop:
            for pg in grp:
                pg["autoplay"] = True
        vk = webcache.key(webcache.VIDEO_VERSION, VW, VH, OUT_FPS, fps, *(["loop"] if loop else []),
                          *[fp.page(pg["page"]) for pg in grp])
        if webcache.fetch(cache, vk, ".mp4", os.path.join(out, name)):
            stats["video"][0] += 1
            for pg in grp:
                pg["video"] = name
            continue
        proc = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
                                 "-s", f"{VW}x{VH}", "-r", str(OUT_FPS), "-i", "-",
                                 # RGB -> BT.709 video colour, tagged so browsers convert back with the same formula
                                 "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-colorspace", "bt709",
                                 "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
                                 "-c:v", "libx264", "-preset", "medium", "-crf", "18",
                                 "-pix_fmt", "yuv420p", "-movflags", "+faststart", os.path.join(out, name)],
                                stdin=subprocess.PIPE)

        def put(im, n=1):
            b = np.ascontiguousarray(im).tobytes()
            for _ in range(n):
                proc.stdin.write(b)

        if fps:                   # dense: every page a video frame (streamed in batches), then hold the last one
            rep = max(1, round(OUT_FPS / fps))
            last = None
            with ThreadPoolExecutor(max(1, workers)) as ex:
                pgs = [pg["page"] for pg in grp]
                chunk, n = 8, max(1, workers)
                for c0 in range(0, len(pgs), chunk * n):
                    parts = [pgs[i:i + chunk] for i in range(c0, min(len(pgs), c0 + chunk * n), chunk)]
                    for ims in ex.map(raster_range, parts):
                        for im in ims:
                            put(im, rep)
                            last = im
            if not loop:
                put(last, int(OUT_FPS * 1.6))
        else:                     # sparse: hold each page 0.65 s, cross-fade 0.2 s; hold the last 1.95 s
            imgs = [raster(pg["page"]) for pg in grp]
            hold, fade = int(OUT_FPS * 0.45), int(OUT_FPS * 0.2)
            for a, b in zip(imgs[:-1], imgs[1:]):
                put(a, hold)
                for k in range(1, fade + 1):
                    w = k / (fade + 1)
                    w = w * w * (3 - 2 * w)
                    put((a * (1 - w) + b * w).astype(np.uint8))
            put(imgs[-1], int(OUT_FPS * 1.95))
        proc.stdin.close()
        proc.wait()
        webcache.store(cache, vk, ".mp4", os.path.join(out, name))
        stats["video"][1] += 1
        for pg in grp:
            pg["video"] = name
    shutil.rmtree(tmpdir, ignore_errors=True)
    subprocess.run(["pdftoppm", "-r", "110", "-png", "-singlefile", "-f", "1", "-l", "1", pdf,
                    os.path.join(out, "cover")], check=True)
    ar = {"16:9": "16 / 9", "4:3": "4 / 3", "16:10": "16 / 10", "3:2": "3 / 2", "5:4": "5 / 4"}
    man = {"slug": cfg.get("slug", "deck"), "title": cfg.get("title", ""), "venue": cfg.get("venue", ""),
           "date": cfg.get("date", ""), "aspect": aspect, "aspect_css": ar.get(cfg.get("aspect"), f"{w_pt:.2f} / {h_pt:.2f}"),
           "cover": "cover.png", "video": [VW, VH], "pages": pages}
    with open(os.path.join(out, "manifest.json"), "w") as fh:
        json.dump(man, fh, indent=1)
    _say(quiet, f"web: {stats['svg'][0]} slides and {stats['video'][0]} animations reused, {stats['svg'][1]} slides "
                f"and {stats['video'][1]} animations made; {len(pages)} pages, {len(groups)} animations")
    man["stats"] = stats
    return man


def animate_pdf(src: str, pagemap: str, animfile: str, out: str) -> dict:
    """Makes the presentation PDF play its animations in full-screen readers, without resampling any image.

    Every animation waits on its first page for a click, its middle pages get a display duration of $1/f$ seconds,
    where $f$ is the frame's ``\\animfps`` (else 0.65 s per page), and the last page holds; the file opens full
    screen. Honoured in presentation mode by Acrobat Reader, Skim, Okular and pdfpc; other viewers
    show every frame as a page. Lossless: no image is resampled."""
    import pikepdf
    pages = [(p["page"], p["frame"], p["anim"]) for p in _read_pagemap(pagemap)]
    fps, _, _ = _read_anim(animfile)
    groups = {}
    for p, f, a in pages:
        if a:
            groups.setdefault(f, []).append(p)
    pdf = pikepdf.open(src)
    timed = 0
    for f, ps in groups.items():
        dur = 1.0 / fps[f] if f in fps else 0.65
        for p in ps[1:-1]:
            pdf.pages[p - 1].obj["/Dur"] = round(dur, 4)
            timed += 1
    pdf.Root["/PageMode"] = pikepdf.Name("/FullScreen")
    pdf.save(out, compress_streams=True, recompress_flate=True,
             object_stream_mode=pikepdf.ObjectStreamMode.generate,
             stream_decode_level=pikepdf.StreamDecodeLevel.generalized)
    return {"pages": len(pdf.pages), "animations": len(groups), "timed": timed, "path": out}


def _missing(tools):
    return [t for t in tools if not shutil.which(t)]


def build(dir: str, only=None, out: str | None = None, workers: int | None = None, animated_pdf: bool = False,
          offline: bool | None = None, max_mb: float | None = None, video_height: int = 2160, fonts: dict | None = None,
          quiet: bool = False) -> dict:
    """Builds the deck in ``dir`` and returns the path of each output made.

    ``only`` is one of, or a list of, ``"pdf"``, ``"handout"``, ``"notes"``, ``"web"`` and ``"animated"`` (default:
    the PDF, plus handout, notes and web as ``deck.json`` asks). ``out`` is the output folder (default ``dir/build``) and
    ``workers`` the number of rasterising threads for the videos (default half the CPUs, at most 8). The result
    maps each output to its path, with ``"skipped"`` mapping outputs that were not made to the reason. The module
    text describes each output."""
    deck = os.path.abspath(os.path.expanduser(str(dir)))
    cfg_path = os.path.join(deck, "deck.json")
    cfg = {}
    if os.path.exists(cfg_path):
        with open(cfg_path, encoding="utf-8") as fh:
            cfg = json.load(fh)
    main = cfg.get("main", "main.tex")
    if not os.path.exists(os.path.join(deck, main)):
        raise FileNotFoundError(f"{os.path.join(deck, main)} not found (make one with python -m splinx deck new)")
    cfg.setdefault("slug", re.sub(r"[^a-z0-9]+", "-", os.path.basename(deck).lower()).strip("-") or "deck")
    cfg.setdefault("title", os.path.basename(deck))
    want = {"pdf", "handout", "web"} if only is None else ({only} if isinstance(only, str) else set(only))
    if only is None:
        if not cfg.get("handout", True):
            want.discard("handout")
        if not cfg.get("web", True):
            want.discard("web")
        if cfg.get("notes", False):
            want.add("notes")
        if animated_pdf:
            want.add("animated")
    bad = want - {"pdf", "handout", "notes", "web", "animated"}
    if bad:
        raise ValueError(f"build: unknown outputs {sorted(bad)} (pdf, handout, notes, web, animated)")
    workers = workers or max(1, min(8, (os.cpu_count() or 2) // 2))
    out = os.path.abspath(os.path.expanduser(out)) if out else os.path.join(deck, "build")
    os.makedirs(out, exist_ok=True)
    slug, job = cfg["slug"], main[:-4]
    done, skipped = {}, {}
    if want & {"pdf", "animated"}:
        pdf = _compile(deck, main, quiet)
        if "pdf" in want:
            done["pdf"] = shutil.copyfile(pdf, os.path.join(out, f"{slug}.pdf"))
        if "animated" in want:
            try:
                done["animated"] = animate_pdf(pdf, os.path.join(deck, job + ".pagemap"),
                                               os.path.join(deck, job + ".anim"),
                                               os.path.join(out, f"{slug}-animated.pdf"))["path"]
            except ImportError:
                skipped["animated"] = "pikepdf is not installed"
    if "handout" in want:
        h = _compile(deck, variant(deck, main, "handout"), quiet)
        done["handout"] = shutil.copyfile(h, os.path.join(out, f"{slug}-handout.pdf"))
    if "notes" in want:
        n = _compile(deck, variant(deck, main, "notes"), quiet)
        done["notes"] = shutil.copyfile(n, os.path.join(out, f"{slug}-notes.pdf"))
    if "web" in want:
        miss = _missing(["pdftocairo", "pdftoppm", "ffmpeg"])
        try:
            import pikepdf  # noqa: F401
        except ImportError:
            miss.append("pikepdf (Python)")
        if miss:
            skipped["web"] = "missing " + ", ".join(miss)
        else:
            wtex = variant(deck, main, "web")
            wpdf = _compile(deck, wtex, quiet)
            webdir = os.path.join(out, "web")
            web(deck, wpdf, wtex[:-4], webdir, cfg, workers=workers, video_height=video_height, quiet=quiet)
            done["web"] = webdir
            if offline is not False:
                from .offline import offline_html
                pal = None
                ppath = os.path.join(deck, cfg.get("palette", "palette.json"))
                if os.path.exists(ppath):
                    from .palettes import DeckPalette
                    pal = DeckPalette.load(ppath)
                done["html"] = offline_html(webdir, os.path.join(out, f"{slug}.html"), palette=pal, fonts=fonts,
                                            max_mb=max_mb, language=cfg.get("language", "en"), quiet=quiet)
    for k, why in skipped.items():
        _say(quiet, f"skipped {k}: {why}")
    for k, v in done.items():
        _say(quiet, f"{k}: {v}")
    if skipped:
        done["skipped"] = skipped
    return done


def add_arguments(b):
    """Adds the options of ``deck build`` to an argument parser."""
    b.add_argument("dir", nargs="?", default=".", help="the deck's folder (default here)")
    b.add_argument("--only", action="append", choices=["pdf", "handout", "notes", "web", "animated"],
                   help="build only this (repeat for several)")
    b.add_argument("--out", help="output folder (default DIR/build)")
    b.add_argument("--workers", type=int, help="threads rasterising animation frames (default half the CPUs, max 8)")
    b.add_argument("--animated-pdf", action="store_true", help="also a PDF that plays its animations full screen")
    b.add_argument("--no-offline", action="store_true", help="no single-file offline HTML")
    b.add_argument("--max-mb", type=float, help="size cap of the offline HTML in MB (default 90)")
    b.add_argument("--video-height", type=int, default=2160, help="height of the animation videos (default 2160)")
    b.add_argument("--font-serif", help="a .woff2 to embed in the offline HTML as its text font (yours to share)")
    b.add_argument("--font-mono", help="a .woff2 for the offline HTML's labels")
    b.add_argument("--quiet", action="store_true")


def run(a):
    """Runs ``deck build`` with parsed command-line arguments, exiting with status 1 on an error."""
    fonts = {k: v for k, v in (("serif", a.font_serif), ("mono", a.font_mono)) if v} or None
    try:
        build(a.dir, only=a.only, out=a.out, workers=a.workers, animated_pdf=a.animated_pdf,
              offline=not a.no_offline, max_mb=a.max_mb, video_height=a.video_height, fonts=fonts, quiet=a.quiet)
    except (RuntimeError, FileNotFoundError, ValueError) as e:
        print(f"deck build: {e}", file=sys.stderr)
        sys.exit(1)


def main(argv=None):
    """The command line ``python -m splinx deck build``."""
    ap = argparse.ArgumentParser(prog="python -m splinx deck build")
    add_arguments(ap)
    run(ap.parse_args(argv))
