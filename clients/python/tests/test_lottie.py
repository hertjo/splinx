"""Lottie export: the file's structure, and, where an independent player is installed (rlottie-python), its frames
against Splinx's own."""
import json
import os

import pytest

from splinx import draw as sx
from splinx.anim import clips, frames, keys, operators, repeaters, rig


def scene(out, then):
    with sx.doc("lottie", 240, 160, out=out):
        s = sx.session()
        sq = s.ex("shape.rectangle", x=20, y=60, width=40, height=40, appearance={"fill": "#3B5BDB", "stroke": None})["id"]
        keys.key(sq, "x", 0, 0, ease="smooth")
        keys.key(sq, "x", 1, 140)
        keys.key(sq, "rotation", 0, 0, ease="linear")
        keys.key(sq, "rotation", 1, 90)
        keys.key(sq, "opacity", 0, 100)
        keys.key(sq, "opacity", 1, 40)
        ring = sx.circle(190, 40, 20, fill=None, stroke="#E8590C", width=4)
        operators.draw_on(ring, 0, 1)
        dot = sx.circle(30, 140, 5, fill="#16143C", stroke=None)
        trail = repeaters.step(dot, copies=6, dx=16)
        repeaters.key(trail, "offset", 0, 0, ease="linear")
        repeaters.key(trail, "offset", 1, 1)
        keys.expression(sq, "y", "10 * sin(tau * t)")
        keys.settings(duration=1, fps=24)
        return then()


def test_lottie_structure(tmp_path):
    path = str(tmp_path / "a.json")
    r = scene(str(tmp_path), lambda: frames.lottie(path))
    assert r["frames"] == 25 and r["layers"] >= 3
    lot = json.load(open(path))
    assert lot["w"] == 240 and lot["h"] == 160 and lot["fr"] == 24 and lot["op"] == 24
    square = next(l for l in lot["layers"] if l["ty"] == 3 and l["nm"].startswith("Rectangle"))
    assert square["ks"]["p"]["a"] == 1 and square["ks"]["r"]["a"] == 1, "the square's motion is keyed"
    # the turn is linear: one eased key and the end
    assert len(square["ks"]["r"]["k"]) == 2, square["ks"]["r"]
    # the x move is one smooth key, but the expression on y is baked frame by frame
    shapes = json.dumps(lot)
    assert '"ty": "tm"' in shapes or '"ty":"tm"' in shapes, "the ring's draw-on is a trim path"
    assert '"rp"' in shapes, "the trail is a repeater"


def _alpha(png):
    from PIL import Image
    return Image.open(png).convert("RGBA")


@pytest.mark.skipif(not os.environ.get("SPLINX_LOTTIE_PLAYER"), reason="set SPLINX_LOTTIE_PLAYER=1 with rlottie-python installed")
def test_lottie_frames_match_an_independent_player(tmp_path):
    import numpy as np
    from rlottie_python import LottieAnimation
    path = str(tmp_path / "a.json")
    scene(str(tmp_path), lambda: (frames.lottie(path), frames.render_frames(str(tmp_path / "own"), format="png", transparent=True)))
    anim = LottieAnimation.from_file(path)
    for f in (0, 6, 12, 18, 24):
        theirs = np.asarray(anim.render_pillow_frame(frame_num=f, width=240, height=160).convert("RGBA"), dtype=float)
        ours = np.asarray(_alpha(str(tmp_path / "own" / f"f-{f + 1:05d}.png")), dtype=float)
        a, b = theirs[..., 3] > 127, ours[..., 3] > 127
        iou = (a & b).sum() / max((a | b).sum(), 1)
        assert iou > 0.97, f"frame {f}: coverage overlap {iou:.3f}"

