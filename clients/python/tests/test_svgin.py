"""SVG art as drawings."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import capture

SVG = '''<svg xmlns="http://www.w3.org/2000/svg" width="100" height="60" viewBox="0 0 100 60">
<rect x="5" y="5" width="40" height="40" fill="#3b5bdb"/>
<circle cx="70" cy="30" r="20" fill="none" stroke="#e8862a" stroke-width="4" opacity="0.5"/>
<g transform="translate(10,50)"><path d="M0 0 L30 0" stroke="#000" stroke-width="2" fill="none"/></g></svg>'''


def test_svg_text_and_files_become_drawings(tmp_path):
    items = capture(sx.svg(SVG)).items
    assert [it.look["fill"] for it in items] == ["#3B5BDB", None, None]
    assert items[1].look["stroke"] == "#E8862A" and items[1].look["width"] == pytest.approx(4)
    assert items[1].look["opacity"] == pytest.approx(50)
    assert np.allclose(items[0].bbox(), (5, 5, 45, 45)) and np.allclose(items[2].bbox(), (10, 50, 40, 50))
    f = tmp_path / "a.svg"
    f.write_text(SVG)
    placed = capture(sx.svg(str(f), 100, 200, w=50)).items
    assert np.allclose(placed[0].bbox(), (102.5, 202.5, 122.5, 222.5)), "scaled by half and moved"
    assert placed[1].look["width"] == pytest.approx(2)
    tall = capture(sx.svg(str(f), 0, 0, h=120)).items
    assert np.allclose(tall[0].bbox(), (10, 10, 90, 90))
