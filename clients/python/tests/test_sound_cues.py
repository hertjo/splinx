"""Sounds tied to markers: placed after a marker, they move with it; in a persistent scene, after at_word."""
import numpy as np

from splinx import draw as sx
from splinx.anim import frames, markers
from splinx.anim import persist as p


def _left(path):
    raw = open(path, "rb").read()
    return np.frombuffer(raw[raw.index(b"data") + 8:], "<f4")[::2]


def test_a_sound_on_a_marker_follows_it(tmp_path):
    with sx.doc("cue", 120, 80, out=str(tmp_path)):
        markers.set("hit", 1.0)
        r = markers.sound("chime", at="hit", offset=0.25, db=-6)
        assert (r["start"], r["at"], r["n"]) == (1.25, "hit", 1)
        fixed = markers.sound("tick", t=2.0)
        assert fixed["start"] == 2.0 and fixed["at"] is None


def test_scene_sounds_tie_to_the_word_they_follow(tmp_path):
    with p.Scene("cues", 160, 90, out=str(tmp_path)) as sc:
        dot = sx.circle(20, 45, 6, fill="#3B5BDB", stroke=None)
        sc.mark("go")
        sc.at_word("go")
        sc.play(p.move(dot, dx=100), duration=0.6)
        sc.sound("click")                          # as the move ends: 0.6 s after the marker
        sc.wait(1.0)
        sc.commit()
        markers.set("go", 0.8)                     # the beat moves: so does the click, to 1.4 s
        frames.soundtrack(str(tmp_path / "s.wav"))
        x = _left(tmp_path / "s.wav")
        first = int(np.argmax(np.abs(x) > 0))
        assert abs(first - 1.4 * 48_000) < 48, first
