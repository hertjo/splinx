"""Persistent scenes: plays written as keys and expressions, values baked, the document exported natively."""
import math

from splinx import draw as sx
from splinx.anim import keys, markers
from splinx.anim import persist as p


def test_plays_become_keys_and_values_are_baked(tmp_path):
    with p.Scene("persist", 300, 160, out=str(tmp_path)) as sc:
        dot = sx.circle(40, 80, 10, fill="#3B5BDB", stroke=None)
        bar = sx.rect(20, 140, 10, 8, fill="#E8590C", stroke=None)
        sc.play(p.fade_in(dot), duration=0.5)
        sc.play(p.move(dot, dx=200), p.rotate(bar, 90), duration=1.0, ease="linear")
        sc.wait(0.5)
        w = sx.Value(10.0)
        sc.bind(w, bar, "x", lambda v: 3 * v)
        sc.play(w.to(50), duration=1.0)
        r = sc.commit()
        assert r["keys"] >= 6 and r["baked"] >= 2 and r["expressions"] == 0
        assert keys.value_at(dot, "opacity", 0) == 0
        assert keys.value_at(dot, "opacity", 0.5) == 100
        assert abs(keys.value_at(dot, "x", 1.0) - 100) < 1e-6      # half way through a linear move
        assert keys.value_at(dot, "x", 3.0) == 200
        assert abs(keys.value_at(bar, "x", 3.0) - 150) <= 0.25      # 3 × 50, baked within the tolerance
        assert keys.settings()["duration"] == 3.0
        out = sc.export(str(tmp_path / "persist.gif"), scale=1, fps=10)
        assert out["frames"] == 31


def test_beats_tied_to_a_word_follow_the_marker(tmp_path):
    with p.Scene("words", 300, 160, out=str(tmp_path)) as sc:
        dot = sx.circle(40, 80, 10, fill="#3B5BDB", stroke=None)
        sc.at(1.0).mark("agent")
        sc.at_word("agent")
        sc.play(p.move(dot, dx=100), duration=1.0, ease="linear")
        assert sc.commit()["expressions"] == 1
        assert abs(keys.value_at(dot, "x", 1.5) - 50) < 1e-6
        markers.set("agent", 2.0)                                    # re-voiced: the word comes later
        assert abs(keys.value_at(dot, "x", 1.5)) < 1e-6
        assert abs(keys.value_at(dot, "x", 2.5) - 50) < 1e-6


def test_bake_reduces_an_expression():
    with sx.doc("bake", 200, 100):
        dot = sx.circle(40, 50, 6, fill="#3B5BDB", stroke=None)
        keys.settings(duration=4, fps=30)
        keys.expression(dot, "y", "20 * sin(tau * t / 4)")
        tr = keys.bake(dot)[0]
        assert tr["samples"] == 121 and tr["keys"] < 40 and tr["maxError"] <= 0.25
        assert abs(keys.value_at(dot, "y", 1) - 20 * math.sin(math.pi / 2)) <= 0.25


def test_anim_persistent_is_a_scene():
    assert isinstance(sx.Anim("x", 100, 100, persistent=True, fps=24), p.Scene)
