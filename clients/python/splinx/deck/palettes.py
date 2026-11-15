"""The colour roles of a slide deck, derived in OKLab and checked for contrast.

A deck palette names the colours a deck draws with (background, text, key words, accents, header band, figure
series) and keeps them readable on each other. It can come from one colour, a named palette, a list or dict of
roles, or the dominant colours of logo images; ``sx.deck.use`` then makes figures follow it, and the Beamer theme
and the web deck take their colours from it.

    p = sx.deck.palette()                          # the default palette (dark, Splinx's lecture colours)
    p = sx.deck.palette(main="#B94700")            # derived from one colour (light: theme="light")
    p = sx.deck.palette("ember")                   # a named palette (sx.deck.PALETTES)
    p = sx.deck.palette("infer", logos=["logo.svg"])   # inferred from logo images (clustered in OKLab)
    p.check()                                      # WCAG contrast of the text on its backgrounds
    p.preview("palette.png")                       # a swatch sheet (PNG or PDF)
    sx.deck.use(p)                                 # figures drawn after this use the deck's colours

A palette has these roles (hex strings): ``bg`` (slide background), ``ink`` (text), ``muted`` (captions, footer),
``hair`` (hairlines, grids), ``main`` (key words, bullets, rules, theorem cards), ``title`` (the title on the title
slide, card titles), ``accent`` (definitions, a second series), ``band`` (the header background), ``header`` (the
header's title text), and ``figure``: a list of series colours for plots, starting with main and accent.
"""
from __future__ import annotations

import json
import os
from dataclasses import asdict, dataclass, field, fields, replace

from .color import contrast, hex_rgb, is_hex, mix, normalize_hex, oklab, oklch, oklch_hex, rgb_hex

__all__ = ["DeckPalette", "palette", "PALETTES", "DEFAULT", "derive", "infer", "logo_colors", "named"]

ROLES = ("bg", "ink", "muted", "hair", "main", "title", "accent", "band", "header")

# (role a, role b, minimum ratio, what): the pairs a deck puts on top of each other
CHECKS = (
    ("ink", "bg", 4.5, "body text on the slide"),
    ("header", "band", 4.5, "frame titles on the header"),
    ("title", "bg", 4.5, "the title on the title slide"),
    ("main", "bg", 4.5, "key words and bullets"),
    ("muted", "bg", 3.0, "captions and the footer (small, so 3:1 at least)"),
    ("accent", "bg", 3.0, "definition rules and second series (non-text)"),
)


