r"""Protein folding simulated with a structure-based model, a chain of beads that folds from a random coil into a known native structure.

This module runs the simulation offline in numpy, in seconds, and returns a folding trajectory with its
observables per frame: the fraction of native contacts, the RMSD to the native structure, the radius of gyration,
the energy, the secondary structure, hydrogen bonds and burial. A reader uses it to show how a small protein folds;
``foldview``, ``foldplots``, ``foldtime`` and ``funnel`` draw what it computes, and ``dynamics`` does the same for
trajectories from real molecular dynamics::

    f = chem.fold("1L2Y")              # a Protein, a PDB ID or a file: the native structure to fold into
    f.ca                               # (F, n, 3) Å per frame, aligned onto the native structure
    f.q, f.rmsd, f.rg, f.energy        # per frame: fraction of native contacts, RMSD to native (Å), radius of
                                       # gyration (Å), potential energy (in units of the well depth)
    f.ss                               # (F, n) secondary structure per frame from the alpha-carbon trace (H, E or C)
    f.formed                           # (F, n_contacts) which native contacts are formed
    f.hbonds()                         # the native backbone hydrogen bonds and which are made per frame
    f.burial()                         # (F, n) neighbours of each residue's alpha carbon within 10 Å per frame
    f.settled()                        # (n,) the frame each residue settled into its native place

The model (Clementi, Nymeyer and Onuchic, J. Mol. Biol. 298, 937 (2000)) is a Gō model that keeps one bead per
residue at its $\mathrm{C}_\alpha$. Its energy is built from the native structure: bonds and bond angles are
harmonic springs about their native values, and each dihedral $\phi$ has the native angle $\phi_0$ as the minimum of

$$ V(\phi) = K_1 \left[1 - \cos(\phi - \phi_0)\right] + K_3 \left[1 - \cos 3(\phi - \phi_0)\right]. $$

Every native contact (residues four or more apart with heavy atoms within 4.5 Å in the structure) is a
Lennard-Jones 12–10 well of depth $\varepsilon$ at the native distance, and all other pairs feel a soft repulsion
(4 Å). The chain moves by Langevin dynamics (the BAOAB integrator) below its folding temperature, starting from a
random coil (a self-avoiding chain relaxed with the native attractions switched off).

This is not a structure prediction: the energy only rewards the contacts of the known native state, so the chain
folds to it by construction (a funnelled landscape, the minimal frustration picture). What it does show faithfully
is the order and the cooperativity of folding for a two-state protein: collapse, nucleation of local elements,
their zipping and docking. Units are reduced: energies in $\varepsilon$, temperatures in $\varepsilon / k_B$, time
in $\tau$ (bead mass 1, lengths in Å).

Several replicas run at once (vectorised), in chunks of steps until one has folded and stayed folded; of those that
folded, the one with the median folding time is kept, from the coil to a stretch after it has folded. Results are
cached under ``chem/fold`` in the cache folder (see :mod:`splinx.storage`), keyed by the native coordinates and
every parameter; a fixed seed makes runs reproducible."""
from __future__ import annotations

import hashlib
import os

import numpy as np

from .. import storage

__all__ = ["Folding", "FoldHBonds", "fold"]

_VERSION = 3
# force constants (Clementi et al. 2000), in ε, Å and radians
K_BOND, K_ANGLE, K_DIH1, K_DIH3 = 100.0, 20.0, 1.0, 0.5
SIGMA_REP = 4.0  # Å, the non-native repulsion
CONTACT_CUTOFF = 4.5  # Å between heavy atoms of residues |i − j| ≥ 4
Q_FACTOR = 1.2  # a native contact counts as formed within 1.2 × its native distance
FOLDED_Q = 0.88  # folded: Q at or above this, held
MAX_CHUNKS = 6  # the run is extended by its steps this many times at most, until a replica folds


