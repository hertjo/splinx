"""Transitions of images: FadeIn / FadeOut fade an image's opacity, Transform moves its box (two different images
cross-fade), Write / Create fade it in; the pixels are captured as they are and sent once (by digest)."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.anim import export as ex
from splinx.anim.morphs import Morph, _image, capture

BLUE = np.zeros((4, 4, 3), np.uint8)
BLUE[..., 2] = 255
RED = np.zeros((4, 4, 3), np.uint8)
RED[..., 0] = 255


def img_a():
    sx.image(BLUE, 10, 10, 40, 40)


def img_b():
    sx.image(BLUE, 110, 50, 80, 40)


def img_red():
    sx.image(RED, 110, 50, 80, 40)


def test_capture_keeps_an_image_in_its_box():
    d = capture(lambda: (sx.rect(0, 0, 5, 5, fill="#000000", stroke=None), img_a()))
    assert len(d.items) == 2 and _image(d.items[0]) is None
    ref = _image(d.items[1])
    assert ref is not None and ref.arr is BLUE or np.array_equal(ref.arr, BLUE)
    assert d.items[1].bbox() == (10.0, 10.0, 50.0, 50.0)
    assert d.bbox() == (0.0, 0.0, 50.0, 50.0)
    assert capture(img_a).digest() == capture(img_a).digest() != capture(img_b).digest()


def test_domain_colouring_is_captured_not_refused():
    import splinx.math as sm
    P = sx.Plot(0, 0, 120, 60, (-2, 2), (-1, 1))
    d = capture(lambda: sm.domain_color(P, lambda z: z ** 2 - 1, stops=["#FF0000", "#00FF00", "#0000FF"]))
    assert len(d.items) == 1 and _image(d.items[0]).smooth
    for obj in (lambda: sm.RiemannSphere(0, 0, 120, 120, lambda z: z)(),
                sm.PowerSeriesDisc(P, lambda z: 1 / (1 - z))):
        assert any(_image(it) is not None for it in capture(obj).items)


def test_transform_moves_the_same_image_and_cross_fades_different_ones():
    m = Morph(img_a, img_b)
    (it,) = m.items(0.5)
    assert it.bbox() == (60.0, 30.0, 120.0, 70.0) and it.look["opacity"] == 100
    a, b = Morph(img_a, img_red).items(0.75)
    assert a.bbox() == b.bbox() == (85.0, 40.0, 155.0, 80.0)
    assert np.array_equal(_image(a).arr, BLUE) and np.array_equal(_image(b).arr, RED)
    assert (a.look["opacity"], b.look["opacity"]) == (50.0, 75.0)
    # the old one stays opaque under the new one until half way
    assert [x.look["opacity"] for x in Morph(img_a, img_red).items(0.25)] == [100.0, 25.0]


class _Log:
    """A session that records what it is sent (an app whose file.place takes ``opacity`` with ``takes_opacity``)."""

    kind = "log"

    def __init__(self, takes_opacity=False):
        self.sent = []
        self._queue = []
        self.prelude = None
        self.takes_opacity = takes_opacity

    def queue(self, command, **p):
        from splinx.client import Pending
        self.sent.append((command, p))
        h = Pending(self, "engine.execute", {"command": command, "params": p}, "?")
        h.done = True
        h._result = {"id": len(self.sent), "image": "k1"} if command == "file.place" else {"id": len(self.sent)}
        if command == "file.place" and self.takes_opacity and "opacity" in p:
            h._result["opacity"] = p["opacity"]
        return h

    def flush(self):
        pass


def test_a_fade_places_the_image_by_key_with_its_opacity(monkeypatch):
    log = _Log()
    monkeypatch.setattr(sx, "_S", log)
    monkeypatch.setattr(sx, "_IMAGES", {})
    f = sx.FadeIn(img_a)
    for u in (0.25, 0.5, 1.0):
        f.draw(u)
    places = [p for c, p in log.sent if c == "file.place"]
    assert len(places) == 3 and "dataBase64" in places[0], "the pixels go once"
    assert all(p.get("image") == "k1" and "dataBase64" not in p for p in places[1:]), "then by key"
    ops = [p["opacity"] for c, p in log.sent if c == "transparency.set"]
    assert ops == [25.0, 50.0], "a faded image gets its opacity in the same batch (none at full)"
    assert "opacity" in places[0] and all("opacity" not in p for p in places[1:]), "an older app: transparency.set"


def test_file_place_carries_the_opacity_when_the_app_takes_it(monkeypatch):
    log = _Log(takes_opacity=True)
    monkeypatch.setattr(sx, "_S", log)
    monkeypatch.setattr(sx, "_IMAGES", {})
    f = sx.FadeIn(img_a)
    for u in (0.25, 0.5, 0.75, 1.0):
        f.draw(u)
    places = [p for c, p in log.sent if c == "file.place"]
    assert [p.get("opacity") for p in places] == [25.0, 50.0, 75.0, None], "full opacity sends none"
    ops = [p["opacity"] for c, p in log.sent if c == "transparency.set"]
    assert ops == [25.0], "only the first faded image, until the app's answer shows file.place takes it"


def test_write_and_create_fade_an_image_in():
    for cls in (sx.Write, sx.Create):
        rec = ex._Recorder()
        saved = sx._S
        sx._S = rec
        try:
            cls(img_a).draw(0.5)
        finally:
            sx._S = saved
        imgs = [o for o in rec.ops if "img" in o]
        assert len(imgs) == 1 and 0 < imgs[0].get("op", 100) < 100, cls.__name__


def test_web_export_keeps_image_opacity(tmp_path):
    seq = sx.Sequence()
    seq.play(sx.FadeIn(img_a), duration=0.5)
    a = sx.Anim("imgfade", 200, 100, seq, fps=8, out=str(tmp_path))
    frames, rec = a._record_web(4)
    alphas = [o.get("op", 100) for f in frames for o in f if "img" in o]
    assert len(rec.images) == 1 and alphas[0] < alphas[-2] < alphas[-1] == 100
    slot = ex._slot([f[0] for f in frames[1:]], True)
    assert slot["alpha"][-1] == 100 and slot["alpha"][0] < 100, "the player interpolates the image's opacity"


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def _stills(a, ks, tmp):
    from PIL import Image
    a.export({"format": "stills", "frames": ks, "path": str(tmp / "st"), "scale": 1})
    return [np.asarray(Image.open(tmp / "st" / f"{a.name}-{k:05d}.png").convert("RGB")).astype(int) for k in ks]


def test_rendered_fade_and_move_of_an_image(engine):
    seq = sx.Sequence()
    seq.background("#FFFFFF")
    for anim in (sx.FadeIn(img_a), sx.Transform(img_a, img_b), sx.Transform(img_b, img_red)):
        seq.play(anim, duration=1.0)
        seq.wait(1.0)
    a = sx.Anim("imgmove", 200, 100, seq, fps=4, loop=True)  # frame k at (k - 1) / 4 s
    assert a.n_frames() == 24
    first, mid, full, moved, cross, red = _stills(a, [1, 3, 7, 15, 19, 23], engine)
    assert tuple(first[30, 30]) == (255, 255, 255), "not there yet"
    r, g, b = mid[30, 30]
    assert b > 240 and 60 < r < 200 and abs(r - g) < 6, f"half faded in over white: {mid[30, 30]}"
    assert tuple(full[30, 30]) == (0, 0, 255)
    assert tuple(moved[70, 150]) == (0, 0, 255) and tuple(moved[30, 30]) == (255, 255, 255), "moved to its new box"
    r, g, b = cross[70, 150]
    assert r > 60 and b > 30, f"blue and red cross-fade: {cross[70, 150]}"
    assert tuple(red[70, 150]) == (255, 0, 0)


def test_rendered_fade_of_the_domain_colouring_example(engine):
    """A pixel check on an existing example's colouring: the faded frame is the full one blended with white."""
    import splinx.math as sm
    P = sx.Plot(0, 0, 160, 90, (-2.4, 2.4), (-1.35, 1.35))
    paint = lambda: sm.domain_color(P, lambda z: (z ** 2 - 1) / (z ** 2 + 1), modulus=None)  # noqa: E731
    seq = sx.Sequence()
    seq.background("#FFFFFF")
    seq.play(sx.FadeIn(paint), duration=1.0)
    seq.wait(1.0)
    a = sx.Anim("domfade", 160, 90, seq, fps=4, loop=True)
    half, full = _stills(a, [3, 7], engine)
    k = (half - 255) / np.where(np.abs(full - 255) > 30, full - 255, np.nan)
    k = k[np.isfinite(k)]
    assert len(k) > 1000 and 0.4 < np.median(k) < 0.6, np.median(k)


def test_the_engine_fades_a_placed_image_in_one_request(engine):
    s = sx.session()
    s.ex("file.new", width=100, height=100)
    first = sx.image(BLUE, 0, 0, 10, 10, opacity=30)
    s.flush()
    assert first.result.get("opacity") == 30.0, "this engine's file.place takes opacity"
    sx.image(BLUE, 20, 0, 10, 10, opacity=60)
    s.flush()
    kids = s.call("document.inspect")["layers"][0]["children"]
    assert sorted(round(k["opacity"], 2) for k in kids) == [0.3, 0.6]
