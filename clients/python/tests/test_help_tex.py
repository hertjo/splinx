"""sx.help() stays complete; labels with % and # work; LaTeX errors are short and say what's wrong."""
import pytest

from splinx import draw as sx
from splinx.tex import LatexError, escape, render


def test_the_sheets_mention_every_public_name(capsys):
    from splinx.help import PACK_SHEETS
    text = sx.help()
    assert capsys.readouterr().out == text
    every = sx.help("all")
    capsys.readouterr()
    missing = [n for n in sx.__all__ if n not in every and n not in ("session", "use")]
    assert not missing, f"add to splinx/help.py: {missing}"
    assert len(text.splitlines()) < 100, "keep the core sheet short"
    for name in ("anim", "plot", "geo", "three", "cs", "physics", "chem", "math"):
        assert name in text, f"the core sheet lists the pack {name}"
        sheet = sx.help(name)
        capsys.readouterr()
        assert sheet == PACK_SHEETS[name] and len(sheet.splitlines()) < 70


def test_help_on_one_object(capsys):
    text = sx.help(sx.Plot.heat)
    assert text.startswith("Plot.heat(self, arr, lo, hi") and "bottom row first" in text


def test_escape_only_unescaped_percent_and_hash():
    assert escape(r"50% of #3") == r"50\% of \#3"
    assert escape(r"already 50\% and \#") == r"already 50\% and \#"
    assert escape(r"$a & b$") == r"$a & b$"


def test_labels_with_percent_typeset_fully():
    whole = render(r"loss falls by 40% overall", 10)
    cut = render(r"loss falls by 40", 10)
    assert whole["width"] > cut["width"] + 20, "the text after % is kept"


def test_latex_errors_are_short_and_name_the_label():
    with pytest.raises(LatexError) as e:
        render(r"$\frac{1}{$", 10)
    msg = str(e.value)
    assert r"\frac{1}{" in msg and len(msg) < 400, msg
    with pytest.raises(LatexError, match="Undefined control sequence"):
        render(r"$\nosuchmacro x$", 10)


def test_render_identifies_every_glyph():
    a = render(r"$a^2+b^2=c^2$", 10)
    assert len(a["glyphs"]) == len(a["paths"]) == 8
    ids = [g["id"] for g in a["glyphs"]]
    assert ids[1] == ids[4] == ids[7], "the three exponents are the same glyph"
    assert len(set(ids)) == 6
    b = render(r"$c^2=a^2+b^2$", 10)
    assert sorted(g["id"] for g in b["glyphs"]) == sorted(ids), "same glyphs, same ids, in another label"
    frac = render(r"$\frac{1}{2}$", 10)
    assert any(g["id"].startswith("rule:") for g in frac["glyphs"]), "the fraction bar is a glyph too"


def test_morphid_tags_glyphs_and_strips_cleanly():
    from splinx.tex import strip_morphid
    r = render(r"$\morphid{lhs}{a^2}+b^2=\morphid{rhs}{c^2}$", 10)
    assert [g["tag"] for g in r["glyphs"]] == ["lhs", "lhs", None, None, None, None, "rhs", "rhs"]
    plain = render(r"$a^2+b^2=c^2$", 10)
    assert [g["id"] for g in r["glyphs"]] == [g["id"] for g in plain["glyphs"]]
    assert strip_morphid(r"\morphid{x}{\frac{a}{\morphid{y}{b}}}+1") == r"{\frac{a}{{b}}}+1"
    assert strip_morphid(r"\morphid{broken") == r"\morphid{broken"


def test_captured_labels_are_one_shape_per_glyph():
    d = sx.capture(lambda: (sx.tex(r"$x+1$", 10, 20, 12), sx.tex(r"$y$", 50, 20, 12)))
    assert len(d.items) == 4
    assert [it.meta["group"] for it in d.items] == [1, 1, 1, 2]
    assert [it.meta["index"] for it in d.items] == [0, 1, 2, 0]
    assert all(it.look["fill"] == sx.INK for it in d.items)


def test_glyphs_come_out_the_same_in_every_label():
    import numpy as np
    from splinx.tex import NUM

    def first_glyph_box(latex):
        d = render(latex, 10)["paths"][0][0]
        v = np.array([float(x) for x in NUM.findall(d)]).reshape(-1, 2)
        return v.max(0) - v.min(0)

    a1, a2 = first_glyph_box(r"$a+b$"), first_glyph_box(r"$a^2+2ab+b^2$")
    assert np.allclose(a1, a2, atol=0.02), f"{a1} vs {a2}: no hinting to a coarse grid"
    one, many = render(r"$1$", 10), render(r"$1.52$", 10)
    assert abs(many["width"] - 17.71) < 0.02 and abs(one["width"] - 4.98) < 0.02


def test_labels_typeset_at_once_by_several_workers(tmp_path, monkeypatch):
    # Frames rendered by parallel workers typeset the same new label at the same moment: each must get it whole.
    from concurrent.futures import ThreadPoolExecutor
    from splinx import tex
    monkeypatch.setattr(tex, "CACHE", tmp_path)
    label = r"$\int_0^1 x^{7}\,dx$ (parallel)"
    with ThreadPoolExecutor(6) as pool:
        widths = list(pool.map(lambda _: tex._svg(label, 10.0).read_text().count("<path"), range(6)))
    assert len(set(widths)) == 1 and widths[0] > 0, widths
    assert sorted(p.suffix for p in tmp_path.iterdir()) == [".svg"], "no half-written or scratch files left"


def test_the_baseline_comes_from_the_log():
    from splinx import tex
    log = "(./x.tex\nLaTeX2e <2023>\nsplinx-box 84.48318pt,34.4841pt\n)\n"
    assert tex._baseline_from_log(log) == pytest.approx(84.167, abs=1e-3)
    assert tex._baseline_from_log("nothing") is None
    svg = tex._with_baseline('<?xml version="1.0"?>\n<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"></svg>', 8.5)
    assert '<svg data-baseline="8.5000" xmlns=' in svg
