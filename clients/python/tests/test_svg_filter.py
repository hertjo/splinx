"""SVG filters (Effect › SVG Filters) from Python: sx.svg_filter builds the effect, sx.svg_filters lists the filters,
and a shape drawn through a filter shows it in the exported PDF's pixels."""
import os
import shutil
import subprocess

import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_the_effect_names_a_filter_or_carries_code():
    assert sx.svg_filter("Glow") == {"effect": "svg.filter", "params": {"name": "Glow"}}
    xml = '<filter id="mine"><feOffset dx="2"/></filter>'
    e = sx.svg_filter("mine", xml=xml, scale=2, origin=(10, 20))
    assert e["params"] == {"name": "mine", "xml": xml, "scale": 2.0, "origin": [10.0, 20.0]}


def test_the_list_holds_the_defaults(engine):
    sx.single("list", 100, 100, lambda: sx.rect(10, 10, 20, 20, fill="#000000", stroke=None))
    names = [f["name"] for f in sx.svg_filters()]
    assert names[:3] == ["Soft Blur", "Strong Blur", "Drop Shadow"] and "Bevel" in names


@pytest.mark.skipif(not shutil.which("pdftoppm"), reason="needs pdftoppm")
def test_a_grayscale_filter_greys_a_red_square_in_the_pdf(engine):
    from PIL import Image

    def fig():
        sx.background("#FFFFFF")
        sx.rect(20, 20, 60, 60, fill="#FF0000", stroke=None, effects=[sx.svg_filter("Grayscale")])

    sx.single("gray", 100, 100, fig)
    stem = os.path.join(str(engine), "gray")
    subprocess.run(["pdftoppm", "-r", "72", "-png", "-singlefile", stem + ".pdf", stem], check=True)
    r, g, b = Image.open(stem + ".png").convert("RGB").getpixel((50, 50))
    assert abs(r - g) < 6 and abs(g - b) < 6 and 30 < r < 90, (r, g, b)
