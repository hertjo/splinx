"""Where Splinx keeps files it can make again (caches): the folder the operating system expects.

- macOS: ``~/Library/Caches/Splinx``
- Windows: ``%LOCALAPPDATA%\\Splinx\\cache``
- Linux and the rest: ``$XDG_CACHE_HOME/splinx``, else ``~/.cache/splinx``

``$SPLINX_CACHE_DIR`` replaces the folder; ``$SPLINX_TEX_CACHE`` and ``$SPLINX_CHEM_CACHE`` replace one cache each.
The app resolves the same folders (``crates/engine/src/storage.rs``), so a label typeset here is ready in the app.

Older versions kept every cache in ``~/.cache/splinx``. The first time a process asks for a cache, its folder there
is moved to the new place (one rename); when that fails the old folder stays in use, so nothing cached is lost.
"""
from __future__ import annotations

import os
import sys
import threading

__all__ = ["cache_root", "cache_dir", "CACHE_ENV", "TEX", "CHEM"]

CACHE_ENV = "SPLINX_CACHE_DIR"
TEX = "tex"
CHEM = "chem"
_KIND_ENV = {TEX: "SPLINX_TEX_CACHE", CHEM: "SPLINX_CHEM_CACHE"}


def _platform(platform: str | None) -> str:
    """``"macos"``, ``"windows"`` or ``"other"`` (Linux and the rest)."""
    p = platform or sys.platform
    if p in ("darwin", "macos"):
        return "macos"
    if p in ("win32", "cygwin", "windows"):
        return "windows"
    return "other"


def _var(env, key):
    v = env.get(key)
    return v if v else None


def _join(platform: str, *parts: str) -> str:
    """Joined with the platform's separator (a Windows path built on macOS in a test stays a Windows path)."""
    sep = "\\" if platform == "windows" else "/"
    out = parts[0]
    for p in parts[1:]:
        out = out.rstrip("\\/") + sep + p
    return out


def _home(platform: str, env) -> str | None:
    keys = ("USERPROFILE", "HOME") if platform == "windows" else ("HOME", "USERPROFILE")
    for k in keys:
        if _var(env, k):
            return _var(env, k)
    return None


def cache_root(platform: str | None = None, env=None) -> str | None:
    """The cache folder for ``platform`` (default: this one) and ``env`` (default: ``os.environ``)."""
    env = os.environ if env is None else env
    p = _platform(platform)
    if _var(env, CACHE_ENV):
        return _var(env, CACHE_ENV)
    home = _home(p, env)
    if p == "macos":
        return _join(p, home, "Library", "Caches", "Splinx") if home else None
    if p == "windows":
        local = _var(env, "LOCALAPPDATA") or (_join(p, home, "AppData", "Local") if home else None)
        return _join(p, local, "Splinx", "cache") if local else None
    xdg = _var(env, "XDG_CACHE_HOME")
    if xdg and xdg.startswith("/"):  # XDG: a relative path is invalid and ignored
        return _join(p, xdg, "splinx")
    return _join(p, home, ".cache", "splinx") if home else None


def legacy_root(platform: str | None = None, env=None) -> str | None:
    """Where older versions kept the caches (``~/.cache/splinx``); None when ``$SPLINX_CACHE_DIR`` is set."""
    env = os.environ if env is None else env
    p = _platform(platform)
    if _var(env, CACHE_ENV):
        return None
    home = _home(p, env)
    return _join(p, home, ".cache", "splinx") if home else None


def cache_dir_for(kind: str, platform: str | None = None, env=None) -> str | None:
    """The folder of cache ``kind`` before any migration: its own variable, else ``<cache folder>/<kind>``."""
    env = os.environ if env is None else env
    own = _KIND_ENV.get(kind)
    if own and _var(env, own):
        return _var(env, own)
    root = cache_root(platform, env)
    return _join(_platform(platform), root, kind) if root else None


def migrate(old: str, new: str) -> str:
    """Move the cache folder ``old`` to ``new`` → the folder to use: ``new``, or ``old`` when it couldn't be moved.
    When both exist, what only the old one has is moved over."""
    if os.path.normcase(os.path.abspath(old)) == os.path.normcase(os.path.abspath(new)) or not os.path.isdir(old):
        return new
    if not os.path.exists(new):
        try:
            os.makedirs(os.path.dirname(new), exist_ok=True)
            os.rename(old, new)
            return new
        except OSError:
            if not os.path.isdir(new):  # not moved by another process at the same time either
                return old
    try:
        names = os.listdir(old)
    except OSError:
        return new
    for name in names:
        src, dst = os.path.join(old, name), os.path.join(new, name)
        try:
            if os.path.exists(dst):
                if os.path.isfile(src):
                    os.remove(src)  # the new folder has it already
            else:
                os.rename(src, dst)
        except OSError:
            pass
    try:
        os.rmdir(old)
    except OSError:
        pass
    return new


_RESOLVED: dict[str, str] = {}
_LOCK = threading.Lock()


def cache_dir(kind: str) -> str:
    """The folder of cache ``kind`` (``"tex"``, ``"chem"``), moved from ``~/.cache/splinx`` the first time (once per
    process; later calls are a lookup). Not created: writers create it. Without a home folder: the temporary
    folder."""
    own = _KIND_ENV.get(kind)
    if own and os.environ.get(own):
        return os.environ[own]
    key = os.environ.get(CACHE_ENV, "") + "|" + kind
    with _LOCK:
        hit = _RESOLVED.get(key)
        if hit is not None:
            return hit
        new = cache_dir_for(kind)
        if new is None:
            import tempfile
            new = os.path.join(tempfile.gettempdir(), "splinx-" + kind)
        old_root = legacy_root()
        d = new
        if old_root:
            d = migrate(os.path.join(old_root, kind), new)
            try:
                os.rmdir(old_root)  # once it holds nothing more
            except OSError:
                pass
        _RESOLVED[key] = d
        return d
