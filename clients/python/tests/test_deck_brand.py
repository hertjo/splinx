"""Brand palettes: a few brand colours → a whole deck palette with contrast guarantees, the brand hues kept,
deterministic; the swatch card (PNG, SVG), JSON with RGB, the Markdown table and the CLI."""
import json
import subprocess
import sys
import xml.etree.ElementTree as ET

import pytest
from PIL import Image

from splinx import draw as sx
from splinx.deck.color import contrast, oklch

BRANDS = [["#A31F34", "#8A8B8C"], ["#00693E", "#12312B", "#267ABA"], ["#1D4F91"], ["#F0B323", "#B94700"],
          ["#FFD200"], ["#000000", "#215CAF"], ["#E4002B", "#00A3E0", "#FFC72C", "#8A8B8C"], ["#0E7A4D", "#1EC677"]]


def _hue_gap(a, b):
    d = abs(a - b) % 360
    return min(d, 360 - d)


@pytest.mark.parametrize("mode", ["light", "dark"])
@pytest.mark.parametrize("cols", BRANDS)
def test_text_roles_pass_wcag(cols, mode):
    p = sx.deck.brand_palette(cols, name="X", mode=mode)
    assert contrast(p.ink, p.bg) >= 7.0
    assert contrast(p.title, p.bg) >= 4.5 and contrast(p.main, p.bg) >= 4.5
    assert contrast(p.header, p.band) >= 4.5
    assert contrast(p.muted, p.bg) >= 3.0
    assert all(contrast(a, p.bg) >= 3.0 for a in p.accents)
    assert p.ok(), p.check()
    assert len(p.accents) == 3 and p.theme == mode


@pytest.mark.parametrize("mode", ["light", "dark"])
@pytest.mark.parametrize("cols", BRANDS)
def test_brand_hues_are_kept(cols, mode):
    p = sx.deck.brand_palette(cols, mode=mode)
    L0, C0, h0 = oklch(cols[0])
    for role in (p.title, p.main, p.header):
        L, C, h = oklch(role)
        if C0 > 0.03 and C > 0.03:
            assert _hue_gap(h, h0) < 4, (role, cols[0])
    for given, acc in zip(cols[1:4], p.accents):
        Lg, Cg, hg = oklch(given)
        La, Ca, ha = oklch(acc)
        if Cg > 0.03 and Ca > 0.03:
            assert _hue_gap(ha, hg) < 4, (acc, given)
    # a colour that already passes is used exactly as given
    if contrast(cols[0], p.bg) >= 4.5 and mode == "light":
        assert p.title == cols[0].upper()


def test_adjustments_are_reported_and_lightness_only():
    p = sx.deck.brand_palette(["#FFD200"], name="Yellow", mode="light")     # yellow can't carry text on white
    assert p.title != "#FFD200" and any(n.startswith("primary") for n in p.notes)
    assert _hue_gap(oklch(p.title)[2], oklch("#FFD200")[2]) < 4
    assert oklch(p.title)[0] < oklch("#FFD200")[0]
    d = sx.deck.brand_palette(["#A31F34"], mode="dark")                   # dark red on a dark slide: lighter
    assert oklch(d.title)[0] > oklch("#A31F34")[0]


FILL_BRANDS = [["#A31F34", "#8A8B8C"], ["#4285F4"], ["#B94700"], ["#1D4F91"], ["#00693E", "#12312B"], ["#0E7A4D"],
               ["#FFD200"], ["#000000"]]


def _de(a, b):
    import math
    (L1, C1, h1), (L2, C2, h2) = oklch(a), oklch(b)
    da = C1 * math.cos(math.radians(h1)) - C2 * math.cos(math.radians(h2))
    db = C1 * math.sin(math.radians(h1)) - C2 * math.sin(math.radians(h2))
    return math.sqrt((L1 - L2) ** 2 + da * da + db * db)


@pytest.mark.parametrize("mode", ["light", "dark"])
@pytest.mark.parametrize("cols", FILL_BRANDS)
def test_filled_accents_stay_near_the_brand_hues(cols, mode):
    from splinx.deck.brand import DISTINCT
    p = sx.deck.brand_palette(cols, mode=mode)
    brand = [oklch(c)[2] for c in cols if oklch(c)[1] >= 0.05]
    fills = p.accents[len(cols) - 1:]
    assert len(fills) == 4 - len(cols)
    near = [f for f in fills if not brand or min(_hue_gap(oklch(f)[2], h) for h in brand) <= 45]
    # near the brand hues unless distinctness forces otherwise: at most one fill may leave (split-complementary).
    # Yellow on white is the exception: every tone near it that carries 3:1 is olive or mustard.
    if not (cols == ["#FFD200"] and mode == "light"):
        assert len(near) >= len(fills) - 1, (cols, mode, fills)
    xs = [p.main] + p.accents
    for i, a in enumerate(xs):
        for b in xs[i + 1:]:
            if a in fills or b in fills:
                assert _de(a, b) >= DISTINCT - 1e-3, (a, b)


