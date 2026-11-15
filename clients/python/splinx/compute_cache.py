"""Keeping the result of a slow computation, such as a simulation or a flow, between runs of a script.

A figure is usually run many times while its layout is adjusted, and a simulation or a mesh computation at its top
would be repeated on each run. Decorating that computation with ``sx.cached`` stores its result on disk, in the
caches of :mod:`splinx.storage`, and reads it back on later runs until the code or the arguments change.

    @sx.cached
    def setup(iterations=300):
        snaps = sm.developable_flow(V, F, iterations=iterations)
        return snaps, sm.papercraft(snaps[-1], F)

    snaps, pieces = setup()          # slow the first time, then read back in milliseconds

The key is the function's code (its source, else its bytecode), its arguments (numpy arrays by their bytes) and the
installed splinx package's files, so editing the function, calling it differently or updating splinx computes again.
Results are pickled into the computation cache (``splinx-cli cache info``; cap 1 GB, least recently used dropped
first; ``splinx-cli cache clear compute`` empties it). Only cache pure functions of their arguments: a function
reading globals that change between runs keeps its old result (pass them as arguments). ``SPLINX_CACHE=0`` turns it
off. ``setup.compute(...)`` always recomputes (and stores); ``setup.key(...)`` names the entry.
"""
from __future__ import annotations

import functools
import hashlib
import inspect
import os
import pickle
import tempfile
from pathlib import Path

import numpy as np

from . import storage

__all__ = ["cached"]

_PKG_KEY: str | None = None


def _package_key() -> str:
    """One hash of this package's files (names, sizes, modification times): updating splinx changes it."""
    global _PKG_KEY
    if _PKG_KEY is None:
        h = hashlib.blake2b(digest_size=16)
        root = Path(__file__).resolve().parent
        for p in sorted(root.rglob("*.py")):
            try:
                st = p.stat()
            except OSError:
                continue
            h.update(f"{p.relative_to(root)}|{st.st_size}|{st.st_mtime_ns}\n".encode())
        _PKG_KEY = h.hexdigest()
    return _PKG_KEY


def _feed(h, value, depth=0):
    """Hash ``value`` into ``h``: numpy arrays by dtype, shape and bytes, containers element by element, other values
    by their pickle (their repr when they can't be pickled)."""
    if depth > 50:
        raise ValueError("sx.cached: arguments nested too deeply")
    if isinstance(value, np.ndarray):
        a = np.ascontiguousarray(value)
        h.update(f"nd{a.dtype.str}{a.shape}".encode())
        h.update(a.view(np.uint8).reshape(-1) if a.dtype != object else pickle.dumps(a.tolist()))
    elif isinstance(value, (list, tuple)):
        h.update(f"{type(value).__name__}{len(value)}[".encode())
        for v in value:
            _feed(h, v, depth + 1)
        h.update(b"]")
    elif isinstance(value, dict):
        h.update(f"dict{len(value)}{{".encode())
        for k in sorted(value, key=repr):
            _feed(h, k, depth + 1)
            _feed(h, value[k], depth + 1)
        h.update(b"}")
    else:
        try:
            h.update(b"p" + pickle.dumps(value, protocol=4))
        except Exception:  # noqa: BLE001 - not picklable: its repr stands in
            h.update(b"r" + repr(value).encode())


def _code_of(fn) -> bytes:
    try:
        return inspect.getsource(fn).encode()
    except (OSError, TypeError):
        code = getattr(fn, "__code__", None)
        return code.co_code + repr(code.co_consts).encode() if code else repr(fn).encode()


def _enabled() -> bool:
    return os.environ.get("SPLINX_CACHE", "1") not in ("0", "false", "no", "off")


def cached(fn=None, *, name: str | None = None):
    """Keep a function's results on disk between runs, keyed by its code, its arguments and the splinx version.

    Use it as a decorator (see the module docs). ``name`` is the entry's prefix (default the function's name)."""
    if fn is None:
        return functools.partial(cached, name=name)
    label = "".join(c if c.isalnum() or c in "-_" else "_" for c in (name or getattr(fn, "__name__", "fn")))[:40]

    def key(*args, **kwargs) -> str:
        h = hashlib.blake2b(digest_size=20)
        h.update(_package_key().encode())
        h.update(_code_of(fn))
        _feed(h, args)
        _feed(h, kwargs)
        return f"{label}-{h.hexdigest()}"

    def path_of(k: str) -> str:
        return os.path.join(storage.cache_dir(storage.COMPUTE), k + ".pkl")

    def compute(*args, **kwargs):
        value = fn(*args, **kwargs)
        if _enabled():
            _store(path_of(key(*args, **kwargs)), value)
        return value

    @functools.wraps(fn)
    def wrapper(*args, **kwargs):
        if not _enabled():
            return fn(*args, **kwargs)
        path = path_of(key(*args, **kwargs))
        try:
            with open(path, "rb") as f:
                value = pickle.load(f)
            storage.touch(path)
            return value
        except FileNotFoundError:
            pass
        except Exception:  # noqa: BLE001 - a damaged or stale entry: compute again and replace it
            pass
        return compute(*args, **kwargs)

    wrapper.compute = compute
    wrapper.key = key
    return wrapper


def _store(path: str, value):
    """Write ``value`` to ``path`` atomically (a temporary file renamed into place); failures are ignored."""
    folder = os.path.dirname(path)
    try:
        os.makedirs(folder, exist_ok=True)
        fd, tmp = tempfile.mkstemp(dir=folder, suffix=".part")
        with os.fdopen(fd, "wb") as f:
            pickle.dump(value, f, protocol=pickle.HIGHEST_PROTOCOL)
        os.replace(tmp, path)
    except Exception:  # noqa: BLE001 - not picklable, disk full, read-only: the result is still returned
        try:
            os.unlink(tmp)
        except Exception:  # noqa: BLE001
            pass
        return
    storage.note_write(folder, storage.cap(storage.COMPUTE))