@dataclass
class DeckPalette:
    """The colour roles of a deck, with where they came from and what was adjusted for contrast.

    The roles are described in the module text. ``theme`` is ``"light"`` or ``"dark"``; ``source`` says
    where it came from (``"default"``, ``"named"``, ``"main"``, ``"logo"``, ``"custom"``); ``swatches`` are the
    logo colours it was inferred from as (hex, weight); ``notes`` lists what was adjusted to pass the contrast
    checks."""

    bg: str
    ink: str
    muted: str
    hair: str
    main: str
    title: str
    accent: str
    band: str
    header: str
    figure: list = field(default_factory=list)
    theme: str = "light"
    name: str = ""
    source: str = "custom"
    swatches: list = field(default_factory=list)
    notes: list = field(default_factory=list)
    accents: list = field(default_factory=list)
    grid: str = ""
    brand: str = ""
    sources: list = field(default_factory=list)
    brand_colors: list = field(default_factory=list)

    def __post_init__(self):
        if not self.accents:
            extra = [c for c in self.figure if c not in (self.main, self.accent, self.title)]
            self.accents = ([self.accent] + extra + [self.accent] * 3)[:3]
        if not self.grid:
            self.grid = self.hair

    # ------------------------------------------------------------------ reading and writing
    def card_roles(self) -> list:
        """The roles a swatch card and :meth:`markdown` show, as (role, hex, what it is for)."""
        return [("bg", self.bg, "slide background"), ("ink", self.ink, "body text"),
                ("title", self.title, "title slide, card titles"), ("header", self.header, "frame-title text"),
                ("band", self.band, "frame-title band"), ("main", self.main, "key words, bullets, rules"),
                ("accent1", self.accents[0], "definitions, second series"),
                ("accent2", self.accents[1], "third series"), ("accent3", self.accents[2], "fourth series"),
                ("muted", self.muted, "captions, footer"), ("grid", self.grid, "hairlines, plot grids")]

    def to_dict(self) -> dict:
        """Every field as a dict, plus ``rgb``, which maps each role a card shows to its RGB values from 0 to 255."""
        d = asdict(self)
        d["rgb"] = {r: list(_rgb255(h)) for r, h, _ in self.card_roles()}
        return d

    def to_json(self, path: str | None = None) -> str:
        text = json.dumps(self.to_dict(), indent=1)
        if path:
            with open(path, "w") as fh:
                fh.write(text + "\n")
        return text

    def markdown(self) -> str:
        """A Markdown table of the roles with hex and RGB (for a chat that can't show images), the adjustments made
        for contrast and the sources."""
        head = f"**{self.brand or self.name or 'Deck palette'}** ({self.theme})\n\n"
        rows = ["| Role | Hex | RGB | Used for |", "|---|---|---|---|"]
        for r, h, what in self.card_roles():
            rows.append(f"| {r} | `{h}` | {', '.join(map(str, _rgb255(h)))} | {what} |")
        tail = ""
        if self.notes:
            tail += "\n\nAdjusted for contrast (lightness only, hue kept):\n" + "\n".join(f"- {n}" for n in self.notes)
        if self.sources:
            tail += "\n\nSources:\n" + "\n".join(f"- {u}" for u in self.sources)
        return head + "\n".join(rows) + tail + "\n"

    def card(self, path: str, fmt: str | None = None, scale: int = 2) -> str:
        """Writes a compact swatch card in the palette's own colours, as PNG or SVG.

        The card measures $900 \\times 260$ units and shows a rectangle per role with its name, hex and RGB values,
        the brand name and the sources in small print. ``fmt`` is ``"png"`` or ``"svg"`` (default by extension)."""
        from .card import card
        return card(self, path, fmt, scale)

    @classmethod
    def from_dict(cls, d: dict) -> "DeckPalette":
        known = {f.name for f in fields(cls)}
        d = {k: v for k, v in d.items() if k in known}
        missing = [r for r in ROLES if r not in d]
        if missing:
            raise ValueError(f"palette: missing roles {missing}")
        for r in ROLES:
            d[r] = normalize_hex(d[r])
        d["figure"] = [normalize_hex(c) for c in d.get("figure") or []]
        d["swatches"] = [(normalize_hex(c), float(w)) for c, w in d.get("swatches") or []]
        d["accents"] = [normalize_hex(c) for c in d.get("accents") or []]
        d["brand_colors"] = [normalize_hex(c) for c in d.get("brand_colors") or []]
        if d.get("grid"):
            d["grid"] = normalize_hex(d["grid"])
        return cls(**d)

    def save(self, path: str) -> str:
        with open(path, "w") as fh:
            json.dump(self.to_dict(), fh, indent=1)
        return path

    @classmethod
    def load(cls, path: str) -> "DeckPalette":
        with open(path) as fh:
            return cls.from_dict(json.load(fh))

    def with_roles(self, **roles) -> "DeckPalette":
        """A copy with some roles replaced (hex strings); ``band`` follows a new ``main`` unless given."""
        roles = {k: normalize_hex(v) for k, v in roles.items() if v is not None}
        bad = set(roles) - set(ROLES)
        if bad:
            raise ValueError(f"palette: unknown roles {sorted(bad)} (roles: {', '.join(ROLES)})")
        out = replace(self, **roles, notes=list(self.notes), figure=list(self.figure), accents=list(self.accents))
        if "main" in roles and "band" not in roles:
            out.band = _band(out.main, out.bg, out.theme)
        if "main" in roles or "accent" in roles:
            out.figure = _figure(out.main, out.accent, out.title, out.theme)
            if not self.brand:
                out.accents = []
                out.__post_init__()
        if "accent" in roles and out.accents:
            out.accents[0] = out.accent
        if "hair" in roles and self.grid == self.hair:
            out.grid = out.hair
        return out

    # ------------------------------------------------------------------ checks
    def check(self) -> list:
        """The WCAG contrast of each pair of roles that a deck draws on top of each other.

        The result is a list of dicts with ``pair``, ``ratio``, ``needed``, ``ok`` and ``what``."""
        out = []
        for a, b, need, what in CHECKS:
            r = contrast(getattr(self, a), getattr(self, b))
            out.append({"pair": f"{a} on {b}", "ratio": round(r, 2), "needed": need, "ok": r >= need, "what": what})
        return out

    def ok(self) -> bool:
        return all(c["ok"] for c in self.check())

    # ------------------------------------------------------------------ other forms
    def tex(self) -> str:
        r"""The ``\splinxset{...}`` colour keys for the Beamer theme."""
        keys = ",".join(f"{r}={getattr(self, r)[1:]}" for r in ROLES)
        return f"\\splinxset{{theme={self.theme},{keys}}}"

    def css(self) -> str:
        """The roles as CSS custom properties, such as ``--deck-main``, for an HTML deck."""
        lines = [f"--deck-{r}: {getattr(self, r)};" for r in ROLES]
        lines += [f"--deck-figure-{i}: {c};" for i, c in enumerate(self.figure, 1)]
        return " ".join(lines)

    def as_palette(self):
        """The colours as a :class:`splinx.palette.Palette` (``pal.main``, ``pal.ink``, …, ``pal.figure1``)."""
        from ..palette import Palette
        cols = {r: getattr(self, r) for r in ROLES}
        cols.update({f"figure{i}": c for i, c in enumerate(self.figure, 1)})
        return Palette(cols)

    def preview(self, path: str, title: str | None = None) -> str:
        """Writes a printable swatch sheet, PNG or PDF by the extension, and returns its path."""
        from .sheet import preview
        return preview(self, path, title=title)

    def use(self):
        """Make figures match the deck (see :func:`splinx.deck.use`)."""
        from .theme_use import use
        return use(self)

    def __repr__(self):
        return (f"DeckPalette({self.name or self.source}, {self.theme}: main {self.main}, title {self.title}, "
                f"accent {self.accent}, bg {self.bg}, ink {self.ink})")


