"""The LaTeX cache shared by threads, frame workers and several processes: entries appear whole (written aside and
renamed into place), and a broken entry is typeset again instead of failing the figure."""
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

from splinx import tex

pytestmark = pytest.mark.skipif(not (shutil.which("tectonic") and shutil.which("pdftocairo")),
                                reason="needs tectonic and pdftocairo")

PACKAGE = str(Path(__file__).resolve().parents[1])
LABEL = r"$\int_0^1 x^2\,dx=\frac{1}{3}$"


@pytest.fixture
def cache(tmp_path, monkeypatch):
    monkeypatch.setattr(tex, "CACHE", tmp_path / "tex")
    tex._MEMO.clear()
    yield tmp_path / "tex"
    tex._MEMO.clear()


def run_all(scripts, cache_dir):
    """Start every script at once (each in its own Python process) and wait for them all → their stdouts."""
    env = dict(os.environ, SPLINX_TEX_CACHE=str(cache_dir), PYTHONPATH=PACKAGE)
    procs = [subprocess.Popen([sys.executable, "-c", s], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
             for s in scripts]
    outs = []
    for p in procs:
        out, err = p.communicate(timeout=300)
        assert p.returncode == 0, err
        outs.append(out)
    return outs


def test_processes_typesetting_the_same_label_at_once_agree(cache):
    script = ("import json, sys; from splinx.tex import render; "
              f"print(json.dumps([render({LABEL!r}, 10), render({LABEL!r}, 12)]))")
    outs = run_all([script] * 6, cache)
    assert len({o for o in outs}) == 1, "every process read the same whole pages"
    first = json.loads(outs[0])
    assert first[0]["paths"] and first[0]["width"] > 5
    # One entry per size, and nobody's scratch files left behind.
    assert sorted(p.suffix for p in cache.iterdir()) == [".svg", ".svg"]


def test_readers_never_see_a_partial_entry(cache):
    tex.render(LABEL, 10)
    entry = next(cache.glob("*.svg"))
    # Writers keep republishing the entry (as concurrent workers finishing the same label do) while readers parse it.
    writer = ("import os, shutil, sys; from pathlib import Path; from splinx import tex; "
              f"e = Path({str(entry)!r})\n"
              "for i in range(300):\n"
              "    part = e.with_name(f'{e.stem}-{os.getpid()}-{i}-w.svg'); shutil.copyfile(e, part); tex._publish(part, e)\n")
    reader = ("from pathlib import Path; from splinx import tex; "
              f"e = Path({str(entry)!r})\n"
              "bad = sum(tex._page(e) is None for _ in range(300))\n"
              "print(bad)\n")
    outs = run_all([writer, writer, reader, reader, reader], cache)
    assert [int(o) for o in outs[2:]] == [0, 0, 0]


@pytest.mark.parametrize("damage", ["truncated", "empty", "garbage"])
def test_a_broken_entry_is_typeset_again(cache, damage):
    good = tex.render(LABEL, 10)
    entry = next(cache.glob("*.svg"))
    text = entry.read_bytes()
    entry.write_bytes({"truncated": text[: len(text) // 2], "empty": b"", "garbage": b"\x00\xff not svg"}[damage])
    tex._MEMO.clear()
    assert tex.render(LABEL, 10) == good
    assert tex._page(entry) is not None, "the entry was repaired"


def test_the_baseline_is_texs_not_the_first_glyphs(cache):
    """An equation starting with a fraction (its numerator comes first) sits on the same baseline as one ending in it."""
    a, b = tex.render(r"$\frac{1}{2}x$", 10), tex.render(r"$x\frac{1}{2}$", 10)
    assert a["baseline"] == pytest.approx(b["baseline"], abs=0.2)
    assert a["baseline"] == pytest.approx(8.4, abs=0.2)
    # an entry from before the baseline was kept is typeset again
    entry = cache / f"{tex._cache_key(r'$x$', 10)}.svg"
    tex.render(r"$x$", 10)
    entry.write_text(entry.read_text().replace("data-baseline=", "data-old="))
    tex._MEMO.clear()
    tex.render(r"$x$", 10)
    assert tex._page(entry).get("data-baseline")


def test_a_failed_label_leaves_no_entry(cache):
    with pytest.raises(tex.LatexError):
        tex.render(r"$\frac{1}{$", 10)
    assert list(cache.iterdir()) == []


def test_live_labels_outside_the_equation_size_range_fall_back_to_outlines(monkeypatch):
    """A label animated below 0.5 pt (or above 2000 pt) must not become a live equation, which the app rejects."""
    from splinx import draw as sx

    sent = []

    class FakeSession:
        kind = "app"

        def queue(self, cmd, **params):
            sent.append(cmd)

    monkeypatch.setattr(sx, "session", lambda: FakeSession())
    monkeypatch.setattr(sx, "live", lambda: True)
    monkeypatch.setattr(sx, "render", lambda s, size: {"width": 10.0, "height": 8.0, "baseline": 6.0,
                                                       "paths": [("M0 0 L1 0 L1 1 Z", None)], "glyphs": [{"tag": None, "id": 0}]})
    sx.tex("O", 0, 0, 0.37)
    sx.tex("O", 0, 0, 12)
    sx.tex("O", 0, 0, 2500)
    assert sent == ["path.create", "equation.create", "path.create"]
