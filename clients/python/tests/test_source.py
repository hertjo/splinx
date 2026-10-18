"""Objects remember the script line that drew them (`source` on create requests): the line itself, the script's
lines that called the code that drew it, and for captured drawings the line that first drew them."""
import json
import os
import subprocess
import sys
import textwrap
import time
from pathlib import Path

from splinx import client
from splinx import draw as sx

PACKAGE = str(Path(__file__).resolve().parents[1])

SCRIPT = '''\
import json
from splinx import draw as sx

s = sx.session()
s.ex("file.new", width=200, height=200)


def petal(x):
    return sx.circle(x, 50, 10)


a = petal(20)
b = petal(60)
c = sx.poly([(0, 0), (50, 50)])
D = sx.capture(lambda: sx.rect(10, 10, 20, 20))
s.flush()
D()
s.flush()
d = (s.ex("document.objectsOf", line=15)["ids"] or [0])[-1]
out = {k: s.ex("document.sourceOf", id=h.id) for k, h in (("a", a), ("b", b), ("c", c))}
out["d"] = s.ex("document.sourceOf", id=d) if d else None
out["lines"] = s.ex("document.sourceLines")["lines"]
out["of9"] = s.ex("document.objectsOf", line=9)["count"]
print(json.dumps(out))
'''


def run(script, tmp_path, **env):
    path = tmp_path / "fig.py"
    path.write_text(script)
    e = {**os.environ, "PYTHONPATH": PACKAGE, **env}
    e.pop("SPLINX_PORT", None)
    r = subprocess.run([sys.executable, str(path)], cwd=tmp_path, env=e, capture_output=True, text=True, timeout=120)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout.strip().splitlines()[-1])


def test_objects_know_the_lines_that_drew_them(tmp_path):
    out = run(SCRIPT, tmp_path, SPLINX_SOURCE="1")
    # The helper's line first, then the line that called it.
    assert (out["a"]["line"], out["a"]["lines"]) == (9, [9, 12])
    assert out["b"]["lines"] == [9, 13]
    assert (out["c"]["line"], out["c"]["lines"]) == (14, [14])
    assert out["a"]["file"] is None, "the script itself: no file"
    # A captured drawing drawn later keeps the line that drew it.
    assert out["d"]["line"] == 15, out["d"]
    assert out["of9"] == 2
    assert dict(map(tuple, out["lines"])) == {9: 2, 12: 1, 13: 1, 14: 1, 15: 1}


def test_headless_runs_send_no_sources_unless_asked(tmp_path):
    out = run(SCRIPT, tmp_path, SPLINX_SOURCE="")
    assert out["a"] is None and out["lines"] == []


def test_without_a_script_the_innermost_file_is_named(monkeypatch):
    # No frame in the script that ran (an interactive session): the innermost caller's file and line.
    monkeypatch.setattr(sys.modules["__main__"], "__file__", None, raising=False)
    src = client.source()
    assert src["file"].endswith("test_source.py") and src["line"] > 0


def test_one_call_site_one_source_object():
    srcs = [client.source() for _ in range(3)]
    assert srcs[0] is srcs[1] is srcs[2]


def test_finding_the_line_is_cheap():
    def deep(n):
        if n:
            return deep(n - 1)
        t = time.perf_counter()
        for _ in range(2000):
            client._site()
        return time.perf_counter() - t
    # 2000 shapes 25 frames deep: well under a millisecond each (about 2 µs here).
    assert deep(25) < 0.2