def _rgb255(h: str) -> tuple:
    return tuple(int(round(c * 255)) for c in hex_rgb(h))


# ---------------------------------------------------------------------- derivation
def _band(main: str, bg: str, theme: str) -> str:
    return mix(main, bg, 0.20 if theme == "light" else 0.24)


def _figure(main: str, accent: str, title: str, theme: str) -> list:
    L, C, h = oklch(main)
    Lf = 0.60 if theme == "light" else 0.74
    Cf = max(0.07, min(0.14, C))
    extra = [oklch_hex(Lf, Cf, h + d) for d in (90, 210, 270)]
    return [main, accent] + extra + [title]


def _push(color: str, against: str, need: float, notes: list, role: str) -> str:
    """``color`` with its OKLab lightness moved away from ``against`` until the contrast reaches ``need``
    (hue kept, chroma reduced only to stay in gamut)."""
    if contrast(color, against) >= need:
        return color
    L, C, h = oklch(color)
    darker = oklch(against)[0] > 0.5
    for _ in range(100):
        L = L - 0.01 if darker else L + 0.01
        c = oklch_hex(L, C, h)
        if contrast(c, against) >= need or L <= 0 or L >= 1:
            notes.append(f"{role}: {color} → {c} for {need:g}:1 contrast on {against}")
            return c
    return color


