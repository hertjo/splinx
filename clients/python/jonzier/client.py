"""A client for Jonziér's control protocol (docs/control-protocol.md).

A :class:`Session` talks to one engine:

* ``Session()`` (the default) starts ``jonzier-cli serve --stdio``: a headless engine of its own, with no window
  and no frame waits, so separate sessions (separate processes) can draw in parallel.
* ``Session.connect(7980)`` talks to a running desktop app instead (to watch a figure being drawn).

Drawing calls are queued with :meth:`Session.queue` and sent together as one ``batch`` request when a result is
needed (:meth:`Session.flush`, any :meth:`Session.call`, or a queue that grows past ``max_batch_bytes``). A failed
call raises :class:`JonzierError` naming the command, its params and the line of *your* code that queued it.
"""
from __future__ import annotations

import json
import os
import shutil
import socket
import subprocess
import traceback
from pathlib import Path

__all__ = ["JonzierError", "Pending", "Session", "find_cli"]


class JonzierError(RuntimeError):
    """A request the engine refused or failed, with the command, its params and where it was issued."""


def find_cli() -> str:
    """The ``jonzier-cli`` binary: ``$JONZIER_CLI``, then ``jonzier-cli`` on the PATH, then this repository's
    ``target/release`` or ``target/debug`` build (the package lives in ``clients/python`` of the repo)."""
    env = os.environ.get("JONZIER_CLI")
    if env:
        return env
    on_path = shutil.which("jonzier-cli")
    if on_path:
        return on_path
    repo = Path(__file__).resolve().parents[3]
    for profile in ("release", "debug"):
        exe = repo / "target" / profile / "jonzier-cli"
        if exe.is_file():
            return str(exe)
    raise FileNotFoundError(
        "jonzier-cli not found: build it (cargo build --release -p jonzier-cli) or set JONZIER_CLI to its path"
    )


def _origin() -> str:
    """`file:line` of the first stack frame outside this package (the user's call)."""
    here = str(Path(__file__).resolve().parent)
    for fr in reversed(traceback.extract_stack()[:-1]):
        if not str(Path(fr.filename).resolve()).startswith(here):
            return f"{fr.filename}:{fr.lineno}"
    return "?"


def _short(v, n=240) -> str:
    s = json.dumps(v, default=str)
    return s if len(s) <= n else s[: n - 1] + "…"


class Pending:
    """A queued call. ``.result`` (or ``.id``) sends the queue if it hasn't gone yet."""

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
        return r.get("id") if isinstance(r, dict) else None

    def __repr__(self):
        return f"<Pending {self.method} {'done' if self.done else 'queued'}>"


class Session:
    """One engine: a headless ``jonzier-cli serve`` process (default) or a running desktop app (:meth:`connect`)."""

    def __init__(self, cli: str | None = None, max_batch_bytes: int = 3_000_000):
        self._proc = subprocess.Popen(
            [cli or find_cli(), "serve", "--stdio"], stdin=subprocess.PIPE, stdout=subprocess.PIPE  # stderr: inherited (works when sys.stderr is replaced, e.g. Jupyter, pytest)
        )
        self._r, self._w = self._proc.stdout, self._proc.stdin
        self._sock = None
        self.kind = "headless"
        self._init(max_batch_bytes)

    @classmethod
    def connect(cls, port: int = 7980, host: str = "127.0.0.1", max_batch_bytes: int = 3_000_000) -> "Session":
        """A session on a running desktop app (``jonzier --control PORT``)."""
        self = cls.__new__(cls)
        self._proc = None
        self._sock = socket.create_connection((host, port))
        f = self._sock.makefile("rwb")
        self._r, self._w = f, f
        self.kind = f"app {host}:{port}"
        self._init(max_batch_bytes)
        return self

    def _init(self, max_batch_bytes):
        self.max_batch_bytes = max_batch_bytes
        self._queue: list[Pending] = []
        self._qbytes = 0
        self._next = 0
        # Run once right before the next request goes out (a document created only when something is sent).
        self.prelude = None
        self.requests = 0  # round trips, for curiosity and tests

    # ---------------------------------------------------------------- wire
    def _send(self, method: str, params: dict) -> dict:
        self._next += 1
        line = json.dumps({"id": self._next, "method": method, "params": params}, separators=(",", ":"))
        self._w.write(line.encode() + b"\n")
        self._w.flush()
        raw = self._r.readline()
        if not raw:
            raise JonzierError(f"the engine closed the connection ({self.kind})")
        self.requests += 1
        return json.loads(raw)

    def _run_prelude(self):
        if self.prelude is not None:
            fn, self.prelude = self.prelude, None
            fn()

    def call(self, method: str, params: dict | None = None):
        """Send one request now (after anything queued) and return its result."""
        self._run_prelude()
        self.flush()
        r = self._send(method, params or {})
        if not r.get("ok"):
            raise JonzierError(f"{method} {_short(params)} failed at {_origin()}: {r.get('error')}")
        return r.get("result")

    def ex(self, command: str, **params):
        """Run one engine command now and return its result."""
        return self.call("engine.execute", {"command": command, "params": params})

    # ---------------------------------------------------------------- batching
    def queue(self, command: str, **params) -> Pending:
        """Queue one engine command; it is sent with the next batch. Returns a :class:`Pending`."""
        p = Pending(self, "engine.execute", {"command": command, "params": params}, _origin())
        self._queue.append(p)
        self._qbytes += len(json.dumps(params, default=str)) + 64
        if self._qbytes > self.max_batch_bytes:
            self.flush()
        return p

    def flush(self):
        """Send everything queued as one ``batch``; raise :class:`JonzierError` on the first failed call."""
        if not self._queue:
            return
        self._run_prelude()
        q, self._queue, self._qbytes = self._queue, [], 0
        calls = [{"method": p.method, "params": p.params} for p in q]
        r = self._send("batch", {"calls": calls})
        if not r.get("ok"):
            raise JonzierError(f"batch of {len(q)} failed: {r.get('error')}")
        results = r["result"]["results"]
        for p, reply in zip(q, results):
            p.done = True
            p._result = reply.get("result")
            if not reply.get("ok"):
                cmd = p.params.get("command")
                raise JonzierError(f"{cmd} {_short(p.params.get('params'))} failed at {p.origin}: {reply.get('error')}")

    # ---------------------------------------------------------------- lifetime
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
