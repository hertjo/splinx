"""glow=, shadow= and blur= on shapes: live effects set in the creating call (an outer glow in the shape's colour,
screen on dark backgrounds), checked in the rendered PDF's pixels."""
import os
import shutil
import subprocess

import pytest

from splinx import Session
from splinx import draw as sx

pytestmark = pytest.mark.skipif(not shutil.which("pdftoppm"), reason="needs pdftoppm")


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def gray(tmp, name, dpi=144):
    from PIL import Image
    stem = os.path.join(tmp, name)
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", stem + ".pdf", stem], check=True)
    return Image.open(stem + ".png").convert("L")


def figure(glow=None, shadow=None, bg="#08072A"):
    def draw():
        if bg:
            sx.background(bg)
        sx.line(20, 50, 180, 50, stroke="#1EAAF3", width=2, glow=glow)
        if shadow:
            sx.rect(80, 70, 40, 20, fill="#6B67EE", stroke=None, shadow=shadow)
    return draw


def test_a_glow_lights_the_dark_around_a_line(engine):
    sx.single("plain", 200, 100, figure())
    sx.single("glowing", 200, 100, figure(glow=True))
    plain, glowing = gray(str(engine), "plain"), gray(str(engine), "glowing")
    near = lambda im: max(im.getpixel((200, 100 + dy)) for dy in (8, 10, 12))  # 4–6 pt below the line (144 dpi)
    assert near(glowing) > near(plain) + 15, (near(plain), near(glowing))
    assert glowing.getpixel((200, 30)) < 40, "far away stays dark"


def test_the_glow_takes_the_shapes_colour_and_adapts_to_the_background():
    sx._BG = "#08072A"
    core, halo = sx.glow_effects(True, {"stroke": "#FF0000", "width": 2})
    assert core["effect"] == halo["effect"] == "stylize.outerGlow"
    assert core["params"]["color"] == halo["params"]["color"] == "#FF0000" and halo["params"]["mode"] == "screen"
    assert core["params"]["blur"] < halo["params"]["blur"], "a tight halo and a wide one"
    assert sx.glow_effect("#00FF00", {"stroke": "#FF0000"})["params"]["color"] == "#00FF00"
    assert sx.glow_effect(12)["params"]["blur"] == 12.0
    sx._BG = "#FFFFFF"
    assert sx.glow_effect(True, {"fill": "#123456"})["params"]["mode"] == "normal", "screen would vanish on white"
    sx._BG = None


def test_a_shadow_falls_below_and_right_of_its_shape(engine):
    sx.single("shadow", 200, 100, figure(shadow=True, bg="#FFFFFF"))
    im = gray(str(engine), "shadow")
    # the rectangle spans x 80–120, y 70–90 pt; just past its lower-right corner the shadow darkens the white
    assert im.getpixel((int(122 * 2), int(92 * 2))) < 235, im.getpixel((int(122 * 2), int(92 * 2)))
    assert im.getpixel((int(76 * 2), int(66 * 2))) > 245, "no shadow above and left"


def test_any_live_effect_goes_on_a_shape_in_its_creating_call(engine):
    assert sx.effect("distort.roughen", size=4) == {"effect": "distort.roughen", "params": {"size": 4}}
    assert sx.effect(("warp.flag", {"bend": 30})) == sx.effect({"effect": "warp.flag", "params": {"bend": 30}})
    assert sx.effect("stylize.feather")["params"] == {}
    with pytest.raises(TypeError):
        sx.effect(3)

    def fig():
        sx.circle(50, 50, 30, fill=None, stroke="#1EAAF3", width=2, effects=[("distort.roughen", {"size": 6})], glow=True)
        sx.rect(110, 20, 60, 60, fill="#6B67EE", stroke=None, effects=["distort.twist"])
    from splinx import draw
    s = draw.session()
    s.ex("file.new", name="probe", width=200, height=100, units="Points")
    fig()
    s.flush()
    path = os.path.join(str(engine), "probe.splinx")
    s.ex("file.saveCopy", path=path)
    import json
    import time
    for _ in range(50):  # the copy is written in the background
        if os.path.exists(path) and os.path.getsize(path) > 0:
            break
        time.sleep(0.1)
    kids = json.load(open(path))["document"]["layers"][0]["kind"]["children"]
    fx = [[e["id"] for e in k.get("appearance", {}).get("effects", [])] for k in kids]
    assert fx[0] == ["distort.roughen", "stylize.outerGlow", "stylize.outerGlow"], fx
    assert fx[1] == ["distort.twist"], fx