def derive(main: str, theme: str = "light", accent: str | None = None, title: str | None = None,
           header: str | None = None, bg: str | None = None, ink: str | None = None, fix: bool = True,
           name: str = "", source: str = "main") -> DeckPalette:
    """A whole palette derived from one colour, in OKLCh around its hue.

    The neutrals are tinted towards the colour, the title is dark, the accent is split complementary (light) or
    analogous (dark), and the header band is 20 % main. With ``fix`` the text
    roles are lightened or darkened (hue kept) until they pass WCAG contrast; ``notes`` lists the changes."""
    if theme not in ("light", "dark"):
        raise ValueError(f'theme must be "light" or "dark", not {theme!r}')
    main = normalize_hex(main)
    L, C, h = oklch(main)
    notes: list = []
    if theme == "light":
        bg = normalize_hex(bg) if bg else "#FFFFFF"
        nh = h
        ink = normalize_hex(ink) if ink else oklch_hex(0.23, 0.014, nh)
        muted = oklch_hex(0.53, 0.02, nh)
        hair = oklch_hex(0.885, 0.012, nh)
        title = normalize_hex(title) if title else oklch_hex(0.27, min(0.07, 0.45 * C), h)
        accent = normalize_hex(accent) if accent else oklch_hex(0.57, max(0.04, min(0.11, 0.7 * C)), h + 150)
    else:
        bg = normalize_hex(bg) if bg else oklch_hex(0.16, max(0.02, min(0.07, 0.5 * C)), h + 30)
        nh = oklch(bg)[2] if oklch(bg)[1] > 0.01 else h
        ink = normalize_hex(ink) if ink else oklch_hex(0.94, 0.03, nh)
        muted = oklch_hex(0.72, max(0.03, min(0.11, 0.7 * C)), nh)
        hair = oklch_hex(0.29, max(0.02, min(0.09, 0.6 * C)), nh)
        title = normalize_hex(title) if title else oklch_hex(0.86, max(0.03, min(0.08, 0.5 * C)), nh)
        accent = normalize_hex(accent) if accent else oklch_hex(0.62, max(0.05, min(0.19, C)), h + 40)
    if fix:
        main = _push(main, bg, 4.5, notes, "main")
        title = _push(title, bg, 4.5, notes, "title")
        ink = _push(ink, bg, 7.0, notes, "ink")
        muted = _push(muted, bg, 3.0, notes, "muted")
        accent = _push(accent, bg, 3.0, notes, "accent")
    band = _band(main, bg, theme)
    header = normalize_hex(header) if header else ink
    if fix:
        header = _push(header, band, 4.5, notes, "header")
    return DeckPalette(bg=bg, ink=ink, muted=muted, hair=hair, main=main, title=title, accent=accent, band=band,
                       header=header, figure=_figure(main, accent, title, theme), theme=theme, name=name,
                       source=source, notes=notes)


# ---------------------------------------------------------------------- named palettes
def _light(name, main, title, accent, ink="#1E1B26", muted="#6B6878", hair="#D9D6E0", band=None):
    return DeckPalette(bg="#FFFFFF", ink=ink, muted=muted, hair=hair, main=main, title=title, accent=accent,
                       band=band or mix(main, "#FFFFFF", 0.20), header=ink,
                       figure=_figure(main, accent, title, "light"), theme="light", name=name, source="named")


_SPLINX = DeckPalette(bg="#08072A", ink="#ECE9FF", muted="#9C9AE8", hair="#22205A", main="#1EAAF3", title="#C9C6FF",
                      accent="#6B67EE", band=mix("#6B67EE", "#08072A", 0.25), header="#ECE9FF",
                      figure=["#1EAAF3", "#6B67EE", "#C9C6FF", "#9C9AE8", "#1B3F8F"], theme="dark", name="splinx",
                      source="default")

