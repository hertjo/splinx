"""Speaker notes and slide order in a deck's LaTeX (sx.deck.notes, set_notes, move_frame), the notes output of the
build, and the same text format the app's Deck view writes."""
import os
import shutil
import subprocess

import pytest

from splinx import draw as sx
from splinx.deck.builder import variant
from splinx.deck.notes import escape, unescape

TECTONIC = shutil.which("tectonic")
MAIN = ("\\documentclass[aspectratio=169]{beamer}\n\\begin{document}\n\\begin{frame}\\titlepage\\end{frame}\n"
        "\\begin{frame}{Text}\n  Hello\n\\end{frame}\n\\input{part}\n\\end{document}\n")
PART = "\\begin{frame}{Moving}\n  World\n\\end{frame}\n"


@pytest.fixture
def deck(tmp_path):
    (tmp_path / "main.tex").write_text(MAIN)
    (tmp_path / "part.tex").write_text(PART)
    return tmp_path


def test_plain_text_round_trips():
    for s in ["", "one", "50% of {x}_1 & #2 costs $3 ~ ^ \\ done", "First\nSecond\n\nAfter a gap", "Ünïcode ✓"]:
        assert unescape(escape(s)) == s
    assert escape("a%\nb") == "a\\%\\par\nb", "the format the Deck view writes"
    assert unescape("Say $x^2$ here\\\\\n and\n  there") == "Say $x^2$ here\nand there"


def test_notes_are_set_read_and_removed(deck):
    f = sx.deck.set_notes(deck, 2, "Say 50% & more\nthen pause")
    assert f["notes"] == "Say 50% & more\nthen pause"
    assert "  Hello\n  \\note{Say 50\\% \\& more\\par\nthen pause}\n\\end{frame}" in (deck / "main.tex").read_text()
    sx.deck.set_notes(deck, 1, "Welcome")
    sx.deck.set_notes(deck, 3, "In the input file")
    got = [(n["frame"], n["title"], n["notes"]) for n in sx.deck.notes(deck)]
    assert got == [(1, "", "Welcome"), (2, "Text", "Say 50% & more\nthen pause"), (3, "Moving", "In the input file")]
    assert sx.deck.notes(deck)[2]["file"] == str(deck / "part.tex")
    for i in (1, 2, 3):
        sx.deck.set_notes(deck, i, "")
    assert (deck / "main.tex").read_text() == MAIN.replace("\\begin{frame}\\titlepage\\end{frame}",
                                                           "\\begin{frame}\\titlepage\n\\end{frame}")
    assert (deck / "part.tex").read_text() == PART
    with pytest.raises(IndexError):
        sx.deck.set_notes(deck, 9, "x")


def test_frames_move_with_their_notes(deck):
    sx.deck.set_notes(deck, 2, "Text notes")
    assert sx.deck.move_frame(deck, 2, 3) == ["", "Moving", "Text"]
    assert (deck / "part.tex").read_text().startswith(PART), "after Moving, in its file"
    assert sx.deck.notes(deck)[2]["notes"] == "Text notes"
    assert sx.deck.move_frame(deck, 3, 1) == ["Text", "", "Moving"]
    assert sx.deck.move_frame(deck, 1, 1) == ["Text", "", "Moving"]


def test_new_frames_take_notes(tmp_path):
    d = str(tmp_path / "talk")
    sx.deck.new(d, title="T", presenter="P", palette=["#8C1515", "#4D4F53"],
                slides=[{"title": "One", "body": ["a"], "notes": "Start slowly."}])
    sx.deck.add_frame(d, "Two", body="b", notes="Then faster")
    notes = {n["title"]: n["notes"] for n in sx.deck.notes(d)}
    assert notes["One"] == "Start slowly." and notes["Two"] == "Then faster"


def test_the_notes_variant(deck):
    name = variant(str(deck), "main.tex", "notes")
    src = (deck / name).read_text()
    assert name == "main-notes.tex"
    assert src.startswith("\\documentclass[aspectratio=169,handout]{beamer}\n\\setbeameroption{show notes}\n"), src


@pytest.mark.skipif(not TECTONIC, reason="needs tectonic")
def test_notes_pages_build(deck):
    sx.deck.set_notes(deck, 2, "Say hi")
    name = variant(str(deck), "main.tex", "notes")
    r = subprocess.run([TECTONIC, name], cwd=deck, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-2000:]
    assert os.path.exists(deck / "main-notes.pdf")
    if shutil.which("pdftotext"):
        text = subprocess.run(["pdftotext", str(deck / "main-notes.pdf"), "-"], capture_output=True, text=True).stdout
        assert "Say hi" in text
