"""Script parameters, the values a figure reads that the app's Script panel turns into controls.

A parameter lets a figure be tuned without editing its script: a slider for a constant, a checkbox for a grid, a
dropdown for a choice of curve. In a normal run each parameter is simply its default value, so scripts stay ordinary
Python; in the app's Script panel, the same calls become live controls.

    k = sx.slider("k", 0, 1, default=0.5)        # a number slider from 0 to 1
    n = sx.slider("waves", 1, 12, default=3, step=1)  # an int slider (an int step)
    grid = sx.checkbox("grid", True)             # a checkbox
    n = sx.param("waves", 3, 1, 12)              # the general form: the kind follows the default (an int slider)
    damping = sx.param("damping", 0.12, 0, 0.5)  # a number slider
    grid = sx.param("grid", True)                # a toggle
    curve = sx.param("curve", ["sin", "cos"])    # a dropdown (the first option is the default)
    ink = sx.color("ink", "#3b5bdb")             # a colour well

In a normal run a parameter is its default, or the value an override gives it: ``$SPLINX_PARAMS`` holds a JSON
object ``{name: value}`` (or the path of a JSON file holding one), and :func:`set_overrides` sets them from Python.
When the Script panel runs the script (live mode), the parameters it declares are reported to the app with the
``script.params`` command (the panel shows a control for each), and the panel passes the values the controls hold
back in ``$SPLINX_PARAMS`` on the next run.

The report (``engine.execute`` of ``script.params``)::

    {"params": [{"name": "waves", "kind": "int", "value": 3, "default": 3, "min": 1, "max": 12, "step": 1}, …]}

``kind`` is ``number`` or ``int`` (sliders: ``min``, ``max``, ``step``), ``bool`` (a toggle), ``choice`` (a
dropdown: ``options``, a list of strings) or ``color`` (``"#rrggbb"``).
"""
from __future__ import annotations

import atexit
import json
import math
import os
import re

__all__ = ["param", "slider", "checkbox", "color", "params", "set_overrides", "KINDS"]

KINDS = ("number", "int", "bool", "choice", "color")
_HEX = re.compile(r"^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})$")

# name -> spec, in declaration order
_DECLARED: dict[str, dict] = {}
_OVERRIDES: dict | None = None  # None: read $SPLINX_PARAMS on first use
_REPORT = {"dirty": False, "session": None}  # a report waiting for the next request to the app


def _env_overrides() -> dict:
    raw = os.environ.get("SPLINX_PARAMS", "").strip()
    if not raw:
        return {}
    if not raw.startswith("{"):
        try:
            with open(raw, encoding="utf-8") as fh:
                raw = fh.read()
        except OSError as e:
            raise ValueError(f"SPLINX_PARAMS is neither a JSON object nor a readable file: {e}") from None
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as e:
        raise ValueError(f"SPLINX_PARAMS isn't valid JSON: {e}") from None
    if not isinstance(data, dict):
        raise ValueError("SPLINX_PARAMS must hold a JSON object {name: value}")
    return data


def set_overrides(values: dict | None):
    """Use these values instead of the defaults, or read ``$SPLINX_PARAMS`` again with ``None``.

    It forgets the declared parameters, as a fresh run would."""
    global _OVERRIDES
    _OVERRIDES = dict(values) if values is not None else None
    _DECLARED.clear()
    _REPORT["dirty"] = False


def _overrides() -> dict:
    global _OVERRIDES
    if _OVERRIDES is None:
        _OVERRIDES = _env_overrides()
    return _OVERRIDES


def params() -> list[dict]:
    """Return the parameters declared so far, as the app is told about them."""
    return [dict(s) for s in _DECLARED.values()]


def _range(default: float, is_int: bool) -> tuple[float, float]:
    if default == 0:
        return (0, 10) if is_int else (0.0, 1.0)
    span = abs(default) * 2
    return (-span, span) if default < 0 else (0, span)


def _coerce(spec: dict, v):
    """``v`` as a value of this parameter, or None when it can't be one."""
    kind = spec["kind"]
    if kind == "bool":
        return v if isinstance(v, bool) else None
    if kind in ("number", "int"):
        if isinstance(v, bool) or not isinstance(v, (int, float)) or not math.isfinite(v):
            return None
        v = min(max(v, spec["min"]), spec["max"])
        return int(round(v)) if kind == "int" else float(v)
    if kind == "choice":
        return v if isinstance(v, str) and v in spec["options"] else None
    if kind == "color":
        return _norm_color(v) if isinstance(v, str) and _HEX.match(v) else None
    return None


def _norm_color(c: str) -> str:
    c = c.lower()
    if len(c) == 4:
        c = "#" + "".join(ch * 2 for ch in c[1:])
    return c


