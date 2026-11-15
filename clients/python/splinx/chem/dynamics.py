r"""All-atom molecular dynamics, measured frame by frame and played with the folding visuals.

A simulation's trajectory file (DCD, XTC, TRR) with its topology becomes an :class:`MD`, usable wherever a
:func:`~splinx.chem.fold` result is: the cartoon, the folding views, the clock, the funnel and the analysis panels.
Use it to show a real simulation the way the coarse-grained folding model is shown, with the fraction of native
contacts, RMSD, secondary structure and hydrogen bonds computed from the atoms. The files themselves are read by
:mod:`~splinx.chem.mdfiles`::

    md = chem.md("protein.pdb", "run.xtc", stride=5)      # reference: the topology's structure (or reference=…)
    md.q, md.rmsd, md.rg, md.ss, md.formed                  # per frame, as a Folding's
    md.hbonds()                                             # the reference's backbone H-bonds, made per frame
    md.atoms([0, 10], "sidechain")                          # aligned all-atom coordinates, read on demand
    w = chem.World(); it = w.add(md, hbonds=True, contacts=True, sticks="sidechain")
    chem.FoldClock(md, …), chem.fold_transition(md), chem.FoldFunnel(md), chem.fold_series(md, "q", …)

What it measures, frame by frame, on the chain it shows (the first unbroken segment of the first chain, or
``chain``):

- **Q**, the fraction of native contacts (Best, Hummer and Eaton, PNAS 110, 17874 (2013)): the heavy-atom pairs of
  residues four or more apart within 4.5 Å in the reference, each pair at distance $r$ (native distance $r_0$)
  counted by

  $$ \frac{1}{1 + e^{\beta (r - \lambda r_0)}} $$

  with $\beta = 5$ per Å and $\lambda = 1.8$.

  A residue contact (``contacts``, ``formed``) is formed when its pairs are, on average, more than half formed.
- **RMSD** of the C$\alpha$ to the reference after superposition, and **Rg** of the C$\alpha$.
- **Secondary structure** from the real backbone as DSSP assigns it (the N–H···O=C electrostatic energy below
  $-0.5$ kcal/mol; the trajectory's own amide hydrogens when the topology has them, else placed as DSSP places them;
  prolines donate none), held for ``steady`` frames before it changes (no flicker). Without carbonyl oxygens:
  from the C$\alpha$ trace (:func:`~splinx.chem.folding.ca_ss`).
- **Hydrogen bonds** (:meth:`MD.hbonds`): the reference's backbone H-bonds, each made in a frame when that frame has
  it by the same energy, not a C$\alpha$ stand-in.
- ``energy``: what you give (one value per frame, for example from the simulation's energy file), else a free
  energy over $(Q, \mathrm{RMSD})$ from how often the frames visit each region, $-\ln P$ in $kT$
  (``energy_unit``); meaningful for a long equilibrium simulation, a rough picture for a single folding event.

Frames are superimposed on the reference's C$\alpha$ (``align="backbone"``: N, C$\alpha$, C, O; ``onto="first"``:
frame 0; ``onto="reference"``: every frame on its own; ``onto="smooth"``, the default, as :func:`~splinx.chem.fold`
does: from the last frame backwards, each onto a blend of the next aligned frame and the reference weighted by
$Q^2$, so an unfolded chain turns smoothly instead of jumping). The trajectory file stays open: the backbone and the atoms the contacts
need are read once (every ``stride``-th frame from ``start`` to ``stop``), everything else (side chains, ligands,
water) when asked for. The derived per-frame data are cached under ``chem/md`` in the cache folder (see
:mod:`splinx.storage`), keyed by the file (path, size, modification time), the topology, the reference and the
options: a second run starts at once.
"""
from __future__ import annotations

import copy
import hashlib
import os

import numpy as np

from .. import storage
from .folding import FoldHBonds, Folding, _hysteresis, _kabsch, ca_ss, native_contacts

__all__ = ["MD", "md"]

_VERSION = 2
BHE_BETA, BHE_LAMBDA, CONTACT_CUTOFF = 5.0, 1.8, 4.5
HB_CUTOFF = -0.5  # kcal/mol


def cache_dir() -> str:
    from .sources import cache_dir as cd
    return os.path.join(cd(), "md")


