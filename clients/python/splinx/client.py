"""A client for Splinx's control protocol, which sends drawing requests to a headless engine or the desktop app.

Every drawing call of the package ends up here: :mod:`splinx.draw` and the packs queue engine commands on a
:class:`Session`, which sends them in batches and reports failures against the line of the script that made them.
Most scripts never use it directly; it matters when connecting to a running app or targeting a particular
document. The protocol is described in ``docs/control-protocol.md``.

A :class:`Session` talks to one engine:

* ``Session()`` (the default) starts ``splinx-cli serve --stdio``: a headless engine of its own, with no window
  and no frame waits, so separate sessions (separate processes) can draw in parallel.
* ``Session.connect(7980)`` talks to a running desktop app instead (to watch a figure being drawn).

Requests act on the app's active document unless they name another: ``Session(doc=...)`` (or setting
``session.doc``) targets every request of a session, ``with session.target(doc):`` the requests made inside it, and
``call(..., doc=...)`` one request. ``doc`` is a document id (``doc`` in ``file.new`` / ``document.open`` /
``document.list`` results) or its name, tab title, path or file name; the active document stays active. Two scripts
connected to one app can so draw into two documents at once.

Drawing calls are queued with :meth:`Session.queue` and sent together as one ``batch`` request when a result is
needed (:meth:`Session.flush`, any :meth:`Session.call`, or a queue that grows past ``max_batch_bytes``). A failed
call raises :class:`SplinxError` naming the command, its params and the line of *your* code that queued it.
"""
from __future__ import annotations

import json
import os
import shutil
import socket
import subprocess
import sys
from contextlib import contextmanager
from pathlib import Path

__all__ = ["SplinxError", "Pending", "Session", "find_cli", "source_of"]


class SplinxError(RuntimeError):
    """A request the engine refused or failed, with the command, its params and where it was issued."""


def find_cli() -> str:
    """Find the ``splinx-cli`` binary.

    It is ``$SPLINX_CLI``, then ``splinx-cli`` on the PATH, then this repository's ``target/release`` or
    ``target/debug`` build (the package lives in ``clients/python`` of the repo)."""
    env = os.environ.get("SPLINX_CLI")
    if env:
        return env
    on_path = shutil.which("splinx-cli")
    if on_path:
        return on_path
    repo = Path(__file__).resolve().parents[3]
    for profile in ("release", "debug"):
        for name in ("splinx-cli", "splinx-cli.exe"):
            exe = repo / "target" / profile / name
            if exe.is_file():
                return str(exe)
    raise FileNotFoundError(
        "splinx-cli not found: build it (cargo build --release -p splinx-cli) or set SPLINX_CLI to its path"
    )


# ---------------------------------------------------------------- where a call comes from
# Every queued call knows the line of the user's script that made it: errors name it, and objects created in the
# desktop app carry it as their source (click a shape, see its line). Walking the stack is cheap when each code
# file is classified once: this package, the main script, or something else.
_HERE = str(Path(__file__).resolve().parent)
_PACKAGE, _MAIN, _OTHER = 0, 1, 2
_KIND: dict[str, int] = {}
_MAIN_FILE: list = [None, None]  # [__main__.__file__ as given, its resolved path]
_SOURCES: dict = {}  # (file, lines) → the source dict sent (one object per call site and chain)
_OVERRIDE: list = []  # sources set by source_of() (innermost last)
MAX_CHAIN = 8  # script lines kept per source (the innermost first)


def _main_file() -> str | None:
    f = getattr(sys.modules.get("__main__"), "__file__", None)
    if f != _MAIN_FILE[0]:
        _MAIN_FILE[0] = f
        _MAIN_FILE[1] = os.path.realpath(f) if f else None
        _KIND.clear()
    return _MAIN_FILE[1]


def _kind(filename: str, main: str | None) -> int:
    k = _KIND.get(filename)
    if k is None:
        real = os.path.realpath(filename) if not filename.startswith("<") else filename
        k = _PACKAGE if real.startswith(_HERE) else _MAIN if real == main else _OTHER
        _KIND[filename] = k
    return k