def scene_more(out, then):
    """Parents, a followed path, a clip, type, a gradient, a radial repeat with a fade and a clip group."""
    with sx.doc("lottie-more", 240, 160, out=out):
        s = sx.session()
        pivot = rig.null(60, 80)
        moon = s.ex("shape.ellipse", x=96, y=74, width=12, height=12, appearance={"fill": "#E8590C", "stroke": None})["id"]
        rig.parent(moon, pivot)
        keys.key(pivot, "rotation", 0, 0, ease="linear")
        keys.key(pivot, "rotation", 1, 180)
        route = s.ex("path.create", d="M 140 20 C 180 20 220 60 220 100", appearance={"fill": None, "stroke": "#C9CDE4", "width": 2})["id"]
        arrow = s.ex("path.create", d="M 150 20 L 136 14 L 136 26 Z", appearance={"fill": "#16143C", "stroke": None})["id"]
        rig.follow(arrow, route, 0, 1, orient=True)
        s.ex("text.create", x=10, y=150, text="Lottie", size=22, color="#3B5BDB")
        sx.rect(110, 110, 50, 30, fill=sx.gradient(["#3B5BDB", "#E8590C"]), stroke=None)
        petal = s.ex("shape.ellipse", x=196, y=112, width=6, height=14, appearance={"fill": "#3B5BDB", "stroke": None})["id"]
        ring = repeaters.radial(petal, 8, radius=14)
        repeaters.options(ring, end_opacity=20)
        repeaters.key(ring, "offset", 0, 0, ease="linear")
        repeaters.key(ring, "offset", 1, 8)
        pulse = s.ex("shape.ellipse", x=20, y=20, width=16, height=16, appearance={"fill": "#16143C", "stroke": None})["id"]
        keys.key(pulse, "scale", 0, 1, ease="out")
        keys.key(pulse, "scale", 0.5, 1.6)
        first = clips.make(pulse, "Pulse")
        clips.clock(first, loop=True)
        clips.clock(clips.place("Pulse", 70, 28), offset=0.25, loop=True)
        keys.settings(duration=1, fps=24)
        return then()


@pytest.mark.skipif(not os.environ.get("SPLINX_LOTTIE_PLAYER"), reason="set SPLINX_LOTTIE_PLAYER=1 with rlottie-python installed")
def test_more_features_match_an_independent_player(tmp_path):
    import numpy as np
    from rlottie_python import LottieAnimation
    path = str(tmp_path / "b.json")
    scene_more(str(tmp_path), lambda: (frames.lottie(path), frames.render_frames(str(tmp_path / "own"), format="png", transparent=True)))
    anim = LottieAnimation.from_file(path)
    for f in (0, 6, 12, 18):
        theirs = np.asarray(anim.render_pillow_frame(frame_num=f, width=240, height=160).convert("RGBA"), dtype=float)
        ours = np.asarray(_alpha(str(tmp_path / "own" / f"f-{f + 1:05d}.png")), dtype=float)
        a, b = theirs[..., 3] > 127, ours[..., 3] > 127
        iou = (a & b).sum() / max((a | b).sum(), 1)
        assert iou > 0.97, f"frame {f}: coverage overlap {iou:.3f}"


def scene_motion(out, then):
    """The document camera (with a far object and an attached title), an echo trail and particles."""
    with sx.doc("lottie-motion", 240, 160, out=out):
        s = sx.session()
        s.ex("shape.rectangle", x=100, y=60, width=40, height=40, appearance={"fill": "#3B5BDB", "stroke": None})
        far = s.ex("shape.ellipse", x=20, y=20, width=30, height=30, appearance={"fill": "#C9CCDA", "stroke": None})["id"]
        title = s.ex("shape.rectangle", x=10, y=140, width=80, height=10, appearance={"fill": "#16143C", "stroke": None})["id"]
        ball = s.ex("shape.ellipse", x=20, y=110, width=16, height=16, appearance={"fill": "#E8590C", "stroke": None})["id"]
        keys.key(ball, "x", 0, 0, ease="linear")
        keys.key(ball, "x", 1, 160)
        keys.echo(ball, copies=3, interval=0.08, opacity=60)  # (50 % sits on the coverage threshold)
        dot = s.ex("shape.ellipse", x=196, y=120, width=8, height=8, appearance={"fill": "#2B8A3E", "stroke": None})["id"]
        keys.particles(dot, rate=12, speed=80, speedVar=0, spread=30, life=0.6, lifeVar=0, size=6, sizeEnd=6, opacityEnd=100)
        rig.camera_key(0)
        rig.camera_key(1, x=140, y=80, zoom=1.4)
        rig.camera_depth(far, depth=400)
        rig.camera_depth(title, attached=True)
        keys.settings(duration=1, fps=24)
        return then()


