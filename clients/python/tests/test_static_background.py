"""sx.background in a still figure: a backdrop under everything in it, called first or after part is drawn."""
import os
import shutil
import subprocess

import pytest

from splinx import Session
from splinx import draw as sx

pytestmark = pytest.mark.skipif(not shutil.which("pdftoppm"), reason="needs pdftoppm")

BG, DOT = (8, 7, 42), (30, 170, 243)


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def pixels(tmp, name):
    from PIL import Image
    stem = os.path.join(tmp, name)
    subprocess.run(["pdftoppm", "-r", "72", "-png", "-singlefile", stem + ".pdf", stem], check=True)
    im = Image.open(stem + ".png").convert("RGB")
    return im.getpixel((3, 3)), im.getpixel((50, 25))


@pytest.mark.parametrize("flushed", [False, True])
def test_background_lies_under_the_figure(engine, flushed):
    def figure():
        sx.circle(50, 25, 14, fill="#1EAAF3", stroke=None)
        if flushed:  # part of the figure already went to the engine
            sx.session().flush()
        sx.background("#08072A")
    sx.single("fig", 100, 50, figure)
    corner, centre = pixels(str(engine), "fig")
    assert max(abs(a - b) for a, b in zip(corner, BG)) <= 3, corner
    assert max(abs(a - b) for a, b in zip(centre, DOT)) <= 3, centre


def test_background_stays_an_animation_backdrop_outside_a_figure():
    seq = sx.background("#08072A")
    assert isinstance(seq, sx.Sequence)