PALETTES = {
    # the default: Splinx's lecture colours (night background, lilac ink, sky and violet)
    "splinx": _SPLINX,
    # the same colours on paper
    "lilac": _light("lilac", "#5753D8", "#29377F", "#1E8FD0"),
    # light decks with one strong colour, a near-black title and a quiet accent
    "ember": _light("ember", "#B94700", "#1F1F1F", "#898D8D"),
    "forest": _light("forest", "#00693E", "#12312B", "#267ABA"),
    "crimson": _light("crimson", "#A51C30", "#1E1E1E", "#8996A0"),
    "navy": _light("navy", "#1D4F91", "#003087", "#5B8DB8"),
    "mono": _light("mono", "#000000", "#000000", "#215CAF", band="#E0E0E0"),
    "teal": _light("teal", "#0E7A6D", "#0B2E2A", "#C0582E"),
    # dark decks
    "slate": derive("#5CC8D6", "dark", bg="#111820", name="slate", source="named"),
    "plum": derive("#E39AF0", "dark", bg="#1A0F24", name="plum", source="named"),
}
DEFAULT = "splinx"


def named(name: str) -> DeckPalette:
    """A copy of a named palette (``sx.deck.PALETTES``)."""
    key = str(name).strip().lower()
    if key not in PALETTES:
        raise ValueError(f"unknown palette {name!r}; named palettes: {', '.join(PALETTES)}")
    p = PALETTES[key]
    return replace(p, figure=list(p.figure), notes=list(p.notes), swatches=list(p.swatches), accents=list(p.accents))


# ---------------------------------------------------------------------- logos
def _pixels(path: str, max_px: int = 160):
    """RGBA pixels (n × 4, 0..1) of a logo: raster images with Pillow, SVG and PDF rendered by splinx-cli or
    poppler when available (SVG falls back to the colours written in the file). None if it can't be read."""
    import numpy as np
    from PIL import Image

    ext = os.path.splitext(path)[1].lower()
    if ext in (".svg", ".pdf", ".eps"):
        png = _render_vector(path)
        if png is None:
            if ext == ".svg":
                return _svg_colours(path)
            return None
        path = png
    try:
        im = Image.open(path).convert("RGBA")
    except Exception:
        return None
    im.thumbnail((max_px, max_px))
    return np.asarray(im, float).reshape(-1, 4) / 255.0


def _render_vector(path: str):
    import shutil
    import subprocess
    import tempfile

    out = os.path.join(tempfile.mkdtemp(prefix="sx-logo-"), "logo.png")
    ext = os.path.splitext(path)[1].lower()
    if ext == ".pdf" and shutil.which("pdftoppm"):
        r = subprocess.run(["pdftoppm", "-png", "-singlefile", "-r", "72", "-f", "1", "-l", "1", path, out[:-4]],
                           capture_output=True)
        if r.returncode == 0 and os.path.exists(out):
            return out
    try:
        from ..client import find_cli
        cli = find_cli()
    except Exception:
        cli = None
    if cli:
        r = subprocess.run([cli, "convert", path, out], capture_output=True)
        if r.returncode == 0 and os.path.exists(out):
            return out
    return None


def _svg_colours(path: str):
    """Colours written in an SVG (fill, stroke, stop-color; hex or rgb()) as pixels, one per use: a fallback when
    nothing can render it."""
    import re

    import numpy as np
    try:
        text = open(path, encoding="utf-8", errors="replace").read()
    except OSError:
        return None
    cols = []
    for m in re.finditer(r"#([0-9A-Fa-f]{6}|[0-9A-Fa-f]{3})\b", text):
        cols.append(hex_rgb("#" + m.group(1)))
    for m in re.finditer(r"rgb\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)", text):
        cols.append(tuple(min(255, int(v)) / 255 for v in m.groups()))
    if not cols:
        return None
    a = np.array(cols, float)
    return np.hstack([a, np.ones((len(a), 1))])


