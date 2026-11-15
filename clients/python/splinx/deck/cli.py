"""The deck commands of the command line, for palettes, new decks and deck builds.

``python -m splinx deck …`` offers from a terminal what ``sx.deck`` offers from Python: making and checking a
palette, writing a new deck from the lecture template, and building it. Each subcommand calls the module that does
the work."""
from __future__ import annotations

import argparse
import sys

__all__ = ["add_parser"]


def _palette(a):
    from . import brand_palette, palette
    sources = a.source or []
    if a.colors:
        p = brand_palette(a.colors, name=a.brand or "", sources=sources, mode=a.mode or "light")
    elif a.infer:
        p = palette("infer", logos=a.infer, main=a.main, theme=a.mode)
    elif a.name:
        p = palette(a.name, main=a.main, theme=a.mode)
    else:
        p = palette(main=a.main, theme=a.mode)
    if a.brand and not a.colors:
        p.brand = a.brand
    wrote = []
    if a.card:
        wrote.append(p.card(a.card))
    if a.json:
        p.to_json(a.json)
        wrote.append(a.json)
    if a.preview:
        wrote.append(p.preview(a.preview))
    if a.print_json:
        print(p.to_json())
    else:
        print(p.markdown(), end="")
    for w in wrote:
        print(f"wrote {w}", file=sys.stderr)
    bad = [c for c in p.check() if not c["ok"]]
    for c in bad:
        print(f"warning: {c['pair']} contrast {c['ratio']}:1 < {c['needed']}:1", file=sys.stderr)


def _bool_or(v):
    low = str(v).lower()
    if low in ("true", "yes", "on", "1"):
        return True
    if low in ("false", "no", "off", "0"):
        return False
    return v


def _new(a):
    from .generator import OPTIONS, new
    opts = {}
    for k in OPTIONS:
        v = getattr(a, k, None)
        if v is None:
            continue
        opts[k] = v
    for k in ("slide_numbers", "footer", "bibliography"):
        if k in opts:
            opts[k] = _bool_or(opts[k])
    if "palette" in opts and isinstance(opts["palette"], str) and "," in opts["palette"]:
        opts["palette"] = [c.strip() for c in opts["palette"].split(",") if c.strip()]
    if isinstance(opts.get("slides"), str):
        import json
        import os
        src = opts["slides"]
        opts["slides"] = json.load(open(os.path.expanduser(src))) if os.path.isfile(os.path.expanduser(src)) \
            else json.loads(src)
    if a.font_main or a.font_mono:
        opts["fonts"] = {"main": a.font_main, "mono": a.font_mono}
    r = new(a.dir, **opts)
    print(f"deck: {r['dir']}")
    print(f"palette: {r['palette']!r}")
    print("sample animation: " + (f"rendered ({r['sample_frames']} frames)" if r["sample_rendered"]
                                 else "not rendered (run python figs/intro.py in the deck)"))
    for s in r.get("slides") or []:
        if s.get("janim"):
            print(f"animation: figs/{s['base']} ({s['frames']} frames)")
    print(f"build: python -m splinx deck build {r['dir']}")


def add_parser(sub):
    """Adds the ``deck`` command with its subcommands to an argparse subparsers object."""
    d = sub.add_parser("deck", help="slide decks: palettes, new decks, builds (see sx.deck)")
    ds = d.add_subparsers(dest="deck_cmd", required=True)
    p = ds.add_parser("palette", help="a deck palette: from brand colours, logos, a main colour or a name; prints a "
                      "Markdown table, writes a swatch card / JSON / swatch sheet")
    p.add_argument("--brand", help='the organisation, e.g. "MIT CSAIL" (shown on the card)')
    p.add_argument("--colors", help='brand colours, primary first: "#A31F34,#8A8B8C"')
    p.add_argument("--source", action="append", help="where the colours come from (a URL; repeat for several)")
    p.add_argument("--mode", choices=["light", "dark"], help="light (white slides) or dark")
    p.add_argument("--infer", nargs="+", metavar="LOGO", help="infer from logo images (SVG, PDF, PNG …)")
    p.add_argument("--main", help="derive from one colour")
    p.add_argument("--name", help="a named palette (splinx, lilac, ember, forest, crimson, navy, mono, teal, slate, plum)")
    p.add_argument("--card", help="the swatch card: .png or .svg (900 × 260)")
    p.add_argument("--json", help="the palette as JSON (hex and RGB per role); deck new --palette-json reads it")
    p.add_argument("--preview", help="the full swatch sheet with the contrast checks: .png or .pdf")
    p.add_argument("--print-json", action="store_true", help="print JSON instead of the Markdown table")
    p.set_defaults(fn=_palette)

    from .generator import OPTIONS
    n = ds.add_parser("new", help="a new deck: main.tex, preamble, theme, palette, a sample animation, a Makefile")
    n.add_argument("dir", help="the deck's folder")
    for k, (default, what) in OPTIONS.items():
        flag = "--" + k.replace("_", "-")
        if k in ("logo", "logo_mark"):
            n.add_argument(flag, nargs="+", help=what)
        elif isinstance(default, bool) and k not in ("bibliography", "slide_numbers"):
            n.add_argument(flag, action=argparse.BooleanOptionalAction, default=None,
                           help=f"{what} (default {'on' if default else 'off'})")
        elif k == "font_size":
            n.add_argument(flag, type=int, help=what)
        elif k == "fonts":
            n.add_argument(flag, help=what)
        else:
            n.add_argument(flag, help=what + (f" (default {default})" if default not in (None, "") else ""))
    n.add_argument("--font-main", help="a system font by name for the text (sets --fonts system)")
    n.add_argument("--font-mono", help="a system font by name for code")
    n.set_defaults(fn=_new)

    from .builder import add_arguments, run
    b = ds.add_parser("build", help="build a deck: the PDF, the handout, the web deck (SVG + video) and its offline "
                      "HTML, optionally an animated PDF")
    add_arguments(b)
    b.set_defaults(fn=run)
    return d


def main(argv=None):
    """The command line ``python -m splinx deck …``, run on ``argv`` (default the process's arguments)."""
    ap = argparse.ArgumentParser(prog="python -m splinx")
    add_parser(ap.add_subparsers(dest="cmd", required=True))
    a = ap.parse_args(argv)
    a.fn(a)


if __name__ == "__main__":  # pragma: no cover
    main()
