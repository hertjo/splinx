"""Live linear maps: the native Linear Map effect placed and keyed from a script."""
import numpy as np

from splinx import draw as sx
from splinx.anim import keys
from splinx.math import linalg
from splinx.math import live as sm


def test_eigen_and_matrix_path():
    e = sm.eigen([[2, 1], [1, 2]])
    assert e["kind"] == "distinct"
    assert [v[0] for v in e["values"]] == [3.0, 1.0]
    assert sm.eigen([[0, -1], [1, 0]])["kind"] == "complex"
    r = sm.matrix_path([[0, -1], [1, 0]], t=0.5)
    assert r["path"] == "exp"
    # the engine's path is the Python one
    assert np.allclose(r["matrices"][0], linalg.MatrixPath([[0, -1], [1, 0]])(0.5))
    r = sm.matrix_path([[1, 2], [3, 4]], t=[0.3, 0.7])
    assert r["path"] == "polar" and "singular" in r["note"]
    assert np.allclose(r["matrices"][1], linalg.MatrixPath([[1, 2], [3, 4]])(0.7))


def test_live_plane_records_a_sequence(tmp_path):
    with sx.doc("linear", 320, 200, out=str(tmp_path)):
        P = sx.Plot(10, 10, 300, 180, (-5, 5), (-3, 3))
        L = sm.linear_plane(P, eigen=True, probe=(1, 1))
        assert "Grid" in L.parts and "î" in L.parts
        L.to([[1, 1], [0, 1]], duration=1.5)
        L.apply([[0, -1], [1, 0]])
        L.inverse()
        assert len(L.matrices) == 4
        assert np.allclose(L.matrices[2], [[0, -1], [1, 1]])
        assert np.allclose(L.matrices[3], [[1, 1], [0, 1]])
        prop = "effect:math.linearMap:/step"
        assert keys.value_at(L.id, prop, 0) == 0.0
        assert keys.value_at(L.id, prop, 1.5) == 1.0
        assert keys.value_at(L.id, prop, 2.5) == 2.0
        assert abs(keys.value_at(L.id, prop, 2.0) - 1.5) < 0.01
        # art through a matrix
        c = sx.circle(160, 100, 30, fill="#1EAAF3")
        a = sm.linear_map(c, [[2, 0], [0, 1]], P, t=0)
        a.key("t", 0, 0.0)
        a.key("t", 1, 1.0)
        assert a.effect == "math.linearMap"
        # the numpy class hands over to the native plane
        Lp = linalg.LinearMap(P, [[1, 0], [0, 1]], live=True)
        assert Lp.live is not None
        assert isinstance(Lp.to([[2, 0], [0, 1]]), sm.LivePlane)
