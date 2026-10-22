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


def test_missing_accents_are_filled_far_from_the_brand_hues():
    p = sx.deck.brand_palette(["#1D4F91"])
    hues = [oklch(c)[2] for c in [p.main] + p.accents]
    gaps = [_hue_gap(a, b) for i, a in enumerate(hues) for b in hues[i + 1:]]
    assert min(gaps) > 45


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
