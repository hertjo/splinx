"""SVG Interactivity from Python: event handlers and a title on an object, linked scripts, in the SVG export."""
import base64

from splinx import draw as sx


def test_events_title_and_scripts_reach_the_svg(tmp_path):
    with sx.doc("interactive", 200, 100, out=str(tmp_path)):
        s = sx.session()
        r = sx.rect(20, 20, 60, 40, fill="#3B5BDB")
        sx.interactive(r, title="Sample A", click="highlight(evt)", onmouseout=None)
        sx.svg_scripts("figure.js")
        info = s.ex("svg.interactivity", id=r.id)
        assert info["events"] == {"onclick": "highlight(evt)"}
        assert (info["title"], info["scripts"]) == ("Sample A", ["figure.js"])
        svg = base64.b64decode(s.ex("document.export", format="svg")["dataBase64"]).decode()
        assert '<g onclick="highlight(evt)">' in svg and "<title>Sample A</title>" in svg
        assert 'xlink:href="figure.js"' in svg
