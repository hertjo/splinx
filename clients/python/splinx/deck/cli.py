"""``python -m splinx deck …``: palettes, new decks and deck builds from the command line."""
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


def add_parser(sub):
    """Add ``deck`` with its subcommands to an argparse subparsers object."""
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
    return d


def main(argv=None):
    ap = argparse.ArgumentParser(prog="python -m splinx")
    add_parser(ap.add_subparsers(dest="cmd", required=True))
    a = ap.parse_args(argv)
    a.fn(a)


if __name__ == "__main__":  # pragma: no cover
    main()
