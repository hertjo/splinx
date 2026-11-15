"""sx.deck.new(slides=[…]), sx.deck.add_frame and sx.deck.add_animation: content in the lecture template's own frames.

The title slide, the header band, the logos, the fonts and the footer come from the template unchanged: the pages of a
deck made with slides=[…] match the default deck's pixel for pixel, light and dark."""
import json
import os
import shutil
import subprocess
import sys

import pytest
from PIL import Image, ImageChops, ImageDraw

from splinx import draw as sx
from splinx.deck.frames import MARKER

TECTONIC = shutil.which("tectonic")
PDFTOPPM = shutil.which("pdftoppm")
META = dict(title="Spirals on the Riemann Sphere", presenter="Ada Presenter", affiliation="The University",
            event="Colloquium", date="May 2027")


def _logo(path):
    im = Image.new("RGBA", (240, 100), (0, 0, 0, 0))
    ImageDraw.Draw(im).rectangle([0, 0, 100, 100], fill="#8C1515")
    im.save(path)
    return str(path)


def _script(path):
    path.write_text('from splinx import draw as sx\nW, H = 320, 180\nsx.background("#FFFFFF")\nc = sx.Value(0.0)\n'
                    'sx.slide("in")\nsx.add(lambda: sx.circle(W / 2 + 80 * c(), H / 2, 20, fill="#8C1515"))\n'
                    'sx.play(c.to(1.0), duration=0.5)\nsx.slide("back")\nsx.play(c.to(-1.0), duration=0.5)\n'
                    'sx.Anim("spin", W, H, fps=8).preview()\n')
    return str(path)


def _frames(main):
    return [ln for ln in main.splitlines() if ln.startswith(r"\begin{frame}")]


def test_a_two_slide_deck_is_one_call(tmp_path):
    d = str(tmp_path / "talk")
    r = sx.deck.new(d, **META, palette=["#8C1515", "#4D4F53"], theme="light",
                    slides=[{"title": "A loxodromic flow", "figure": "figs/flow.pdf"}])
    main = open(os.path.join(d, "main.tex")).read()
    assert _frames(main) == [r"\begin{frame}[plain]", r"\begin{frame}{A loxodromic flow}"], main
    assert r"\titlepage" in main and r"\includegraphics[width=\linewidth,height=0.78\textheight,keepaspectratio]{figs/flow.pdf}" in main
    for gone in (r"\thanksslide", r"\closingslide", "The one idea", "intro-slides"):
        assert gone not in main, gone
    assert "figs/intro.py" not in r["files"] and not r["sample_rendered"]
    pre = open(os.path.join(d, "preamble.tex")).read()
    assert r"\usetheme[style=band,fonts=palatino,mode=light]{splinx}" in pre, "the template's look, only the palette differs"


def test_frames_take_text_bullets_sections_and_keep_the_endings_last(tmp_path):
    d = str(tmp_path / "talk")
    sx.deck.new(d, **META, thanks=True, slides=["Motivation", {"title": "Two points", "body": ["a & b", "c"],
                                                               "section": "Results"}])
    sx.deck.add_frame(d, "Later", body=r"The map $z \mapsto 2z$.")
    main = open(os.path.join(d, "main.tex")).read()
    order = [main.index(s) for s in (r"\titlepage", "{Motivation}", r"\section{Results}", r"\item a \& b",
                                     "{Later}", r"$z \mapsto 2z$", MARKER, r"\thanksslide")]
    assert order == sorted(order), main
    with pytest.raises(TypeError):
        sx.deck.new(str(tmp_path / "x"), slides=[{"titel": "typo"}])
    with pytest.raises(TypeError):
        sx.deck.new(str(tmp_path / "y"), slides="one slide")
    with pytest.raises(FileNotFoundError):
        sx.deck.add_frame(str(tmp_path / "none"), "T")


def test_add_frame_on_the_default_deck_goes_before_the_closing_slides(tmp_path):
    d = str(tmp_path / "talk")
    sx.deck.new(d, **META, render_sample=False, bibliography=True)
    sx.deck.add_frame(d, "Added")
    main = open(os.path.join(d, "main.tex")).read()
    assert main.index("The full proof") < main.index("{Added}") < main.index("{References}") < main.index(r"\thanksslide")


