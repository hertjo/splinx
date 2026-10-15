"""Palettes: named colours, dark values, and SVG that follows a page's theme."""
import json
import re

import pytest

from jonzier import Session
from jonzier import draw as jz
from jonzier.palette import Palette

SITE = {
    "ink": "#1E1B3A", "paper": "#F4F3FB",
    "accents": {"navy": {"light": "#0500B5", "dark": "#C9C6FF"}, "mint": {"light": "#2FBF8F", "dark": "#3FD9A4"}},
}


@pytest.fixture
def pal(tmp_path):
    p = tmp_path / "palette.json"
    p.write_text(json.dumps(SITE))
    return Palette.load(p)


def test_colours_are_attributes_and_have_dark_values(pal):
    assert (pal.navy, pal.mint, pal.ink, pal.paper) == ("#0500B5", "#2FBF8F", "#1E1B3A", "#F4F3FB")
    assert pal.dark().navy == "#C9C6FF" and pal.dark().paper == "#F4F3FB"
    with pytest.raises(AttributeError, match="has no colour 'teal'"):
        pal.teal


def test_flat_palettes_load_too(tmp_path):
    p = tmp_path / "flat.json"
    p.write_text(json.dumps({"blue": "#215caf", "note": "not a colour"}))
    assert Palette.load(p).names() == ["blue"]


def test_themed_svg_maps_accents_to_css_variables_and_ink_to_current_color(pal):
    svg = ('<svg><path d="M0 0" fill="#0500b5" stroke="#2FBF8F"/><path fill="#1e1b3a" style="opacity:.5"/>'
           '<rect fill="#123456"/></svg>')
    out = pal.themed_svg(svg)
    assert '<path d="M0 0" style="fill:var(--c-navy);stroke:var(--c-mint)"/>' in out, out
    assert 'fill="currentColor"' in out
    assert '<rect fill="#123456"/>' in out, "colours outside the palette stay"
    assert len(re.findall(r"style=", out)) == 2, "one style attribute per element"


def test_doc_writes_a_themed_svg(pal, tmp_path):
    jz.use(Session())
    jz.OUT = str(tmp_path)
    jz.use_palette(pal)
    try:
        with jz.doc("themed", 100, 60, svg=True):
            jz.rect(10, 10, 30, 20, fill=pal.navy, stroke=pal.ink)
            jz.circle(70, 30, 10, fill=pal.mint, stroke=None)
        svg = (tmp_path / "themed.svg").read_text()
        assert "var(--c-navy)" in svg and "var(--c-mint)" in svg and "currentColor" in svg, svg
        assert (tmp_path / "themed.pdf").exists()
    finally:
        jz.use_palette(None)
        jz.session().close()
        jz._S = None
