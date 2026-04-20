"""Measured layout: labels placed from their real boxes never collide."""
import pytest

from jonzier import Session
from jonzier import check as _check
from jonzier import draw as jz


@pytest.fixture(autouse=True)
def engine(tmp_path):
    jz.use(Session())
    jz.OUT = str(tmp_path)
    yield
    jz.session().close()
    jz._S = None


def in_doc(draw, W=400, H=120):
    out = {}

    def run():
        out["ret"] = draw()
        out["msgs"] = jz.check(lines=False)
        out["items"] = _check.items()

    jz.single("l", W, H, run)
    return out


def test_a_row_legend_with_long_labels_never_overlaps():
    items = [("I$^2$SB", "#215CAF", "box"), ("conditional diffusion (Palette, ADM)", "#D2C2A1", "box"),
             ("inverse models, need the corruption operator", "#B9B9B9", "box"), ("standard SB", "#c9c6ff", "box")]
    r = in_doc(lambda: jz.legend(items, 10, 60, 6, row=True))
    assert r["msgs"] == [], r["msgs"]
    w, h = r["ret"]
    texts = [it for it in r["items"] if it.kind == "text"]
    assert texts[-1].box[2] == pytest.approx(10 + w, abs=0.5), "returned width ends at the last label"


def test_valign_and_texbox_agree_with_what_is_drawn():
    def draw():
        b = jz.texbox(r"$\int_0^1 f$", 9)
        jz.tex(r"$\int_0^1 f$", 50, 30, 9, valign="top")
        jz.tex(r"$\int_0^1 f$", 150, 30, 9, valign="middle")
        jz.tex(r"$\int_0^1 f$", 250, 30, 9, valign="bottom")
        return b
    r = in_doc(draw)
    b = r["ret"]
    tops = [it.box[1] for it in r["items"] if it.kind == "text"]
    assert tops == pytest.approx([30, 30 - b["h"] / 2, 30 - b["h"]], abs=1e-6)
    assert b["ascent"] + b["descent"] == pytest.approx(b["h"])


def test_maxw_shrinks_a_label_to_fit():
    long = r"a rather long label that will not fit"

    def draw():
        return jz.tex(long, 10, 30, 9, maxw=100)
    r = in_doc(draw)
    assert r["ret"] == pytest.approx(100, abs=1e-6)
    full = jz.texw(long, 9)
    floor = in_doc(lambda: jz.tex(long, 10, 30, 9, maxw=10))["ret"]
    assert floor == pytest.approx(0.6 * full, rel=1e-6), "never below min_size (60 % by default)"


def test_tex_row_places_labels_apart():
    labels = [r"$\alpha$", r"$\beta_t$", r"$\nabla\log p$", r"first-order"]
    r = in_doc(lambda: jz.tex_row(labels, 10, 40, 9, gap=6))
    assert r["msgs"] == []
    boxes = [it.box for it in r["items"] if it.kind == "text"]
    gaps = [b[0] - a[2] for a, b in zip(boxes, boxes[1:])]
    assert gaps == pytest.approx([6, 6, 6], abs=1e-6)
    assert r["ret"] == pytest.approx(boxes[-1][2])
