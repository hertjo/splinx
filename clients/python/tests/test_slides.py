"""Slides: ``sx.slide`` marks where a slide begins; ``Sequence.slides`` / ``Anim.slides`` list them with the frames a
presentation holds, and the app's timeline receives them with ``script.timeline.begin``."""
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.transitions import FadeIn, FadeOut, Sequence, _slide_frames, _slides_from_marks

from test_timeline import TimelineApp, live  # noqa: F401  (the fixture)


def dot(x=20):
    return lambda: sx.circle(x, 20, 6, fill="#0500b5", stroke=None)


def deck():
    a, b = dot(20), dot(60)
    q = Sequence()
    q.play(FadeIn(a), duration=1)              # before the first mark: slide 1
    q.slide("b")
    q.play(FadeIn(b), duration=2)
    q.slide("idle", loop=True)
    q.wait(1)
    q.slide("gone")
    q.play(FadeOut(a), FadeOut(b), duration=0.5)
    return q


def test_marks_split_the_sequence_into_slides():
    s = deck().slides
    assert [x["label"] for x in s] == ["Slide 1", "b", "idle", "gone"]
    assert [(x["start"], x["end"]) for x in s] == [(0, 1), (1, 3), (3, 4), (4, 4.5)]
    assert [x["loop"] for x in s] == [False, False, True, False]
    # the nearest frames at 30 fps over 4.5 s (135 frames, k at (k - 1) / 134 × 4.5 s)
    assert [(x["start_frame"], x["hold_frame"]) for x in s] == [(1, 31), (31, 90), (90, 120), (120, 135)]


def test_a_sequence_without_marks_has_no_slides():
    q = Sequence().play(FadeIn(dot()), duration=1)
    assert q.slides == []
    assert sx.Anim("plain", 100, 50, q).slides == []


def test_marks_at_the_start_together_and_at_the_end_make_no_empty_slides():
    q = Sequence().slide("first").slide("second").play(FadeIn(dot()), duration=1).slide("after the end")
    s = q.slides
    assert [(x["label"], x["start"], x["end"]) for x in s] == [("second", 0, 1)]


def test_only_marks_is_one_still_slide():
    q = Sequence().add(dot()).slide("still")
    assert [(x["label"], x["start_frame"], x["hold_frame"]) for x in q.slides] == [("still", 1, 1)]


def test_next_slide_is_slide():
    assert Sequence.next_slide is Sequence.slide
    assert sx.next_slide is sx.slide


def test_the_default_sequence_takes_marks():
    sx.sequence(reset=True)
    try:
        sx.play(FadeIn(dot()), duration=1)
        sx.next_slide("two", loop=True)
        sx.wait(1)
        assert [(x["label"], x["loop"]) for x in sx.sequence().slides] == [("Slide 1", False), ("two", True)]
    finally:
        sx.sequence(reset=True)


def test_anim_counts_frames_at_its_own_rate():
    a = sx.Anim("deck", 100, 50, deck(), fps=10)
    assert a.n_frames() == 45
    assert [(x["start_frame"], x["hold_frame"]) for x in a.slides] == [(1, 11), (11, 30), (30, 40), (40, 45)]
    assert a.slides_at(10)[-1]["hold_frame"] == 10


def test_anim_slides_for_a_scene_function():
    a = sx.Anim("fn", 100, 50, lambda t: None, duration=4, loop=False,
                slides=[2, {"at": 1, "label": "one", "loop": True}])
    s = a.slides
    assert [(x["label"], x["start"], x["end"], x["loop"]) for x in s] == [
        ("Slide 1", 0, 1, False), ("one", 1, 2, True), ("Slide 3", 2, 4, False)]
    with pytest.raises(ValueError):
        sx.Anim("bad", 10, 10, lambda t: None, slides=[-1])


def test_frames_of_a_looping_animation_wrap_onto_the_last_frame():
    s = _slide_frames([{"label": "a", "start": 0, "end": 2, "loop": False}], 60, 2, loop=True)
    assert (s[0]["start_frame"], s[0]["hold_frame"]) == (1, 60)
    assert _slides_from_marks([], 3) == []


def test_slides_go_to_the_app_with_the_timeline(live):  # noqa: F811
    app = TimelineApp(live)
    a = sx.Anim("deck", 100, 50, deck(), fps=4)
    n = a.preview()
    assert n == 18
    sent = app.begun["slides"]
    assert [(x["label"], x["hold_frame"], x["loop"]) for x in sent] == [
        ("Slide 1", 5, False), ("b", 12, False), ("idle", 16, True), ("gone", 18, False)]
    assert app.begun["segments"], "segments still sent"


