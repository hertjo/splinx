"""sx.deck.new: a ready-to-build deck from options (generated placeholder logos only), and python -m splinx deck new."""
import json
import os
import shutil
import subprocess
import sys

import pytest
from PIL import Image, ImageDraw

from splinx import draw as sx
from splinx.deck.color import oklch

TECTONIC = shutil.which("tectonic")
PDFTOTEXT = shutil.which("pdftotext")


def _logo(path, colours=("#C2410C", "#8A8E8E")):
    im = Image.new("RGBA", (240, 100), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    for i, c in enumerate(colours):
        d.rectangle([i * 120, 0, i * 120 + 100, 100], fill=c)
    im.save(path)
    return str(path)


def _svg(path):
    path.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60"><rect width="70" height="60" '
                    'fill="#1D4F91"/><circle cx="95" cy="30" r="20" fill="#C0582E"/></svg>')
    return str(path)


def _compile(d):
    if not TECTONIC:
        pytest.skip("tectonic is not installed")
    r = subprocess.run([TECTONIC, "-X", "compile", "main.tex"], cwd=d, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-2000:]
    return os.path.join(d, "main.pdf")


def _text(pdf):
    if not PDFTOTEXT:
        pytest.skip("pdftotext is not installed")
    return subprocess.run([PDFTOTEXT, pdf, "-"], capture_output=True, text=True).stdout


def test_a_deck_with_everything(tmp_path):
    full = _logo(tmp_path / "full.png")
    mark = _logo(tmp_path / "mark.png", ("#C2410C",))
    d = str(tmp_path / "talk")
    r = sx.deck.new(d, title="Flow Matching & Diffusion", subtitle="An introduction", presenter="Ada Presenter",
                    affiliation="The Lab", event="Course 101", date="May 2027", logo=[full], logo_mark=mark,
                    palette="infer", toc=True, bibliography=True, contact="ada@example.com", render_sample=False)
    for f in ("main.tex", "preamble.tex", "beamerthemesplinx.sty", "palette.json", "deck.json", "Makefile",
              "build.py", ".gitignore", "figs/intro.py", "figs/placeholder.pdf", "refs.bib", "logos/full.png",
              "logos/mark.png"):
        assert f in r["files"], f
    p = r["palette"]
    assert p.source == "logo" and abs(oklch(p.main)[2] - oklch("#C2410C")[2]) < 8
    pre = open(os.path.join(d, "preamble.tex")).read()
    assert r"\usetheme[style=band,fonts=palatino,mode=light]{splinx}" in pre
    assert f"main={p.main[1:]}" in pre and "title logos={logos/full.png}" in pre
    assert "header logos={logos/mark.png}" in pre and r"\title{Flow Matching \& Diffusion}" in pre
    cfg = json.load(open(os.path.join(d, "deck.json")))
    assert cfg["slug"] == "flow-matching-diffusion" and cfg["handout"] and cfg["web"]
    main = open(os.path.join(d, "main.tex")).read()
    assert r"\tocframe" in main and r"\thanksslide[ada@example.com]" in main and r"\bibliography{refs}" in main
    pdf = _compile(d)
    t = _text(pdf)
    for s in ("Flow Matching & Diffusion", "Ada Presenter", "The Lab · Course 101 · May 2027", "Contents",
              "Definition 1 (Flow)", "Theorem 2 (existence and uniqueness)", "References", "Thank you",
              "Run python figs/intro.py"):
        assert s in t, s


def test_the_sample_animation_is_rendered_with_the_engine(tmp_path):
    d = str(tmp_path / "deck")
    r = sx.deck.new(d, title="T", palette="ember")
    assert r["sample_rendered"] and r["sample_frames"] > 30
    tex = open(os.path.join(d, "figs", "intro-slides.tex")).read()
    assert r"\janim[\linewidth]{figs/intro}" in tex and "stops=" in tex
    assert os.path.exists(os.path.join(d, "figs", "intro-final.pdf"))
    assert r"\closingslide[T]{figs/intro-final.pdf}" in open(os.path.join(d, "main.tex")).read()
    if TECTONIC:
        pdf = _compile(d)
        import pikepdf
        with pikepdf.open(pdf) as doc:
            assert len(doc.pages) >= 9, "the animation's three key frames are overlays"


