"""sx.check(): layout problems reported as text, from what the drawing calls recorded."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield
    sx.session().close()
    sx._S = None


def report(draw, W=200, H=100, **opts):
    out = {}

    def run():
        draw()
        out["msgs"] = sx.check(**opts)

    sx.single("c", W, H, run)
    return out["msgs"]


def kinds(msgs):
    return sorted({m.split(":")[0] for m in msgs})


def test_a_clean_figure_reports_nothing():
    def draw():
        sx.poly([[10, 80], [190, 80]], stroke="#000000", fill=None)
        sx.tex(r"$x$", 20, 30, 9)
        sx.tex(r"$y$", 150, 30, 9)
    assert report(draw) == []


def test_overlapping_labels():
    def draw():
        sx.tex(r"first label", 20, 30, 9)
        sx.tex(r"second label", 30, 32, 9)
    msgs = report(draw)
    assert kinds(msgs) == ["overlap"], msgs
    assert "first label" in msgs[0] and "second label" in msgs[0]
    assert "test_check.py:" in msgs[0], "names the drawing lines"


def test_labels_off_the_canvas():
    def draw():
        sx.tex(r"too far right", 170, 30, 9)
        sx.tex(r"above", 20, 2, 9)
    msgs = report(draw)
    assert kinds(msgs) == ["off-canvas"], msgs
    assert any("right edge" in m for m in msgs) and any("top edge" in m for m in msgs)


def test_a_curve_through_a_label():
    def draw():
        x = np.linspace(0, 200, 100)
        sx.poly(np.c_[x, 30 - 3 * np.sin(x / 10)], stroke="#0500b5", fill=None)
        sx.tex(r"$f(x)$", 90, 32, 9)
    msgs = report(draw)
    assert kinds(msgs) == ["crossed"], msgs
    assert report(draw, lines=False) == []


def test_a_label_on_its_backing_covers_lines_drawn_before_it():
    x = np.linspace(0, 200, 100)
    curve = lambda: sx.poly(np.c_[x, 30 - 3 * np.sin(x / 10)], stroke="#0500b5", fill=None)  # noqa: E731

    def under():
        curve()
        sx.tex(r"$f(x)$", 90, 32, 9, bg="#ffffff")
    assert report(under) == []

    def over():
        sx.tex(r"$f(x)$", 90, 32, 9, bg="#ffffff")
        curve()
    assert kinds(report(over)) == ["crossed"]


def test_small_labels_at_the_shown_size():
    def draw():
        sx.tex(r"small", 20, 30, 6)
    assert report(draw) == []
    msgs = report(draw, scale=0.5)
    assert kinds(msgs) == ["tiny"] and "3.0 pt as shown" in msgs[0], msgs


def test_an_empty_figure():
    assert report(lambda: None) == ["empty: nothing was drawn"]


def test_frames_report_each_distinct_issue_once_with_its_frames(capsys):
    def frame(k):
        sx.tex(r"label", 20, 30, 9)
        if k >= 3:
            sx.tex(r"label", 22, 31, 9)

    issues = sx.frames("f", 5, 200, 100, frame, workers=2, check=True)
    assert [k for k, ms in sorted(issues.items()) if ms] == [3, 4, 5]
    out = capsys.readouterr().out
    assert "check f: 1 issue" in out and "[frames 3-5]" in out, out


def test_a_label_partly_over_a_shape():
    def draw():
        sx.rect(100, 40, 40, 60, fill="#3B5BDB", stroke=None)   # a bar
        sx.text("legend", 85, 50, 10)                          # half over it
    msgs = report(draw)
    assert kinds(msgs) == ["covered"], msgs


def test_a_label_inside_its_box_or_over_a_backdrop_is_fine():
    def draw():
        sx.rect(0, 0, 200, 100, fill="#F5F5FA", stroke=None)   # backdrop
        sx.rect(40, 30, 120, 40, fill="#DDEFFA", stroke=None)  # a box
        sx.text("label", 80, 55, 10)                           # its label, inside
    assert report(draw) == []


def test_a_backdrop_hides_the_lines_and_shapes_drawn_before_it():
    x = np.linspace(0, 200, 100)
    key = lambda: sx.legend([("data", "#3B5BDB", "line"), ("fit", "#212529", "dash")], 60, 40)  # noqa: E731

    def under():
        sx.rect(50, 20, 120, 60, fill="#DDEFFA", stroke=None)                       # a band partly under the key
        sx.poly(np.c_[x, 37 + 0 * x], stroke="#CCCCCC", fill=None)                  # a grid line through it
        sx.backdrop(key, pad=3)
        key()
    assert report(under) == []

    def over():
        sx.backdrop(key, pad=3)
        key()
        sx.poly(np.c_[x, 37 + 0 * x], stroke="#CCCCCC", fill=None)                  # drawn after: on top
    assert kinds(report(over)) == ["crossed"]


def test_a_label_among_scattered_dots_is_judged_by_the_dots_it_touches():
    """A scatter used to be one box for the check, so any label inside the box round all its dots was 'covered'."""
    def draw():
        sx.dots(np.array([[20.0, 20.0], [100.0, 80.0]]), r=2)
        sx.tex("between the dots", 70, 50, 7)          # reaches past the box round the dots, touches none

    assert report(draw) == []

    def touching():
        sx.dots(np.array([[20.0, 20.0], [64.0, 47.0]]), r=4)
        sx.tex("on a dot", 60, 50, 7)

    assert kinds(report(touching)) == ["covered"]


# ---------------------------------------------------------------- the engine's check (View › Check Layout)

def test_check_layout_finds_faults_in_the_documents_own_objects():
    """sx.check_layout() checks the open document in the engine: objects made by engine commands count too, and
    lines are measured against the glyphs."""
    def draw():
        s = sx.session()
        s.ex("text.create", x=20, y=40, text="Alpha", size=12)
        s.ex("text.create", x=24, y=42, text="Beta", size=12)
        s.ex("text.create", x=20, y=80, text="fine print", size=3)
        out["issues"] = sx.check_layout()
        out["msgs"] = sx.check(engine=True)

    out = {}
    sx.single("c", 200, 100, draw)
    kinds_found = [i["kind"] for i in out["issues"]]
    assert kinds_found == ["overlap", "tiny"], out["issues"]
    assert all(set(i) >= {"kind", "message", "ids", "bounds"} for i in out["issues"])
    assert out["msgs"][0].startswith("overlap: text 'Alpha' and 'Beta' overlap by")
    assert out["msgs"][1] == "tiny: text 'fine print' is 3.0 pt (min 4.5)"


def test_check_layout_honours_lint_ok_ids_and_scale():
    from splinx import check

    def draw():
        s = sx.session()
        t = s.ex("text.create", x=20, y=50, text="Struck through", size=12)["id"]
        line = s.ex("path.create", anchors=[{"x": 10, "y": 46}, {"x": 190, "y": 46}],
                    appearance={"fill": None, "stroke": "#000000", "width": 1})["id"]
        out["crossed"] = [i["kind"] for i in sx.check_layout(ids=[t])]
        out["ids"] = sx.check_layout()[0]["ids"]
        out["other"] = sx.check_layout(ids=[s.ex("text.create", x=20, y=90, text="else", size=12)["id"]])
        out["small"] = [i["kind"] for i in sx.check_layout(min_pt=7, scale=0.5)]
        s.ex("attributes.set", ids=[line], note="lint-ok: strikes it out")
        out["after"] = check.engine_issues(s)
        out["t"], out["line"] = t, line

    out = {}
    sx.single("c", 200, 100, draw)
    assert out["crossed"] == ["crossed"]
    assert out["ids"] == [out["t"], out["line"]]
    assert out["other"] == []
    assert out["small"] == ["crossed", "tiny", "tiny"], "12 pt shown at half size is 6 pt"
    assert out["after"] == []
    assert check.format_issue({"kind": "tiny", "message": "m", "lines": [12, 0]}) == "tiny: m (line 12)"


def test_check_layout_sees_text_drawn_as_outlines():
    """sx.text and sx.tex outside the app draw glyph outlines; they tag those paths with their text, so the engine
    checks them as labels: overlaps by glyph, named by their text, and one label in several colours is one label."""
    from splinx import plaintext

    def draw():
        s = sx.session()
        plaintext.text("Alpha", 20, 40, 12)
        plaintext.text("Beta", 24, 42, 12)
        sx.tex(r"$x^2$", 120, 40, 12, colors={"x": "#c0392b"})
        sx.tex(r"$e^{i\pi}$", 20, 85, 12)
        line = s.ex("path.create", anchors=[{"x": 10, "y": 81}, {"x": 60, "y": 81}],
                    appearance={"fill": None, "stroke": "#000000", "width": 1})["id"]
        out["issues"] = sx.check_layout()
        out["line"] = line

    out = {}
    sx.single("c", 200, 100, draw)
    msgs = [check_msg["message"] for check_msg in out["issues"]]
    assert [i["kind"] for i in out["issues"]] == ["overlap", "crossed"], msgs
    assert "'Alpha' and 'Beta'" in msgs[0]
    assert r"'$e^{i\pi}$'" in msgs[1] and out["issues"][1]["ids"][1] == out["line"]
