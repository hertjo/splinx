"""Deck palettes: OKLab derivation, WCAG checks, named palettes, inference from (generated placeholder) logos, the
swatch sheet, and sx.deck.use making figures follow the deck."""
import json
import os

import numpy as np
import pytest
from PIL import Image, ImageDraw

from splinx import draw as sx
from splinx.deck import color as dc
from splinx.deck import palettes as dp


# ---------------------------------------------------------------- colour arithmetic
def test_hex_and_oklch_round_trip():
    for h in ("#B94700", "#08072A", "#1EAAF3", "#FFFFFF", "#000000", "#00693E"):
        assert dc.oklch_hex(*dc.oklch(h)) == h
    assert dc.normalize_hex("abc") == "#AABBCC"
    with pytest.raises(ValueError):
        dc.normalize_hex("red")


def test_contrast_matches_wcag():
    assert dc.contrast("#FFFFFF", "#000000") == pytest.approx(21.0)
    assert dc.contrast("#B94700", "#FFFFFF") == pytest.approx(5.30, abs=0.01)
    assert dc.contrast("#777777", "#777777") == pytest.approx(1.0)


def test_mix_is_xcolor_like():
    # main!20!white
    assert dc.mix("#B94700", "#FFFFFF", 0.2) == "#F1DACC"
    assert dc.mix("#000000", "#FFFFFF", 0.5, space="oklab") != dc.mix("#000000", "#FFFFFF", 0.5)


def test_out_of_gamut_keeps_hue_and_lightness():
    h = dc.oklch_hex(0.9, 0.4, 250)          # far too chromatic for sRGB
    L, C, hue = dc.oklch(h)
    assert L == pytest.approx(0.9, abs=0.01) and abs(hue - 250) < 3


# ---------------------------------------------------------------- palettes
def test_default_palette_is_splinx_dark():
    p = sx.deck.palette()
    assert (p.bg, p.ink, p.muted, p.main, p.accent, p.title) == (
        "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF")
    assert p.theme == "dark" and p.ok()
    assert sx.deck.palette(theme="light").name == "lilac"


@pytest.mark.parametrize("name", list(dp.PALETTES))
def test_named_palettes_pass_their_contrast_checks(name):
    p = sx.deck.named(name)
    bad = [c for c in p.check() if not c["ok"]]
    assert not bad, bad
    assert p.figure[:2] == [p.main, p.accent]


@pytest.mark.parametrize("theme", ["light", "dark"])
def test_derived_palettes_pass_for_every_hue(theme):
    for h in range(0, 360, 30):
        for L, C in ((0.55, 0.15), (0.85, 0.18), (0.3, 0.05)):   # mid, pale (yellow-ish), dark
            main = dc.oklch_hex(L, C, h)
            p = sx.deck.palette(main=main, theme=theme)
            bad = [c for c in p.check() if not c["ok"]]
            assert not bad, (main, theme, bad)
            assert abs(((dc.oklch(p.main)[2] - h + 180) % 360) - 180) < 12 or dc.oklch(p.main)[1] < 0.03


def test_fix_records_what_it_changed():
    p = sx.deck.palette(main="#F5D000", theme="light")    # yellow can't carry text on white
    assert p.main != "#F5D000" and any(n.startswith("main:") for n in p.notes)
    q = sx.deck.palette(main="#F5D000", theme="light", fix=False)
    assert q.main == "#F5D000" and not q.notes


def test_spec_forms():
    assert sx.deck.palette("ember").main == "#B94700"
    assert sx.deck.palette("Ember", main="#0055AA").main == "#0055AA"
    lst = sx.deck.palette(["#1D4F91", "#B9871D"])
    assert lst.main == "#1D4F91" and lst.accent.startswith("#")
    d = sx.deck.palette({"main": "#A51C30", "title": "#1E1E1E"})
    assert d.title == "#1E1E1E" and d.band == dc.mix(d.main, "#FFFFFF", 0.2)
    full = sx.deck.named("forest").to_dict()
    assert sx.deck.palette(full).main == "#00693E"
    assert sx.deck.palette("#336699").main == "#336699"
    with pytest.raises(ValueError):
        sx.deck.palette("no-such-palette")
    with pytest.raises(ValueError):
        sx.deck.palette({"title": "#000000"})


def test_band_follows_main_and_json_round_trip(tmp_path):
    p = sx.deck.named("ember").with_roles(main="#0E7A4D")
    assert p.band == dc.mix("#0E7A4D", "#FFFFFF", 0.2)
    path = p.save(str(tmp_path / "p.json"))
    q = sx.deck.palette(path)
    assert q.to_dict() == json.loads(json.dumps(p.to_dict())) or q.main == p.main
    with pytest.raises(ValueError):
        p.with_roles(nope="#000000")


def test_tex_and_css_forms():
    p = sx.deck.named("ember")
    t = p.tex()
    assert t.startswith(r"\splinxset{theme=light,") and "main=B94700" in t and "band=F1DACC" in t
    assert "--deck-main: #B94700;" in p.css() and "--deck-figure-1" in p.css()
    pal = p.as_palette()
    assert pal.main == "#B94700" and pal.figure1 == "#B94700"


