"""Script parameters (sx.param / sx.color): defaults, overrides from $SPLINX_PARAMS, and the report to the app."""
import json

import pytest

from splinx import Session
from splinx import draw as sx
from splinx import params as P


@pytest.fixture
def fresh(monkeypatch, tmp_path):
    monkeypatch.delenv("SPLINX_PORT", raising=False)
    monkeypatch.delenv("SPLINX_LIVE", raising=False)
    monkeypatch.delenv("SPLINX_PARAMS", raising=False)
    monkeypatch.setattr(sx, "_S", None)
    monkeypatch.setattr(sx, "OUT", str(tmp_path))
    monkeypatch.setattr(sx, "QUIET", True)
    P.set_overrides(None)
    yield monkeypatch
    P.set_overrides(None)
    P._REPORT["session"] = None
    if isinstance(sx._S, Session):
        sx._S.close()
    sx._S = None


def test_defaults_and_kinds(fresh):
    assert sx.param("n", 3, 1, 12) == 3
    assert sx.param("damping", 0.12, 0, 0.5, step=0.01) == 0.12
    assert sx.param("grid", True) is True
    assert sx.param("curve", ["sin", "cos"]) == "sin"
    assert sx.param("mode", "b", options=["a", "b"]) == "b"
    assert sx.color("ink", "#3B5BDB") == "#3b5bdb"
    assert sx.color("short", "#abc") == "#aabbcc"
    specs = {s["name"]: s for s in P.params()}
    assert [s["name"] for s in P.params()] == ["n", "damping", "grid", "curve", "mode", "ink", "short"], "declaration order"
    assert specs["n"] == {"name": "n", "kind": "int", "min": 1, "max": 12, "step": 1, "default": 3, "value": 3}
    assert specs["damping"]["kind"] == "number" and specs["damping"]["step"] == 0.01
    assert specs["grid"]["kind"] == "bool"
    assert specs["curve"] == {"name": "curve", "kind": "choice", "options": ["sin", "cos"], "default": "sin", "value": "sin"}
    assert specs["ink"]["kind"] == "color"


def test_ranges_default_around_the_value(fresh):
    sx.param("a", 5.0)
    sx.param("b", -2.0)
    sx.param("c", 0)
    s = {x["name"]: x for x in P.params()}
    assert (s["a"]["min"], s["a"]["max"]) == (0.0, 10.0)
    assert (s["b"]["min"], s["b"]["max"]) == (-4.0, 4.0)
    assert (s["c"]["min"], s["c"]["max"]) == (0, 10)


def test_bad_declarations_say_so(fresh):
    with pytest.raises(ValueError):
        sx.param("", 1)
    with pytest.raises(ValueError):
        sx.param("x", 1.0, 2, 1)
    with pytest.raises(TypeError):
        sx.param("x", object())
    with pytest.raises(ValueError):
        sx.param("x", [], kind="choice")
    with pytest.raises(ValueError):
        sx.color("x", "blue")
    with pytest.raises(ValueError):
        sx.param("x", 1, kind="slider")


def test_overrides_from_the_environment(fresh):
    fresh.setenv("SPLINX_PARAMS", json.dumps({"n": 7.6, "grid": False, "curve": "cos", "ink": "#FF0000", "d": 9}))
    P.set_overrides(None)
    assert sx.param("n", 3, 1, 12) == 8, "rounded for an int slider"
    assert sx.param("grid", True) is False
    assert sx.param("curve", ["sin", "cos"]) == "cos"
    assert sx.color("ink", "#000000") == "#ff0000"
    assert sx.param("d", 0.5, 0, 1) == 1.0, "clamped to the range"
    s = {x["name"]: x for x in P.params()}
    assert s["n"]["value"] == 8 and s["n"]["default"] == 3, "the report has both"


def test_wrong_overrides_are_ignored(fresh):
    P.set_overrides({"n": "many", "grid": 1, "curve": "tan", "ink": "red", "x": float("nan")})
    assert sx.param("n", 3, 1, 12) == 3
    assert sx.param("grid", True) is True
    assert sx.param("curve", ["sin", "cos"]) == "sin"
    assert sx.color("ink", "#000000") == "#000000"
    assert sx.param("x", 0.5) == 0.5