def param(name: str, default, lo=None, hi=None, step=None, kind: str | None = None, options=None, label: str | None = None):
    """Declare a value the Script panel can change and return its current value.

    The value is ``default``, or the value ``$SPLINX_PARAMS`` (or :func:`set_overrides`) gives ``name``.

    The kind follows ``default``: a bool is a toggle, an int an int slider, a float a number slider, a list (or
    ``options=[…]``) a dropdown, ``kind="color"`` a colour well (:func:`color`). Sliders run from ``lo`` to ``hi``
    (default: 0 to twice the default) in steps of ``step`` (an int slider: 1). An override outside the range is
    clamped; one of the wrong type is ignored.
    """
    if not isinstance(name, str) or not name or len(name) > 64:
        raise ValueError(f"a parameter's name is a string of 1 to 64 characters, not {name!r}")
    if isinstance(default, (list, tuple)):
        options, default = list(default), (default[0] if default else None)
    if kind is None:
        if options is not None:
            kind = "choice"
        elif isinstance(default, bool):
            kind = "bool"
        elif isinstance(default, int):
            kind = "int"
        elif isinstance(default, float):
            kind = "number"
        elif isinstance(default, str) and _HEX.match(default):
            kind = "color"
        else:
            raise TypeError(f"param {name!r}: can't tell the kind of {default!r} (a number, bool, list of options or colour)")
    if kind not in KINDS:
        raise ValueError(f"param {name!r}: kind must be one of {', '.join(KINDS)}, not {kind!r}")
    spec: dict = {"name": name, "kind": kind}
    if label:
        spec["label"] = str(label)
    if kind in ("number", "int"):
        if isinstance(default, bool) or not isinstance(default, (int, float)) or not math.isfinite(default):
            raise TypeError(f"param {name!r}: a slider's default is a finite number, not {default!r}")
        a, b = _range(default, kind == "int")
        lo = a if lo is None else lo
        hi = b if hi is None else hi
        if not (math.isfinite(lo) and math.isfinite(hi)) or hi <= lo:
            raise ValueError(f"param {name!r}: the range needs lo < hi (got {lo!r}, {hi!r})")
        spec.update(min=int(lo) if kind == "int" else float(lo), max=int(hi) if kind == "int" else float(hi))
        if kind == "int":
            spec["step"] = max(1, int(step or 1))
        elif step is not None:
            if not (math.isfinite(step) and step > 0):
                raise ValueError(f"param {name!r}: step must be a positive number")
            spec["step"] = float(step)
        default = int(round(default)) if kind == "int" else float(default)
    elif kind == "bool":
        default = bool(default)
    elif kind == "choice":
        options = [str(o) for o in (options or [])]
        if not options:
            raise ValueError(f"param {name!r}: a dropdown needs at least one option")
        spec["options"] = options
        default = str(default) if default is not None and str(default) in options else options[0]
    elif kind == "color":
        if not isinstance(default, str) or not _HEX.match(default):
            raise ValueError(f"param {name!r}: a colour is '#rrggbb', not {default!r}")
        default = _norm_color(default)
    spec["default"] = default
    value = default
    if name in _overrides():
        got = _coerce(spec, _overrides()[name])
        if got is not None:
            value = got
    spec["value"] = value
    if _DECLARED.get(name) != spec:  # declared again as it was (a scene drawn per frame): nothing new to report
        _DECLARED[name] = spec
        _report()
    return value


def slider(name: str, lo, hi, default=None, step=None, label: str | None = None):
    """Declare a slider from ``lo`` to ``hi`` that the Script panel can drag, and return its value.

    The value is ``default`` (``lo`` when not given), or the value an override gives it. It is a number slider, or
    an int slider when ``step`` is an int (``step=1``) and ``lo``,
    ``hi`` and ``default`` are ints too.
    """
    default = lo if default is None else default
    ints = [lo, hi, default, step]
    is_int = all(isinstance(v, int) and not isinstance(v, bool) for v in ints)
    if not is_int:
        if isinstance(default, bool) or not isinstance(default, (int, float)):
            raise TypeError(f"slider {name!r}: the default is a number, not {default!r}")
        default = float(default)
    return param(name, default, lo, hi, step, kind="int" if is_int else "number", label=label)


def checkbox(name: str, default: bool = False, label: str | None = None) -> bool:
    """Declare a checkbox the Script panel can toggle, and return its value, ``True`` or ``False``."""
    if not isinstance(default, bool):
        raise TypeError(f"checkbox {name!r}: the default is True or False, not {default!r}")
    return param(name, default, kind="bool", label=label)


def color(name: str, default: str = "#3b5bdb", label: str | None = None) -> str:
    """Declare a colour the Script panel can change with a colour well, and return it as ``'#rrggbb'``."""
    return param(name, default, kind="color", label=label)


def _report():
    """In live mode, tell the app about the parameters: a ``script.params`` request sent right before the next
    request the script makes (so declaring several costs one round trip), or when the script ends."""
    from . import draw  # draw imports this module

    if not draw.live():
        return
    s = draw.session()
    _REPORT["dirty"], _REPORT["session"] = True, s
    hooks = getattr(s, "hooks", None)
    if hooks is not None and _send_report not in hooks:
        hooks.append(_send_report)


def _send_report(s=None):
    """Send the report if one is due. An app without the command (an older one) is not an error: the script runs
    with its defaults all the same."""
    s = s or _REPORT["session"]
    if s is None or not _REPORT["dirty"]:
        return
    _REPORT["dirty"] = False
    try:
        s._send("engine.execute", {"command": "script.params", "params": {"params": params()}})
    except Exception:  # noqa: BLE001 - see above; a closed app is reported by the next real request
        pass


# A script that declares parameters and then ends (or fails) before sending anything still reports them.
atexit.register(_send_report)
