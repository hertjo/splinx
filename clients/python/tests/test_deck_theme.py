"""The Beamer theme (beamerthemesplinx.sty): compiled with tectonic when installed, in both styles, light and dark,
16:9 and 4:3, with generated placeholder logos; numbered cards, footers, slide numbers, the page map and \\janim."""
import os
import shutil
import subprocess

import pytest
from PIL import Image, ImageDraw

from splinx import draw as sx

TECTONIC = shutil.which("tectonic")
PDFTOTEXT = shutil.which("pdftotext")
needs_tex = pytest.mark.skipif(not TECTONIC, reason="tectonic is not installed")


def test_the_theme_ships_with_the_package(tmp_path):
    path = sx.deck.theme_file()
    assert os.path.exists(path) and path.endswith("beamerthemesplinx.sty")
    text = open(path).read()
    for key in (r"\splinxset", r"\janim", r"\janimh", r"\webdensemode", r"\animfps", ".pagemap", "thmcard",
                "defcard", "proofcard", "ideacard", "prooflayout", "derivation", r"\closingslide", r"\thanksslide",
                r"\tocframe", "codecard", "slide numbers", "header logos", "title logos", "footer logos", "progress"):
        assert key in text, key
    copy = sx.deck.install_theme(str(tmp_path / "deck"))
    assert open(copy).read() == text


def _logo(path, colour):
    im = Image.new("RGBA", (200, 80), (0, 0, 0, 0))
    ImageDraw.Draw(im).rectangle([0, 0, 120, 80], fill=colour)
    im.save(path)
    return os.path.basename(path)


def _frames(dir, base, n):
    os.makedirs(dir, exist_ok=True)
    for k in range(1, n + 1):
        im = Image.new("RGB", (160, 90), (255, 255, 255))
        ImageDraw.Draw(im).rectangle([0, 0, 16 * k, 90], fill=(185, 71, 0))
        im.save(os.path.join(dir, f"{base}-{k}.pdf"))


def _deck(tmp_path, body, opts="style=band,fonts=palatino", keys="", aspect="169", cls=""):
    d = tmp_path
    sx.deck.install_theme(str(d))
    _logo(str(d / "mark.png"), "#B94700")
    _logo(str(d / "full.png"), "#1D4F91")
    tex = (rf"\documentclass[aspectratio={aspect},10pt{cls}]{{beamer}}" "\n"
           rf"\usetheme[{opts}]{{splinx}}" "\n"
           rf"\splinxset{{{keys}}}" "\n"
           r"\author{Ada Presenter}\title{A Test Deck}\subtitle{Of the theme}" "\n"
           r"\begin{document}" "\n" + body + "\n" r"\end{document}" "\n")
    (d / "deck.tex").write_text(tex)
    r = subprocess.run([TECTONIC, "-X", "compile", "--keep-intermediates", "deck.tex"], cwd=d, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-2000:]
    return d / "deck.pdf"


def _text(pdf):
    if not PDFTOTEXT:
        pytest.skip("pdftotext is not installed")
    return subprocess.run([PDFTOTEXT, "-layout", str(pdf), "-"], capture_output=True, text=True).stdout


def _pages(pdf):
    import pikepdf
    with pikepdf.open(pdf) as p:
        return len(p.pages), [float(x) for x in p.pages[0].mediabox]


LIGHT = ("theme=light,bg=FFFFFF,ink=1E1B26,muted=6B6878,hair=D9D6E0,main=B94700,title=1F1F1F,accent=898D8D,"
         "header=1E1B26,venue={Course 6.S184},date={February 2026},short title={Short Title},affiliation={The Lab},"
         "header logos={mark.png},title logos={full.png,mark.png}")
BODY = r"""
\begin{frame}[plain]\titlepage\end{frame}
\section{The first part}
\begin{frame}{Cards}
  \begin{theorem}[existence]Statement.\end{theorem}
  \begin{lemma}A lemma.\end{lemma}
  \begin{definition}[Flow]Words.\end{definition}
  \begin{thmcard}[Theorem 9 (as in the source)]Free title.\end{thmcard}
\end{frame}
\begin{frame}{Second}Text with a \key{key word}.\end{frame}
"""


@needs_tex
@pytest.mark.parametrize("style", ["band", "rule"])
def test_light_deck_in_both_styles(tmp_path, style):
    pdf = _deck(tmp_path, BODY, opts=f"style={style},fonts=palatino", keys=LIGHT)
    n, box = _pages(pdf)
    assert n == 4, "title, section slide, two frames"
    assert box[2] == pytest.approx(453.54, abs=0.5), "16:9"
    t = _text(pdf)
    for s in ("A Test Deck", "Ada Presenter", "The Lab · Course 6.S184 · February 2026", "Theorem 1 (existence)",
              "Lemma 2", "Definition 3 (Flow)", "Theorem 9 (as in the source)", "The first part"):
        assert s in t, s
    assert "Short Title" in t and "4/4" in t.replace(" ", ""), "footer: short title, n / N"