def test_an_animation_script_becomes_a_frame(tmp_path):
    d = str(tmp_path / "talk")
    r = sx.deck.new(d, **META, slides=[{"title": "Flow", "animation": _script(tmp_path / "spin.py")}])
    a = r["slides"][0]
    assert a["base"] == "spin" and a["frames"] == 8
    assert a["janim"].startswith(r"\janim[\linewidth,height=0.78\textheight,keepaspectratio]{figs/spin}{8}")
    tex = open(os.path.join(d, "figs", "spin-slides.tex")).read()
    assert a["janim"] in tex and os.path.exists(os.path.join(d, "figs", "spin-8.pdf"))
    main = open(os.path.join(d, "main.tex")).read()
    assert "\\begin{frame}{Flow}\n  \\centering\n  \\input{figs/spin-slides}\n\\end{frame}" in main


def test_add_animation_takes_an_anim(tmp_path):
    d = str(tmp_path / "talk")
    sx.deck.new(d, **META, slides=[])
    from splinx.transitions import Sequence
    W, H = 160, 90
    c = sx.Value(0.0)
    q = Sequence().slide("one").add(lambda: sx.circle(W / 2 + 40 * c(), H / 2, 10, fill="#8C1515"))
    q.play(c.to(1.0), duration=0.5)
    r = sx.deck.add_animation(d, sx.Anim("dot", W, H, q, fps=8), slide_title="A dot", body=["it moves"])
    assert r["base"] == "dot" and r["frames"] == 4
    main = open(os.path.join(d, "main.tex")).read()
    assert r"\input{figs/dot-slides}" in main and r"\begin{column}{0.40\textwidth}" in main
    assert os.path.exists(os.path.join(d, "figs", "dot-slides.tex"))


def test_cli_new_with_slides(tmp_path):
    spec = tmp_path / "slides.json"
    spec.write_text(json.dumps([{"title": "Only one", "body": "Hello"}]))
    for i, arg in enumerate((str(spec), spec.read_text())):
        d = tmp_path / f"c{i}"
        r = subprocess.run([sys.executable, "-m", "splinx", "deck", "new", str(d), "--title", "CLI",
                            "--slides", arg], capture_output=True, text=True)
        assert r.returncode == 0, r.stderr
        assert _frames(open(d / "main.tex").read()) == [r"\begin{frame}[plain]", r"\begin{frame}{Only one}"]


def _pages(d, pages):
    if not (TECTONIC and PDFTOPPM):
        pytest.skip("tectonic and pdftoppm are needed")
    r = subprocess.run([TECTONIC, "-X", "compile", "main.tex"], cwd=d, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-2000:]
    out = []
    for p in pages:
        subprocess.run([PDFTOPPM, "-r", "72", "-png", "-f", str(p), "-l", str(p), "-singlefile",
                        os.path.join(d, "main.pdf"), os.path.join(d, f"p{p}")], check=True)
        out.append(Image.open(os.path.join(d, f"p{p}.png")).convert("RGB"))
    return out


@pytest.mark.parametrize("theme", ["light", "dark"])
def test_the_template_pages_are_identical(tmp_path, theme):
    """The title slide, and a frame's header band, logo and footer (without its page number), are the default
    deck's exactly: only the content differs."""
    logo = _logo(tmp_path / "logo.png")
    common = dict(META, logo=[logo], palette=["#8C1515", "#4D4F53"], theme=theme)
    ref, ours = str(tmp_path / "ref"), str(tmp_path / "ours")
    sx.deck.new(ref, **common, render_sample=False)
    sx.deck.new(ours, **common, slides=[{"title": "The one idea of this lecture", "body": "Other content."}])
    assert open(os.path.join(ref, "preamble.tex")).read() == open(os.path.join(ours, "preamble.tex")).read()
    rt, rf = _pages(ref, [1, 2])
    ot, of = _pages(ours, [1, 2])
    assert ImageChops.difference(rt, ot).getbbox() is None, "title slide"
    W, H = rf.size
    for box in ((0, 0, W, int(0.16 * H)), (0, int(0.93 * H), int(0.8 * W), H)):   # header band; footer text
        assert ImageChops.difference(rf.crop(box), of.crop(box)).getbbox() is None, box
    assert ImageChops.difference(rf, of).getbbox() is not None, "the content differs"


def test_text_with_inline_maths_is_kept_as_latex():
    from splinx.deck.generator import _tex_escape
    assert _tex_escape("a rate of order $1/N$") == "a rate of order $1/N$"     # maths without a backslash
    assert _tex_escape(r"$b_n = 4/(n\pi)$") == r"$b_n = 4/(n\pi)$"
    assert _tex_escape("costs 5$ & more") == r"costs 5\$ \& more"            # a lone dollar is text
    assert _tex_escape("50% of x_1") == r"50\% of x\_1"