def test_overrides_from_a_file(fresh, tmp_path):
    f = tmp_path / "p.json"
    f.write_text(json.dumps({"n": 2}))
    fresh.setenv("SPLINX_PARAMS", str(f))
    P.set_overrides(None)
    assert sx.param("n", 3, 1, 12) == 2
    fresh.setenv("SPLINX_PARAMS", "[1, 2]")
    P.set_overrides(None)
    with pytest.raises(ValueError, match="JSON object"):
        sx.param("n", 3)


class FakeApp:
    """Stands in for the app's session: records the raw requests the hooks send."""

    def __init__(self):
        self.hooks = []
        self.sent = []

    def _send(self, method, params):
        self.sent.append((method, json.loads(json.dumps(params))))
        return {"ok": True, "result": None}

    def request(self):
        """What Session does before any request goes out."""
        for h in list(self.hooks):
            h(self)


def live_fake(fresh):
    app = FakeApp()
    fresh.setattr(sx, "_S", app)
    fresh.setenv("SPLINX_PORT", "1")
    fresh.setenv("SPLINX_LIVE", "1")
    return app


def test_live_runs_report_the_parameters_once_before_the_next_request(fresh):
    app = live_fake(fresh)
    sx.param("n", 3, 1, 12)
    sx.param("grid", True)
    assert app.sent == [], "nothing sent yet: declaring is free"
    app.request()
    assert len(app.sent) == 1
    method, params = app.sent[0]
    assert method == "engine.execute" and params["command"] == "script.params"
    assert [p["name"] for p in params["params"]["params"]] == ["n", "grid"]
    app.request()
    assert len(app.sent) == 1, "nothing new: no second report"
    # Declared again as it was (a scene per frame): still nothing new.
    sx.param("n", 3, 1, 12)
    app.request()
    assert len(app.sent) == 1
    # A new one: the whole list again.
    sx.color("ink", "#112233")
    app.request()
    assert [p["name"] for p in app.sent[-1][1]["params"]["params"]] == ["n", "grid", "ink"]


def test_a_script_ending_after_its_parameters_still_reports_them(fresh):
    app = live_fake(fresh)
    sx.param("n", 3, 1, 12)
    P._send_report()  # what atexit runs
    assert len(app.sent) == 1


def test_normal_runs_report_nothing(fresh):
    app = FakeApp()
    fresh.setattr(sx, "_S", app)
    sx.param("n", 3, 1, 12)
    app.request()
    P._send_report()
    assert app.sent == [] and app.hooks == []


def test_an_engine_without_the_command_still_draws(fresh):
    """A headless engine in live mode (no Script panel to report to): the report fails quietly."""
    s = Session()
    sx.use(s)
    fresh.setenv("SPLINX_PORT", "1")
    fresh.setenv("SPLINX_LIVE", "1")
    n = sx.param("n", 4, 1, 12)
    sx.single("params-fig", 200, 100, lambda: [sx.circle(20 + 10 * i, 20, 4) for i in range(n)])
    assert len(s.call("document.inspect")["layers"][0]["children"]) == 4


def test_slider_and_checkbox(fresh):
    assert sx.slider("k", 0, 1, default=0.5) == 0.5
    assert P.params()[-1] == {"name": "k", "kind": "number", "min": 0.0, "max": 1.0, "default": 0.5, "value": 0.5}
    assert sx.slider("lo", 2, 5) == 2.0, "the default is lo"
    assert P.params()[-1]["kind"] == "number"
    assert sx.slider("n", 1, 12, default=3, step=1) == 3
    assert P.params()[-1]["kind"] == "int" and P.params()[-1]["step"] == 1
    assert sx.slider("f", 0, 10, default=4, step=0.5) == 4.0
    assert P.params()[-1]["kind"] == "number" and P.params()[-1]["step"] == 0.5
    assert sx.checkbox("grid") is False
    assert sx.checkbox("axes", True) is True
    assert P.params()[-1]["kind"] == "bool"
    with pytest.raises(TypeError):
        sx.checkbox("bad", 1)
    with pytest.raises(TypeError):
        sx.slider("bad", 0, 1, default="half")
    with pytest.raises(ValueError):
        sx.slider("bad", 1, 0)


def test_slider_and_checkbox_take_overrides(fresh):
    P.set_overrides({"k": 0.8, "n": 7.4, "grid": True, "far": 9})
    assert sx.slider("k", 0, 1, default=0.5) == 0.8
    assert sx.slider("n", 1, 12, default=3, step=1) == 7
    assert sx.checkbox("grid") is True
    assert sx.slider("far", 0, 1, default=0.5) == 1.0, "clamped"
