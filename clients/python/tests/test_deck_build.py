"""python -m splinx deck build: PDF, handout, the web deck (SVG slides, MP4 animations, manifest), the offline HTML
under its size cap, the animated PDF, and the build cache."""
import json
import os
import shutil
import subprocess
import sys

import pytest
from PIL import Image, ImageDraw

from splinx import draw as sx
from splinx.deck import builder as B

TOOLS = all(shutil.which(t) for t in ("tectonic", "pdftocairo", "pdftoppm", "ffmpeg"))
needs_tools = pytest.mark.skipif(not TOOLS, reason="needs tectonic, poppler and ffmpeg")


def test_variants(tmp_path):
    (tmp_path / "main.tex").write_text("\\documentclass[aspectratio=169,10pt]{beamer}\n\\input{preamble}\nbody\n")
    h = B.variant(str(tmp_path), "main.tex", "handout")
    assert (tmp_path / h).read_text().startswith("\\documentclass[aspectratio=169,10pt,handout]{beamer}")
    w = B.variant(str(tmp_path), "main.tex", "web")
    assert (tmp_path / w).read_text().split("\n")[1] == "\\def\\webdensemode{}"
    wh = B.variant(str(tmp_path), "main.tex", "web-handout")
    t = (tmp_path / wh).read_text()
    assert ",handout]" in t and "\\webdensemode" in t


def test_anim_file_parsing(tmp_path):
    p = tmp_path / "x.anim"
    p.write_text("3 30\n5 20 stops=4,9\n7 30 loop\nbad line\n")
    fps, stops, loop = B._read_anim(str(p))
    assert fps == {3: 30.0, 5: 20.0, 7: 30.0} and stops == {5: [4, 9]} and loop == {7}
    assert B._read_anim(str(tmp_path / "missing.anim")) == ({}, {}, set())


def _deck(tmp_path):
    d = tmp_path / "deck"
    sx.deck.new(str(d), title="Build Test", presenter="Ada", palette="ember", render_sample=False, closing=False)
    figs = d / "figs"
    for k in range(1, 7):
        im = Image.new("RGB", (160, 90), "white")
        ImageDraw.Draw(im).rectangle([0, 0, 25 * k, 90], fill=(185, 71, 0))
        im.save(figs / f"bar-{k}.pdf")
    main = (d / "main.tex").read_text()
    frame = ("\\begin{frame}{Bars}\\janim[0.6\\linewidth]{figs/bar}{6}{12 stops=3}{3,6}\\end{frame}\n"
             "\\begin{frame}{Steps}\\jframes[0.6\\linewidth]{figs/bar}{3}\\end{frame}\n\\end{document}")
    (d / "main.tex").write_text(main.replace("\\end{document}", frame))
    return d


@needs_tools
def test_build_everything(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_CACHE", str(tmp_path / "cache"))
    d = _deck(tmp_path)
    out = sx.deck.build(str(d), workers=2, video_height=360, animated_pdf=True, quiet=True)
    for k in ("pdf", "handout", "web", "html", "animated"):
        assert k in out and os.path.exists(out[k]), k
    assert out["pdf"].endswith("build/build-test.pdf")
    import pikepdf
    with pikepdf.open(out["pdf"]) as p, pikepdf.open(out["handout"]) as h:
        assert len(p.pages) > len(h.pages)
    man = json.load(open(os.path.join(out["web"], "manifest.json")))
    assert man["title"] == "Build Test" and man["video"] == [640, 360]
    anim = [pg for pg in man["pages"] if pg["anim"]]
    videos = sorted({pg["video"] for pg in anim})
    assert len(videos) == 2, "the dense \\janim and the stepped \\jframes"
    dense = [pg for pg in anim if pg.get("stops")]
    assert dense and dense[0]["stops"] == [round(2 * 2 / 30, 3)], "stop at frame 3 of 12 fps on a 30 fps video"
    assert len([pg for pg in anim if pg["video"] == dense[0]["video"]]) == 6, "the web build shows all six frames"
    for pg in man["pages"]:
        assert os.path.exists(os.path.join(out["web"], pg["src"]))
    html = open(out["html"]).read()
    assert '"kind":"anim"' in html and "video/mp4" in html and "image/svg+xml" in html
    assert "#B94700" in html or "#b94700" in html.lower(), "the palette colours the viewer"
    with pikepdf.open(out["animated"]) as a:
        durs = [float(pg.obj.get("/Dur", 0)) for pg in a.pages]
        assert any(abs(x - 0.65) < 1e-3 for x in durs) and str(a.Root.PageMode) == "/FullScreen"
    # a rebuild reuses every slide and video
    again = B.web(str(d), str(d / "main-web.pdf"), "main-web", str(tmp_path / "w2"), {"slug": "x"}, workers=2,
                  video_height=360, quiet=True)
    assert again["stats"]["svg"][1] == 0 and again["stats"]["video"][1] == 0


@needs_tools
def test_offline_cap_reencodes_videos(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_CACHE", str(tmp_path / "cache"))
    d = _deck(tmp_path)
    out = sx.deck.build(str(d), only="web", workers=2, video_height=360, quiet=True, offline=False)
    from splinx.deck.offline import offline_html
    big = offline_html(out["web"], str(tmp_path / "a.html"), quiet=True)
    small = offline_html(out["web"], str(tmp_path / "b.html"), max_mb=0.0001, quiet=True)
    assert os.path.exists(big) and os.path.exists(small)
    cached = os.listdir(tmp_path / "cache" / "offline")
    assert any(f.endswith("-1080.mp4") for f in cached), "over the cap: videos embedded at 1080p"


@needs_tools
def test_cli_build_only_pdf(tmp_path):
    d = tmp_path / "c"
    sx.deck.new(str(d), title="CLI", render_sample=False)
    r = subprocess.run([sys.executable, "-m", "splinx", "deck", "build", str(d), "--only", "pdf", "--quiet"],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    assert (d / "build" / "cli.pdf").exists() and not (d / "build" / "web").exists()


def test_build_reports_a_missing_deck(tmp_path):
    with pytest.raises(FileNotFoundError):
        sx.deck.build(str(tmp_path))
    r = subprocess.run([sys.executable, "-m", "splinx", "deck", "build", str(tmp_path)], capture_output=True, text=True)
    assert r.returncode == 1 and "not found" in r.stderr