# ---------------------------------------------------------------- geometry
def _kabsch_rt(A, B):
    r"""Per frame the rotation R (…, 3, 3) and centroids ca, cb with $(A - c_a) R + c_b \approx B$ (never a mirror)."""
    ca = A.mean(-2, keepdims=True)
    cb = B.mean(-2, keepdims=True)
    H = np.swapaxes(A - ca, -1, -2) @ (B - cb)
    U, _, Vt = np.linalg.svd(H)
    d = np.sign(np.linalg.det(U @ Vt))
    d = np.where(d == 0, 1.0, d)
    D = np.zeros(H.shape)
    D[..., 0, 0] = D[..., 1, 1] = 1.0
    D[..., 2, 2] = d
    return U @ D @ Vt, ca, cb


def hbond_matrix(N, CA, C, O, H=None, donor=None, chunk_cells: int = 4_000_000) -> np.ndarray:
    r"""(F, n, n) bool backbone hydrogen bonds per frame of backbones (F, n, 3) each: [f, i, j] when the C=O of
    residue $i$ accepts one from the N–H of residue $j$ (DSSP's electrostatic energy below $-0.5$ kcal/mol, C$\alpha$
    within 9 Å, $\lvert i - j \rvert \ge 2$). ``H``: amide hydrogens (NaN where missing: placed 1 Å from N opposite the previous C=O);
    ``donor`` (n,) which residues can donate (default all but the first)."""
    N, CA, C, O = (np.asarray(a, float) for a in (N, CA, C, O))
    F, n = CA.shape[:2]
    Hp = N.copy()
    co = C[:, :-1] - O[:, :-1]
    co /= np.maximum(np.linalg.norm(co, axis=-1, keepdims=True), 1e-9)
    Hp[:, 1:] = N[:, 1:] + co
    if H is not None:
        H = np.asarray(H, float)
        have = ~np.isnan(H).any(-1)
        Hp = np.where(have[..., None], H, Hp)
    dn = np.ones(n, bool) if donor is None else np.asarray(donor, bool).copy()
    if donor is None:
        dn[0] = False
    sep = np.abs(np.arange(n)[:, None] - np.arange(n)[None]) >= 2
    mask0 = sep & dn[None, :]
    q = 0.084 * 332.0
    out = np.zeros((F, n, n), bool)
    step = max(1, chunk_cells // max(n * n, 1))

    def r(P, Q):
        return np.maximum(np.sqrt(((P - Q) ** 2).sum(-1)), 0.5)

    for s in range(0, F, step):
        e = slice(s, s + step)
        Cc = np.nan_to_num(CA[e], nan=1e6)
        sq = (Cc * Cc).sum(-1)
        D2 = sq[:, :, None] + sq[:, None, :] - 2 * Cc @ np.swapaxes(Cc, 1, 2)  # Cα pairs within 9 Å only
        fi, ii, jj = np.nonzero((D2 < 81.0) & mask0)
        fi = fi + s
        with np.errstate(invalid="ignore"):
            E = q * (1 / r(O[fi, ii], N[fi, jj]) + 1 / r(C[fi, ii], Hp[fi, jj]) - 1 / r(O[fi, ii], Hp[fi, jj])
                     - 1 / r(C[fi, ii], N[fi, jj]))
            g = E < HB_CUTOFF
        out[fi[g], ii[g], jj[g]] = True
    return out


def dssp_frames(hb, segments=None) -> np.ndarray:
    """(F, n) secondary structure (H, G, E, C) per frame from hydrogen bonds (F, n, n) (:func:`hbond_matrix`)."""
    from .proteins import _dssp_keys
    hb = np.asarray(hb, bool)
    F, n = hb.shape[:2]
    seg = segments or [(0, n)]
    out = np.empty((F, n), "<U1")
    for k in range(F):
        out[k] = _dssp_keys(np.flatnonzero(hb[k].reshape(-1)).astype(np.int64), n, seg)
    return out


def free_energy(q, r, bins: int = 30, sigma: float = 1.2) -> np.ndarray:
    r"""Per frame $-\ln P(Q, \mathrm{RMSD})$ in $kT$ (0 at the most visited region), $P$ from a smoothed 2D
    histogram of every frame."""
    q, r = np.asarray(q, float), np.asarray(r, float)
    if len(q) < 2:
        return np.zeros(len(q))
    qe = np.linspace(min(q.min(), 0.0), max(q.max(), 1e-6) + 1e-9, bins + 1)
    re = np.linspace(r.min() - 1e-9, r.max() + 1e-9, bins + 1)
    Hh, _, _ = np.histogram2d(q, r, (qe, re))
    k = np.arange(-3, 4)
    w = np.exp(-0.5 * (k / sigma) ** 2)
    w /= w.sum()
    for ax in (0, 1):
        Hh = np.apply_along_axis(lambda v: np.convolve(np.pad(v, 3, mode="edge"), w, "valid"), ax, Hh)
    P = Hh / Hh.sum()
    iq = np.clip(np.searchsorted(qe, q) - 1, 0, bins - 1)
    ir = np.clip(np.searchsorted(re, r) - 1, 0, bins - 1)
    G = -np.log(np.maximum(P[iq, ir], 1e-12))
    return G - G.min()


# ---------------------------------------------------------------- the trajectory
class MD(Folding):
    r"""An all-atom MD trajectory with its per-frame observables, usable wherever a folding result is.

    See the module. It has everything a :class:`~splinx.chem.Folding` has (``protein``: the reference structure,
    ``native`` its C$\alpha$, ``ca`` (F, n, 3) aligned, ``q``, ``rmsd``, ``rg``, ``energy``, ``contacts``, ``formed``, ``ss``, ``native_ss``, ``folded``,
    ``time``, :meth:`hbonds`, :meth:`burial`, :meth:`settled`, …) plus ``topology`` (the topology's
    :class:`~splinx.chem.Protein`), ``file`` (the open :class:`~splinx.chem.mdfiles.TrajectoryFile`),
    ``frame_index`` (F,) the file's frames used, ``backbone`` {"N", "CA", "C", "O"}: (F, n, 3) aligned (None
    without a backbone), ``q_atoms`` (F,) Best–Hummer–Eaton $Q$, ``time`` in ns (``time_unit``), and :meth:`atoms`
    for any atoms of any frame, aligned."""

    time_unit = "ns"

    def __init__(self, topology, trajectory, reference=None, stride: int = 1, start: int = 0, stop=None,
                 chain: str | None = None, align: str = "ca", onto: str = "smooth", steady: int = 3, energy=None,
                 engine: str = "auto", cache: bool = True, unwrap: bool = True):
        from .mdfiles import TrajectoryFile, load_topology, open_trajectory
        tf = trajectory if isinstance(trajectory, TrajectoryFile) else open_trajectory(trajectory, engine=engine)
        top, keep = load_topology(topology, tf.natoms)
        if align not in ("ca", "backbone", None, False):
            raise ValueError(f'align is "ca", "backbone" or None, not {align!r}')
        if onto not in ("smooth", "reference", "first"):
            raise ValueError(f'onto is "smooth", "reference" or "first", not {onto!r}')
        self.file, self.topology, self._keep = tf, top, np.asarray(keep, int)
        self.unwrap = bool(unwrap)
        n_at = len(top.coords)
        key = np.char.add(np.char.add(top.chain, "|"), np.char.add(top.resi.astype(str), top.icode))
        first = np.r_[True, key[1:] != key[:-1]] if n_at else np.zeros(0, bool)
        self._anchor = np.flatnonzero(first)[np.cumsum(first) - 1] if n_at else np.zeros(0, int)
        has = top.atom_res >= 0
        ca_all = top._bb["CA"]
        self._anchor[has] = ca_all[top.atom_res[has]]
        self.frame_index = np.arange(len(tf))[slice(start, stop, max(int(stride), 1))]
        if not len(self.frame_index):
            raise ValueError(f"no frames selected (the file has {len(tf)})")
        F = len(self.frame_index)
        # the chain shown: the first unbroken segment of the first chain (or of ``chain``)
        a0 = 0
        if chain is not None:
            idx = np.flatnonzero(top.res_chain == chain)
            if not len(idx):
                raise ValueError(f"no chain {chain!r} in the topology (chains {top.chains})")
            a0 = int(idx[0])
        seg = next(((a, b) for a, b in top.segments if a <= a0 < b), None)
        if seg is None:
            raise ValueError("the topology has no polymer residues (amino acids with N, CA and C)")
        a, b = seg
        n = b - a
        if n < 4:
            raise ValueError(f"a chain of {n} residues is too short")
        bb = {k: top._bb[k][a:b].copy() for k in ("N", "CA", "C", "O")}
        for k in np.flatnonzero(bb["O"] < 0).tolist():  # a C terminus's carboxylate: its first oxygen
            sl = top.res_atoms[a + k]
            w = np.flatnonzero(np.isin(top.names[sl], ["OC1", "OT1", "O1", "OXT"]))
            if len(w):
                bb["O"][k] = sl.start + w[0]
        has_bb = all((bb[k] >= 0).mean() >= 0.9 for k in ("N", "C", "O"))
        hidx = np.full(n, -1, int)
        for k, r in enumerate(range(a, b)):
            sl = top.res_atoms[r]
            nm = top.names[sl]
            w = np.flatnonzero(np.isin(nm, ["H", "HN"]))
            if len(w):
                hidx[k] = sl.start + w[0]
        donor = np.array([top.res_name[r] != "PRO" for r in range(a, b)]) & (np.arange(n) > 0)
        res_heavy = np.concatenate([np.arange(top.res_atoms[r].start, top.res_atoms[r].stop) for r in range(a, b)])
        res_heavy = res_heavy[np.array([top.elements[i] != "H" for i in res_heavy.tolist()], bool)]
        self.params = dict(seg=(int(a), int(b)), stride=int(stride), start=int(start),
                           stop=None if stop is None else int(stop), align=align or "none", onto=onto,
                           steady=int(steady), unwrap=bool(unwrap))
        # the reference: the topology's structure, a frame of the trajectory, or another file of the same residues
        ref = self._reference(reference, top, tf)
        self.protein = ref
        self.native = ref.coords[bb["CA"]]
        # what is read of every frame: the backbone, amide H and the heavy atoms of the contacts
        need = np.unique(np.r_[bb["CA"], bb["N"][bb["N"] >= 0], bb["C"][bb["C"] >= 0], bb["O"][bb["O"] >= 0],
                               hidx[hidx >= 0], res_heavy])
        pos = {int(v): k for k, v in enumerate(need.tolist())}
        col = lambda ids: np.array([pos.get(int(i), -1) for i in ids.tolist()], int)  # noqa: E731
        key = self._key(tf, top, ref, need) if cache else None
        path = os.path.join(cache_dir(), key + ".npz") if key else None
        got = None
        if path and os.path.exists(path):
            try:
                z = np.load(path)
                got = {k: z[k] for k in z.files}
                storage.touch(path)
            except Exception:
                got = None
        if got is None:
            got = self._compute(tf, top, ref, need, col, bb, hidx, donor, res_heavy, has_bb, align, onto, steady,
                                n)
            if path:
                os.makedirs(cache_dir(), exist_ok=True)
                with open(path + ".part", "wb") as fh:
                    np.savez_compressed(fh, **got)
                os.replace(path + ".part", path)
                from .sources import cache_dir as chem_dir
                storage.note_write(chem_dir(), storage.cap(storage.CHEM))
        self._rot, self._c0, self._c1 = got["rot"], got["c0"], got["c1"]
        X = got["bb"].astype(float)  # (F, n, 4, 3) aligned N, CA, C, O (NaN: missing)
        self.backbone = {k: X[:, :, i] for i, k in enumerate(("N", "CA", "C", "O"))} if has_bb else None
        self.ca = X[:, :, 1]
        self.contacts = got["contacts"].astype(int).reshape(-1, 2)
        self.formed, self.q_atoms = got["formed"].astype(bool), got["q"]
        self.q = self.q_atoms
        self.rmsd, self.rg = got["rmsd"], got["rg"]
        self._ss_raw = got["ss"].astype("<U1")
        self.native_ss = got["native_ss"].astype("<U1")
        self.ss = _hysteresis(self._ss_raw, steady, steady) if steady > 0 and F > 2 else self._ss_raw.copy()
        self._hb_pairs, self._hb_kind = got["hb_pairs"].astype(int).reshape(-1, 2), got["hb_kind"].astype("<U1")
        self._hb_made = got["hb_made"].astype(bool)
        t = np.asarray(tf.times, float)[self.frame_index] / 1000.0
        self.time = t if (len(t) > 1 and np.ptp(t) > 0) else np.arange(F, dtype=float)
        if not (len(t) > 1 and np.ptp(t) > 0):
            self.time_unit = "frames"
        if energy is not None:
            e = np.asarray(energy, float).reshape(-1)
            if len(e) == len(tf):
                e = e[self.frame_index]
            if len(e) != F:
                raise ValueError(f"energy: one value per frame ({F}, or {len(tf)} for the whole file), got {len(e)}")
            self.energy, self.energy_unit, self.energy_label = e, "", "energy"
        else:
            self.energy, self.energy_unit, self.energy_label = free_energy(self.q, self.rmsd), "kT", "free energy"
        self.T = 0.0
        # folded: from where Q stays near its high level (0: it never leaves it, e.g. a native-state run)
        # folded: the start of the last stretch near its high level that lasts to the end (an unfolding and
        # refolding: the refolding); 0: it never leaves it; F − 1: it ends unfolded
        from .trajectories import _gauss
        qs = _gauss(np.asarray(self.q, float), max(2.0, F / 150), False)
        lo_q, hi_q = float(np.percentile(qs, 10)), float(np.percentile(qs, 95))
        level = lo_q + 0.6 * (hi_q - lo_q) if hi_q - lo_q > 0.15 else 0.85 * hi_q
        above = qs >= level
        if above.all():
            self.folded = 0
        elif not above[-max(3, F // 50):].all():
            self.folded = F - 1
        else:
            self.folded = int(F - np.argmax(~above[::-1]))
        self._lazy: dict = {}

    # -------------------------------------------------------- building
    def _reference(self, reference, top, tf):
        from .proteins import Protein, protein
        if reference is None or (isinstance(reference, str) and reference == "topology"):
            return top
        if isinstance(reference, (int, np.integer)) or reference in ("first", "last"):
            k = 0 if reference == "first" else (len(tf) - 1 if reference == "last" else int(reference))
            X = top.coords.copy()
            X[:] = tf.read(k, atoms=self._keep)
            return _with_coords(top, X)
        p = reference if isinstance(reference, Protein) else protein(reference)
        # atoms matched by residue (in order along the chain) and name
        a, b = self.params["seg"]
        seg = next(((s, e) for s, e in p.segments if e - s == b - a and
                    (p.res_name[s:e] == top.res_name[a:b]).all()), None)
        if seg is None:
            raise ValueError(f"the reference {p.name or ''} has no segment with the residues of the topology's "
                             f"chain ({b - a} residues, {''.join(top.sequence().get(top.res_chain[a], ''))[:20]}…)")
        alias = {"OT1": "O", "O1": "O", "OC1": "O", "OT2": "OXT", "O2": "OXT", "OC2": "OXT", "HN": "H"}
        src, dst = [], []
        for k in range(b - a):
            ts, ps = top.res_atoms[a + k], p.res_atoms[seg[0] + k]
            names = {nm: ps.start + i for i, nm in enumerate(p.names[ps].tolist())}
            for i, nm in enumerate(top.names[ts].tolist()):
                j = names.get(nm, names.get(alias.get(nm, "")))
                if j is not None:
                    src.append(ts.start + i)
                    dst.append(j)
        if len(src) < 3 * (b - a):
            raise ValueError("the reference shares too few atom names with the topology")
        # the atoms the reference lacks (hydrogens, other chains): the topology's, superimposed onto it
        src, dst = np.array(src), np.array(dst)
        R, c0, c1 = _kabsch_rt(top.coords[src], p.coords[dst])
        X = (top.coords - c0[0]) @ R + c1[0]
        X[src] = p.coords[dst]
        q = _with_coords(top, X)
        q._matched = np.zeros(len(X), bool)
        q._matched[src] = True
        return q

    def _key(self, tf, top, ref, need) -> str:
        h = hashlib.sha256()
        st = os.stat(tf.path)
        h.update(f"{os.path.abspath(tf.path)}|{st.st_size}|{st.st_mtime_ns}|{_VERSION}".encode())
        h.update(np.round(top.coords, 3).tobytes())
        h.update("|".join(top.names.tolist()).encode())
        h.update(np.round(ref.coords, 3).tobytes())
        h.update(self.frame_index.tobytes())
        h.update(repr(sorted(self.params.items())).encode())
        return h.hexdigest()[:24]

    def _compute(self, tf, top, ref, need, col, bb, hidx, donor, res_heavy, has_bb, align, onto, steady, n):
        F = len(self.frame_index)
        A = np.empty((F, len(need), 3), np.float32)
        for s in range(0, F, 256):  # in blocks: bounded memory for long runs
            A[s:s + 256] = tf.frames(self.frame_index[s:s + 256], atoms=self._keep[need])
        A = A.astype(float)
        if self.unwrap:
            from .mdfiles import file_boxes, unwrap
            B = file_boxes(tf, self.frame_index)
            if B is not None:  # a chain split across the periodic boundary: whole again
                A = unwrap(A, B)
        R0 = ref.coords
        ci = col(bb["CA"])
        CA = A[:, ci]
        # contacts and Q: heavy-atom pairs of the reference
        heavy_cols = col(res_heavy)
        owner = top.atom_res[res_heavy] - self.params["seg"][0]
        P = R0[res_heavy]
        is_ca_only = len(res_heavy) <= n + 1
        if is_ca_only:
            contacts = native_contacts(_with_coords(top, R0))
            a, b = self.params["seg"]
            contacts = contacts[(contacts[:, 0] >= a) & (contacts[:, 1] < b)] - a
            i, j = contacts[:, 0], contacts[:, 1]
            r0 = np.linalg.norm(self.native[i] - self.native[j], axis=1)
            r = np.linalg.norm(CA[:, i] - CA[:, j], axis=-1)
            formed = r < 1.2 * r0
            q = formed.mean(1) if len(contacts) else np.zeros(F)
        else:
            from .proteins import _pairs
            got = list(_pairs(P, CONTACT_CUTOFF))
            ia = np.concatenate([g[0] for g in got]) if got else np.zeros(0, int)
            ja = np.concatenate([g[1] for g in got]) if got else np.zeros(0, int)
            keep = (ia < ja) & (np.abs(owner[ia] - owner[ja]) >= 4)
            ia, ja = ia[keep], ja[keep]
            ri, rj = np.minimum(owner[ia], owner[ja]), np.maximum(owner[ia], owner[ja])
            pk = ri * n + rj
            contacts_k, inv = np.unique(pk, return_inverse=True)
            contacts = np.c_[contacts_k // n, contacts_k % n].astype(int)
            r0 = np.linalg.norm(P[ia] - P[ja], axis=1)
            sw = np.empty((F, len(ia)))
            Xa, Xb = heavy_cols[ia], heavy_cols[ja]
            for s in range(0, F, 256):
                r = np.linalg.norm(A[s:s + 256, Xa] - A[s:s + 256, Xb], axis=-1)
                sw[s:s + 256] = 1.0 / (1.0 + np.exp(np.clip(BHE_BETA * (r - BHE_LAMBDA * r0), -50, 50)))
            q = sw.mean(1) if len(ia) else np.zeros(F)
            cnt = np.bincount(inv, minlength=len(contacts_k)).astype(float)
            per = np.zeros((F, len(contacts_k)))
            for s in range(0, F, 256):
                per[s:s + 256] = np.stack([np.bincount(inv, weights=row, minlength=len(contacts_k))
                                           for row in sw[s:s + 256]]) / np.maximum(cnt, 1)
            formed = per > 0.5
        # RMSD and Rg of the Cα
        _, rmsd = _kabsch(CA, self.native)
        c = CA - CA.mean(1, keepdims=True)
        rg = np.sqrt((c * c).sum(-1).mean(-1))
        # the superposition
        sel = ci if align in ("ca", None, False) else np.r_[ci, col(bb["N"]), col(bb["C"]), col(bb["O"])]
        tgt_idx = bb["CA"] if align in ("ca", None, False) else np.r_[bb["CA"], bb["N"], bb["C"], bb["O"]]
        T = R0[tgt_idx]
        M = A[:, sel]
        if not align:
            rot = np.repeat(np.eye(3)[None], F, 0)
            c0 = np.zeros((F, 1, 3))
            c1 = np.zeros((F, 1, 3))
        elif onto == "reference":
            rot, c0, c1 = _kabsch_rt(M, T)
        elif onto == "first":
            rot, c0, c1 = _kabsch_rt(M, M[0])
        else:  # from the end backwards, onto a blend of the next aligned frame and the reference (by Q²)
            rot, c0, c1 = np.empty((F, 3, 3)), np.empty((F, 1, 3)), np.empty((F, 1, 3))
            qq = np.clip(q / max(float(np.percentile(q, 95)), 1e-6), 0, 1)
            nxt = T
            for k in range(F - 1, -1, -1):
                w = 1.0 if k == F - 1 else float(qq[k]) ** 2
                ref_k = (1 - w) * nxt + w * T
                R_, a_, b_ = _kabsch_rt(M[k], ref_k)
                rot[k], c0[k], c1[k] = R_, a_, b_
                nxt = (M[k] - a_) @ R_ + b_
        Aal = (A - c0) @ rot + c1
        bbX = np.full((F, n, 4, 3), np.nan)
        for i, kname in enumerate(("N", "CA", "C", "O")):
            ok = bb[kname] >= 0
            if ok.any():
                bbX[:, ok, i] = Aal[:, col(bb[kname][ok])]
        # secondary structure and hydrogen bonds from the real backbone
        if has_bb:
            H = None
            if (hidx >= 0).any():
                H = np.full((F, n, 3), np.nan)
                okh = hidx >= 0
                H[:, okh] = Aal[:, col(hidx[okh])]
            hb = hbond_matrix(bbX[:, :, 0], bbX[:, :, 1], bbX[:, :, 2], bbX[:, :, 3], H, donor)
            Href = None
            mt = getattr(ref, "_matched", None)  # the reference's own hydrogens only (else placed)
            okr = (hidx >= 0) & (True if mt is None else mt[np.maximum(hidx, 0)])
            if okr.any():
                Href = np.full((1, n, 3), np.nan)
                Href[0, okr] = R0[hidx[okr]]
            nb = {k: np.where((bb[k] >= 0)[:, None], R0[bb[k]], np.nan)[None] for k in ("N", "CA", "C", "O")}
            hb0 = hbond_matrix(nb["N"], nb["CA"], nb["C"], nb["O"], Href, donor)[0]
            ss = dssp_frames(hb)
            native_ss = dssp_frames(hb0[None])[0]
            ii, jj = np.nonzero(hb0)
            far = np.abs(ii - jj) >= 3
            pairs = np.unique(np.c_[np.minimum(ii, jj)[far], np.maximum(ii, jj)[far]], axis=0).reshape(-1, 2)
            made = hb[:, pairs[:, 0], pairs[:, 1]] | hb[:, pairs[:, 1], pairs[:, 0]]
            hel = lambda s: (s == "H") | (s == "G")  # noqa: E731
            i, j = pairs[:, 0], pairs[:, 1]
            kind = np.where((j - i <= 5) & hel(native_ss[i]) & hel(native_ss[j]), "H",
                            np.where((native_ss[i] == "E") & (native_ss[j] == "E"), "E", "T"))
        else:
            ss = ca_ss(bbX[:, :, 1])
            native_ss = ca_ss(self.native)
            pairs, kind, made = np.zeros((0, 2), int), np.zeros(0, "<U1"), np.zeros((F, 0), bool)
        return dict(rot=rot, c0=c0, c1=c1, bb=bbX.astype(np.float32), contacts=contacts, formed=formed, q=q,
                    rmsd=rmsd, rg=rg, ss=ss, native_ss=native_ss, hb_pairs=pairs, hb_kind=kind, hb_made=made)

    # -------------------------------------------------------- access
    def __repr__(self):
        nm = getattr(self.topology, "name", "") or "protein"
        a, b = self.params["seg"]
        return (f"MD({nm!r}, {len(self)} frames of {len(self.file)}, {b - a} residues, {self.file.natoms} atoms, "
                f"{len(self.contacts)} native contacts)")

    def atoms(self, frames=None, select=None) -> np.ndarray:
        """Aligned coordinates (F', m, 3) Å of the atoms ``select`` (a topology query such as "sidechain" or
        "resname LIG", atom indices of the topology, or None: all) in ``frames`` (indices into this trajectory's
        frames; None: all), read from the file now."""
        top = self.topology
        idx = np.arange(len(top.coords)) if select is None else \
            (top.select(select) if isinstance(select, str) else np.asarray(select, int).reshape(-1))
        ks = np.arange(len(self)) if frames is None else np.asarray(frames, int).reshape(-1)
        out = np.empty((len(ks), len(idx), 3))
        from .mdfiles import file_boxes
        # each atom placed from its anchor (its residue's Cα, else its residue's first atom) by the nearest image
        # of the offset, the anchor from the chain's Cα or the fitted centre: whole across periodic boundaries
        anc = self._anchor[idx]
        U, inv = np.unique(np.r_[idx, anc], return_inverse=True)
        ix, ia = inv[:len(idx)], inv[len(idx):]
        a = self.params["seg"][0]
        ca_row = np.full(len(top.coords), -1, int)
        ca_row[top._bb["CA"][a:self.params["seg"][1]]] = np.arange(self.params["seg"][1] - a)
        rows = ca_row[anc]
        for s in range(0, len(ks), 256):
            k = ks[s:s + 256]
            X = self.file.frames(self.frame_index[k], atoms=self._keep[U]).astype(float)
            B = file_boxes(self.file, self.frame_index[k]) if self.unwrap else None
            if B is not None and not (np.abs(np.linalg.det(B)) > 1e-6).all():
                B = None
            Bi = None if B is None else np.linalg.inv(B)

            def near(d):
                return d if B is None else d - np.einsum("fmj,fjk->fmk", np.rint(np.einsum("fmi,fij->fmj", d, Bi)), B)

            R = self._rot[k]
            xa = X[:, ia]
            off = near(X[:, ix] - xa) @ R
            pa = self._c1[k] + near(xa - self._c0[k]) @ R
            inseg = rows >= 0
            if inseg.any():
                pa[:, inseg] = self.ca[k][:, rows[inseg]]
            out[s:s + 256] = pa + off
        return out

    def hbonds(self, tol: float = 1.0) -> FoldHBonds:
        """The reference's backbone hydrogen bonds and which are made per frame (by the DSSP energy in that frame,
        held for ``steady`` frames); a topology without N, C and O: the C$\alpha$ stand-in of :meth:`Folding.hbonds`
        (``tol``)."""
        if self.backbone is None:
            return super().hbonds(tol)
        got = self._lazy.get("hbonds")
        if got is None:
            p = self._hb_pairs
            d0 = np.linalg.norm(self.native[p[:, 0]] - self.native[p[:, 1]], axis=1) if len(p) else np.zeros(0)
            st = self.params["steady"]
            made = self._hb_made
            if st > 0 and len(made) > 2 and made.shape[1]:
                made = _hysteresis(np.where(made, "E", "C"), st, st) == "E"
            got = self._lazy["hbonds"] = FoldHBonds(p, self._hb_kind, d0, made)
        return got

    def ribbon_guides(self, smooth: float = 1.0):
        """(F, n, 3) unit ribbon guides from the carbonyls (C → O), agreeing along the chain and from frame to frame
        and smoothed over ``smooth`` frames; None without a backbone (the C$\alpha$ trace's are used)."""
        if self.backbone is None:
            return None
        from .trajectories import _gauss
        G = self.backbone["O"] - self.backbone["C"]
        bad = np.isnan(G).any(-1)
        if bad.any():  # a residue without its carbonyl: its neighbour's
            for k in np.flatnonzero(bad.any(0)).tolist():
                j = k - 1 if k > 0 and not bad[:, k - 1].any() else min(k + 1, G.shape[1] - 1)
                G[:, k] = np.nan_to_num(G[:, j])
        CA = self.ca
        T = np.zeros_like(CA)
        T[:, 1:-1] = CA[:, 2:] - CA[:, :-2]
        T[:, 0], T[:, -1] = CA[:, 1] - CA[:, 0], CA[:, -1] - CA[:, -2]
        T /= np.maximum(np.linalg.norm(T, axis=-1, keepdims=True), 1e-9)
        G = G - (G * T).sum(-1, keepdims=True) * T
        G /= np.maximum(np.linalg.norm(G, axis=-1, keepdims=True), 1e-9)
        for k in range(1, G.shape[1]):  # agree along the chain (a strand's carbonyls alternate)
            flip = (G[:, k] * G[:, k - 1]).sum(-1) < 0
            G[flip, k] = -G[flip, k]
        for f in range(1, len(G)):  # and with the frame before
            if (G[f] * G[f - 1]).sum() < 0:
                G[f] = -G[f]
        G = _gauss(G, max(float(smooth), 1.0), False)
        return G / np.maximum(np.linalg.norm(G, axis=-1, keepdims=True), 1e-9)


def _with_coords(p, X):
    """A copy of protein ``p`` with the coordinates X (its secondary structure assigned from them)."""
    q = copy.copy(p)
    q.coords = np.ascontiguousarray(X, float)
    q.ca = q.coords[q._bb["CA"]] if len(q._bb["CA"]) else np.zeros((0, 3))
    q._cache, q._mol = {}, None
    if len(q.res_name):
        q.assign_ss()
    return q


def md(topology, trajectory, reference=None, stride: int = 1, start: int = 0, stop=None, chain: str | None = None,
       align: str = "ca", onto: str = "smooth", steady: int = 3, energy=None, engine: str = "auto",
       cache: bool = True, unwrap: bool = True) -> MD:
    """Opens a simulation's trajectory with its topology as an :class:`MD`, measured against a reference structure.

    See the module. ``topology`` is a PDB / mmCIF / GRO file (or a PDB ID or a Protein) of the trajectory's atoms
    in its order; ``trajectory`` a DCD / XTC / TRR path (or an open file); ``reference`` the native structure $Q$
    and RMSD are measured against: None (the topology's), "first", "last", a frame index, or a structure (path,
    PDB ID, Protein) with the same residues. Every ``stride``-th frame from ``start`` to ``stop`` is used.

    ``chain`` is the chain shown and measured (its first unbroken segment); ``align`` "ca" / "backbone" / None and
    ``onto`` "smooth" / "reference" / "first" set the superposition; ``steady`` is the frames a
    secondary-structure or H-bond change must hold; ``energy`` per frame (else a free energy over $Q$ and RMSD);
    ``engine`` the XTC decoder; ``cache`` the per-frame results on disk; ``unwrap``: molecules split across the periodic boundary
    made whole (from the file's boxes; a no-op for a processed trajectory)."""
    return MD(topology, trajectory, reference, stride, start, stop, chain, align, onto, steady, energy, engine,
              cache, unwrap)