def _kmeans(X, w, k: int, iters: int = 40, seed: int = 7):
    """Weighted k-means with k-means++ seeding (deterministic): (centres, weights per centre)."""
    import numpy as np
    rng = np.random.default_rng(seed)
    n = len(X)
    k = max(1, min(k, n))
    p = w / w.sum()
    centres = [X[rng.choice(n, p=p)]]
    for _ in range(1, k):
        d = np.min(((X[:, None, :] - np.array(centres)[None]) ** 2).sum(-1), axis=1) * w
        if d.sum() <= 1e-12:
            break
        centres.append(X[rng.choice(n, p=d / d.sum())])
    C = np.array(centres)
    for _ in range(iters):
        lab = np.argmin(((X[:, None, :] - C[None]) ** 2).sum(-1), axis=1)
        newC = np.array([np.average(X[lab == j], axis=0, weights=w[lab == j]) if np.any(lab == j) else C[j]
                         for j in range(len(C))])
        if np.allclose(newC, C, atol=1e-6):
            break
        C = newC
    lab = np.argmin(((X[:, None, :] - C[None]) ** 2).sum(-1), axis=1)
    weights = np.array([w[lab == j].sum() for j in range(len(C))]) / w.sum()
    return C, weights


def logo_colors(logos, k: int = 6) -> list:
    """The dominant colours of logo images as ``(hex, weight)`` pairs, heaviest first.

    The opaque pixels of all the logos are clustered by weighted $k$-means in OKLab. White and near-white (the paper behind a logo) is left
    out; clusters under 2 % are dropped."""
    import numpy as np
    if isinstance(logos, (str, os.PathLike)):
        logos = [logos]
    chunks = []
    for path in logos:
        px = _pixels(os.path.expanduser(str(path)))
        if px is None or not len(px):
            continue
        px = px[px[:, 3] > 0.5]
        if len(px):
            chunks.append(px[:, :3] * 1.0)
    if not chunks:
        return []
    rgb = np.vstack(chunks)
    lab = oklab(rgb)
    chroma = np.hypot(lab[:, 1], lab[:, 2])
    keep = ~((lab[:, 0] > 0.95) & (chroma < 0.03))
    if not keep.any():
        return []
    lab = lab[keep]
    # equal say for each distinct colour run, so a big pale fill doesn't drown a strong small mark
    w = np.ones(len(lab))
    C, weights = _kmeans(lab, w, k)
    from .color import oklab_rgb
    out = [(rgb_hex(oklab_rgb(c)), float(wt)) for c, wt in zip(C, weights) if wt >= 0.02]
    merged: list = []
    for hx, wt in sorted(out, key=lambda t: -t[1]):
        for i, (h2, w2) in enumerate(merged):
            if _dist(hx, h2) < 0.04:
                merged[i] = (h2, w2 + wt)
                break
        else:
            merged.append((hx, wt))
    return sorted(merged, key=lambda t: -t[1])


def _dist(a: str, b: str) -> float:
    import numpy as np
    return float(np.linalg.norm(oklab(np.array(hex_rgb(a))) - oklab(np.array(hex_rgb(b)))))


def _hue_gap(a: float, b: float) -> float:
    d = abs(a - b) % 360
    return min(d, 360 - d)


def infer(logos=None, main: str | None = None, theme: str | None = None, **roles) -> DeckPalette:
    """A palette inferred from logo images, else from ``main``, else the default.

    The logos' dominant colours (:func:`logo_colors`) are scored by weight times chroma: the strongest chromatic
    colour becomes ``main``; a second chromatic colour at least $35^\\circ$ of hue away becomes ``accent`` (else the
    harmonised one). A logo with no chromatic colour (black, grey) gives a monochrome deck with its darkest colour
    as main. Then the palette is derived around main (:func:`derive`) and its text roles pushed to WCAG contrast.
    ``theme`` defaults to light for logos (they are drawn for paper) and for ``main``, dark otherwise."""
    swatches = logo_colors(logos) if logos else []
    if swatches:
        theme = theme or "light"
        chrom = [(hx, wt, oklch(hx)) for hx, wt in swatches if oklch(hx)[1] >= 0.05]
        if chrom:
            paper = "#FFFFFF" if theme == "light" else "#101018"

            def score(t):
                # heavy and colourful, and readable on the slide as it is (a pale yellow would need darkening to
                # brown to carry text, so a strong orange next to it wins)
                fit = min(1.0, contrast(t[0], paper) / 4.5) ** 2
                return t[1] * min(t[2][1], 0.2) * fit
            best = max(chrom, key=score)
            m = best[0]
            acc = None
            for hx, wt, (L, C, h) in sorted(chrom, key=lambda t: -t[1]):
                if hx != m and _hue_gap(h, best[2][2]) >= 35:
                    acc = hx
                    break
            p = derive(m, theme, accent=roles.pop("accent", None) or acc, source="logo", **roles)
        else:
            dark = min(swatches, key=lambda t: oklch(t[0])[0])[0]
            p = derive(dark, theme, accent=roles.pop("accent", None), source="logo", **roles)
        p.swatches = swatches
        p.name = "inferred"
        return p
    if main:
        return derive(main, theme or "light", source="main", **roles)
    p = named(DEFAULT)
    if theme == "light":
        p = named("lilac")
    return p.with_roles(**roles) if roles else p


