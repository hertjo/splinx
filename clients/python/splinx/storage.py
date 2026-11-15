"""Where Splinx keeps the files it can make again, its caches, in the folder each operating system expects.

Typeset labels, molecule data and slow computations are cached so that a second run of a script is fast. This
module decides where those caches live, moves them from the folder older versions used, and keeps each cache under
its size cap by removing the least recently used files. :mod:`splinx.tex` and :mod:`splinx.compute_cache` use it.
The folders are:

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
import time

__all__ = ["cache_root", "cache_dir", "cap", "evict", "folder_size", "note_write", "touch", "CACHE_ENV", "TEX", "CHEM",
           "COMPUTE", "TEX_CAP", "CHEM_CAP", "COMPUTE_CAP"]

CACHE_ENV = "SPLINX_CACHE_DIR"
TEX = "tex"
CHEM = "chem"
COMPUTE = "compute"  # results of slow computations scripts keep (sx.cached)
_KIND_ENV = {TEX: "SPLINX_TEX_CACHE", CHEM: "SPLINX_CHEM_CACHE", COMPUTE: "SPLINX_COMPUTE_CACHE"}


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
    """Return the cache folder for ``platform`` and ``env``, by default this platform and ``os.environ``."""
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
    """Return where older versions kept the caches (``~/.cache/splinx``), or None when ``$SPLINX_CACHE_DIR`` is set."""
    env = os.environ if env is None else env
    p = _platform(platform)
    if _var(env, CACHE_ENV):
        return None
    home = _home(p, env)
    return _join(p, home, ".cache", "splinx") if home else None


def cache_dir_for(kind: str, platform: str | None = None, env=None) -> str | None:
    """Return the folder of cache ``kind`` before any migration.

    It is the cache's own variable, else ``<cache folder>/<kind>``."""
    env = os.environ if env is None else env
    own = _KIND_ENV.get(kind)
    if own and _var(env, own):
        return _var(env, own)
    root = cache_root(platform, env)
    return _join(_platform(platform), root, kind) if root else None


def migrate(old: str, new: str) -> str:
    """Move the cache folder ``old`` to ``new`` and return the folder to use.

    That is ``new``, or ``old`` when it could not be moved. When both exist, what only the old one has is moved
    over."""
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
    """Return the folder of cache ``kind``, such as ``"tex"`` or ``"chem"``.

    It is moved from ``~/.cache/splinx`` the first time (once per process; later calls are a lookup). The folder is
    not created: writers create it. Without a home folder it is the temporary folder."""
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


# ---------------------------------------------------------------- size caps
# Nothing on the hit path looks at the folder: a hit marks its entry used through its modified time, at most once a
# day (:func:`touch`); a write bumps a counter (:func:`note_write`), and the first write of a process and every
# SWEEP_EVERY-th one evict the least recently used entries on a background thread (:func:`evict`).

MB = 1024 * 1024
TEX_CAP = 256 * MB  # $SPLINX_TEX_CACHE_MB changes it
CHEM_CAP = 512 * MB  # $SPLINX_CHEM_CACHE_MB changes it
COMPUTE_CAP = 1024 * MB  # $SPLINX_COMPUTE_CACHE_MB changes it
LOW_WATER = 0.9  # eviction stops at this share of the cap
REFRESH_AFTER = 24 * 3600.0  # a hit rewrites the mark only when it is older than this (seconds)
GRACE = 3600.0  # files modified this recently are never evicted: a writer may still use them
SWEEP_EVERY = 64

_WRITES: dict[str, int] = {}
_SWEEPING: set[str] = set()
SCANS: dict[str, int] = {}  # folder → times listed (tests check that hits never list)


def cap(kind: str) -> int:
    """Return the cap of cache ``kind`` in bytes, from its constant or ``$SPLINX_<KIND>_CACHE_MB``."""
    default, env = {CHEM: (CHEM_CAP, "SPLINX_CHEM_CACHE_MB"), COMPUTE: (COMPUTE_CAP, "SPLINX_COMPUTE_CACHE_MB")}.get(
        kind, (TEX_CAP, "SPLINX_TEX_CACHE_MB"))
    try:
        mb = int(os.environ.get(env, "").strip())
    except ValueError:
        return default
    return mb * MB if mb > 0 else default


def touch(path, st=None):
    """Mark the cache entry ``path`` as used now, on a cache hit, when its mark is older than a day.

    This costs one ``stat``, or none when ``st`` is given, and a write at most once a day per entry. Failures are
    ignored."""
    try:
        st = st or os.stat(path)
        now = time.time()
        if now - st.st_mtime > REFRESH_AFTER:
            os.utime(path, (st.st_atime, now))
    except OSError:
        pass


def note_write(folder, cap_bytes: int):
    """Note that an entry was written into the cache ``folder``, and start an eviction now and then.

    The first write of the process and every ``SWEEP_EVERY``-th one start :func:`evict` on a background thread (one
    per folder at a time)."""
    folder = str(folder)
    with _LOCK:
        n = _WRITES[folder] = _WRITES.get(folder, 0) + 1
        if not (n == 1 or n % SWEEP_EVERY == 0) or folder in _SWEEPING:
            return
        _SWEEPING.add(folder)

    def run():
        try:
            evict(folder, cap_bytes)
        finally:
            with _LOCK:
                _SWEEPING.discard(folder)

    threading.Thread(target=run, name="splinx-cache-evict", daemon=True).start()


def _files(folder: str):
    with _LOCK:
        SCANS[folder] = SCANS.get(folder, 0) + 1
    out = []
    for root, _dirs, names in os.walk(folder):
        for n in names:
            p = os.path.join(root, n)
            try:
                st = os.stat(p, follow_symlinks=False)
            except OSError:
                continue
            out.append((p, st.st_size, st.st_mtime))
    return out


def folder_size(folder) -> int:
    """Return the size in bytes of the files under ``folder`` (0 when it does not exist)."""
    return sum(n for _, n, _ in _files(str(folder)))


def evict(folder, cap_bytes: int) -> dict:
    """Bring the cache ``folder`` under ``cap_bytes`` by removing the least recently used files.

    When it holds more than the cap, files are removed oldest modified time first, down to ``LOW_WATER`` of the cap.
    Files newer than ``GRACE`` stay; one that cannot be removed (in use on Windows) is skipped. Returns
    ``{"total", "removed", "freed"}``."""
    files = _files(str(folder))
    total = sum(n for _, n, _ in files)
    done = {"total": total, "removed": 0, "freed": 0}
    if total <= cap_bytes:
        return done
    target, left = int(cap_bytes * LOW_WATER), total
    now = time.time()
    for p, size, mtime in sorted(files, key=lambda f: f[2]):
        if left <= target:
            break
        if now - mtime < GRACE:
            continue
        try:
            os.remove(p)
        except OSError:
            continue
        left -= size
        done["removed"] += 1
        done["freed"] += size
    return done