# ---------------------------------------------------------------- the model
class GoModel:
    r"""The $\mathrm{C}_\alpha$ structure-based model of a native structure ``native`` ($n \times 3$, Å) with native
    ``contacts`` ($k \times 2$) residue pairs: :meth:`forces` / :meth:`energy` of a batch of conformations
    ($B \times n \times 3$)."""

    def __init__(self, native, contacts):
        X = np.asarray(native, float)
        self.native, self.n = X, len(X)
        n = self.n
        self.contacts = np.asarray(contacts, int).reshape(-1, 2)
        b = X[1:] - X[:-1]
        self.r0 = np.linalg.norm(b, axis=1)
        self.theta0 = _angles(X[None])[0]
        self.phi0 = _dihedrals(X[None])[0]
        # pair matrices: native well (σ = native distance) or repulsion, residues four or more apart
        i, j = np.triu_indices(n, 4)
        self.nat = np.zeros((n, n), bool)
        self.nat[self.contacts[:, 0], self.contacts[:, 1]] = True
        self.nat |= self.nat.T
        D = np.linalg.norm(X[:, None] - X[None], axis=2)
        self.pair = np.zeros((n, n), bool)
        self.pair[i, j] = self.pair[j, i] = True
        self.rep_off = self.pair.astype(float)  # every pair repels (the coil)
        self.rep_on = (self.pair & ~self.nat).astype(float)  # non-native pairs repel
        self.sig_c = D[self.contacts[:, 0], self.contacts[:, 1]]
        self.sig_c2 = self.sig_c ** 2

    def forces(self, X, attract: bool = True):
        r"""(forces ($B \times n \times 3$), potential energies ($B$)) of the conformations ``X`` ($B \times n \times 3$);
        ``attract=False``: the native wells replaced by the repulsion (a coil)."""
        F = np.zeros_like(X)
        # bonds
        d = X[:, 1:] - X[:, :-1]
        r = np.sqrt((d * d).sum(-1))
        dr = r - self.r0
        g = (2 * K_BOND * dr / r)[..., None] * d
        F[:, 1:] -= g
        F[:, :-1] += g
        E = K_BOND * (dr * dr).sum(-1)
        # angles
        a, c = X[:, :-2] - X[:, 1:-1], X[:, 2:] - X[:, 1:-1]
        la, lc = np.sqrt((a * a).sum(-1)), np.sqrt((c * c).sum(-1))
        cos = np.clip((a * c).sum(-1) / (la * lc), -0.999999, 0.999999)
        th = np.arccos(cos)
        dth = th - self.theta0
        E += K_ANGLE * (dth * dth).sum(-1)
        k = (2 * K_ANGLE * dth / np.sqrt(1 - cos * cos))[..., None]  # −dV/dθ · dθ/dcos … = +k dcos
        ga = (c / (la * lc)[..., None] - cos[..., None] * a / (la * la)[..., None])
        gc = (a / (la * lc)[..., None] - cos[..., None] * c / (lc * lc)[..., None])
        F[:, :-2] += k * ga
        F[:, 2:] += k * gc
        F[:, 1:-1] -= k * (ga + gc)
        # dihedrals
        b1, b2, b3 = X[:, 1:-2] - X[:, :-3], X[:, 2:-1] - X[:, 1:-2], X[:, 3:] - X[:, 2:-1]
        m, nn = np.cross(b1, b2), np.cross(b2, b3)
        lb2 = np.sqrt((b2 * b2).sum(-1))
        phi = np.arctan2(lb2 * (b1 * nn).sum(-1), (m * nn).sum(-1))
        dp = phi - self.phi0
        E += (K_DIH1 * (1 - np.cos(dp)) + K_DIH3 * (1 - np.cos(3 * dp))).sum(-1)
        dV = K_DIH1 * np.sin(dp) + 3 * K_DIH3 * np.sin(3 * dp)
        mm, n2 = (m * m).sum(-1), (nn * nn).sum(-1)
        gi = -(lb2 / mm)[..., None] * m
        gl = (lb2 / n2)[..., None] * nn
        s1, s3 = ((b1 * b2).sum(-1) / (lb2 * lb2))[..., None], ((b3 * b2).sum(-1) / (lb2 * lb2))[..., None]
        gj = s3 * gl - (s1 + 1) * gi
        gk = s1 * gi - (s3 + 1) * gl
        dV = dV[..., None]
        F[:, :-3] -= dV * gi
        F[:, 1:-2] -= dV * gj
        F[:, 2:-1] -= dV * gk
        F[:, 3:] -= dV * gl
        # pairs (dense: n is small): repulsion between non-native pairs, 12–10 wells at the native contacts
        G = X @ np.swapaxes(X, 1, 2)
        d = np.einsum("bii->bi", G)
        r2 = np.maximum(d[:, :, None] + d[:, None, :] - 2 * G, 0.01)
        inv = 1.0 / r2
        s = (SIGMA_REP * SIGMA_REP) * inv
        s3 = s * s * s
        rep = s3 * s3 * (self.rep_on if attract else self.rep_off)
        f = (12 * rep) * inv
        E += 0.5 * rep.sum((1, 2))
        if attract and len(self.contacts):
            ci, cj = self.contacts[:, 0], self.contacts[:, 1]
            rn = r2[:, ci, cj]
            sn = self.sig_c2 / rn
            s5 = sn * sn * sn * sn * sn
            s6 = s5 * sn
            E += (5 * s6 - 6 * s5).sum(-1)
            fn = 60 * (s6 - s5) / rn  # −dV/dr / r
            f[:, ci, cj] = fn
            f[:, cj, ci] = fn
        F += f.sum(-1)[..., None] * X - f @ X
        return F, E

    def q(self, X) -> np.ndarray:
        r"""Formed native contacts ($\ldots \times k$) of conformations ``X`` ($\ldots \times n \times 3$)."""
        i, j = self.contacts[:, 0], self.contacts[:, 1]
        r = np.linalg.norm(X[..., i, :] - X[..., j, :], axis=-1)
        return r < Q_FACTOR * self.sig_c


