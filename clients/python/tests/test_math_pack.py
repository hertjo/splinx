"""The math pack: registered like the others, lazy, numpy only, never mistaken for the standard library's math;
its theme; the adaptive sampler and the vectorised clip."""
import ast
import os
import pathlib
import subprocess
import sys

import numpy as np
import pytest

import splinx
from splinx import draw as sx
from splinx.anim.morphs import _rgb, _to_oklab

PKG = pathlib.Path(splinx.__file__).parent / "math"


def test_reached_as_sx_math_and_import_splinx_math():
    import splinx.math as sm
    assert sx.math is sm and splinx.math is sm and sm.__name__ == "splinx.math"
    assert sx.fplot is sm.fplot and sx.math_theme is sm.math_theme


def test_math_inside_the_pack_is_the_standard_library():
    import math
    assert math.__name__ == "math" and math.floor(2.5) == 2
    for f in PKG.glob("*.py"):
        tree = ast.parse(f.read_text())
        for node in ast.walk(tree):
            if isinstance(node, ast.ImportFrom) and node.level and any(a.name == "math" for a in node.names):
                pytest.fail(f"{f.name}: a relative import of math")


def test_a_script_beside_the_pack_still_gets_the_standard_math():
    # a script run from inside the splinx folder has the pack's folder first on the path
    code = "import math, sys; assert math.floor(2.5) == 2 and math.pi > 3; print(type(math).__name__)"
    r = subprocess.run([sys.executable, "-c", code], cwd=PKG.parent, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr


def test_numpy_only_no_scipy():
    code = ("import sys; import splinx.math as sm; import splinx.math.calculus; "
            "print('scipy' in sys.modules)")
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True,
                         env={**os.environ, "PYTHONPATH": str(PKG.parent.parent)}).stdout.strip()
    assert out == "False"
    for f in PKG.glob("*.py"):
        assert "scipy" not in f.read_text().split('"""', 2)[-1], f.name


def test_theme_roles_override_and_reset():
    import splinx.math as sm
    t = sm.math_theme()
    assert (t.bg, t.ink, t.sky, t.violet) == ("#08072A", "#ECE9FF", "#1EAAF3", "#6B67EE")
    assert t.pos == t.sky and t.neg == t.violet
    try:
        assert sm.math_theme(sky="#123456").sky == "#123456"
        assert sm.math_theme().sky == "#123456"
        with pytest.raises(ValueError):
            sm.math_theme(orange="#FF8800")
    finally:
        sm.math_theme(sm.Theme())
    assert sm.math_theme().sky == "#1EAAF3"


def _hue(c):
    lab = _to_oklab(_rgb(c))
    return np.degrees(np.arctan2(lab[2], lab[1])) % 360, np.hypot(lab[1], lab[2])


def test_no_orange_or_red_in_the_theme_or_the_phase_loop():
    import splinx.math as sm
    t = sm.math_theme()
    loop = sm.phase_colors(np.linspace(-np.pi, np.pi, 64, endpoint=False))
    for c in list(vars(t).values()) + loop:
        h, chroma = _hue(c)
        # orange / red / yellow live at OKLab hues ~0–110°: only greys may sit there
        assert chroma < 0.03 or 200 <= h <= 320, (c, h, chroma)


def test_phase_loop_is_closed_and_injective():
    import splinx.math as sm
    lut = sm.theme.phase_lut(256)
    lab = np.array([_to_oklab(c / 255) for c in lut.astype(float)])
    steps = np.linalg.norm(np.diff(np.vstack([lab, lab[:1]]), axis=0), axis=1)
    assert steps.max() < 4 * np.median(steps), "no jumps, the end meets the start"
    far = np.linalg.norm(lab[:, None] - lab[None], axis=2)
    i, j = np.triu_indices(256, 32)
    ring = np.minimum(np.abs(i - j), 256 - np.abs(i - j)) >= 32
    assert far[i[ring], j[ring]].min() > 0.025, "colours far apart in phase stay apart"
    assert sm.phase_colors(-np.pi) == sm.phase_colors(np.pi)


# ---------------------------------------------------------------- sampling
def _plot():
    return sx.Plot(0, 0, 400, 240, (-5, 5), (-4, 4))


def test_tan_is_cut_at_every_pole():
    import splinx.math as sm
    pieces = sm.sample_function(np.tan, -5, 5, _plot())
    poles = [-3 * np.pi / 2, -np.pi / 2, np.pi / 2, 3 * np.pi / 2]
    assert len(pieces) == len(poles) + 1
    for (xa, _), (xb, _) in zip(pieces[:-1], pieces[1:]):
        p = next(p for p in poles if xa[-1] < p < xb[0])
        assert p - xa[-1] < 1e-3 and xb[0] - p < 1e-3, "cut right at the pole"
    for xs, ys in pieces:
        assert np.all(np.diff(ys) > 0), "each branch rises"


def test_one_over_x_and_a_step():
    import splinx.math as sm
    assert len(sm.sample_function(lambda x: 1 / x, -5, 5, _plot())) == 2
    assert len(sm.sample_function(lambda x: np.where(x < 1, -2.0, 2.0), -5, 5, _plot())) == 2
    assert len(sm.sample_function(np.sin, -5, 5, _plot())) == 1


def test_sin_one_over_x_keeps_its_oscillation():
    import splinx.math as sm
    pieces = sm.sample_function(lambda x: np.sin(1 / x), 0.01, 1, sx.Plot(0, 0, 400, 240, (0, 1), (-1.5, 1.5)))
    n = sum(len(x) for x, _ in pieces)
    assert len(pieces) <= 3 and n > 500, "an oscillation is sampled densely, not cut into pieces"


def test_samples_stay_close_to_the_curve():
    import splinx.math as sm
    P = _plot()
    (xs, ys), = sm.sample_function(np.sin, -5, 5, P, tol=0.25)
    mid = 0.5 * (xs[:-1] + xs[1:])
    err = np.abs(np.sin(mid) - 0.5 * (ys[:-1] + ys[1:])) * P.h / (P.yb - P.ya)
    assert err.max() < 0.3


def test_clip_polyline_exact_crossings():
    import splinx.math as sm
    pts = np.array([[-10, 5], [5, 5], [5, 15], [5, 5], [20, 5]], float)
    runs = sm.clip_polyline(pts, (0, 0, 10, 10))
    assert len(runs) == 2
    assert np.allclose(runs[0][0], (0, 5)) and np.allclose(runs[0][-1], (5, 10))
    assert np.allclose(runs[1][0], (5, 10)) and np.allclose(runs[1][-1], (10, 5))
    assert sm.clip_polyline([[20, 20], [30, 30]], (0, 0, 10, 10)) == []


def test_fplot_draws_one_path_inside_the_window():
    import splinx.math as sm
    P = _plot()
    d = sx.capture(lambda: sm.fplot(P, np.tan))
    assert len(d.items) == 1
    x0, y0, x1, y1 = d.bbox()
    assert x0 >= -0.01 and y0 >= -0.01 and x1 <= 400.01 and y1 <= 240.01
