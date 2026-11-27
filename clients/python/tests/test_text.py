"""Plain text in ordinary fonts (sx.text): metrics from the font, weights resolved to the family's styles, glyph
outlines placed at the baseline, one shape per glyph in transitions (Write traces, Transform pairs the glyphs)."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.morph import capture
from splinx.transitions import Sequence, Transform, Write


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def bbox(items):
    b = np.array([it.bbox() for it in items])
    return b[:, 0].min(), b[:, 1].min(), b[:, 2].max(), b[:, 3].max()


def test_metrics_scale_with_size_and_come_from_the_font():
    a, b = sx.textbox("Gradient flow", 10), sx.textbox("Gradient flow", 20)
    assert b["w"] == pytest.approx(2 * a["w"]) and b["ascent"] == pytest.approx(2 * a["ascent"])
    assert 0.8 < a["ascent"] / 10 < 1.1 and 0.15 < a["descent"] / 10 < 0.35, "Inter's line metrics"
    c = sx.textbox("x", 10)
    assert c["ascent"] == pytest.approx(a["ascent"]) and c["w"] < a["w"] / 5, "same line metrics, own advance"
    assert sx.textw("Gradient flow", 10) == pytest.approx(a["w"])
    assert sx.textbox("Gradient flow", 10, tracking=200)["w"] > a["w"] + 15, "tracking widens it"
    two = sx.textbox("one\ntwo", 10)
    assert two["h"] > 1.8 * a["h"] * 0.9 and two["ascent"] == pytest.approx(a["ascent"])


def test_weights_pick_the_family_s_nearest_style():
    from splinx.plaintext import _style
    assert _style("Inter", "semibold", False, None) == "SemiBold"
    assert _style("Inter", 900, False, None) == "SemiBold", "Inter is bundled up to SemiBold"
    assert _style("Inter", 300, False, None) == "Regular"
    assert _style("Inter", 400, False, "Medium") == "Medium"
    assert sx.textw("Wide", 20, weight="semibold") > sx.textw("Wide", 20)
    with pytest.raises(ValueError):
        sx.textbox("x", 10, weight="chunky")
    assert "Inter" in sx.fonts() and "SemiBold" in sx.fonts("Inter")


def test_outlines_sit_on_the_baseline_and_anchor(engine):
    d = capture(lambda: sx.text("H", 50, 80, 20))
    (it,) = d.items
    x0, y0, x1, y1 = it.bbox()
    assert y1 == pytest.approx(80, abs=0.05), "the baseline is at y"
    assert 13 < 80 - y0 < 16, "Inter's cap height is ~0.73 em"
    assert 50 < x0 < 53
    w = sx.textw("Hello", 20)
    for anchor, left in (("left", 100), ("center", 100 - w / 2), ("right", 100 - w)):
        d = capture(lambda: sx.text("Hello", 100, 50, 20, anchor=anchor))
        assert bbox(d.items)[0] == pytest.approx(left + 1.5, abs=1.5)
    top = capture(lambda: sx.text("H", 0, 0, 20, valign="top")).items[0].bbox()
    assert top[1] > 0 and top[1] < 6, "the ascender line at y, the cap a little below"
    assert capture(lambda: sx.text(" ", 0, 0, 20)).items == []


def test_a_transition_gets_one_shape_per_glyph_with_ids_that_follow_the_glyph(engine):
    def glyphs(s, x=0):
        return capture(lambda: sx.text(s, x, 40, 20)).items

    ab, ba = glyphs("ab"), glyphs("ba", 100)
    assert len(ab) == 2 and [it.meta["index"] for it in ab] == [0, 1]
    assert ab[0].meta["glyph"] == ba[1].meta["glyph"] and ab[1].meta["glyph"] == ba[0].meta["glyph"]
    assert ab[0].meta["glyph"] != ab[1].meta["glyph"]
    other = capture(lambda: sx.text("a", 0, 40, 20, font="Source Serif 4")).items
    assert other[0].meta["glyph"] != ab[0].meta["glyph"], "another font, another glyph"
    assert all(it.look["fill"] == sx.INK for it in ab)


def test_transform_pairs_the_same_glyphs_and_write_traces_them(engine):
    a = lambda: sx.text("listen", 20, 40, 24)  # noqa: E731
    b = lambda: sx.text("silent", 20, 90, 24)  # noqa: E731
    q = Sequence().add(a).play(Transform(a, b), duration=1, ease="linear")
    mid = capture(lambda: q.at(0.5)).items
    assert sum(len(it.subs) for it in mid) == 8 and all(it.look.get("opacity", 100) == 100 for it in mid), \
        "the six letters (8 outlines) fly to their places: an anagram, nothing fades"
    end = capture(lambda: q.at(1)).items
    assert np.allclose(bbox(end), bbox(capture(b).items), atol=0.05)
    w = Sequence().play(Write(a, lag=0), duration=1, ease="linear")
    early = capture(lambda: w.at(0.3)).items
    assert early and all(it.look["fill"] is None and it.look["stroke"] for it in early), "outlines traced first"


def test_maxw_shrinks_and_the_layout_check_sees_it(engine):
    def draw():
        w = sx.text("A long title in a narrow box", 10, 30, 20, maxw=200)
        assert w == pytest.approx(200, abs=0.5)
        sx.text("left", 10, 60, 12)
        sx.text("overlap", 12, 61, 12)
        msgs = sx.check()
        assert any("overlap" in m and "left" in m for m in msgs), msgs

    sx.single("checked", 200, 100, draw)


def test_parts_of_plain_text_are_coloured_tagged_and_paired_by_key_map(engine):
    from splinx.morph import Morph
    from splinx.annotate import part
    f = lambda: sx.text("speed = distance / time", 0, 40, 20, colors={"distance": "#1EAAF3", "time": "#6B67EE"})  # noqa: E731
    d = capture(f).items
    assert [it.meta["tag"] for it in d].count("distance") == 8 and [it.meta["tag"] for it in d].count("time") == 4
    assert {it.look["fill"] for it in d if it.meta["tag"] == "time"} == {"#6B67EE"}
    assert len(part(f, "distance").items) == 8, "a coloured part is a part, as in LaTeX"
    a = lambda: sx.text("area = w * h", 20, 40, 24)  # noqa: E731
    b = lambda: sx.text("A = w * h", 20, 90, 24)  # noqa: E731
    plain = Morph(a, b, unmatched="fade")
    keyed = Morph(a, b, unmatched="fade", match={"area": "A"})
    assert len(plain.gone) == 4 and len(plain.new) == 1, "area fades out and A fades in"
    assert not keyed.gone and not keyed.new, "with the key map the word merges into the letter"
    from splinx.transitions import TransformMatchingTex
    q = Sequence().add(a).play(TransformMatchingTex(a, b, key_map={"area": "A"}), duration=1, ease="linear")
    assert np.allclose(bbox(capture(lambda: q.at(1)).items), bbox(capture(b).items), atol=0.05)


def test_a_font_file_is_added_by_path_and_stays_after_the_engine_restarts(tmp_path):
    import os
    import shutil

    from splinx import plaintext
    src = os.path.join(os.path.dirname(__file__), "..", "..", "..", "assets", "fonts", "JetBrainsMono-Regular.ttf")
    one = tmp_path / "fonts" / "mono.ttf"
    one.parent.mkdir()
    shutil.copy(src, one)
    assert sx.add_font(one) == ["JetBrains Mono"]
    assert sx.add_font(one.parent) == ["JetBrains Mono"], "a folder gives the families of the files in it"
    mono, inter = sx.textw("iiii", 20, font=str(one)), sx.textw("iiii", 20)
    assert mono == pytest.approx(sx.textw("iiii", 20, font="JetBrains Mono")), "a font file stands for its family"
    assert mono > 1.5 * inter, "set in the monospaced font, not in the default"
    plaintext._ENGINE.clear()
    plaintext._LAYOUTS.clear()
    assert sx.textw("iiii", 20, font="JetBrains Mono") == pytest.approx(mono), "a new engine loads it again"
    with pytest.raises(Exception, match="no font|not found|No such"):
        sx.add_font(tmp_path / "missing.ttf")