def _angles(X):
    a, c = X[:, :-2] - X[:, 1:-1], X[:, 2:] - X[:, 1:-1]
    cos = (a * c).sum(-1) / (np.linalg.norm(a, axis=-1) * np.linalg.norm(c, axis=-1))
    return np.arccos(np.clip(cos, -1, 1))


def _dihedrals(X):
    b1, b2, b3 = X[:, 1:-2] - X[:, :-3], X[:, 2:-1] - X[:, 1:-2], X[:, 3:] - X[:, 2:-1]
    m, nn = np.cross(b1, b2), np.cross(b2, b3)
    return np.arctan2(np.linalg.norm(b2, axis=-1) * (b1 * nn).sum(-1), (m * nn).sum(-1))


def native_contacts(p, cutoff: float = CONTACT_CUTOFF, min_sep: int = 4) -> np.ndarray:
    r"""The native contacts of a structure: ($k \times 2$) residue pairs $i < j$ with $j - i \ge$ ``min_sep`` and
    heavy atoms within ``cutoff`` Å in the structure ``p`` (a :class:`~splinx.chem.Protein`); for a
    $\mathrm{C}_\alpha$-only structure, $\mathrm{C}_\alpha$ within 8 Å."""
    n = len(p)
    heavy = np.array([e != "H" for e in p.elements], bool)
    owner = p.atom_res
    use = heavy & (owner >= 0)
    if use.sum() <= n + 1:  # Cα only
        D = np.linalg.norm(p.ca[:, None] - p.ca[None], axis=2)
        i, j = np.nonzero(np.triu(D < 8.0, min_sep))
        return np.c_[i, j]
    P, o = p.coords[use], owner[use]
    from .proteins import _pairs
    got = list(_pairs(P, cutoff))
    if not got:
        return np.zeros((0, 2), int)
    a, b = np.concatenate([g[0] for g in got]), np.concatenate([g[1] for g in got])
    ri, rj = np.minimum(o[a], o[b]), np.maximum(o[a], o[b])
    keep = rj - ri >= min_sep
    pairs = np.unique(np.c_[ri[keep], rj[keep]], axis=0)
    return pairs.astype(int)


def go_model(p) -> GoModel:
    r"""The $\mathrm{C}_\alpha$ structure-based model of protein ``p`` (first segment of the first chain)."""
    from .proteins import Protein
    if not isinstance(p, Protein):
        from .proteins import protein
        p = protein(p)
    return GoModel(p.ca, native_contacts(p))


# ---------------------------------------------------------------- dynamics
def _coil(n, r0, rng, B):
    r"""$B$ self-avoiding random chains ($B \times n \times 3$) with bond lengths $r_0$ and bond angles about $110^\circ$."""
    out = np.zeros((B, n, 3))
    for b in range(B):
        for _ in range(200):
            X = np.zeros((n, 3))
            d = rng.normal(size=3)
            d /= np.linalg.norm(d)
            X[1] = r0[0] * d
            ok = True
            for k in range(2, n):
                for _ in range(60):
                    prev = X[k - 1] - X[k - 2]
                    prev /= np.linalg.norm(prev)
                    v = rng.normal(size=3)
                    v -= (v @ prev) * prev
                    v /= np.linalg.norm(v)
                    th = np.radians(rng.uniform(55, 80))  # the turn from straight on: angles 100–125°
                    nd = np.cos(th) * prev + np.sin(th) * v
                    cand = X[k - 1] + r0[k - 1] * nd
                    if k < 3 or np.min(np.linalg.norm(X[:k - 2] - cand, axis=1)) > 4.2:
                        X[k] = cand
                        break
                else:
                    ok = False
                    break
            if ok:
                break
        out[b] = X - X.mean(0)
    return out


def _kabsch(A, B):
    r"""$A$ ($\ldots \times n \times 3$) turned and moved onto $B$ ($n \times 3$ or $\ldots \times n \times 3$); returns (moved $A$, RMSD)."""
    ca = A.mean(-2, keepdims=True)
    cb = B.mean(-2, keepdims=True)
    H = np.swapaxes(A - ca, -1, -2) @ (B - cb)
    U, _, Vt = np.linalg.svd(H)
    d = np.sign(np.linalg.det(U @ Vt))
    d = np.where(d == 0, 1.0, d)
    D = np.zeros(H.shape)
    D[..., 0, 0] = D[..., 1, 1] = 1.0
    D[..., 2, 2] = d
    R = U @ D @ Vt
    M = (A - ca) @ R + cb
    rmsd = np.sqrt(((M - B) ** 2).sum(-1).mean(-1))
    return M, rmsd


