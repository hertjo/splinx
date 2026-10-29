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


def test_axes_and_legend_turn_light_on_a_dark_background(engine):
    seen = {}

    def figure(bg):
        if bg:
            sx.background(bg)
        seen[bg] = sx.ink()
        P = sx.Plot(10, 5, 80, 40, (0, 1), (0, 1))
        P.frame(xl="$x$", yl="$y$", grid=False)
    sx.single("dark", 100, 50, lambda: figure("#08072A"))
    sx.single("light", 100, 50, lambda: figure("#FFFFFF"))
    sx.single("plain", 100, 50, lambda: figure(None))
    assert seen["#08072A"][0] == sx.INK_DARK
    assert seen["#FFFFFF"][0] == seen[None][0] == sx.INK
    assert sx.ink("#FF0000")[:2] == ("#FF0000", "#FF0000")
    # the axis line on the dark figure is light: a pixel on the left axis
    from PIL import Image
    stem = os.path.join(str(engine), "dark")
    subprocess.run(["pdftoppm", "-r", "144", "-png", "-singlefile", stem + ".pdf", stem], check=True)
    px = Image.open(stem + ".png").convert("L")
    assert max(px.getpixel((20 + dx, 50)) for dx in range(-2, 3)) > 150


def test_default_label_sizes_follow_the_canvas(engine):
    seen = {}

    def figure(key):
        seen[key] = (sx.label_size(), sx.label_size(9), sx.legend([("a", "#1EAAF3", "dot"), ("b", "#6B67EE", "dot")], 5, 10))
    sx.single("paper", 240, 160, lambda: figure("paper"))
    sx.single("video", 960, 540, lambda: figure("video"))
    assert seen["paper"][0] == 6.5 and seen["video"][0] == pytest.approx(6.5 * 1.8)
    assert seen["paper"][1] == seen["video"][1] == 9, "a size given is kept"
    (wp, hp), (wv, hv) = seen["paper"][2], seen["video"][2]
    assert hv == pytest.approx(hp * 1.8) and wv > wp * 1.5, "the legend grows with its labels"
