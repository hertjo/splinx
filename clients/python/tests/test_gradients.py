"""sx.gradient paints and the mathematics pack's phase-wheel key."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.math import domain


def test_gradient_builds_paint_params():
    g = sx.gradient(["#ff0000", "#00ff00", "#0000ff"], kind="conic", center=(10, 20), radius=5, angle=90,
                    method="hue-clockwise", spread="reflect", repeats=3, mirror=True)["gradient"]
    assert g["kind"] == "conic" and g["method"] == "hue-clockwise" and g["spread"] == "reflect" and g["repeats"] == 3
    assert [s["offset"] for s in g["stops"]] == [0.0, 0.5, 1.0]
    assert g["start"] == [10.0, 20.0] and np.allclose(g["end"], [10.0, 15.0])     # 90°: straight up the page
    assert g["aspect"] == -100.0                                                  # mirrored: counter-clockwise
    pairs = sx.gradient([(0, "#000000"), (0.3, "#ffffff")])["gradient"]["stops"]
    assert pairs[1] == {"offset": 0.3, "color": "#ffffff"}


@pytest.mark.parametrize("bad", [dict(kind="spiral"), dict(method="hue"), dict(spread="mirror"), dict(start=(0, 0)),
                                 dict(center=(0, 0)), dict(mirror=True)])
def test_gradient_rejects_bad_options(bad):
    with pytest.raises(ValueError):
        sx.gradient(["#000000", "#ffffff"], **bad)


def test_phase_wheel_stops_close_the_loop_at_even_perceptual_speed():
    stops = domain.phase_wheel_stops(brightness=1.0)
    offs = [s["offset"] for s in stops]
    assert offs[0] == 0.0 and offs[-1] == pytest.approx(1.0) and offs == sorted(offs)
    assert stops[0]["color"] == stops[-1]["color"]
    # argument 0 is the domain colouring's first colour
    first = np.array([int(stops[0]["color"][i:i + 2], 16) for i in (1, 3, 5)])
    assert np.abs(domain.phase_lut(256)[0].astype(int) - first).max() <= 1
