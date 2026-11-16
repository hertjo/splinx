"""TikZ figures placed through the engine's ``file.importTikz`` (``sx.tikz``)."""
import shutil

import pytest

from splinx import SplinxError, Session, find_cli
from splinx import draw as sx


def _cli():
    try:
        return find_cli()
    except FileNotFoundError:
        return None


pytestmark = pytest.mark.skipif(not (shutil.which("tectonic") and _cli()), reason="needs tectonic and splinx-cli")

FIGURE = r"""\begin{tikzpicture}
  \fill[red] (0,0) circle (1);
  \draw[blue, dashed, ->] (1.5,0) -- (4,1);
  \node at (2,-1) {$x^2$};
\end{tikzpicture}"""


@pytest.fixture
def session(monkeypatch, tmp_path):
    monkeypatch.setenv("SPLINX_SUPPORT_DIR", str(tmp_path))
    s = Session()
    s.ex("file.new", width=400, height=300)
    monkeypatch.setattr(sx, "_S", s)
    yield s
    s.close()


def _find(node, id_):
    if node.get("id") == id_:
        return node
    for c in node.get("kind", {}).get("children", []):
        hit = _find(c, id_)
        if hit:
            return hit
    return None


def _paths(node, out):
    kind = node.get("kind", {})
    if "path" in kind:
        out.append(node)
    for c in kind.get("children", []):
        _paths(c, out)
    return out


def _hex(paint):
    """An RGB or grey solid paint as #RRGGBB (TeX paints black text as grey)."""
    c = (paint or {}).get("color")
    if not c:
        return None
    if c.get("model") == "gray":
        v = round((1 - float(c.get("k", 0))) * 255)
        return f"#{v:02X}{v:02X}{v:02X}"
    return "#" + "".join(f"{round(float(c.get(k, 0)) * 255):02X}" for k in ("r", "g", "b"))


def _paint(node, what):
    for it in node.get("appearance", {}).get("items", []):
        if it.get("kind") == what:
            return _hex(it.get("paint"))
    return None


def test_tikz_places_the_figure_as_editable_paths(session):
    p = sx.tikz(FIGURE, 10, 20, w=200, labels="outlines")
    r = p.result
    assert r["bounds"][:3] == pytest.approx([10, 20, 200])
    assert r["paths"] == 4 and all("downloaded" in w for w in r["warnings"])
    assert p.id == r["id"]
    doc = session.ex("document.json")
    group = next(g for g in (_find(layer, p.id) for layer in doc["layers"]) if g)
    assert group["name"] == "TikZ figure"
    paths = _paths(group, [])
    assert [(_paint(n, "fill"), _paint(n, "stroke")) for n in paths] == [
        ("#FF0000", None), (None, "#0000FF"), (None, "#0000FF"), ("#000000", None)]
    assert paths[3]["name"] == "Text"
    # Its natural size: 1 TikZ pt is 1 pt (a 2 cm disc and a line to 4 cm, about 143 pt with half the line's width).
    natural = sx.tikz(FIGURE, 0, 0, labels="outlines").result
    assert natural["width"] == pytest.approx(5 * 72.27 / 2.54 + 0.2, abs=0.6)


def test_tikz_errors_name_the_line(session):
    with pytest.raises(SplinxError, match="line 2: Undefined control sequence"):
        sx.tikz("\\begin{tikzpicture}\n\\drwa (0,0) circle (1);\n\\end{tikzpicture}", 0, 0).result


def test_labels_come_in_as_type_and_live_equations(session):
    fig = sx.tikz(r"\begin{tikzpicture}\node[draw] at (0,0) {input layer}; \node at (2,0) {$x^2$};\end{tikzpicture}", 0, 0)
    counts = fig.result["labels"]
    assert counts["equations"] >= 1 and counts["text"] + counts["equations"] == 2
    eqs = session.ex("equation.list")
    assert any(e["latex"] == "$x^2$" for e in eqs)


def test_a_figure_updates_in_place(session):
    fig = sx.tikz(r"\draw (0,0) rectangle (2,1);", 50, 60, labels="outlines")
    first = session.ex("tikz.inspect", id=fig.id)
    assert first["code"] == r"\draw (0,0) rectangle (2,1);"
    fid = fig.id
    fig.code = r"\draw[red] (0,0) rectangle (4,1);"
    after = session.ex("tikz.inspect", id=fig.id)
    assert fig.id == fid and after["code"] == fig.code
    assert after["center"] == pytest.approx(first["center"])
    assert after["size"][0] > first["size"][0] * 1.8
    # replace= does the same from a new call, keeping the top-left corner when asked.
    again = sx.tikz(r"\draw[blue] (0,0) circle (1);", replace=fig)
    assert again is fig and fig.result["id"] == fid
    fig.update(anchor="topLeft", code=r"\draw (0,0) -- (1,1);")
    assert session.ex("tikz.inspect", id=fid)["code"] == r"\draw (0,0) -- (1,1);"
    ex = sx.tikz_examples()
    assert "transformer" in ex and r"\begin{tikzpicture}" in ex["transformer"]