def _site(depth: int = 1, chain: bool = True):
    """``(file, line, source)`` of the innermost frame outside this package (the user's call) and the source an
    object created by it records: ``{"line": n}`` with the main script's lines in the call chain (``lines``,
    innermost first, when there are several), or ``{"file", "line"}`` when no frame is in the main script.

    ``chain=False``: only ``(file, line, None)``; the walk stops at the user's frame instead of climbing the whole
    stack (what error messages and the layout check need, at a fraction of the cost)."""
    if _OVERRIDE:
        src = _OVERRIDE[-1]
        return src.get("file") or _main_file() or "?", src["line"], src
    main = _main_file()
    kinds = _KIND
    f = sys._getframe(depth)
    if not chain:
        while f is not None:
            name = f.f_code.co_filename
            k = kinds.get(name)
            if k is None:
                k = _kind(name, main)
            if k != _PACKAGE:
                return name, f.f_lineno, None
            f = f.f_back
        return "?", 0, None
    first, lines = None, []
    while f is not None:
        name = f.f_code.co_filename
        k = kinds.get(name)
        if k is None:
            k = _kind(name, main)
        if k != _PACKAGE:
            if first is None:
                first = (name, f.f_lineno)
            if k == _MAIN:
                lines.append(f.f_lineno)
                if len(lines) >= MAX_CHAIN:
                    break
        f = f.f_back
    if first is None:
        return "?", 0, None
    key = (None, tuple(lines)) if lines else (first[0], (first[1],))
    src = _SOURCES.get(key)
    if src is None:
        src = {"line": key[1][0]}
        if len(key[1]) > 1:
            src["lines"] = list(key[1])
        if key[0] is not None:
            src["file"] = key[0]
        if len(_SOURCES) > 100_000:
            _SOURCES.clear()
        _SOURCES[key] = src
    return first[0], first[1], src


def _origin() -> str:
    """`file:line` of the first stack frame outside this package (the user's call)."""
    file, line, _ = _site(chain=False)
    return f"{file}:{line}" if line else "?"


def source() -> dict | None:
    """Return the source an object created here would record, the line of the script that creates it."""
    return _site()[2]


@contextmanager
def source_of(src: dict | None):
    """Make objects created inside the ``with`` block record ``src`` instead of the line that creates them.

    ``src`` is a :func:`source` result; this way a drawing captured earlier and drawn later keeps the line that
    drew it first."""
    if src is None:
        yield
        return
    _OVERRIDE.append(src)
    try:
        yield
    finally:
        _OVERRIDE.pop()


# Commands that create an object (their result has its id): they carry the source.
CREATES = frozenset({
    "path.create", "shape.rectangle", "shape.ellipse", "shape.polygon", "shape.star", "shape.line", "shape.spiral",
    "shape.arc", "shape.rectangularGrid", "shape.polarGrid", "text.create", "equation.create", "file.place",
})


def _short(v, n=240) -> str:
    s = json.dumps(v, default=str)
    return s if len(s) <= n else s[: n - 1] + "…"


def _approx_size(params: dict) -> int:
    """About the length of ``params`` as JSON, without encoding them (what decides when a growing queue is sent):
    strings (path data, the bulk of a drawing) are counted exactly, numbers and lists roughly, one level of
    nested dicts (an appearance) looked into."""
    n = 2
    for k, v in params.items():
        t = type(v)
        if t is str:
            n += len(k) + len(v) + 6
        elif t is dict:
            n += len(k) + 4 + _approx_size(v)
        elif t is list or t is tuple:
            per = 2 + 8 * len(v[0]) if v and isinstance(v[0], (list, tuple)) else 8
            n += len(k) + 4 + per * len(v)
        else:
            n += len(k) + 12
    return n


