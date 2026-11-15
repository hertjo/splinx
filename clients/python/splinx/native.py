r"""Native kernels for heavy per-frame work, run in a long-lived helper process with a numpy fallback.

The 3D scenes, the liquid simulation and the geometry processing of the maths pack call these kernels when the
work would be too slow in numpy. They run in a long-lived ``splinx-cli raster-serve`` helper (numbers go over its pipes,
so there is no extension module to build). Every function here falls back to numpy when the helper is missing,
fails, or ``SPLINX_NATIVE=0`` is set, so results never depend on it being there; only speed does.

The two solvers handle a sparse symmetric positive definite system $A x = b$ and the generalised eigenproblem
$K \varphi = \lambda M \varphi$ for its smallest eigenvalues.

    ok = native.rasterize(img, zb, X, Y, Z, C)   # opaque triangles into an RGBA image and depth buffer, in place
    native.depth_of_field(img, zb, focus, depth_range, radius)   # blur by distance from the focus, in place
    native.ambient_occlusion(img, zb, radius, reach, strength)    # darken creases and contacts, in place
    x = native.sparse_solve(n, rows, cols, vals, b)        # a sparse symmetric positive definite system
    lam, phi = native.sparse_eigen(n, rows, cols, vals, mass, sigma, k)   # the k smallest eigenpairs
"""
from __future__ import annotations

import atexit
import os
import struct
import subprocess
import threading

import numpy as np

__all__ = ["available", "rasterize", "depth_of_field", "ambient_occlusion", "liquid2d", "sparse_solve", "sparse_eigen"]

_lock = threading.Lock()
_proc: subprocess.Popen | None = None
_broken = False


def _enabled() -> bool:
    return os.environ.get("SPLINX_NATIVE", "1") not in ("0", "false", "no", "off")


