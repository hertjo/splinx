"""Incremental frames (unchanged frames are not sent) and contact sheets."""
import numpy as np
import pytest
from PIL import Image

from splinx import Session
from splinx import draw as sx


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def wave(shift):
    def frame(k):
        x = np.linspace(0, 1, 50)
        sx.poly(np.c_[10 + 180 * x, 50 + 20 * np.sin(6 * x + k + shift)], stroke="#000000", fill=None)
    return frame


def test_unchanged_frames_are_skipped_and_changed_ones_redrawn(engine, capsys):
    sx.frames("w", 6, 200, 100, wave(0))
    assert "6 drawn" in capsys.readouterr().out
    mtimes = {p.name: p.stat().st_mtime_ns for p in engine.glob("*.pdf")}
    sent = sx.session().requests
    sx.frames("w", 6, 200, 100, wave(0))
    out = capsys.readouterr().out
    assert "0 drawn, 6 unchanged" in out, out
    assert sx.session().requests == sent, "nothing reached the engine"
    assert {p.name: p.stat().st_mtime_ns for p in engine.glob("*.pdf")} == mtimes
    sx.frames("w", 6, 200, 100, wave(0.5))
    assert "6 drawn" in capsys.readouterr().out


def test_a_deleted_pdf_is_drawn_again(engine, capsys):
    sx.frames("w", 3, 200, 100, wave(0))
    (engine / "w-2.pdf").unlink()
    sx.frames("w", 3, 200, 100, wave(0))
    assert "1 drawn, 2 unchanged" in capsys.readouterr().out
    assert (engine / "w-2.pdf").exists()


def test_incremental_can_be_turned_off(engine, capsys):
    sx.frames("w", 2, 200, 100, wave(0))
    sx.INCREMENTAL = False
    try:
        sx.frames("w", 2, 200, 100, wave(0))
    finally:
        sx.INCREMENTAL = True
    assert capsys.readouterr().out.count("2 drawn") == 2


def test_quiet_prints_nothing(engine, capsys):
    sx.QUIET = True
    try:
        sx.frames("w", 2, 200, 100, wave(0))
    finally:
        sx.QUIET = False
    assert capsys.readouterr().out == ""


def test_sheet_tiles_first_middle_and_last(engine):
    sx.frames("w", 9, 200, 100, wave(0))
    path = sx.sheet("w", dpi=36)
    im = Image.open(path)
    tile_w = round(200 / 72 * 36)
    assert im.width >= 3 * tile_w, im.size
    path2 = sx.sheet("w", frames=[2, -1], dpi=36, cols=1, path=str(engine / "two.png"))
    assert Image.open(path2).height > Image.open(path2).width
    with pytest.raises(FileNotFoundError):
        sx.sheet("nothing")