class Pending:
    """A queued call, whose ``.result`` (or ``.id``) sends the queue if it has not gone yet."""

    __slots__ = ("session", "method", "params", "origin", "_result", "done")

    def __init__(self, session: "Session", method: str, params: dict, origin: str):
        self.session, self.method, self.params, self.origin = session, method, params, origin
        self._result, self.done = None, False

    @property
    def result(self):
        if not self.done:
            self.session.flush()
        return self._result

    @property
    def id(self):
        r = self.result
        if not isinstance(r, dict):
            return None
        # a call that makes several objects (an image placed, a paste) answers with their ``ids``: the first
        ids = r.get("ids")
        return r.get("id", ids[0] if isinstance(ids, list) and ids else None)

    def __repr__(self):
        return f"<Pending {self.method} {'done' if self.done else 'queued'}>"


class Session:
    """A connection to one engine, a headless ``splinx-cli serve`` process (default) or a running desktop app.

    Use :meth:`connect` for the desktop app."""

    def __init__(self, cli: str | None = None, max_batch_bytes: int = 3_000_000, doc: int | str | None = None):
        self._proc = subprocess.Popen(
            [cli or find_cli(), "serve", "--stdio"], stdin=subprocess.PIPE, stdout=subprocess.PIPE  # stderr: inherited (works when sys.stderr is replaced, e.g. Jupyter, pytest)
        )
        self._r, self._w = self._proc.stdout, self._proc.stdin
        self._sock = None
        self.kind = "headless"
        self._init(max_batch_bytes, doc)

    @classmethod
    def connect(
        cls, port: int = 7980, host: str = "127.0.0.1", max_batch_bytes: int = 3_000_000, doc: int | str | None = None
    ) -> "Session":
        """Open a session on a running desktop app (``splinx --control PORT``); ``doc`` targets one of its documents."""
        self = cls.__new__(cls)
        self._proc = None
        self._sock = socket.create_connection((host, port))
        f = self._sock.makefile("rwb")
        self._r, self._w = f, f
        self.kind = f"app {host}:{port}"
        self._init(max_batch_bytes, doc)
        return self

    def _init(self, max_batch_bytes, doc=None):
        self.max_batch_bytes = max_batch_bytes
        # The document requests act on (an id or a name); None: the active document.
        self.doc = doc
        self._queue: list[Pending] = []
        self._qbytes = 0
        self._next = 0
        # Run once right before the next request goes out (a document created only when something is sent).
        self.prelude = None
        # Run (with the session) before every request that sends: they may send requests of their own with _send
        # (the parameter report of splinx.params).
        self.hooks: list = []
        self.requests = 0  # round trips, for curiosity and tests
        # Send each created object's source line (see _site): on by default when drawing in the desktop app.
        env = os.environ.get("SPLINX_SOURCE", "").strip()
        self.sources = env == "1" if env else self.kind != "headless"

    # ---------------------------------------------------------------- wire
    def _send(self, method: str, params: dict) -> dict:
        if self.closed:
            raise SplinxError(f"this session was closed ({self.kind}): make a new one, or draw with splinx.draw.session()")
        self._next += 1
        line = json.dumps({"id": self._next, "method": method, "params": params}, separators=(",", ":"))
        self._w.write(line.encode() + b"\n")
        self._w.flush()
        raw = self._r.readline()
        if not raw:
            raise SplinxError(f"the engine closed the connection ({self.kind})")
        self.requests += 1
        return json.loads(raw)

    def _run_prelude(self):
        for hook in list(self.hooks):
            hook(self)
        if self.prelude is not None:
            fn, self.prelude = self.prelude, None
            fn()

    def _targeted(self, params: dict | None, doc=None) -> dict:
        """``params`` with the request's document (``doc``, else the session's) unless they name one."""
        params = dict(params or {})
        doc = self.doc if doc is None else doc
        if doc is not None:
            params.setdefault("doc", doc)
        return params

    @contextmanager
    def target(self, doc: int | str | None):
        """Make the requests inside the ``with`` block act on document ``doc``, or on the active document for None."""
        before, self.doc = self.doc, doc
        try:
            yield self
        finally:
            self.doc = before

    def call(self, method: str, params: dict | None = None, doc: int | str | None = None):
        """Send one request now (after anything queued) and return its result; ``doc`` overrides the target."""
        self._run_prelude()
        self.flush()
        params = self._targeted(params, doc)
        r = self._send(method, params)
        if not r.get("ok"):
            raise SplinxError(f"{method} {_short(params)} failed at {_origin()}: {r.get('error')}")
        return r.get("result")

    def ex(self, command: str, **params):
        """Run one engine command now and return its result."""
        req = {"command": command, "params": params}
        if self.sources and command in CREATES:
            src = _site()[2]
            if src is not None:
                req["source"] = src
        return self.call("engine.execute", req)

    def split_view(self, mode: str = "horizontal", ratio: float | None = None, active: int | None = None,
                   detail: bool | None = None) -> dict:
        """Window › Split View in the desktop app (a session from :meth:`connect`): two canvases on the document,
        ``"horizontal"`` side by side, ``"vertical"`` stacked, ``"off"`` one again. ``ratio`` is the first pane's
        share (0.15–0.85), ``active`` the pane view commands act on, ``detail=True`` zooms pane 1 to the selection
        (a split opens that way). View commands take ``pane``: ``s.ex("view.setZoom", zoom=400, pane=1)``.
        Returns ``{mode, ratio, active, panes: [{pane, zoom, center, rotation, outline, rect}]}``."""
        params = {"mode": mode, "ratio": ratio, "active": active, "detail": detail}
        return self.ex("view.split", **{k: v for k, v in params.items() if v is not None})

    # ---------------------------------------------------------------- batching
    def queue(self, command: str, **params) -> Pending:
        """Queue one engine command; it is sent with the next batch. Returns a :class:`Pending`."""
        req = {"command": command, "params": params}
        if self.sources and command in CREATES:
            file, line, src = _site()
            if src is not None:
                req["source"] = src
        else:  # only the line for error messages: a short walk
            file, line, _ = _site(chain=False)
        p = Pending(self, "engine.execute", self._targeted(req), f"{file}:{line}" if line else "?")
        size = _approx_size(params) + 64
        # a large call (an image) that would take the batch past the limit goes out in the next batch, so a batch
        # stays under the engine's request size (256 MiB a line) unless one call alone is that large
        if self._queue and self._qbytes + size > self.max_batch_bytes:
            self.flush()
        self._queue.append(p)
        self._qbytes += size
        if self._qbytes > self.max_batch_bytes:
            self.flush()
        return p

    def flush(self):
        """Send everything queued as one ``batch``; raise :class:`SplinxError` on the first failed call."""
        if not self._queue:
            return
        self._run_prelude()
        q, self._queue, self._qbytes = self._queue, [], 0
        calls = [{"method": p.method, "params": p.params} for p in q]
        r = self._send("batch", {"calls": calls})
        if not r.get("ok"):
            raise SplinxError(f"batch of {len(q)} failed: {r.get('error')}")
        results = r["result"]["results"]
        # A call that failed while changing the document takes the whole batch back.
        undone = " (the whole batch was taken back)" if r["result"].get("rolledBack") else ""
        for p, reply in zip(q, results):
            p.done = True
            p._result = reply.get("result")
            if not reply.get("ok"):
                cmd = p.params.get("command")
                raise SplinxError(f"{cmd} {_short(p.params.get('params'))} failed at {p.origin}: {reply.get('error')}{undone}")

    # ---------------------------------------------------------------- lifetime
    @property
    def closed(self) -> bool:
        """Tell whether the session was closed with :meth:`close`, after which it cannot send anything."""
        return self._proc is None and self._sock is None

    def close(self):
        try:
            self.flush()
        finally:
            if self._proc:
                self._w.close()
                self._proc.wait(timeout=30)
                self._proc = None
            if self._sock:
                self._sock.close()
                self._sock = None

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def __del__(self):
        try:
            if self._proc:
                self._proc.kill()
        except Exception:
            pass