def _helper() -> subprocess.Popen | None:
    """The running helper, started on first use; None when it can't be (then numpy does the work)."""
    global _proc, _broken
    if _broken or not _enabled():
        return None
    if _proc is not None and _proc.poll() is None:
        return _proc
    try:
        from .client import find_cli
        _proc = subprocess.Popen([find_cli(), "raster-serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 stderr=subprocess.DEVNULL, bufsize=0)
    except (OSError, FileNotFoundError):
        _broken = True
        return None
    return _proc


def _stop():
    global _proc
    if _proc is not None:
        try:
            _proc.stdin.close()
            _proc.wait(timeout=2)
        except Exception:  # noqa: BLE001 - shutting down; nothing to report
            _proc.kill()
        _proc = None


atexit.register(_stop)


def available() -> bool:
    """Tell whether the native helper runs, starting it if needed."""
    with _lock:
        return _helper() is not None


def _read_exact(f, n: int) -> bytes:
    buf = bytearray(n)
    view = memoryview(buf)
    got = 0
    while got < n:
        k = f.readinto(view[got:])
        if not k:
            raise EOFError("raster helper closed")
        got += k
    return bytes(buf) if n < 64 else buf


def rasterize(img: np.ndarray, zb: np.ndarray, X, Y, Z, C, fresh: bool = False) -> bool:
    """Draw opaque triangles into an image and depth buffer in place, with the native helper.

    ``X``, ``Y`` (pixel coordinates) and ``Z`` (depth) each have shape ``(T, 3)``, the colours ``C`` shape
    ``(T, 3, 3)``. They go into ``img`` (``(h, w, 4)`` uint8) and ``zb`` (``(h, w)`` float64), the nearest kept.
    ``fresh``: the buffers are still empty (they are not sent). Returns False when the helper is not available:
    draw with numpy then."""
    global _broken
    h, w = zb.shape
    X, Y, Z = (np.ascontiguousarray(a, "<f8") for a in (X, Y, Z))
    C = np.ascontiguousarray(C, "<f8")
    n = len(X)
    with _lock:
        p = _helper()
        if p is None:
            return False
        try:
            p.stdin.write(b"SXR1" + struct.pack("<IIII", w, h, n, 0 if fresh else 1))
            if not fresh:
                p.stdin.write(np.ascontiguousarray(img, np.uint8).data)
                p.stdin.write(np.ascontiguousarray(zb, "<f8").data)
            for a in (X, Y, Z, C):
                p.stdin.write(a.data)
            p.stdin.flush()
            head = _read_exact(p.stdout, 8)
            if bytes(head[:4]) != b"SXR1" or struct.unpack("<I", bytes(head[4:8]))[0] != 0:
                raise OSError("raster helper: bad reply")
            img[...] = np.frombuffer(_read_exact(p.stdout, h * w * 4), np.uint8).reshape(h, w, 4)
            zb[...] = np.frombuffer(_read_exact(p.stdout, h * w * 8), "<f8").reshape(h, w)
            return True
        except (OSError, EOFError, ValueError):
            _broken = True   # numpy from now on, for this process
            try:
                p.kill()
            except OSError:
                pass
            return False


def _dof_numpy(img: np.ndarray, zb: np.ndarray, focus: float, depth_range: float, radius: float):
    """The same depth of field as the helper's, in numpy (slower): blurred levels blended by each pixel's radius."""
    h, w = zb.shape
    r = np.where(np.isfinite(zb), np.minimum(np.abs(zb - focus) / depth_range, 1.0) * radius, radius).astype(np.float32)
    a = img[..., 3:4].astype(np.float32)
    pre = np.concatenate([img[..., :3] * (a / 255.0), a], -1)
    levels = int(np.clip(np.ceil(radius / 3.0) + 1, 2, 10))
    step = radius / (levels - 1)
    out = np.zeros_like(pre)

    def box(x, k, axis):
        pad = [(0, 0)] * 3
        pad[axis] = (k + 1, k)   # c[i + 2k + 1] − c[i]: the window i − k … i + k
        c = np.cumsum(np.pad(x, pad, mode="edge"), axis=axis)
        n = x.shape[axis]
        hi = np.take(c, np.arange(2 * k + 1, 2 * k + 1 + n), axis=axis)
        lo = np.take(c, np.arange(0, n), axis=axis)
        return (hi - lo) / (2 * k + 1)

    for j in range(levels):
        lr = step * j
        wt = np.clip(1.0 - np.abs(r - lr) / step, 0.0, None)[..., None]
        if not wt.any():
            continue
        src = pre
        if j:
            k = max(1, int(np.floor(lr / 2 + 0.5)))   # halves round up, as in the helper
            src = box(box(box(box(pre, k, 1), k, 0), k, 1), k, 0)
        out += wt * src
    alpha = np.clip(out[..., 3:4], 0, 255)
    rgb = np.where(alpha > 0, out[..., :3] * 255.0 / np.maximum(alpha, 1e-6), 0)
    img[..., :3] = np.clip(np.round(rgb), 0, 255).astype(np.uint8)
    img[..., 3] = np.round(alpha[..., 0]).astype(np.uint8)


def depth_of_field(img: np.ndarray, zb: np.ndarray, focus: float, depth_range: float, radius: float):
    r"""Blur an image in place by its depth, sharp at the focus, as a camera's depth of field does.

    ``img`` is ``(h, w, 4)`` uint8 and ``zb`` its depth, ``(h, w)``, larger nearer and $-\infty$ for the
    background. The image is sharp at ``focus`` and fully blurred (``radius`` pixels) ``depth_range`` away. It
    runs in the native helper, else in numpy."""
    global _broken
    h, w = zb.shape
    if not (radius >= 0.5):
        return
    depth_range = depth_range if depth_range > 0 else 1.0
    with _lock:
        p = _helper()
        if p is not None:
            try:
                p.stdin.write(b"SXD1" + struct.pack("<IIII", w, h, 0, 0) + struct.pack("<ddd", focus, depth_range, radius))
                p.stdin.write(np.ascontiguousarray(img, np.uint8).data)
                p.stdin.write(np.ascontiguousarray(zb, "<f8").data)
                p.stdin.flush()
                head = _read_exact(p.stdout, 8)
                if bytes(head[:4]) != b"SXR1" or struct.unpack("<I", bytes(head[4:8]))[0] != 0:
                    raise OSError("raster helper: bad reply")
                img[...] = np.frombuffer(_read_exact(p.stdout, h * w * 4), np.uint8).reshape(h, w, 4)
                return
            except (OSError, EOFError, ValueError):
                _broken = True
                try:
                    p.kill()
                except OSError:
                    pass
    _dof_numpy(img, zb, focus, depth_range, radius)


def _ao_numpy(img: np.ndarray, zb: np.ndarray, radius: float, reach: float, strength: float):
    """Ambient occlusion in numpy (the helper's method without its per-pixel jitter)."""
    h, w = zb.shape
    n = 16
    golden = np.pi * (3 - np.sqrt(5))
    occ = np.zeros((h, w))
    z = np.where(np.isfinite(zb), zb, np.nan)
    bias = reach * 0.02
    with np.errstate(invalid="ignore"):   # the tangent plane's slope (central differences on the same surface)
        gx, gy = np.gradient(z, axis=1), np.gradient(z, axis=0)
    gx = np.where(np.abs(gx) < reach, np.nan_to_num(gx), 0.0)
    gy = np.where(np.abs(gy) < reach, np.nan_to_num(gy), 0.0)
    for i in range(n):
        r = np.sqrt((i + 0.5) / n) * radius
        dx, dy = int(round(r * np.cos(i * golden))), int(round(r * np.sin(i * golden)))
        shifted = np.full((h, w), np.nan)
        ys, yd = (slice(dy, h), slice(0, h - dy)) if dy >= 0 else (slice(0, h + dy), slice(-dy, h))
        xs, xd = (slice(dx, w), slice(0, w - dx)) if dx >= 0 else (slice(0, w + dx), slice(-dx, w))
        shifted[yd, xd] = z[ys, xs]
        dz = shifted - (z + gx * dx + gy * dy)
        with np.errstate(invalid="ignore"):
            occ += np.where((dz > bias) & (dz < 2 * reach), np.clip(1 - dz / reach, 0, None), 0.0)
    occ /= n
    k = np.clip(1 - strength * np.minimum(occ * 2, 1), 0, 1)
    k = np.where(np.isfinite(zb), k, 1.0)
    img[..., :3] = np.round(img[..., :3] * k[..., None]).astype(np.uint8)


def ambient_occlusion(img: np.ndarray, zb: np.ndarray, radius: float, reach: float, strength: float):
    """Darken an image in place where nearby pixels lie nearer, shading creases, hollows and contacts.

    ``img`` is ``(h, w, 4)`` uint8 and ``zb`` its depth. ``radius`` is in pixels, ``reach`` in depth units,
    ``strength`` from 0 to 1. It runs in the native helper, else in numpy."""
    global _broken
    h, w = zb.shape
    if not (radius >= 1 and reach > 0 and strength > 0):
        return
    with _lock:
        p = _helper()
        if p is not None:
            try:
                p.stdin.write(b"SXA1" + struct.pack("<IIII", w, h, 0, 0) + struct.pack("<ddd", radius, reach, strength))
                p.stdin.write(np.ascontiguousarray(img, np.uint8).data)
                p.stdin.write(np.ascontiguousarray(zb, "<f8").data)
                p.stdin.flush()
                head = _read_exact(p.stdout, 8)
                if bytes(head[:4]) != b"SXR1" or struct.unpack("<I", bytes(head[4:8]))[0] != 0:
                    raise OSError("raster helper: bad reply")
                img[...] = np.frombuffer(_read_exact(p.stdout, h * w * 4), np.uint8).reshape(h, w, 4)
                return
            except (OSError, EOFError, ValueError):
                _broken = True
                try:
                    p.kill()
                except OSError:
                    pass
    _ao_numpy(img, zb, radius, reach, strength)


def liquid2d(pos, dye, spacing, left, right, floor, gravity, dt, mixing, shelf, frames):
    """Run the native 2D liquid simulation (position based fluids) and return its frames.

    The particles start at ``pos`` (shape ``(n, 2)``) with ``dye`` (shape ``(n, 3)``, linear colour) and run for
    ``frames`` frames ``dt`` apart. Returns a list of ``(positions, dyes)`` per frame, or None without the helper."""
    global _broken
    pos = np.ascontiguousarray(pos, "<f8")
    dye = np.ascontiguousarray(dye, "<f8")
    n = len(pos)
    with _lock:
        p = _helper()
        if p is None:
            return None
        try:
            flags = 1 if shelf is not None else 0
            p.stdin.write(b"SXF1" + struct.pack("<IIII", n, frames, flags, 0))
            p.stdin.write(struct.pack("<7d", spacing, left, right, floor, gravity, dt, mixing))
            if shelf is not None:
                p.stdin.write(struct.pack("<3d", *shelf))
            p.stdin.write(pos.data)
            p.stdin.write(dye.data)
            p.stdin.flush()
            head = _read_exact(p.stdout, 8)
            if bytes(head[:4]) != b"SXR1" or struct.unpack("<I", bytes(head[4:8]))[0] != 0:
                raise OSError("raster helper: bad reply")
            out = []
            for _ in range(frames):
                raw = np.frombuffer(_read_exact(p.stdout, n * 5 * 8), "<f8")
                out.append((raw[:2 * n].reshape(n, 2).copy(), raw[2 * n:].reshape(n, 3).copy()))
            return out
        except (OSError, EOFError, ValueError):
            _broken = True
            try:
                p.kill()
            except OSError:
                pass
            return None


def _sparse(op, n, rows, cols, vals, k, extra):
    """One ``SXS1`` request: the matrix's lower triangle (rows ≥ cols), op, k and its payload; the reply's floats, or
    None (no helper, or the solve failed: not positive definite, say)."""
    global _broken
    rows = np.ascontiguousarray(rows, "<u4")
    cols = np.ascontiguousarray(cols, "<u4")
    vals = np.ascontiguousarray(vals, "<f8")
    with _lock:
        p = _helper()
        if p is None:
            return None
        try:
            p.stdin.write(b"SXS1" + struct.pack("<IIII", n, len(vals), op, k))
            p.stdin.write(rows.data)
            p.stdin.write(cols.data)
            p.stdin.write(vals.data)
            for e in extra:
                p.stdin.write(np.ascontiguousarray(e, "<f8").data)
            p.stdin.flush()
            head = _read_exact(p.stdout, 8)
            if bytes(head[:4]) != b"SXR1":
                raise OSError("raster helper: bad reply")
            if struct.unpack("<I", bytes(head[4:8]))[0] != 0:
                return None   # the solve failed; the helper is fine
            size = n * k + (k if op == 1 else 0)
            return np.frombuffer(_read_exact(p.stdout, size * 8), "<f8").copy()
        except (OSError, EOFError, ValueError):
            _broken = True
            try:
                p.kill()
            except OSError:
                pass
            return None


def sparse_solve(n, rows, cols, vals, b):
    """Solve a sparse symmetric positive definite linear system by sparse Cholesky factorisation in the helper.

    Returns $x$ with $A x = b$, where ``b`` has shape ``(n,)`` or ``(n, k)`` and the lower triangle of $A$ is given
    as ``(rows, cols, vals)``. Returns None without the helper."""
    b = np.asarray(b, float)
    k = 1 if b.ndim == 1 else b.shape[1]
    out = _sparse(0, n, rows, cols, vals, k, [b.reshape(n, k).T.ravel()])
    if out is None:
        return None
    x = out.reshape(k, n).T
    return x[:, 0] if b.ndim == 1 else x


def sparse_eigen(n, rows, cols, vals, mass, sigma, k):
    r"""Compute the ``k`` smallest eigenpairs of a sparse generalised eigenproblem with a diagonal mass matrix.

    The problem is $K \varphi = \lambda M \varphi$, with the lower triangle of $K$ given and
    $M = \operatorname{diag}(\mathrm{mass})$; the eigenvectors are $M$-orthonormal and ``sigma`` lies below the
    smallest $\lambda$. Returns $\lambda$ ascending and $\varphi$ of shape $(n, k)$, or None without the helper."""
    out = _sparse(1, n, rows, cols, vals, k, [np.asarray(mass, float), np.array([float(sigma)])])
    if out is None:
        return None
    return out[:k], out[k:].reshape(k, n).T