def test_no_slides_key_without_marks(live):  # noqa: F811
    app = TimelineApp(live)
    sx.Anim("plain", 100, 50, Sequence().play(FadeIn(dot()), duration=1), fps=4).preview()
    assert "slides" not in app.begun


# ---------------------------------------------------------------- the HTML presentation
@pytest.fixture
def out(tmp_path, monkeypatch):
    monkeypatch.setattr(sx, "QUIET", True)
    return tmp_path


def _data(path):
    import json
    return json.loads(open(path[:-5] + ".json").read())


def test_web_slides_carry_the_slides_and_the_navigation(out):
    a = sx.Anim("deck", 100, 50, deck(), fps=10, out=str(out))
    path = a.web(slides=True)
    data = _data(path)
    assert [(s["label"], s["start"], s["end"], s["loop"]) for s in data["slides"]] == [
        ("Slide 1", 0, 1, False), ("b", 1, 3, False), ("idle", 3, 4, True), ("gone", 4, 4.5, False)]
    html = open(path).read()
    for key in ('"ArrowRight"', '"PageDown"', '"PageUp"', '"Home"', '"End"', '" "', 'requestFullscreen', '"b"',
                'get("slide")', "replaceState"):
        assert key in html, key
    assert "fetch(" not in html and "http" not in html.split("<script>")[1], "self-contained: works offline"


def test_web_without_marks_is_one_slide_and_plain_web_has_none(out):
    q = Sequence().play(FadeIn(dot()), duration=1)
    a = sx.Anim("one", 100, 50, q, out=str(out))
    assert [(s["start"], s["end"]) for s in _data(a.web(slides=True))["slides"]] == [(0, 1)]
    assert "slides" not in _data(a.web())


def _raster(seed, n=24):
    import numpy as np
    rng = np.random.default_rng(seed)
    return rng.integers(0, 255, (n, n, 3), dtype=np.uint8)


def test_web_keeps_images_once_each_as_data(out):
    import base64
    import io

    from PIL import Image
    fixed, moving = _raster(1), [_raster(2), _raster(3)]

    def scene(t):
        sx.image(fixed, 0, 0, 40, 40)                              # the same pixels every frame: stored once
        sx.image(moving[min(1, int(t * 2))], 50, 5 + 10 * t, 30, 30, smooth=True)   # two images, its box moving
        sx.circle(90, 25, 4, fill="#000000", stroke=None)

    path = sx.Anim("img", 100, 50, scene, duration=1, fps=6, loop=False, out=str(out)).web()
    data = _data(path)
    assert len(data["images"]) == 3 and data["smooth"] == [False, True, True]
    pic, mov, _ = data["slots"]
    assert pic == {"img": 0, "r": [0, 0, 40, 40]}
    assert mov["imgs"] == [1, 1, 1, 2, 2, 2] and len(mov["rs"]) == 6, "image stepped, its box interpolated"
    head, b64 = data["images"][0].split(",", 1)
    assert head == "data:image/png;base64"
    im = Image.open(io.BytesIO(base64.b64decode(b64)))
    assert im.size == (24, 24), "kept at its own size (the player scales it)"
    assert "drawImage" in open(path).read()


def test_web_images_shrink_to_the_cap(out, capsys):
    monkey = sx.QUIET
    sx.QUIET = False
    try:
        big = [_raster(s, 200) for s in range(3)]
        path = sx.Anim("big", 100, 50, lambda t: sx.image(big[min(2, int(t * 3))], 0, 0, 100, 50), duration=1, fps=3,
                       loop=False, out=str(out)).web(max_images_mb=0.1)
    finally:
        sx.QUIET = monkey
    import base64
    sizes = [len(base64.b64decode(u.split(",", 1)[1])) for u in _data(path)["images"]]
    assert len(sizes) == 3 and sum(sizes) <= 0.1e6
    assert "shrunk to fit" in capsys.readouterr().out


# ---------------------------------------------------------------- key frames as PDF pages
def _pages(path) -> int:
    import re
    return len(re.findall(rb"/Type\s*/Page(?![s\w])", open(path, "rb").read()))


def _bar_deck():
    """Three slides; slide k ends with k bars (each a fade-in), the bars side by side."""
    q = Sequence().background("#ffffff")
    for k in range(3):
        if k:
            q.slide()
        q.play(FadeIn(lambda k=k: sx.rect(10 + 30 * k, 10, 20, 30, fill="#0500b5", stroke=None)), duration=0.5)
    return q


@pytest.fixture
def engine(out):
    sx.use(Session())
    yield out
    sx.session().close()
    sx._S = None


