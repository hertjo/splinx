"""Checks that the reference's pictures show something: none almost all one colour, none a copy of another on its page.

    python scripts/picture_check.py              # list blank and duplicate pictures under public/media/py and /ref

Used by `python_reference.py --check` and `reference.py --check`. A picture is *blank* when fewer than 0.3 % of its
pixels differ from its most common colour (an empty page, or a page with a hairline on it). Two pictures on the same
page are *duplicates* when they have the same shape and, scaled to 256 px wide, differ in fewer than 0.2 % of their
pixels: four examples that each draw the same dot say nothing about how their functions differ.
"""
from __future__ import annotations

from pathlib import Path

BLANK_INK = 0.003   # the share of pixels that must differ from the background
SAME_SHARE = 0.002  # the share of pixels that may differ (by more than 40) between two pictures that are the same


def _load(f: Path):
    from PIL import Image
    im = Image.open(f).convert("RGB")
    im.thumbnail((256, 256))
    return im


def ink(im) -> float:
    """The share of pixels that differ clearly (by more than 24 in a channel) from the most common colour."""
    b = im.tobytes()
    px = [tuple(b[i:i + 3]) for i in range(0, len(b), 3)]
    q: dict = {}
    for p in px:
        k = (p[0] >> 3, p[1] >> 3, p[2] >> 3)
        q[k] = q.get(k, 0) + 1
    bg = max(q, key=q.get)
    bg = (bg[0] * 8 + 4, bg[1] * 8 + 4, bg[2] * 8 + 4)
    off = sum(1 for p in px if max(abs(p[0] - bg[0]), abs(p[1] - bg[1]), abs(p[2] - bg[2])) > 24)
    return off / max(1, len(px))


def thumb(im):
    """The picture 256 px wide, for comparing."""
    return im.resize((256, max(1, round(256 * im.height / im.width))))


def same(a, b) -> bool:
    """Whether two pictures (as :func:`thumb`) have the same shape and differ in fewer than 0.2 % of their pixels."""
    from PIL import ImageChops
    if abs(a.height - b.height) > 0.02 * max(a.height, b.height):
        return False
    d = ImageChops.difference(a, b.resize(a.size)).convert("L").point(lambda v: 255 if v > 40 else 0)
    return d.histogram()[255] < SAME_SHARE * a.width * a.height


def known(f: Path) -> set[str]:
    """The names listed in ``f`` (one per line, ``#`` comments): pictures known to fall short, each with its reason."""
    if not f.exists():
        return set()
    return {l.split("#")[0].strip() for l in f.read_text().splitlines() if l.split("#")[0].strip()}


def problems(pages: dict[str, list[tuple[str, Path]]]) -> list[str]:
    """`pages` maps a page to its (name, picture file) pairs; returns one line per blank picture and per duplicate."""
    out = []
    for pg, pics in sorted(pages.items()):
        seen: list = []
        for name, f in pics:
            if not f.exists() or f.suffix.lower() not in (".webp", ".png", ".jpg"):
                continue
            im = _load(f)
            if ink(im) < BLANK_INK:
                out.append(f"blank: {name} ({f.name}) is almost all one colour")
                continue
            t = thumb(im)
            twin = next((n for n, u in seen if same(t, u)), None)
            if twin:
                out.append(f"duplicate: {name} ({f.name}) looks the same as {twin} on page {pg}")
            seen.append((name, t))
    return out


if __name__ == "__main__":
    import json
    import sys
    site = Path(__file__).resolve().parent.parent
    media = site / "public" / "media"
    pages: dict[str, list] = {}
    for k, v in json.loads((site / "data" / "python-examples.json").read_text()).items():
        if v.get("ok") and v.get("media") == "shot":
            mod, name = k.rsplit(".", 1)
            stem = mod.removeprefix("splinx.").replace(".", "-")
            safe = name.lower() + ("-c" if any(c.isupper() for c in name) else "")
            pages.setdefault("py:" + mod, []).append((k, media / "py" / f"{stem}-{safe}.webp"))
    for k, v in json.loads((site / "data" / "examples.json").read_text()).items():
        if v.get("ok") and v.get("picture"):
            pages.setdefault("ref:" + k.split(".")[0], []).append((k, media / "ref" / f"{k.replace('.', '-')}.webp"))
    found = problems(pages)
    print("\n".join(found))
    print(f"{len(found)} problems in {sum(len(p) for p in pages.values())} pictures")
    sys.exit(1 if found else 0)
