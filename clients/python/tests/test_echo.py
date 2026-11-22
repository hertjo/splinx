"""Echo trails: copies of a moving object as it was moments before, in rendered frames."""
import os

from splinx import draw as sx
from splinx.anim import frames, keys


def _dark_columns(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    px = head[3]
    row = h // 2
    return [x for x in range(w) if px[3 * (row * w + x)] < 250]


def test_echo_trails_behind_the_object(tmp_path):
    with sx.doc("echo", 300, 60, out=str(tmp_path)):
        dot = sx.rect(0, 25, 10, 10, fill="#3B5BDB", stroke=None)
        keys.key(dot, "x", 0, 0, ease="linear")
        keys.key(dot, "x", 1, 250)
        r = keys.echo(dot, copies=3, interval=0.1)
        assert r[0]["copies"] == 3
        keys.settings(duration=1)
        plain, trail = str(tmp_path / "plain"), str(tmp_path / "trail")
        frames.render_frames(trail, format="ppm", fps=2, start=0.5, end=0.5)
        keys.echo(dot, remove=True)
        frames.render_frames(plain, format="ppm", fps=2, start=0.5, end=0.5)
    a = _dark_columns(os.path.join(trail, sorted(os.listdir(trail))[0]))
    b = _dark_columns(os.path.join(plain, sorted(os.listdir(plain))[0]))
    assert min(a) < min(b) - 50, "copies behind the object"