def test_keyframes_is_one_pdf_with_a_page_per_slide(engine):
    import shutil
    import subprocess
    a = sx.Anim("bars", 100, 50, _bar_deck(), out=str(engine))
    path = a.keyframes()
    assert path == str(engine / "bars-keyframes.pdf") and _pages(path) == 3
    if shutil.which("pdftoppm"):
        import numpy as np
        from PIL import Image
        subprocess.run(["pdftoppm", "-r", "36", "-png", path, str(engine / "p")], check=True)
        bars = []
        for k in (1, 2, 3):
            im = np.asarray(Image.open(engine / f"p-{k}.png").convert("RGB")).astype(int)
            row = im[im.shape[0] * 25 // 50]
            blue = (row[:, 2] > 120) & (row[:, 0] < 60)
            bars.append(int(np.count_nonzero(np.diff(blue.astype(int)) == 1)))
        assert bars == [1, 2, 3], "page k shows slide k's end (k bars), each on its own page"


def test_keyframes_starts_moments_and_one_pdf_per_slide(engine):
    a = sx.Anim("bars", 100, 50, _bar_deck(), out=str(engine))
    assert _pages(a.keyframes(which="starts", path=str(engine / "s.pdf"))) == 3
    assert _pages(a.keyframes(which=[0.25, 1.5], path=str(engine / "m.pdf"))) == 2
    paths = a.keyframes(per_slide=True)
    assert [p.rsplit("/", 1)[1] for p in paths] == ["bars-slide-1.pdf", "bars-slide-2.pdf", "bars-slide-3.pdf"]
    assert all(_pages(p) == 1 for p in paths)
    with pytest.raises(ValueError):
        a.keyframes(which="middles")
    with pytest.raises(ValueError):
        a.keyframes(which=[99])


def test_an_add_right_after_a_mark_warns():
    q = Sequence().play(FadeIn(dot()), duration=1).slide().add(dot(40)).wait(1)
    with pytest.warns(UserWarning, match="slide before's last frame"):
        q.slides


# ---------------------------------------------------------------- Beamer
# A deck's \janim (and \janimh) as Beamer decks define it: a dense animation prefix-1 … prefix-n; the PDF steps
# through the key frames only (a list ending in n), the handout shows frame n.
JANIM = r"""\usepackage{pgffor}
\makeatletter
\newcommand{\herter@keys}[4]{\xdef\herter@animframe{\insertframenumber}%
  \foreach[count=\j]\k in{#4}{\ifnum\k=#3\relax\only<\j-|handout:1>{#1{#2-\k}}\else\only<\j|handout:0>{#1{#2-\k}}\fi}}
\newcommand{\janim}[5][\linewidth]{\herter@keys{\includegraphics[width=#1]}{#2}{#3}{#5}}
\newcommand{\janimh}[5][\textheight]{\herter@keys{\includegraphics[height=#1]}{#2}{#3}{#5}}
\makeatother
"""


def test_beamer_writes_frames_the_call_and_the_manifest(engine):
    import json
    a = sx.Anim("bars", 100, 50, _bar_deck(), fps=10, out=str(engine))
    m = a.beamer(str(engine / "figs"), "bars")
    figs = engine / "figs"
    assert sorted(p.name for p in figs.glob("bars-*.pdf")) == sorted(f"bars-{k}.pdf" for k in range(1, 16))
    assert m["frames"] == 15 and m["keyframes"] == [1, 6, 10, 15] and m["stops"] == [6, 10]
    assert m["janim"] == r"\janim[\linewidth]{figs/bars}{15}{10 stops=6,10}{1,6,10,15}"
    assert m["variant"] == r"\janim[\linewidth]{figs/bars}{15}{10 stops=6,10}{6,10,15}"
    tex = (figs / "bars-slides.tex").read_text()
    assert m["janim"] + "%\n" in tex and "% " + m["variant"] in tex
    assert json.loads((figs / "bars.slides.json").read_text())["slides"][1]["hold_frame"] == 10


def test_beamer_options(engine):
    a = sx.Anim("bars", 100, 50, _bar_deck(), fps=10, out=str(engine))
    m = a.beamer(str(engine / "art"), "b2", height="4.6cm", overlays="slides", stops=False, tex_dir="figs/x", fps=4)
    assert m["janim"] == r"\janimh[4.6cm]{figs/x/b2}{6}{4}{3,4,6}"
    assert a.beamer(str(engine / "art"), "b3", height=True, fps=4)["janim"].startswith(r"\janimh[\textheight]{art/b3}")
    with pytest.raises(ValueError):
        a.beamer(str(engine / "art"), "has space")
    with pytest.raises(ValueError):
        a.beamer(str(engine / "art"), "b", overlays="every")


def test_beamer_output_compiles_with_the_macro(engine):
    import shutil
    import subprocess
    if not shutil.which("tectonic"):
        pytest.skip("needs tectonic")
    sx.Anim("bars", 100, 50, _bar_deck(), fps=10, out=str(engine)).beamer(str(engine / "figs"), "bars")
    (engine / "deck.tex").write_text("\\documentclass[aspectratio=169]{beamer}\n" + JANIM + "\\begin{document}\n"
                                     "\\begin{frame}{Bars}\\input{figs/bars-slides}\\end{frame}\n\\end{document}\n")
    r = subprocess.run(["tectonic", "deck.tex"], cwd=engine, capture_output=True, text=True)
    if r.returncode and "network" in (r.stderr + r.stdout).lower():
        pytest.skip("tectonic can't fetch its bundle")
    assert r.returncode == 0, r.stderr[-2000:]
    if shutil.which("pdfinfo"):  # TeX writes compressed object streams: ask poppler
        info = subprocess.run(["pdfinfo", str(engine / "deck.pdf")], capture_output=True, text=True).stdout
        assert "Pages:           4" in info, "one overlay per key frame"


# ---------------------------------------------------------------- python -m splinx slides
def test_slides_command_writes_the_presentation(tmp_path):
    import json
    import os
    import subprocess
    import sys
    script = tmp_path / "talk.py"
    script.write_text("from splinx import draw as sx\n"
                      "for k in range(3):\n"
                      "    if k:\n        sx.slide(f'bar {k + 1}')\n"
                      "    sx.play(sx.FadeIn(lambda k=k: sx.rect(10 + 30 * k, 10, 20, 30, fill='#0500b5', stroke=None)),"
                      " duration=0.5)\n"
                      "sx.Anim('talk', 100, 50, fps=10).mp4()\n")
    env = dict(os.environ, SPLINX_PORT="1", SPLINX_LIVE="1")  # dropped: never looks for an app
    env["PYTHONPATH"] = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    run = lambda *a: subprocess.run([sys.executable, "-m", "splinx", "slides", str(script), *a], capture_output=True,
                                    text=True, env=env, cwd=tmp_path)
    r = run("--html", "--pdf", "--beamer", "deck/figs", "--workers", "1")
    assert r.returncode == 0, r.stderr
    assert "talk: 3 slides, 1.5 s" in r.stdout and "bar 3" in r.stdout and "@@splinx" not in r.stdout
    data = json.loads((tmp_path / "talk.json").read_text())
    assert [s["label"] for s in data["slides"]] == ["Slide 1", "bar 2", "bar 3"]
    assert _pages(tmp_path / "talk-keyframes.pdf") == 3
    tex = (tmp_path / "deck/figs/talk-slides.tex").read_text()
    assert r"\janim[\linewidth]{figs/talk}{15}{10 stops=6,10}{1,6,10,15}" in tex
    assert (tmp_path / "deck/figs/talk-15.pdf").exists() and (tmp_path / "deck/figs/talk.slides.json").exists()
    assert not (tmp_path / "figs").exists(), "the script's own mp4 isn't written"
    r = run("--pdf", "out.pdf", "--out", "elsewhere")
    assert r.returncode == 0, r.stderr
    assert (tmp_path / "out.pdf").exists() and not (tmp_path / "elsewhere").exists(), "only what was asked for"


def test_a_looping_slide_shows_the_middle_of_its_loop(engine):
    a = sx.Anim("deck", 100, 50, deck(), fps=10, out=str(engine))
    assert [t for _, t in a._slide_times("ends")] == [1, 3, 3.5, 4.5], "its end is where it began"
    assert [t for _, t in a._slide_times("starts")] == [0, 1, 3, 4]
    m = a.beamer(str(engine / "figs"), "deck")
    assert m["keyframes"] == [1, 11, 30, 35, 45] and m["stops"] == [11, 30, 40]
    last = sx.Anim("lastloop", 100, 50, Sequence().play(FadeIn(dot()), duration=1).slide(loop=True)
                   .play(FadeOut(dot()), duration=1), fps=10, out=str(engine))
    assert last.beamer(str(engine / "figs"), "lastloop", overlays="slides")["keyframes"] == [11, 16, 20], \
        "ends with frame n all the same"


def test_the_example_lecture_has_five_slides(tmp_path):
    import os
    import subprocess
    import sys
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    env = dict(os.environ, PYTHONPATH=here)
    env.pop("SPLINX_PORT", None)
    r = subprocess.run([sys.executable, "-m", "splinx", "slides", os.path.join(here, "examples/anim/slides.py"), "--pdf",
                        str(tmp_path / "talk.pdf")], capture_output=True, text=True, env=env, cwd=tmp_path)
    assert r.returncode == 0, r.stderr[-2000:]
    assert "slides: 5 slides" in r.stdout and "displacement" in r.stdout and "(loops)" in r.stdout
    assert _pages(tmp_path / "talk.pdf") == 5