class _Run:
    r"""Langevin dynamics (BAOAB) of ``replicas`` chains under ``model`` at temperature $T$, from random coils:
    :meth:`advance` runs more steps, keeping every ``stride``-th conformation in ``X`` ($B \times$ frames $\times n
    \times 3$) and its energy in ``E`` ($B \times$ frames)."""

    def __init__(self, model: GoModel, T: float, stride: int, replicas: int, seed: int, dt: float, gamma: float,
                 relax: int):
        self.model, self.stride = model, stride
        self.rng = rng = np.random.default_rng(seed)
        X = _coil(model.n, model.r0, rng, replicas)
        hot = max(3.0 * T, 1.5)
        self.c1 = np.exp(-gamma * dt)
        self.h = 0.5 * dt
        # the coil first relaxes hot with no attraction (bonds and angles settle, no structure forms), then cools
        # to the run's temperature, still a coil, and folds
        self.V = rng.normal(size=X.shape) * np.sqrt(hot)
        self.X = X
        self.F, _ = model.forces(X, attract=False)
        self._steps(relax, hot, False)
        self._steps(100, T, False)
        self.c2 = np.sqrt((1 - self.c1 * self.c1) * T)
        self.F, E = model.forces(self.X)
        self.keep_X, self.keep_E = [self.X.copy()], [E.copy()]

    def _steps(self, n, T, attract, keep=False):
        c1, h, rng, X, V, F = self.c1, self.h, self.rng, self.X, self.V, self.F
        c2 = np.sqrt((1 - c1 * c1) * T)
        for s in range(1, n + 1):
            V += h * F
            X += h * V
            V = c1 * V + c2 * rng.normal(size=X.shape)
            X += h * V
            F, E = self.model.forces(X, attract)
            V += h * F
            if keep and s % self.stride == 0:
                self.keep_X.append(X.copy())
                self.keep_E.append(E.copy())
        self.X, self.V, self.F = X, V, F

    def advance(self, steps: int, T: float):
        self._steps(steps, T, True, keep=True)

    @property
    def frames(self):
        return np.stack(self.keep_X, 1), np.stack(self.keep_E, 1)


def _fold_time(q, level: float, hold: int):
    """The first frame from which $Q$ stays at or above ``level`` for ``hold`` frames ($-1$: never)."""
    above = q >= level
    run = 0
    for k, a in enumerate(above.tolist()):
        run = run + 1 if a else 0
        if run >= hold:
            return k - hold + 1
    return -1


# ---------------------------------------------------------------- per-frame secondary structure from Cα only
def ca_ss(X) -> np.ndarray:
    r"""Secondary structure ($\ldots \times n$) of $\mathrm{C}_\alpha$ traces ``X`` ($\ldots \times n \times 3$), from
    $\mathrm{C}_\alpha$ distances and angles alone (after P-SEA, Labesse et al. 1997).

    "H" where the $i \to i+2$, $i+3$, $i+4$ distances and the angle and dihedral of a residue's neighbours look like an
    $\alpha$ helix, "E" where they look like an extended strand that has a partner strand nearby (a $\mathrm{C}_\alpha$
    within 6 Å on a residue at least three away), "C" elsewhere."""
    X = np.asarray(X, float)
    shp = X.shape[:-2]
    X = X.reshape((-1,) + X.shape[-2:])
    B, n, _ = X.shape
    ss = np.full((B, n), "C")
    if n < 5:
        return ss.reshape(shp + (n,))
    d2 = np.full((B, n), np.nan)
    d3 = np.full((B, n), np.nan)
    d4 = np.full((B, n), np.nan)
    d2[:, :-2] = np.linalg.norm(X[:, 2:] - X[:, :-2], axis=-1)
    d3[:, :-3] = np.linalg.norm(X[:, 3:] - X[:, :-3], axis=-1)
    d4[:, :-4] = np.linalg.norm(X[:, 4:] - X[:, :-4], axis=-1)
    ang = np.full((B, n), np.nan)
    ang[:, 1:-1] = np.degrees(_angles(X))
    dih = np.full((B, n), np.nan)
    dih[:, 1:-2] = np.degrees(_dihedrals(X))
    with np.errstate(invalid="ignore"):
        # a helical start at i: residues i … i+4 a helical turn (P-SEA's α criteria, with tolerance)
        hel = (np.abs(d2 - 5.5) < 0.6) & (np.abs(d3 - 5.3) < 0.8) & (np.abs(d4 - 6.4) < 0.9)
        hel_a = (np.abs(ang - 91) < 16) & (np.abs(dih - 50) < 25)
        ext_a = (np.abs(ang - 124) < 28) & (np.abs(dih) > 105)
    H = np.zeros((B, n), bool)
    hs = hel.copy()
    hs[:, 1:] &= hel_a[:, 1:]
    hs[:, :-1] &= hs[:, 1:]  # two helical starts in a row (one alone is a turn): residues i … i+5
    hs[:, -1] = False
    for k in range(6):
        H[:, k:] |= hs[:, :n - k]
    D = np.linalg.norm(X[:, :, None] - X[:, None], axis=-1)
    far = np.abs(np.arange(n)[:, None] - np.arange(n)[None]) >= 3
    partner = ((D < 6.0) & far).any(-1)
    es = np.zeros((B, n), bool)
    es[:, 1:-1] = ext_a[:, 1:-1]
    E = np.zeros((B, n), bool)
    # an extended stretch of three or more residues with partners
    run = es & partner
    E[:, 1:-1] = run[:, :-2] & run[:, 1:-1] | run[:, 1:-1] & run[:, 2:]
    E &= ~H
    ss[H] = "H"
    ss[E] = "E"
    return ss.reshape(shp + (n,))