# ---------------------------------------------------------------------- the one entry point
def palette(spec=None, *, main: str | None = None, theme: str | None = None, logos=None, accent: str | None = None,
            title: str | None = None, header: str | None = None, bg: str | None = None, ink: str | None = None,
            fix: bool = True) -> DeckPalette:
    """A deck palette from a name, a colour, logos, a list or dict of roles, or a saved file.

    ``spec`` is None (derive from ``main``, else the default palette ``"splinx"``; ``theme="light"`` without main
    gives ``"lilac"``), a name from ``PALETTES``, ``"infer"`` (from ``logos``, else ``main``, else the default),
    a list of hex colours (``[main, accent, title]``, the rest derived), a dict of roles (missing ones derived from
    its ``main``), a path to a saved palette JSON, or a :class:`DeckPalette`. ``main``, ``title``, ``accent``,
    ``header``, ``bg`` and ``ink`` override the roles after; ``theme`` picks light or dark when deriving."""
    over = {"title": title, "accent": accent, "header": header, "bg": bg, "ink": ink}
    over = {k: v for k, v in over.items() if v is not None}
    if isinstance(spec, DeckPalette):
        p = spec
    elif spec is None:
        if main:
            return derive(main, theme or "light", fix=fix, **over)
        p = named("lilac" if theme == "light" else DEFAULT)
    elif isinstance(spec, str) and spec.strip().lower() == "infer":
        return infer(logos, main=main, theme=theme, **over)
    elif isinstance(spec, str) and spec.strip().lower() in PALETTES:
        p = named(spec)
    elif isinstance(spec, (str, os.PathLike)) and os.path.exists(os.path.expanduser(str(spec))):
        p = DeckPalette.load(os.path.expanduser(str(spec)))
    elif isinstance(spec, str) and is_hex(spec):
        return derive(spec, theme or "light", fix=fix, **over)
    elif isinstance(spec, (list, tuple)):
        cols = [normalize_hex(c) for c in spec]
        if not cols:
            raise ValueError("palette: an empty list")
        kw = {"accent": cols[1] if len(cols) > 1 else None, "title": cols[2] if len(cols) > 2 else None}
        kw.update(over)
        p = derive(main or cols[0], theme or "light", fix=fix, source="custom", **kw)
        return p
    elif isinstance(spec, dict):
        d = {k: v for k, v in spec.items() if v is not None}
        if all(r in d for r in ROLES):
            p = DeckPalette.from_dict({"source": "custom", **d})
        else:
            if "main" not in d and not main:
                raise ValueError("palette: a dict of roles needs at least main")
            th = d.pop("theme", None) or theme or "light"
            m = main or d.pop("main")
            d.pop("main", None)
            known = {k: d[k] for k in ("accent", "title", "header", "bg", "ink") if k in d}
            known.update(over)
            p = derive(m, th, fix=fix, source="custom", **known)
            rest = {k: d[k] for k in ROLES if k in d and k not in known}
            return p.with_roles(**rest) if rest else p
    else:
        raise ValueError(f"palette: unknown palette {spec!r}; use a name ({', '.join(PALETTES)}), \"infer\", a list "
                         "of hex colours, a dict of roles or a palette JSON")
    if main:
        p = p.with_roles(main=main)
    if over:
        p = p.with_roles(**over)
    return p
