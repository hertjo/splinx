"""Live flows: the native Vector Field, Flowing Particles and Flow in Space effects placed and keyed from a script,
and the engine's flow queries against the numpy ones."""
import math

import numpy as np

from splinx import draw as sx
from splinx.anim import keys
from splinx.math import live as sm
from splinx.math import phase


def test_queries_agree_with_numpy():
    t, pts = sm.field_integrate("[y, -x]", (1.0, 0.0), t1=math.pi, dt=0.001)
    assert abs(t[-1] - math.pi) < 1e-12
    assert abs(pts[-1][0] + 1.0) < 1e-9 and abs(pts[-1][1]) < 1e-9
    _, pts = sm.field_integrate(preset="pendulum", start=(0.5, 2.3), t1=5, method="rk45", tol=1e-10)
    assert pts.shape[1] == 2
    r = sm.field_fixed_points(preset="pendulum", nullclines=True)
    names = [p["name"] for p in r["points"]]
    f = lambda x, y: (y, -0.25 * y - np.sin(x))
    py = phase.fixed_points(f, ((-7, 7), (-3.5, 3.5)))
    assert names == [p.name for p in py]
    for a, b in zip(r["points"], py):
        assert abs(a["at"][0] - b.x) < 1e-6 and abs(a["at"][1] - b.y) < 1e-6
        assert abs(a["trace"] - b.trace) < 1e-5 and abs(a["det"] - b.det) < 1e-5
    assert r["nullclines"]["u"] and r["nullclines"]["v"]
    s = sm.separation("lorenz", t1=20)
    assert abs(s["lyapunov"] - 0.906) < 0.08
    assert len(s["distance"]) == len(s["t"])


def test_a_live_field_and_its_particles(tmp_path):
    with sx.doc("flows", 480, 300, out=str(tmp_path)):
        P = sx.Plot(0, 0, 480, 300, (-7, 7), (-4.375, 4.375))
        V = sm.vector_field(P, preset="pendulum", trajectories=[(0.5, 2.3)], damping=0.3)
        assert len(V.points) == 5
        assert {"Stream lines 1", "Separatrices", "Trajectory 1", "Stable points"} <= set(V.parts)
        V.key("damping", 0, 0.3)
        V.key("damping", 2, 0.0)
        V.grow("Trajectory 1", at=0, duration=2)
        V.set(spacing=20)
        assert abs(keys.value_at(V.id, "effect:math.field:/damping", 1) - 0.15) < 0.1
        assert abs(keys.value_at(V.parts["Trajectory 1"], "effect:math.fieldPart:/draw", 2) - 1.0) < 1e-9
        fl = sm.flow_particles(over=V, count=500, trail=0.3)
        assert fl.params == ["damping"]
        r = sm.flow_particles((0, 0, 200, 100), preset="vortex", seeds="ball", radius=0.4, blend="add")
        assert r.effect == "math.flow"


def test_an_attractor_and_its_separation(tmp_path):
    with sx.doc("lorenz", 640, 360, out=str(tmp_path)):
        A = sm.attractor("lorenz", pair=1e-5, orbit=12)
        assert set(A.members) == {"Trajectory A", "Trajectory B"}
        A.key("rho", 0, 28.0)
        A.orbit(0, 4, 0, 90)
        C = sm.attractor("rossler", mode="cloud", count=200)
        assert set(C.members) == {"Cloud"}
        r = sm.separation_plot((20, 20, 400, 180))
        assert r["lyapunov"] > 0.5 and r["id"] > 0


def test_phase_portrait_live_routes_to_the_native_field(tmp_path):
    from splinx.math import phase as ph
    with sx.doc("live-portrait", 320, 200, out=str(tmp_path)):
        P = sx.Plot(0, 0, 320, 200, (-2.4, 2.4), (-1.5, 1.5))
        V = ph.phase_portrait(P, "[y, x - x^3 - damping*y]", starts=[(0.1, 1.2)], live=True, damping=0.2)
        assert isinstance(V, sm.LiveField)
        assert [p["name"] for p in V.points] == ["stable spiral", "saddle", "stable spiral"]
        assert "Trajectory 1" in V.parts
