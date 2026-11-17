"""Figures written as TikZ through the engine's ``file.exportTikz`` (``sx.export_tikz``)."""
import shutil

import pytest

from splinx import Session, find_cli
from splinx import draw as sx


def _cli():
    try:
        return find_cli()
    except FileNotFoundError:
        return None


pytestmark = pytest.mark.skipif(not _cli(), reason="needs splinx-cli")


@pytest.fixture
def session(monkeypatch, tmp_path):
    monkeypatch.setenv("SPLINX_SUPPORT_DIR", str(tmp_path))
    s = Session()
    s.ex("file.new", width=400, height=300)
    monkeypatch.setattr(sx, "_S", s)
    yield s
    s.close()


def test_export_tikz_returns_and_writes_the_code(session, tmp_path):
    session.ex("shape.rectangle", x=10, y=20, width=100, height=50)
    session.ex("paint.setFill", color="#ff0000")
    session.ex("paint.setStroke", none=True)
    r = sx.export_tikz(units="pt")
    assert r["text"].startswith("% ") and "\\documentclass[tikz, border=0pt]{standalone}" in r["text"]
    assert "\\fill[red] (10,230) rectangle (110,280);" in r["text"]
    bare = sx.export_tikz(standalone=False, decimals=3)["text"]
    assert "documentclass" not in bare and "\\begin{tikzpicture}\n" in bare
    out = tmp_path / "figure.tex"
    w = sx.export_tikz(str(out))
    assert w["path"] == str(out) and "\\fill[red] (0.35,8.11) rectangle (3.88,9.88);" in out.read_text()


@pytest.mark.skipif(not shutil.which("tectonic"), reason="needs tectonic")
def test_exported_code_imports_back(session):
    session.ex("shape.ellipse", x=100, y=100, width=80, height=80)
    session.ex("paint.setFill", color="#7c8cff")
    code = sx.export_tikz()["text"]
    fig = sx.tikz(code, 0, 0, labels="outlines")
    assert fig.result["paths"] >= 1