def _hysteresis(ss, on: int = 3, off: int = 3):
    r"""Per residue, a code changes only after it has held for ``on`` frames (into H / E) or ``off`` (to C): no
    flicker over frames ($F \times n$)."""
    F, n = ss.shape
    out = ss.copy()
    cur = ss[0].copy()
    cand = ss[0].copy()
    cnt = np.zeros(n, int)
    for k in range(F):
        s = ss[k]
        same = s == cand
        cnt = np.where(same, cnt + 1, 1)
        cand = np.where(same, cand, s)
        need = np.where(cand == "C", off, on)
        change = (cand != cur) & (cnt >= need)
        cur = np.where(change, cand, cur)
        out[k] = cur
    return out


# ---------------------------------------------------------------- the result
class Folding:
    r"""A folding trajectory with the chain's positions and its observables per frame (see the module).

    ``protein`` is the native :class:`~splinx.chem.Protein`, ``native`` ($n \times 3$) its $\mathrm{C}_\alpha$, and
    ``ca`` ($F \times n \times 3$) the chain per frame aligned onto it (frames continuous: no rotation jumps while the
    chain is a coil).

    Per frame: ``time`` ($F$) in $\tau$; ``q``, ``rmsd``, ``rg``, ``energy`` ($F$); ``contacts`` ($k \times 2$) native
    residue pairs and ``formed`` ($F \times k$); ``ss`` ($F \times n$) secondary structure from the $\mathrm{C}_\alpha$
    trace (with hysteresis: no flicker), ``native_ss`` that of the native $\mathrm{C}_\alpha$ trace.

    Also ``folded``, the frame from which it stays folded, ``T`` the temperature (in $\varepsilon / k_B$) and
    ``params``, everything the run depended on."""

    def __init__(self, protein, native, ca, time, energy, contacts, folded, T, params):
        self.protein = protein
        self.native = np.asarray(native, float)
        self.time, self.energy = np.asarray(time, float), np.asarray(energy, float)
        self.contacts = np.asarray(contacts, int).reshape(-1, 2)
        self.T, self.params, self.folded = float(T), dict(params), int(folded)
        self.ca = _align_frames(np.asarray(ca, float), self.native, None)
        i, j = self.contacts[:, 0], self.contacts[:, 1]
        sig = np.linalg.norm(self.native[i] - self.native[j], axis=1)
        r = np.linalg.norm(self.ca[:, i] - self.ca[:, j], axis=-1)
        self.formed = r < Q_FACTOR * sig
        self.q = self.formed.mean(1) if len(self.contacts) else np.zeros(len(self.ca))
        self.ca = _align_frames(self.ca, self.native, self.q)
        _, self.rmsd = _kabsch(self.ca, self.native)
        c = self.ca - self.ca.mean(1, keepdims=True)
        self.rg = np.sqrt((c * c).sum(-1).mean(-1))
        self.native_ss = ca_ss(self.native)
        self.ss = _hysteresis(ca_ss(self.ca))

    def __len__(self):
        return len(self.ca)

    def hbonds(self, tol: float = 1.0) -> "FoldHBonds":
        r"""The native structure's backbone hydrogen bonds and, per frame, which of them the chain has made (see
        :class:`FoldHBonds`; ``tol``: Å beyond the native $\mathrm{C}_\alpha$–$\mathrm{C}_\alpha$ distance within which a
        bond counts as made)."""
        key = round(float(tol), 4)
        got = self.__dict__.setdefault("_hbonds", {})
        if key not in got:
            got[key] = _fold_hbonds(self, key)
        return got[key]

    def contacts_held(self) -> np.ndarray:
        r"""($F \times k$) the native contacts formed per frame with hysteresis: made after holding three frames, broken
        after three (:attr:`formed` without its flicker)."""
        got = self.__dict__.get("_held")
        if got is None:
            got = self._held = _hysteresis(np.where(self.formed, "E", "C")) == "E"
        return got

    def contact_flash(self, tau: float = 8.0) -> np.ndarray:
        r"""($F \times k$) a pulse from 0 to 1 as each native contact is made (:meth:`contacts_held` turning on): up within
        a frame or two, down over ``tau`` frames; what the contact map and the 3D contact lines flash by, together."""
        key = round(float(tau), 4)
        got = self.__dict__.setdefault("_flash", {})
        if key not in got:
            from .foldview import _onset_pulse
            got[key] = _onset_pulse(self.contacts_held(), key)
        return got[key]

    def settled(self, level: float = 0.6, smooth: float = 4.0, near: float = 4.0) -> np.ndarray:
        r"""($n$) the frame at which each residue settled into its native place: from then on (to the end) its
        nativeness stays at or above ``level``.

        Nativeness per frame is the mean of what applies to the residue: the share of its native contacts formed
        (:meth:`contacts_held`) and whether its secondary structure is its native helix or strand (:attr:`ss`); a residue
        with neither: whether its $\mathrm{C}_\alpha$ lies within ``near`` Å of its native place (frames are aligned onto
        the native structure). Smoothed over ``smooth`` frames. Early-settling residues form the folding nucleus."""
        key = (round(float(level), 4), round(float(smooth), 4), round(float(near), 4))
        got = self.__dict__.setdefault("_settled", {})
        if key not in got:
            F, n = self.ca.shape[:2]
            parts, count = np.zeros((F, n)), np.zeros(n)
            if len(self.contacts):
                held = self.contacts_held().astype(float)
                M = np.zeros((len(self.contacts), n))
                M[np.arange(len(self.contacts)), self.contacts[:, 0]] = 1
                M[np.arange(len(self.contacts)), self.contacts[:, 1]] = 1
                k = M.sum(0)
                has = k > 0
                parts[:, has] += (held @ M)[:, has] / k[has]
                count += has
            el = np.isin(self.native_ss, ["H", "E"])
            parts[:, el] += (self.ss[:, el] == self.native_ss[el][None]).astype(float)
            count += el
            alone = count == 0  # neither contacts nor helix / strand: its place, then
            parts[:, alone] += (np.linalg.norm(self.ca[:, alone] - self.native[None, alone], axis=-1)
                                < near).astype(float)
            count += alone
            score = parts / count
            if smooth > 0 and F > 2:
                from .trajectories import _gauss
                score = _gauss(score, float(smooth), False)
            # the last frame below the level, plus one (0: native-like throughout; F − 1 at most)
            below = score < level
            last = np.where(below.any(0), F - 1 - np.argmax(below[::-1], axis=0), -1)
            got[key] = np.minimum(last + 1, F - 1).astype(int)
        return got[key]

    def burial(self, radius: float = 10.0) -> np.ndarray:
        r"""($F \times n$) per frame how many other residues' $\mathrm{C}_\alpha$ lie within ``radius`` Å of each residue's
        $\mathrm{C}_\alpha$ (its chain neighbours, two either side, left out): low in the coil, high for a residue buried
        in the core."""
        key = round(float(radius), 4)
        got = self.__dict__.setdefault("_burial", {})
        if key not in got:
            X = self.ca
            n = X.shape[1]
            far = np.abs(np.arange(n)[:, None] - np.arange(n)[None]) > 2
            out = np.empty(X.shape[:2], np.int16)
            for a in range(0, len(X), 64):
                D = np.linalg.norm(X[a:a + 64, :, None] - X[a:a + 64, None], axis=-1)
                out[a:a + 64] = ((D < key) & far).sum(-1)
            got[key] = out
        return got[key]

    def __repr__(self):
        nm = getattr(self.protein, "name", "") or "protein"
        return (f"Folding({nm!r}, {len(self)} frames, {self.native.shape[0]} residues, {len(self.contacts)} native "
                f"contacts, T={self.T:g}, folded at frame {self.folded})")


