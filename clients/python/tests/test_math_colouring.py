"""One set of colouring options (stops, modulus, base, line_width, strength, phase_lines, brightness, or a shared
colouring= spec) for domain_color / domain_rgb, RiemannSphere, SphereMap and PowerSeriesDisc."""
import numpy as np
import pytest

import splinx.math as sm
from splinx import draw as sx
from splinx.anim.morphs import _image, capture

STOPS = ("#B1040E", "#E2A93B", "#1F8F6A", "#3F63B5")
P = sx.Plot(0, 0, 120, 60, (-2, 2), (-1, 1))


def test_spec_is_checked():
    assert sm.colouring(stops=list(STOPS), strength=0.3) == {"stops": STOPS, "strength": 0.3}
    assert sm.colouring(modulus=False) == {"modulus": None}
    with pytest.raises(TypeError, match="unknown colouring option 'hue'"):
        sm.colouring(hue=3)
    with pytest.raises(ValueError, match="stops"):
        sm.colouring(stops="#ff0000")
    with pytest.raises(ValueError, match="modulus"):
        sm.colouring(modulus="dots")
    assert sx.colouring is sm.colouring


def test_domain_rgb_takes_the_spec_and_keywords_override_it():
    f = lambda z: z  # noqa: E731
    direct = sm.domain_rgb(P, f, stops=STOPS, modulus=None, brightness=1.0)
    spec = sm.colouring(stops=STOPS, modulus=None, brightness=1.0)
    assert np.array_equal(sm.domain_rgb(P, f, colouring=spec), direct)
    assert not np.array_equal(sm.domain_rgb(P, f, colouring=spec, brightness=0.5), direct), "a keyword wins"
    # arg 0 (the positive reals) is the first stop
    row = direct[30]
    assert np.abs(row[-3].astype(int) - [0xB1, 0x04, 0x0E]).max() < 30


def _sphere_pixels(obj):
    (it,) = [i for i in capture(obj).items if _image(i) is not None]
    a = _image(it).arr
    return a[..., :3][a[..., 3] > 250].astype(int)


@pytest.mark.parametrize("cls", [sm.RiemannSphere, sm.SphereMap])
def test_spheres_take_stops_and_brightness(cls):
    f = lambda z: z  # noqa: E731
    plain = _sphere_pixels(cls(0, 0, 120, 120, f, az=-90, el=90))
    own = _sphere_pixels(cls(0, 0, 120, 120, f, az=-90, el=90, stops=STOPS, brightness=1.0))
    shared = _sphere_pixels(cls(0, 0, 120, 120, f, az=-90, el=90, colouring=sm.colouring(stops=STOPS,
                                                                                            brightness=1.0)))
    assert np.array_equal(own, shared)
    assert np.abs(own.mean(0) - plain.mean(0)).max() > 10, "the stops change the colours"
    red = (own[:, 0] > 120) & (own[:, 1] < 80)
    assert red.mean() > 0.05, "the first stop (deep red) shows"
    lit = _sphere_pixels(cls(0, 0, 120, 120, lambda z: z, az=-90, el=90, modulus="lines", strength=1.0))
    assert lit.sum() < plain.sum(), "modulus lines painted on the surface darken it"
    assert cls(0, 0, 50, 50, f, stops=STOPS).colors().shape[-1] == 3, "the lifting mesh uses them too"


def test_power_series_disc_takes_the_options():
    f = lambda z: 1 / (1 - z)  # noqa: E731
    d = sm.PowerSeriesDisc(P, f)
    assert d.colouring["brightness"] == 0.62 and d.colouring["strength"] == 0.4, "its own dimmed defaults"
    e = sm.PowerSeriesDisc(P, f, stops=STOPS, brightness=1.0, modulus=False)
    assert e.colouring["stops"] == STOPS and e.colouring["modulus"] is None

    def pixels(obj):
        (it,) = [i for i in capture(obj).items if _image(i) is not None]
        return _image(it).arr.astype(int)
    assert np.abs(pixels(d) - pixels(e)).mean() > 10
    with pytest.raises(TypeError):
        sm.PowerSeriesDisc(P, f, colouring={"tint": 1})