@pytest.mark.parametrize("mode", ["light", "dark"])
@pytest.mark.parametrize("cols", FILL_BRANDS)
def test_no_olive_or_brown_fills(cols, mode):
    p = sx.deck.brand_palette(cols, mode=mode)
    for f in p.accents[len(cols) - 1:]:
        L, C, h = oklch(f)
        assert not (60 <= h <= 135 and (C < 0.12 or L < 0.55)), (cols, mode, f)    # olive, khaki, mustard
        assert not (35 <= h < 60 and L < 0.5 and C < 0.15), (cols, mode, f)        # brown
        assert C >= 0.06, (cols, mode, f)


def test_csail_fills_are_warm_and_near_the_red():
    for mode in ("light", "dark"):
        p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], mode=mode)
        assert p.accents[0] == "#8A8B8C"
        for f in p.accents[1:]:
            assert _hue_gap(oklch(f)[2], oklch("#A31F34")[2]) <= 45, (mode, f)


def test_deterministic():
    a = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="MIT", sources=["https://example.org/brand"])
    b = sx.deck.brand_palette("#A31F34, #8A8B8C", name="MIT", sources=["https://example.org/brand"])
    assert a.to_dict() == b.to_dict()


def test_json_rgb_and_markdown(tmp_path):
    p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="MIT CSAIL", sources=["https://example.org/colour"])
    d = json.loads(p.to_json(str(tmp_path / "p.json")))
    assert d["rgb"]["title"] == [163, 31, 52] and d["rgb"]["accent1"] == [138, 139, 140]
    assert d["brand"] == "MIT CSAIL" and d["sources"] == ["https://example.org/colour"]
    assert set(d["rgb"]) == {"bg", "ink", "title", "header", "band", "main", "accent1", "accent2", "accent3",
                             "muted", "grid"}
    q = sx.deck.palette(str(tmp_path / "p.json"))
    assert q.accents == p.accents and q.brand == "MIT CSAIL" and q.grid == p.grid
    md = p.markdown()
    assert "| Role | Hex | RGB | Used for |" in md and "| title | `#A31F34` | 163, 31, 52 |" in md
    assert "https://example.org/colour" in md
    with pytest.raises(ValueError):
        sx.deck.brand_palette([])


@pytest.mark.parametrize("mode", ["light", "dark"])
def test_card_png_and_svg(tmp_path, mode):
    p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="MIT CSAIL", sources=["https://example.org/c"], mode=mode)
    png = p.card(str(tmp_path / "card.png"))
    im = Image.open(png).convert("RGB")
    assert im.size == (1800, 520)
    assert im.getpixel((4, 4)) == tuple(int(p.bg[i:i + 2], 16) for i in (1, 3, 5)), "in the palette's own colours"
    colours = {c for _, c in im.getcolors(1 << 20)}
    for h in (p.title, p.accents[0], p.ink):
        assert tuple(int(h[i:i + 2], 16) for i in (1, 3, 5)) in colours
    assert p.card(str(tmp_path / "small.png"), scale=1) and Image.open(tmp_path / "small.png").size == (900, 260)
    svg = p.card(str(tmp_path / "card.svg"))
    root = ET.parse(svg).getroot()
    texts = " ".join(t.text or "" for t in root.iter("{http://www.w3.org/2000/svg}text"))
    assert root.get("width") == "900" and "MIT CSAIL" in texts and p.title in texts and ",".join(map(str, p.to_dict()["rgb"]["title"])) in texts
    assert "https://example.org/c" in texts
    with pytest.raises(ValueError):
        p.card(str(tmp_path / "x.gif"))


def test_cli_palette(tmp_path):
    r = subprocess.run([sys.executable, "-m", "splinx", "deck", "palette", "--brand", "MIT CSAIL", "--colors",
                        "#A31F34,#8A8B8C", "--source", "https://example.org/b", "--card", str(tmp_path / "c.png"),
                        "--json", str(tmp_path / "c.json")], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    assert "| title | `#A31F34`" in r.stdout
    assert (tmp_path / "c.png").exists() and json.loads((tmp_path / "c.json").read_text())["brand"] == "MIT CSAIL"
    r = subprocess.run([sys.executable, "-m", "splinx", "deck", "palette", "--name", "forest", "--print-json"],
                       capture_output=True, text=True)
    assert r.returncode == 0 and json.loads(r.stdout)["main"] == "#00693E"
