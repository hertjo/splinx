"""Trim Path from Python: a window of a path's length, keyed to draw it on."""
from splinx import draw as sx
from splinx.anim import keys, operators


def test_trim_and_draw_on(tmp_path):
    with sx.doc("trim", 200, 100, out=str(tmp_path)):
        line = sx.poly([(0, 50), (200, 50)], stroke="#000000", width=4)
        r = operators.trim(line, start=10, end=60)
        assert r["ids"] == [line.id]
        wave = sx.poly([(0, 20), (100, 80), (200, 20)], stroke="#3B5BDB", width=2)
        assert operators.draw_on(wave, 0.5, 1.5, ease="linear")["keys"] == 1
        assert keys.value_at(wave, "effect:path.trim:end", 1.0) == 50.0
        assert keys.value_at(wave, "effect:path.trim:end", 2.0) == 100.0