class FoldHBonds:
    r"""The backbone hydrogen bonds of a folding's native structure and which of them are made per frame.

    Returned by ``f.hbonds()``: ``pairs`` ($m \times 2$) residues $i < j$ of the segment (a pair bonded both ways, as
    across an antiparallel sheet, once), ``kind`` ($m$) "H" (within a helix, $i \to i + 3$ to $i + 5$), "E" (across
    strands) or "T" (turns, caps), ``d0`` ($m$) the native $\mathrm{C}_\alpha$–$\mathrm{C}_\alpha$ distances (Å),
    ``formed`` ($F \times m$).

    The bonds are found in the native structure's own atoms as DSSP finds them (the $\mathrm{N{-}H \cdots O{=}C}$
    electrostatic energy below $-0.5$ kcal/mol; residues three or more apart). A folding trajectory has only
    $\mathrm{C}_\alpha$ positions, so whether a bond is made in a frame is read from the $\mathrm{C}_\alpha$ geometry:
    the pair's $\mathrm{C}_\alpha$–$\mathrm{C}_\alpha$ distance within ``tol`` Å of its native value, and for a helix
    bond the residues between also helical in that frame (:attr:`Folding.ss`). A bond counts as made after it has held
    for three frames and as broken after three (no flicker).

    This is the geometric signature of the bond, not the bond itself: no N, H or O positions exist in the model. A
    $\mathrm{C}_\alpha$-only native gives the bonds from its $\mathrm{C}_\alpha$ trace instead: $i \to i + 4$ in its
    helices and each strand residue's nearest partner within 5.5 Å on another strand."""

    def __init__(self, pairs, kind, d0, formed):
        self.pairs = np.asarray(pairs, int).reshape(-1, 2)
        self.kind = np.asarray(kind, "<U1")
        self.d0 = np.asarray(d0, float)
        self.formed = np.asarray(formed, bool)

    def __len__(self):
        return len(self.pairs)

    def __repr__(self):
        c = {k: int((self.kind == k).sum()) for k in "HET"}
        return f"FoldHBonds({len(self)} bonds: {c['H']} helix, {c['E']} sheet, {c['T']} turn)"


