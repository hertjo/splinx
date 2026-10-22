"""Cartoons of folding trajectories (:func:`~splinx.chem.fold`): what a cartoon that forms while it plays needs.

Only Cα positions are known per frame, so the cartoon is built from the Cα trace alone, as molecular viewers draw Cα
traces: the ribbon's broad direction at a residue comes from the bonds to its neighbours (their cross product: along
the axis in a helix, in the sheet's plane across a strand), turned to agree along the chain and from frame to frame
and smoothed over time, so ribbons neither twist nor flip. Secondary structure per frame comes from
:attr:`Folding.ss` (the Cα trace's, with hysteresis); each residue's share of coil, helix and strand is smoothed over
``blend`` frames, and the cross-sections, colours and arrowheads blend by those shares, so a helix or a strand forms
gradually (ribbons widen, arrowheads grow) instead of popping in. Positions are smoothed over ``smooth`` frames and
played as a cubic through the frames.
"""
from __future__ import annotations

import numpy as np

from .cartoon import _clean
from .trajectories import _gauss

__all__ = []


def ca_guides(X) -> np.ndarray:
    """Unit guide vectors (…, n, 3) for ribbons through Cα traces X (…, n, 3): at each residue the cross product of
    the bonds to its neighbours (ends: their neighbour's), turned to agree along the chain and smoothed over
    neighbours."""
    X = np.asarray(X, float)
    a = X[..., 1:-1, :] - X[..., :-2, :]
    b = X[..., 2:, :] - X[..., 1:-1, :]
    g = np.cross(a, b)
    g = np.concatenate([g[..., :1, :], g, g[..., -1:, :]], axis=-2)
    g /= np.maximum(np.linalg.norm(g, axis=-1, keepdims=True), 1e-9)
    for k in range(1, g.shape[-2]):  # agree with the previous residue (a strand's zigzag flips it every residue)
        flip = (g[..., k, :] * g[..., k - 1, :]).sum(-1) < 0
        g[..., k, :] = np.where(flip[..., None], -g[..., k, :], g[..., k, :])
    s = g.copy()
    s[..., 1:-1, :] = 0.25 * g[..., :-2, :] + 0.5 * g[..., 1:-1, :] + 0.25 * g[..., 2:, :]
    return s / np.maximum(np.linalg.norm(s, axis=-1, keepdims=True), 1e-9)


def ss_weights(ss, blend: float = 3.0):
    """(weights (F, n, 3) of coil, helix, strand; arrowhead strengths (F, n)) from per-frame secondary structure
    ``ss`` (F, n) of H / G / E / C: elements too short to draw become coil, then everything is smoothed over
    ``blend`` frames (a Gaussian's σ)."""
    ss = np.asarray(ss)
    F, n = ss.shape
    W = np.zeros((F, n, 3))
    A = np.zeros((F, n))
    for k in range(F):
        s = _clean(np.array([("H" if c == "G" else c) for c in ss[k].tolist()]))
        h, e = s == "H", s == "E"
        W[k, :, 1], W[k, :, 2] = h, e
        W[k, :, 0] = ~(h | e)
        A[k] = e & np.r_[~e[1:], True]  # a strand's last residue
    if blend > 0 and F > 2:
        W = _gauss(W, blend, False)
        A = _gauss(A, blend, False)
    W = np.clip(W, 0, None)
    W /= np.maximum(W.sum(-1, keepdims=True), 1e-9)
    return W, np.clip(A, 0, 1)