def test_lottie_camera_echo_particles(tmp_path):
    path = str(tmp_path / "c.json")
    r = scene_motion(str(tmp_path), lambda: frames.lottie(path))
    assert r["echoes"] == 1 and r["particles"] == 1 and r["warnings"] == [], r
    lot = json.load(open(path))
    names = [l["nm"] for l in lot["layers"]]
    assert "Camera" in names and "Camera at depth 400" in names, names


@pytest.mark.skipif(not os.environ.get("SPLINX_LOTTIE_PLAYER"), reason="set SPLINX_LOTTIE_PLAYER=1 with rlottie-python installed")
def test_camera_echo_particles_match_an_independent_player(tmp_path):
    import numpy as np
    from rlottie_python import LottieAnimation
    path = str(tmp_path / "c.json")
    scene_motion(str(tmp_path), lambda: (frames.lottie(path), frames.render_frames(str(tmp_path / "own"), format="png", transparent=True)))
    anim = LottieAnimation.from_file(path)
    for f in (0, 6, 12, 18, 24):
        theirs = np.asarray(anim.render_pillow_frame(frame_num=f, width=240, height=160).convert("RGBA"), dtype=float)
        ours = np.asarray(_alpha(str(tmp_path / "own" / f"f-{f + 1:05d}.png")), dtype=float)
        a, b = theirs[..., 3] > 127, ours[..., 3] > 127
        iou = (a & b).sum() / max((a | b).sum(), 1)
        assert iou > 0.97, f"frame {f}: coverage overlap {iou:.3f}"


def scene_equation_steps(out, then):
    """An equation solved in two steps: a term changes side (its sign turns), then a common factor is struck out and
    a slash becomes a fraction bar."""
    with sx.doc("lottie-eqsteps", 240, 120, out=out):
        s = sx.session()
        a = r"\frac{\cancel{2}x}{\cancel{2}} + 1 = a/b"
        eq = s.ex("equation.create", latex=a, x=20, y=70, size=22, color="#16143C")["id"]
        s.ex("equation.steps", id=eq, steps=[
            {"latex": a, "t": 0},
            {"latex": "x + 1 = a/b", "t": 1},
            {"latex": "x = a/b - 1", "t": 2},
            {"latex": r"x = \frac{a}{b} - 1", "t": 3},
        ])
        keys.settings(duration=3, fps=24)
        return then()


def test_lottie_equation_steps_are_vectors(tmp_path):
    path = str(tmp_path / "e.json")
    r = scene_equation_steps(str(tmp_path), lambda: frames.lottie(path))
    assert r["frameByFrame"] == 0, r
    lot = json.load(open(path))
    names = [l["nm"] for l in lot["layers"]]
    assert any(" step " in n for n in names), names
    assert any(" glyph " in n for n in names) and any(" morph " in n for n in names), names
    text = json.dumps(lot)
    assert '"ty": "tm"' in text, "cancel strikes draw on with trim paths"


@pytest.mark.skipif(not os.environ.get("SPLINX_LOTTIE_PLAYER"), reason="set SPLINX_LOTTIE_PLAYER=1 with rlottie-python installed")
def test_equation_steps_match_an_independent_player(tmp_path):
    import numpy as np
    from rlottie_python import LottieAnimation
    path = str(tmp_path / "e.json")
    scene_equation_steps(str(tmp_path), lambda: (frames.lottie(path), frames.render_frames(str(tmp_path / "own"), format="png", transparent=True)))
    anim = LottieAnimation.from_file(path)
    for f in range(0, 73, 6):
        theirs = np.asarray(anim.render_pillow_frame(frame_num=f, width=240, height=120).convert("RGBA"), dtype=float)
        ours = np.asarray(_alpha(str(tmp_path / "own" / f"f-{f + 1:05d}.png")), dtype=float)
        a, b = theirs[..., 3] > 127, ours[..., 3] > 127
        iou = (a & b).sum() / max((a | b).sum(), 1)
        assert iou > 0.9, f"frame {f}: coverage overlap {iou:.3f}"