def _native_hbonds(f):
    r"""(pairs ($m \times 2$), kind ($m$)) of the native backbone H-bonds of the folded segment (see :class:`FoldHBonds`)."""
    p = f.protein
    a, b = f.params.get("seg", (0, len(f.native)))
    n = b - a
    nss = np.asarray(f.native_ss)
    bb = getattr(p, "_bb", None)
    have = bb is not None and all(len(bb.get(k, ())) == len(p.ca) for k in ("N", "C", "O")) and \
        all((bb[k][a:b] >= 0).mean() > 0.9 for k in ("N", "C", "O"))
    pairs = set()
    if have:
        from .proteins import _hbonds
        R = len(p.ca)
        keys = _hbonds(p.coords, bb, p.segments)
        for i, j in zip((keys // R).tolist(), (keys % R).tolist()):
            if a <= i < b and a <= j < b and abs(i - j) >= 3:
                pairs.add((min(i, j) - a, max(i, j) - a))
        pss = np.array([("H" if c == "G" else c) for c in p.ss[a:b].tolist()])
    else:
        pss = nss
        for i in range(n - 4):
            if (nss[i:i + 5] == "H").all():
                pairs.add((i, i + 4))
        e = np.flatnonzero(nss == "E")
        if len(e):
            D = np.linalg.norm(f.native[e][:, None] - f.native[e][None], axis=2)
            D[np.abs(e[:, None] - e[None]) < 3] = np.inf
            for r, i in enumerate(e.tolist()):
                j = int(np.argmin(D[r]))
                if D[r, j] < 5.5:
                    pairs.add((min(i, int(e[j])), max(i, int(e[j]))))
    pairs = np.array(sorted(pairs), int).reshape(-1, 2)
    i, j = pairs[:, 0], pairs[:, 1]
    hel = lambda s: (s == "H") | (s == "G")  # noqa: E731
    kind = np.where((j - i <= 5) & (hel(pss[i]) | hel(nss[i])) & (hel(pss[j]) | hel(nss[j])), "H",
                    np.where((j - i >= 3) & ((pss[i] == "E") | (nss[i] == "E")) & ((pss[j] == "E") | (nss[j] == "E")),
                             "E", "T"))
    return pairs, kind


def _fold_hbonds(f, tol: float) -> FoldHBonds:
    pairs, kind = _native_hbonds(f)
    i, j = pairs[:, 0], pairs[:, 1]
    d0 = np.linalg.norm(f.native[i] - f.native[j], axis=1)
    d = np.linalg.norm(f.ca[:, i] - f.ca[:, j], axis=-1)
    ok = d < d0 + tol
    h = np.flatnonzero(kind == "H")
    if len(h):  # a helix bond: the residues it spans helical in that frame too
        hs = (f.ss == "H").astype(float)
        cs = np.c_[np.zeros(len(hs)), np.cumsum(hs, 1)]
        share = (cs[:, j[h] + 1] - cs[:, i[h]]) / (j[h] - i[h] + 1)
        ok[:, h] &= share >= 0.5
    code = np.where(ok, "E", "C")  # held / broken: the hysteresis of the secondary structure
    return FoldHBonds(pairs, kind, d0, _hysteresis(code) == "E")


def _align_frames(X, native, q):
    """Frames turned onto the native structure from the last frame backwards: each onto a blend of the next aligned
    frame and the native (by its $Q^2$), so the folded end sits exactly on the native and the coil turns smoothly."""
    F = len(X)
    out = X.copy()
    out[-1], _ = _kabsch(X[-1], native)
    for k in range(F - 2, -1, -1):
        w = 0.0 if q is None else float(q[k]) ** 2
        ref = (1 - w) * out[k + 1] + w * native if q is not None else out[k + 1]
        out[k], _ = _kabsch(X[k], ref)
    return out


def _key(native, contacts, params) -> str:
    h = hashlib.sha256()
    h.update(np.round(np.asarray(native, float), 3).tobytes())
    h.update(np.asarray(contacts, np.int64).tobytes())
    h.update(repr(sorted(params.items())).encode())
    h.update(str(_VERSION).encode())
    return h.hexdigest()[:24]


def cache_dir() -> str:
    from .sources import cache_dir as cd
    return os.path.join(cd(), "fold")


def fold(source, frames: int = 400, temperature: float | None = None, seed: int = 1, replicas: int = 8,
         steps: int | None = None, dt: float = 0.01, gamma: float = 0.5, tail: float = 0.25,
         cache: bool = True, chain: str | None = None) -> Folding:
    r"""Fold a protein from a random coil into its native structure with the structure-based model and return a :class:`Folding`.

    ``source``: a :class:`~splinx.chem.Protein`, a PDB ID or a file (the first chain, or ``chain``; its first unbroken
    segment). ``frames``: how many frames to keep, evenly in time from the coil to ``tail`` times the folding time
    after the chain has folded.

    ``temperature`` (in $\varepsilon / k_B$; default $0.8$ times an estimate of the folding temperature from the
    contacts per residue): lower folds faster and more directly. ``replicas`` run at once (the one with the median
    folding time is kept); ``steps`` per chunk (default 2500 per residue; up to six chunks run until a replica folds)
    of ``dt`` $\tau$ with friction ``gamma``. Cached (``cache=False``: always run). See the module for the model."""
    from .proteins import Protein, protein
    p = source if isinstance(source, Protein) else protein(source)
    if chain is not None:
        idx = np.flatnonzero(p.res_chain == chain)
        if not len(idx):
            raise ValueError(f"no chain {chain!r} in {p!r}")
        a0 = int(idx[0])
    else:
        a0 = 0
    seg = next(((a, b) for a, b in p.segments if a <= a0 < b), None)
    if seg is None:
        raise ValueError(f"{p!r} has no polymer residues to fold")
    a, b = seg
    if b - a < 8:
        raise ValueError(f"a chain of {b - a} residues is too short to fold")
    contacts = native_contacts(p)
    contacts = contacts[(contacts[:, 0] >= a) & (contacts[:, 1] < b)] - a
    native = p.ca[a:b]
    n = b - a
    if temperature is None:
        # the folding temperature of Cα Gō models grows with the native contacts per residue; this is well below
        # it, where the chain folds within about 10⁵ steps rather than exploring the unfolded basin
        temperature = round(0.25 + 0.12 * len(contacts) / n, 3)
    steps = int(steps if steps is not None else 2500 * n)
    stride = max(steps // 2000, 1)
    params = dict(T=float(temperature), seed=int(seed), replicas=int(replicas), steps=steps, dt=float(dt),
                  gamma=float(gamma), stride=stride, frames=int(frames), tail=float(tail), seg=(int(a), int(b)))
    path = os.path.join(cache_dir(), _key(native, contacts, params) + ".npz")
    if cache and os.path.exists(path):
        storage.touch(path)
        z = np.load(path)
        return Folding(p, native, z["ca"], z["time"], z["energy"], contacts, int(z["folded"]), temperature, params)
    model = GoModel(native, contacts)
    run = _Run(model, float(temperature), stride, int(replicas), int(seed), float(dt), float(gamma),
               relax=max(steps // 20, 200))
    hold = 50  # recorded frames (2.5 % of a chunk) that Q must stay folded
    for chunk in range(MAX_CHUNKS):  # more chunks of steps until a replica has folded and stayed folded a while
        run.advance(steps, float(temperature))
        Xs, Es = run.frames
        Q = model.q(Xs).mean(-1)  # (B, frames)
        tf = np.array([_fold_time(q, FOLDED_Q, hold) for q in Q])
        done = (tf > 0) & (tf * (1 + tail) + hold < Q.shape[1])
        if done.any():
            break
    ok = np.flatnonzero(done)
    if not len(ok):  # none folded in the time allowed: the one that got furthest
        ok = np.array([int(np.argmax(Q[:, -hold:].mean(1)))])
        tf[ok] = Q.shape[1] - 1
    best = ok[np.argmin(np.abs(tf[ok] - np.median(tf[ok])))]
    t_end = min(int(tf[best] * (1 + tail)) + hold, Q.shape[1] - 1)
    pick = np.unique(np.linspace(0, t_end, int(frames)).round().astype(int))
    ca, energy = Xs[best, pick], Es[best, pick]
    time = pick * stride * dt
    folded = int(np.searchsorted(pick, tf[best]))
    if cache:
        os.makedirs(cache_dir(), exist_ok=True)
        with open(path + ".part", "wb") as fh:
            np.savez_compressed(fh, ca=ca, time=time, energy=energy, folded=folded)
        os.replace(path + ".part", path)
        from .sources import cache_dir as chem_dir
        storage.note_write(chem_dir(), storage.cap(storage.CHEM))
    return Folding(p, native, ca, time, energy, contacts, folded, temperature, params)
