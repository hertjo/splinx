"""Seeded random streams for the probability pack, giving the same numbers in every frame, export worker and run.

Animations redraw every frame, often in parallel workers, so random draws must not depend on the order in which they
are made. Every random quantity in the pack comes from a stream named by a seed and keys, and Brownian paths from
fixed increment tables.

    g = sp.substream(7, "particles")             # a numpy Generator for (seed 7, key "particles")
    dW = sp.brownian_table(7, ts, (500, 2))      # Brownian increments on the time grid ts: (len(ts) - 1, 500, 2)

A substream depends only on the seed and its keys (strings or integers), never on what was drawn before, so a script
can add a stream without changing the others, and a frame drawn in a forked worker sees the same draws."""
from __future__ import annotations

import hashlib

import numpy as np

__all__ = ["substream", "brownian_table"]


def _key_words(keys) -> tuple:
    out = []
    for k in keys:
        if isinstance(k, (int, np.integer)) and k >= 0:
            out.append(int(k) & 0xFFFFFFFF)
        else:
            h = hashlib.blake2b(repr(k).encode(), digest_size=4).digest()
            out.append(int.from_bytes(h, "little"))
    return tuple(out)


def substream(seed: int = 0, *keys) -> np.random.Generator:
    """A numpy ``Generator`` for the stream (``seed``, ``keys``…), reproducible across runs, processes and
    platforms.

    It is independent of every other key: PCG64 from a ``SeedSequence`` with the keys as its spawn key."""
    ss = np.random.SeedSequence(entropy=int(seed) & 0xFFFFFFFFFFFFFFFF, spawn_key=_key_words(keys))
    return np.random.Generator(np.random.PCG64(ss))


_TABLES: dict = {}


def brownian_table(seed: int, ts, shape, key="brownian") -> np.ndarray:
    r"""A fixed, cached table of Brownian increments on the time grid ``ts``, each of shape ``shape``.

    Entry $k$ is $W(t_{k+1}) - W(t_k)$ for $k = 0, \dots, \mathrm{len}(ts) - 2$, with independent
    $\mathcal{N}(0, \Delta t_k)$ entries. There is one read-only table per (seed, key, grid, shape), so every frame
    and every worker integrating with it gets the same paths."""
    ts = np.asarray(ts, float)
    shape = (int(shape),) if np.isscalar(shape) else tuple(int(s) for s in shape)
    ck = (int(seed), repr(key), ts.tobytes(), shape)
    tab = _TABLES.get(ck)
    if tab is None:
        if len(_TABLES) > 32:
            _TABLES.clear()
        dt = np.diff(ts)
        if (dt < 0).any() and (dt > 0).any():
            raise ValueError("brownian_table: the time grid must be monotone")
        z = substream(seed, key).standard_normal((len(dt),) + shape)
        tab = z * np.sqrt(np.abs(dt)).reshape((-1,) + (1,) * len(shape))
        tab.setflags(write=False)
        _TABLES[ck] = tab
    return tab
