"""Domain colouring: the phase picks the colour on the loop, the loop winds k times around a zero of order k
(backwards around a pole), every colour stays in the blue–violet window, modulus lines sit on |f| = 2^k; and the core
image path it uses: smooth images sent as they are, quick PNGs while frames are made."""
import base64
import io

import numpy as np
import pytest
from PIL import Image

from splinx import Session
from splinx import draw as sx
from splinx.anim.morphs import _to_oklab
import splinx.math as sm


class _Fake:
    def __init__(self):
        self.calls = []

    def queue(self, command, **params):
        self.calls.append((command, params))


def _decode(p):
    return np.asarray(Image.open(io.BytesIO(base64.b64decode(p["dataBase64"]))))


def test_image_smooth_sends_the_pixels_as_they_are(monkeypatch):
    fake = _Fake()
    monkeypatch.setattr(sx, "session", lambda: fake)
    arr = np.random.default_rng(1).integers(0, 255, (30, 40, 3)).astype(np.uint8)
    sx.image(arr, 0, 0, 80, 60, "a")
    sx.image(arr, 0, 0, 80, 60, "b", smooth=True)
    crisp, smooth = (_decode(p) for _, p in fake.calls)
    assert smooth.shape == arr.shape and (smooth == arr).all()
    k = crisp.shape[0] // 30
    assert k > 1 and crisp.shape[:2] == (30 * k, 40 * k) and (crisp[::k, ::k] == arr).all(), "nearest, upsampled"
    assert all(p["stretch"] and p["rect"] == [0, 0, 80, 60] for _, p in fake.calls)


def test_fast_png_is_lossless():
    arr = np.random.default_rng(2).integers(0, 255, (50, 70, 4)).astype(np.uint8)
    try:
        slow = sx._png(arr, True)
        sx._FAST_PNG = True
        fast = sx._png(arr, True)
    finally:
        sx._FAST_PNG = False
    a, b = (np.asarray(Image.open(io.BytesIO(x))) for x in (slow, fast))
    assert (a == arr).all() and (b == arr).all()


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_fast_png_while_frames_are_made_and_only_then(engine):
    seen = []

    def scene(t):
        seen.append(sx._FAST_PNG)
        sx.rect(10, 10, 20, 20, fill="#1EAAF3", stroke=None)
    a = sx.Anim("fast", 60, 40, scene, duration=1, fps=2)
    a.profile(count=1)
    a._render(1, 1.0, str(engine), 1, [1])
    assert seen == [True, True] and sx._FAST_PNG is False, "on while frames are made, off after"


def _P(r=2.0):
    return sx.Plot(0, 0, 200, 200, (-r, r), (-r, r))


def _lut_index(rgb):
    lut = sm.theme.phase_lut(256).astype(int)
    d = ((rgb.reshape(-1, 1, 3).astype(int) - lut[None]) ** 2).sum(-1)
    return d.argmin(1).reshape(rgb.shape[:-1])


def test_phase_picks_the_colour():
    P = _P()
    rgb = sm.domain_rgb(P, lambda z: z, res=1, modulus=None, brightness=1.0)
    for ang in np.radians([-170, -90, -30, 0, 45, 120, 179]):
        x, y = 1.2 * np.cos(ang), 1.2 * np.sin(ang)
        px = rgb[int(P.Y(y)), int(P.X(x))]
        want = np.array([int(sm.phase_colors(ang)[i:i + 2], 16) for i in (1, 3, 5)])
        assert np.abs(px.astype(int) - want).max() <= 12, (np.degrees(ang), px, want)


@pytest.mark.parametrize("f, k", [(lambda z: z**3, 3), (lambda z: (z - 0.3) ** 2 * (z + 1.5), 2),
                                  (lambda z: 1 / z**2, -2), (lambda z: z / (z - 1.6j), 1)])
def test_the_loop_winds_k_times_around_a_zero_and_backwards_around_a_pole(f, k):
    P = _P()
    rgb = sm.domain_rgb(P, f, res=1, modulus=None, brightness=1.0)
    th = np.linspace(0, 2 * np.pi, 721)
    c = 0.3 if k == 2 else 0.0
    xs, ys = c + 0.6 * np.cos(th), 0.6 * np.sin(th)
    idx = _lut_index(rgb[P.Y(ys).astype(int), P.X(xs).astype(int)][None])[0]
    step = (np.diff(idx) + 128) % 256 - 128
    assert step.sum() == 256 * k


def _hue(cols):
    lab = np.array([_to_oklab(c / 255) for c in np.unique(cols, axis=0).astype(float)])
    return np.degrees(np.arctan2(lab[:, 2], lab[:, 1])) % 360, np.hypot(lab[:, 1], lab[:, 2])


def test_every_pixel_stays_in_the_blue_violet_window():
    P = _P(2.4)
    for modulus in ("lines", "shade", None):
        rgb = sm.domain_rgb(P, lambda z: (z**2 - 1) / (z**2 + 1) * np.exp(z), res=1, modulus=modulus, phase_lines=8)
        h, chroma = _hue(rgb.reshape(-1, 3)[::7])
        assert np.all((chroma < 0.03) | ((h >= 200) & (h <= 320))), modulus


def test_modulus_lines_sit_on_powers_of_two():
    P = _P()
    rgb = sm.domain_rgb(P, lambda z: z, res=1, brightness=1.0).astype(float)
    plain = sm.domain_rgb(P, lambda z: z, res=1, modulus=None, brightness=1.0).astype(float)
    dark = (plain - rgb).sum(-1)

    def at(r):
        th = np.linspace(0, 2 * np.pi, 200)
        return dark[P.Y(r * np.sin(th)).astype(int), P.X(r * np.cos(th)).astype(int)].mean()
    assert at(1.0) > 4 * at(0.75) and at(0.5) > 4 * at(0.7) and at(1.0) > 20


def test_resolution_follows_the_render():
    from splinx.anim import export
    P = _P()
    assert sm.domain_rgb(P, np.sin).shape == (200, 200, 3)
    try:
        export._MP4_JOB = (None, 1, 2.0, "")
        assert sm.domain_rgb(P, np.sin).shape == (400, 400, 3)
    finally:
        export._MP4_JOB = None
