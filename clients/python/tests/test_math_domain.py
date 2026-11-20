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
from splinx.anim import labels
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
        if not labels._MEASURE[0]:  # the callout planner's dry run draws nothing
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


# ---------------------------------------------------------------- vector
def _tri_area(V, F):
    a, b = V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]
    return 0.5 * (a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0])


@pytest.mark.parametrize("f", [lambda z: z**3 - 1, lambda z: (z - 0.5) / (z**2 + 0.3j), np.exp])
def test_sector_areas_add_up_to_the_window(f):
    P = _P(1.5)
    secs = sm.phase_sectors(P, f, 12)
    areas = [_tri_area(V, F).sum() for V, F in secs]
    assert sum(areas) == pytest.approx(9.0, rel=1e-9)
    assert all(a >= -1e-12 for a in areas) and all((_tri_area(V, F) >= -1e-12).all() for V, F in secs)


def _sector_of(secs, pts):
    """Which sector holds each point (barycentric test over its triangles)."""
    out = np.full(len(pts), -1)
    for k, (V, F) in enumerate(secs):
        if not len(F):
            continue
        a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
        d = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])
        real = np.abs(d) > 1e-14  # (clipping through a vertex leaves slivers of no area)
        a, b, c, d = a[real], b[real], c[real], d[real]
        for i, p in enumerate(pts):
            w1 = ((b[:, 0] - p[0]) * (c[:, 1] - p[1]) - (c[:, 0] - p[0]) * (b[:, 1] - p[1])) / d
            w2 = ((c[:, 0] - p[0]) * (a[:, 1] - p[1]) - (a[:, 0] - p[0]) * (c[:, 1] - p[1])) / d
            if ((w1 >= -1e-9) & (w2 >= -1e-9) & (1 - w1 - w2 >= -1e-9)).any():
                out[i] = k
    return out


@pytest.mark.parametrize("f, k", [(lambda z: z**3, 3), (lambda z: z**-2, -2), (lambda z: z * (z - 1.2), 1)])
def test_sector_order_cycles_k_times_around_a_zero(f, k):
    P = _P(1.5)
    n = 8
    secs = sm.phase_sectors(P, f, n)
    th = np.linspace(0, 2 * np.pi, 241)[:-1] + 0.013
    idx = _sector_of(secs, np.c_[0.4 * np.cos(th), 0.4 * np.sin(th)])
    assert (idx >= 0).all()
    step = (np.diff(np.r_[idx, idx[0]]) + n // 2) % n - n // 2
    assert set(np.abs(step)) <= {0, 1}, "neighbouring sectors in turn"
    assert step.sum() == n * k


def test_vector_painting_is_seam_free_and_true_to_the_phase(engine):
    P = sx.Plot(0, 0, 160, 120, (-1.6, 1.6), (-1.2, 1.2))
    f = lambda z: (z - 0.5) * (z + 0.4 + 0.3j) ** 2
    s = sx.session()
    r = s.ex("file.new", name="v", width=160, height=120, units="Points", backgroundContents="transparent")
    sx.rect(0, 0, 160, 120, fill="#FF00FF", stroke=None)  # anything showing through would be magenta
    got = sm.domain_color(P, f, mode="vector", n=12, modulus=None, cache=False)
    s.flush()
    path = str(engine / "v.png")
    s.call("ui.render", {"path": path, "scale": 2, "transparent": True})
    s.ex("file.close", index=r["index"])
    img = np.asarray(Image.open(path).convert("RGB")).astype(int)[2:-2, 2:-2]
    magenta = (img[..., 0] > 200) & (img[..., 1] < 60) & (img[..., 2] > 200)
    assert magenta.sum() == 0, "no hairline between neighbouring sectors"
    ys, xs = np.mgrid[2:238, 2:318]
    z = (P.xa + (xs + 0.5) / 2 / 160 * 3.2) + 1j * (P.yb - (ys + 0.5) / 2 / 120 * 2.4)
    k = (np.floor((np.angle(f(z)) + np.pi) / (2 * np.pi / 12)).astype(int)) % 12
    cols = np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for _, c in got["sectors"]])
    inner = np.ones(k.shape, bool)  # pixels whose neighbours all lie in their sector (not on an edge)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            inner &= np.roll(np.roll(k, dy, 0), dx, 1) == k
    match = (np.abs(img - cols[k]).max(-1) <= 6)[inner].mean()
    assert match > 0.995, match


def test_phase_net_lines_lie_on_their_levels():
    P = _P(1.5)
    f = lambda z: (z**2 - 0.5) * np.exp(z / 2)
    from splinx.math.domain import _Mesh, _attrs, _modulus_segments, _segments_at
    M = _Mesh(P, f, n=8)
    A = _attrs(M, 2.0)
    V = M.pt(A[:, :2])
    k = 200 / 3  # pt per data unit

    def data(p):
        return P.xa + p[..., 0] / k + 1j * (P.yb - p[..., 1] / k)

    def grad(z):  # |∇ ln|f|| = |∇ arg f| = |f′/f| per pt
        return np.abs(sm.cderiv(f, z) / f(z)) / k
    S = _modulus_segments(M, A, None, 2.5)
    z = data(S)
    L = np.log2(np.abs(f(z)))
    off = np.abs(L - np.round(L)) * np.log(2) / grad(z)
    assert len(S) and off.max() < 0.3, "within 0.3 pt of |f| = 2^k"
    t = 2 * np.pi / 8
    s = A[:, 3] * np.cos(t) - A[:, 2] * np.sin(t)
    c = A[:, 2] * np.cos(t) + A[:, 3] * np.sin(t)
    S = _segments_at(V, M.F, s, 0.0, c)
    z = data(S)
    off = np.abs(np.angle(f(z) * np.exp(-1j * t))) / grad(z)
    assert len(S) and off.max() < 0.3, "within 0.3 pt of the ray arg f = θ"


def test_vector_paths_are_cached_and_drawn_in_few_paths(monkeypatch):
    fake = _Fake()
    monkeypatch.setattr(sx, "session", lambda: fake)
    P = _P(1.5)
    f = lambda z: z**2 - 1
    a = sm.domain_color(P, f, mode="vector", n=12)
    b = sm.domain_color(P, f, mode="vector", n=12)
    assert a is b, "the same still: computed once"
    assert len(fake.calls) == 2 * 13 and all(c == "path.create" for c, _ in fake.calls)
    sm.phase_net(P, f, n=12)
    assert len(fake.calls) == 2 * 13 + 13
