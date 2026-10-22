"""Anim.web(slides=True, deck=…): the HTML presentation styled like its Beamer deck (palette, title slide, header
bar with each slide's label and the logo, footer, slide numbers)."""
import json

import pytest
from PIL import Image

from splinx import draw as sx
from splinx.deck.webstyle import deck_style
from splinx.transitions import FadeIn, Sequence


def _seq():
    q = Sequence()
    q.play(FadeIn(lambda: sx.circle(40, 40, 10, fill="#B94700", stroke=None)), duration=1)
    q.slide("the second")
    q.play(FadeIn(lambda: sx.circle(90, 40, 10, fill="#1D4F91", stroke=None)), duration=1)
    return q


@pytest.fixture
def quiet(monkeypatch):
    monkeypatch.setattr(sx, "QUIET", True)


def test_deck_style_forms(tmp_path):
    s = deck_style(True)
    assert s["palette"]["bg"] == "#08072A" and s["theme"] == "dark" and not s["title_slide"]
    with sx.deck.use(sx.deck.named("forest")):
        assert deck_style(True)["palette"]["main"] == "#00693E"
    assert deck_style("ember")["palette"]["main"] == "#B94700"
    logo = tmp_path / "l.png"
    Image.new("RGBA", (40, 20), (200, 70, 0, 255)).save(logo)
    d = deck_style({"palette": "navy", "title": "T", "presenter": "Ada", "affiliation": "Lab", "event": "Course",
                    "date": "May", "logo": str(logo), "numbers": False})
    assert d["title_slide"] and d["meta"] == "Lab · Course · May" and d["footer"] == "Ada • T • Lab"
    assert d["logo"].startswith("data:image/png;base64,") and d["title_logo"] == d["logo"] and not d["numbers"]
    assert deck_style({"title": "T", "footer": False})["footer"] == ""


def test_deck_style_from_a_deck_folder(tmp_path):
    logo = tmp_path / "logo.png"
    Image.new("RGBA", (60, 30), (14, 122, 77, 255)).save(logo)
    sx.deck.new(str(tmp_path / "d"), title="Folder Deck", presenter="Ada", affiliation="Lab", logo=str(logo),
                palette="teal", slide_numbers=False, render_sample=False)
    s = deck_style(str(tmp_path / "d"))
    assert s["title"] == "Folder Deck" and s["palette"]["main"] == "#0E7A6D" and s["logo"].startswith("data:image/")
    assert s["numbers"] is False


def test_web_slides_with_a_deck(tmp_path, quiet):
    a = sx.Anim("styled", 160, 90, _seq(), fps=10, out=str(tmp_path))
    path = a.web(slides=True, deck={"palette": "ember", "title": "Styled Talk", "presenter": "Ada"})
    data = json.loads(open(path[:-5] + ".json").read())
    assert data["deck"]["title"] == "Styled Talk" and data["bg"] == "#FFFFFF"
    html = open(path).read()
    assert "<title>Styled Talk</title>" in html
    for key in ("showTitle", "#sl .hd", "--band", "title_slide", "get title()"):
        assert key in html, key
    plain = sx.Anim("plain", 160, 90, _seq(), fps=10, out=str(tmp_path)).web(slides=True)
    assert "deck" not in json.loads(open(plain[:-5] + ".json").read())
    nodeck = sx.Anim("nodeck", 160, 90, _seq(), fps=10, out=str(tmp_path)).web(deck="ember")
    assert "deck" not in json.loads(open(nodeck[:-5] + ".json").read()), "only presentations take a deck look"


def test_slides_cli_takes_a_deck(tmp_path):
    import subprocess
    import sys
    script = tmp_path / "talk.py"
    script.write_text("from splinx import draw as sx\nsx.slide('one')\n"
                      "sx.play(sx.FadeIn(lambda: sx.circle(40, 40, 10, fill='#B94700', stroke=None)), duration=0.5)\n"
                      "sx.Anim('talk', 160, 90, fps=8).web(slides=True)\n")
    out = tmp_path / "talk.html"
    r = subprocess.run([sys.executable, "-m", "splinx", "slides", str(script), "--html", str(out), "--deck", "forest"],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-1500:]
    assert json.loads((tmp_path / "talk.json").read_text())["deck"]["palette"]["main"] == "#00693E"