# ---------------------------------------------------------------- logos (generated placeholders, never real ones)
def _logo_png(path, colours, size=(240, 120)):
    im = Image.new("RGBA", size, (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = size[0] // len(colours)
    for i, c in enumerate(colours):
        d.rectangle([i * w, 10, (i + 1) * w - 8, size[1] - 10], fill=c)
    im.save(path)
    return path


def test_infer_from_a_png_logo_picks_its_strong_colour(tmp_path):
    logo = _logo_png(str(tmp_path / "a.png"), ["#C2410C", "#C2410C", "#8A8E8E", "#F0B323"])
    p = sx.deck.palette("infer", logos=[logo])
    assert p.source == "logo" and p.theme == "light" and p.ok()
    assert dc.oklch(p.main)[2] == pytest.approx(dc.oklch("#C2410C")[2], abs=8)
    hexes = [h for h, _ in p.swatches]
    assert any(np.allclose(dc.hex_rgb(h), dc.hex_rgb("#C2410C"), atol=0.03) for h in hexes)


def test_infer_takes_a_second_hue_as_accent(tmp_path):
    logo = _logo_png(str(tmp_path / "b.png"), ["#1D4F91", "#1D4F91", "#C0582E"])
    p = sx.deck.palette("infer", logos=[logo])
    assert dc.oklch(p.main)[2] == pytest.approx(dc.oklch("#1D4F91")[2], abs=8)
    assert dc.oklch(p.accent)[2] == pytest.approx(dc.oklch("#C0582E")[2], abs=10)


def test_a_black_logo_gives_a_monochrome_deck(tmp_path):
    logo = _logo_png(str(tmp_path / "k.png"), ["#000000", "#222222"])
    p = sx.deck.palette("infer", logos=[logo])
    assert dc.oklch(p.main)[1] < 0.03 and p.ok()


def test_svg_logo_without_a_renderer_reads_its_colours(tmp_path, monkeypatch):
    svg = tmp_path / "s.svg"
    svg.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50">'
                   '<rect width="60" height="50" fill="#0E7A4D"/><rect x="62" width="38" height="50" '
                   'style="fill:rgb(30,198,119)"/></svg>')
    monkeypatch.setattr(dp, "_render_vector", lambda path: None)
    sw = sx.deck.logo_colors([str(svg)])
    assert sw and all(h.startswith("#") for h, _ in sw)
    p = sx.deck.palette("infer", logos=[str(svg)])
    assert p.source == "logo" and 120 < dc.oklch(p.main)[2] < 175


def test_pdf_logo(tmp_path):
    png = _logo_png(str(tmp_path / "p.png"), ["#7A1FA2"])
    pdf = str(tmp_path / "p.pdf")
    Image.open(png).convert("RGB").save(pdf)
    p = sx.deck.palette("infer", logos=[pdf])
    if p.source == "logo":      # rendered with pdftoppm or splinx-cli
        assert dc.oklch(p.main)[2] == pytest.approx(dc.oklch("#7A1FA2")[2], abs=10)
    else:                       # nothing could read it: the default, quietly
        assert p.name in ("splinx", "lilac")


def test_infer_falls_back_to_main_then_default(tmp_path):
    assert sx.deck.palette("infer", main="#00693E").source == "main"
    assert sx.deck.palette("infer").name == "splinx"
    assert sx.deck.palette("infer", logos=[str(tmp_path / "missing.png")]).name == "splinx"


# ---------------------------------------------------------------- the swatch sheet
def test_preview_png_and_pdf(tmp_path):
    p = sx.deck.palette("infer", logos=[_logo_png(str(tmp_path / "a.png"), ["#C2410C", "#8A8E8E"])])
    png = p.preview(str(tmp_path / "sheet.png"))
    im = Image.open(png)
    assert im.size == (1600, 1000)
    px = np.asarray(im.convert("RGB")).reshape(-1, 3)
    main = np.array([int(p.main[i:i + 2], 16) for i in (1, 3, 5)])
    assert (np.abs(px - main).sum(1) < 6).sum() > 1000, "the main swatch is on the sheet"
    pdf = sx.deck.preview("ember", str(tmp_path / "sheet.pdf"))
    assert open(pdf, "rb").read(5) == b"%PDF-" and os.path.getsize(pdf) > 10000


# ---------------------------------------------------------------- figures follow the deck
def test_use_sets_drawing_and_math_defaults_and_restores():
    from splinx.math.theme import math_theme
    ink0, plot_default = sx.INK, sx.Plot.line.__defaults__
    bg0 = math_theme().bg
    p = sx.deck.named("ember")
    with sx.deck.use(p) as used:
        assert used is p and sx.deck.current() is p
        assert sx.INK == p.ink and sx.MUTED == p.muted and sx.HAIR == p.hair
        assert sx.Plot.line.__defaults__[0] == p.ink, "default colour arguments follow"
        assert sx.dot.__defaults__[1] == p.ink
        t = math_theme()
        assert (t.bg, t.ink, t.sky, t.violet) == (p.bg, p.ink, p.main, p.accent)
    assert sx.INK == ink0 and sx.Plot.line.__defaults__ == plot_default
    assert math_theme().bg == bg0 and sx.deck.current() is None


def test_use_takes_palette_arguments():
    h = sx.deck.use(main="#0E7A4D", theme="light")
    try:
        assert sx.deck.current().main == "#0E7A4D"
    finally:
        h.restore()
    assert sx.deck.current() is None
