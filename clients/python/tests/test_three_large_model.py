"""A model too large to send in one control request (base64 over the 4 MiB line limit) is placed from a file."""
import os

import numpy as np

from splinx import Session
from splinx import draw as sx
from splinx.three import live


def sphere_obj(nu, nv):
    u = np.linspace(0, 2 * np.pi, nu, endpoint=False)
    v = np.linspace(0, np.pi, nv)
    U, V = np.meshgrid(u, v, indexing="ij")
    P = np.stack([np.sin(V) * np.cos(U), np.cos(V), np.sin(V) * np.sin(U)], -1).reshape(-1, 3)
    lines = [f"v {x:.5f} {y:.5f} {z:.5f}" for x, y, z in P]
    for i in range(nu):
        for j in range(nv - 1):
            a, b = i * nv + j + 1, ((i + 1) % nu) * nv + j + 1
            lines += [f"f {a} {b} {a + 1}", f"f {b} {b + 1} {a + 1}"]
    return ("\n".join(lines) + "\n").encode()


def test_a_model_over_the_line_limit_is_placed_from_a_file():
    data = sphere_obj(400, 200)                       # ~160k triangles, ~5.4 MB of OBJ (7 MB as base64)
    assert len(data) * 4 / 3 > 4 * 1024 * 1024
    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": 300, "height": 300}})
        sx.use(s)
        m = sx.model(data, 50, 50, 200, 200, name="ball.obj", render="raytraced")
        s.flush()
        assert m.id is not None
        info = s.call("engine.execute", {"command": "document.info", "params": {}})
        assert info, "the engine is still there after placing it"
    path = live._model_file(data, "ball.obj")
    assert os.path.exists(path) and os.path.basename(path) == "ball.obj"
    # the same model again: the same file, not another copy
    assert live._model_file(data, "ball.obj") == path