def test_options_reach_the_theme(tmp_path):
    svg = _svg(tmp_path / "logo.svg")
    d = str(tmp_path / "d")
    r = sx.deck.new(d, title="Dunkel", presenter="B", aspect="4:3", theme="dark", main_color="#2E9E6A",
                    logo=svg if shutil.which("tectonic") and _has_cli() else None, logo_position="header-left",
                    slide_numbers="n", progress=True, style="rule", language="de", footer="Ein Fusstext",
                    section_slides=False, cards="minimal", bullets="round", fonts="lmodern", qr_to_web=True,
                    web_url="https://example.org/deck", render_sample=False, closing=False, thanks=False)
    pre = open(os.path.join(d, "preamble.tex")).read()
    for s in ("style=rule,fonts=lmodern,mode=dark", "slide numbers=n", "progress=true", r"\usepackage[ngerman]{babel}",
              "theorem={Satz}", "footer={Ein Fusstext}", "section slides=false", "cards=minimal", "bullets=round",
              "qr={https://example.org/deck}"):
        assert s in pre, s
    assert r["palette"].theme == "dark" and r["palette"].main.startswith("#")
    assert "aspectratio=43" in open(os.path.join(d, "main.tex")).read()
    if "logo.pdf" in " ".join(r["files"]):
        assert "header logo side=left" in pre
    if TECTONIC:
        t = _text(_compile(d))
        assert "Satz 2" in t and "Ein Fusstext" in t


def _has_cli():
    try:
        from splinx.client import find_cli
        return bool(find_cli())
    except Exception:
        return False


def test_logos_by_path_and_positions(tmp_path):
    a = _logo(tmp_path / "a.png")
    r = sx.deck.new(str(tmp_path / "x"), logo=a, copy_logos=False, logo_position="footer-right",
                    render_sample=False)
    pre = open(tmp_path / "x" / "preamble.tex").read()
    assert f"footer logos={{{a}}}" in pre and "header logos" not in pre
    assert not os.path.exists(tmp_path / "x" / "logos")
    r = sx.deck.new(str(tmp_path / "y"), logo=[{"path": a, "where": "title"}], render_sample=False)
    assert r["logos"]["title"] == ["logos/a.png"] and r["logos"]["header"] == []


def test_palette_json_from_a_brand(tmp_path):
    p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="Brand", mode="light")
    path = str(tmp_path / "brand.json")
    p.to_json(path)
    r = sx.deck.new(str(tmp_path / "b"), palette_json=path, render_sample=False)
    assert r["palette"].main == "#A31F34" and r["palette"].brand == "Brand"
    assert "main=A31F34" in open(tmp_path / "b" / "preamble.tex").read()


def test_bad_options(tmp_path):
    with pytest.raises(TypeError):
        sx.deck.new(str(tmp_path / "a"), colour="red")
    for kw in ({"aspect": "2:1"}, {"style": "fancy"}, {"theme": "grey"}, {"language": "xx"}, {"qr_to_web": True},
               {"slide_numbers": "roman"}, {"fonts": "comic"}, {"logo_position": "middle"}):
        with pytest.raises(ValueError):
            sx.deck.new(str(tmp_path / "b"), render_sample=False, logo=_logo(tmp_path / "l.png"), **kw)
    with pytest.raises(FileNotFoundError):
        sx.deck.new(str(tmp_path / "c"), logo=str(tmp_path / "missing.png"), render_sample=False)
    sx.deck.new(str(tmp_path / "e"), render_sample=False)
    with pytest.raises(FileExistsError):
        sx.deck.new(str(tmp_path / "e"), render_sample=False)
    sx.deck.new(str(tmp_path / "e"), render_sample=False, overwrite=True)


def test_every_option_is_documented():
    import inspect
    from splinx.deck import generator
    for k, (default, what) in sx.deck.OPTIONS.items():
        assert what, k
    assert "OPTIONS" in inspect.getsource(generator.new)


def test_cli_new(tmp_path):
    p = sx.deck.named("forest")
    pj = str(tmp_path / "p.json")
    p.save(pj)
    r = subprocess.run([sys.executable, "-m", "splinx", "deck", "new", str(tmp_path / "c"), "--title", "CLI deck",
                        "--presenter", "Ada", "--aspect", "4:3", "--no-render-sample", "--slide-numbers", "false",
                        "--palette-json", pj, "--toc"], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    pre = open(tmp_path / "c" / "preamble.tex").read()
    assert "slide numbers=none" in pre and "main=00693E" in pre
    assert r"\tocframe" in open(tmp_path / "c" / "main.tex").read()
    assert "deck build" in r.stdout


def test_long_titles_make_file_names_cut_at_a_word():
    from splinx.deck.generator import _slug
    title = "Liquid-liquid phase separation of intrinsically disordered proteins in living cells"
    s = _slug(title)
    assert len(s) <= 60 and title.lower().replace(" ", "-").startswith(s), s
    assert s == "liquid-liquid-phase-separation-of-intrinsically-disordered"
    assert _slug("Kinetics of the liquid liquid phase separation in cells and more") == \
        "kinetics-of-the-liquid-liquid-phase-separation-in-cells-and"
    assert _slug("a" * 70) == "a" * 60
    assert _slug("Short title") == "short-title"
    assert _slug("x" * 60 + " y") == "x" * 60
    assert _slug("!!") == "deck"