@needs_tex
def test_dark_four_by_three_with_options(tmp_path):
    keys = ("theme=dark,header logos={mark.png,full.png},header logo side=left,footer logos={mark.png},"
            "slide numbers=n,progress,cards=boxed,section slides=false,bullets=round,names={theorem=Satz},"
            "footer={Custom footer}")
    pdf = _deck(tmp_path, BODY, opts="style=rule,fonts=lmodern,mode=dark", keys=keys, aspect="43")
    n, box = _pages(pdf)
    assert n == 3, "no section slide"
    assert box[2] == pytest.approx(362.83, abs=0.5), "4:3"
    t = _text(pdf)
    assert "Satz 1 (existence)" in t and "Custom footer" in t
    assert "3/3" not in t.replace(" ", ""), "slide numbers=n shows the number alone"
    # the frame title starts right of the logos on the left (two logos, 0.62 cm high, 2.5:1)
    bbox = subprocess.run([PDFTOTEXT, "-bbox", "-f", "2", "-l", "2", str(pdf), "-"], capture_output=True, text=True).stdout
    import re
    x = float(re.search(r'<word xMin="([\d.]+)"[^>]*>Cards</word>', bbox).group(1))
    assert x > (1.25 + 2 * 1.55 + 0.32) / 2.54 * 72, x
    # the dark background really is the palette's
    if shutil.which("pdftoppm"):
        subprocess.run(["pdftoppm", "-png", "-r", "20", "-f", "2", "-l", "2", "-singlefile", str(pdf),
                        str(tmp_path / "p")], check=True)
        px = Image.open(tmp_path / "p.png").convert("RGB").getpixel((5, 60))
        assert px == (8, 7, 42)


@needs_tex
def test_no_numbers_no_footer(tmp_path):
    pdf = _deck(tmp_path, BODY, keys=LIGHT + ",slide numbers=none,footer=none")
    t = _text(pdf)
    assert "/4" not in t.replace(" ", "") and "Short Title" not in t


@needs_tex
def test_janim_page_map_handout_and_web_mode(tmp_path):
    _frames(str(tmp_path / "figs"), "anim", 6)
    body = (r"\begin{frame}{Static}Text.\end{frame}" "\n"
            r"\begin{frame}{Anim}\janim[0.5\linewidth]{figs/anim}{6}{30 stops=3}{1,3,6}\end{frame}")
    pdf = _deck(tmp_path, body, keys=LIGHT)
    assert _pages(pdf)[0] == 4, "one static page, three key frames"
    pm = [line.split() for line in (tmp_path / "deck.pagemap").read_text().split("\n") if line]
    assert pm == [["1", "1", "0"], ["2", "2", "1"], ["3", "2", "1"], ["4", "2", "1"]]
    anim = tmp_path / "deck.anim"
    assert not anim.exists() or anim.read_text().strip() == "", "only the web build records fps"
    # the handout shows the last frame only
    hand = _deck(tmp_path, body, keys=LIGHT, cls=",handout")
    assert _pages(hand)[0] == 2
    # the web build: \webdensemode shows every frame and records the rate
    src = (tmp_path / "deck.tex").read_text().replace(",handout", "")
    first, rest = src.split("\n", 1)
    (tmp_path / "deck-web.tex").write_text(first + "\n" + r"\def\webdensemode{}" + "\n" + rest)
    r = subprocess.run([TECTONIC, "-X", "compile", "--keep-intermediates", "deck-web.tex"], cwd=tmp_path, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-1500:]
    assert _pages(tmp_path / "deck-web.pdf")[0] == 7
    assert (tmp_path / "deck-web.anim").read_text().split() == ["2", "30", "stops=3"]


@needs_tex
def test_closing_thanks_toc_code_and_proof_layout(tmp_path):
    _frames(str(tmp_path / "figs"), "fig", 1)
    body = r"""
\begin{frame}[plain]\titlepage\end{frame}
\tocframe
\section{Only}
\begin{frame}[fragile]{Code}
\begin{codecard}[language=Python]{sample.py}
def f(x):  # a comment
    return x
\end{codecard}
\end{frame}
\begin{frame}{Proof}
\begin{prooflayout}{figs/fig-1}{the picture}
\begin{derivation}
\stepnode{a}{1}{at (0,0)}{$a=b$}
\stepnode[goal]{b}{2}{[right=of a]}{$b=c$}
\draw[flow](a)--(b);
\end{derivation}
\end{prooflayout}
\end{frame}
\closingslide[The last picture.]{figs/fig-1}
\thanksslide[ada@example.com]
"""
    pdf = _deck(tmp_path, body, keys=LIGHT + ",qr={https://example.com/deck},dense")
    t = _text(pdf)
    for s in ("Contents", "1. Only", "sample.py", "def f(x):", "the picture", "The last picture.", "Thank you",
              "ada@example.com"):
        assert s in t, s


@needs_tex
@pytest.mark.parametrize("fonts", ["sans", "fira", "system"])
def test_font_choices_compile(tmp_path, fonts):
    keys = LIGHT + (",main font={No Such Font Anywhere}" if fonts == "system" else "")
    pdf = _deck(tmp_path, BODY, opts=f"style=band,fonts={fonts}", keys=keys)
    assert _pages(pdf)[0] == 4
