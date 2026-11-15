r"""Molecular-dynamics trajectory files in the DCD, XTC and TRR formats, read and written in pure numpy.

These are the files a simulation writes: DCD (CHARMM, NAMD, OpenMM, X-PLOR; either byte order, unit cells, fixed
atoms), XTC (GROMACS, compressed) and TRR (GROMACS, full precision). Use this module to read frames, or a few atoms
of every frame, without loading a whole file, and to write trajectories those programs read back. It is the file
layer under :func:`~splinx.chem.trajectory` and :func:`~splinx.chem.md`::

    with chem.open_trajectory("run.xtc") as t:   # the format from the extension (or format="dcd")
        len(t), t.natoms                        # frames, atoms
        t.read(10)                              # (natoms, 3) float32 Å, frame 10
        t.frames(0, None, 10, atoms=ca)         # (F, len(ca), 3): every 10th frame, only those atoms
        t.times, t.cells                        # (F,) ps; (F, 6) cell lengths (Å) and angles (degrees) or None

Nothing is loaded up front: a DCD or TRR file is memory-mapped and a frame (or a few atoms of every frame) is read
straight out of it, so a file larger than the memory plays as quickly as a small one; an XTC file is indexed once
(the offset of every frame, from the frame headers alone) and a frame is decompressed when it is asked for, then
kept in a small cache. Coordinates come out in Å (XTC and TRR store nm).

XTC decompression is GROMACS's ``xdr3dfcoord`` (integer coordinates packed as mixed-radix big numbers with
run-length coded small differences), here in Python: about a million atoms a second, fine for a protein, slow for a
solvated system of 100 000 atoms. When ``mdtraj`` or ``MDAnalysis`` is installed it is used for XTC instead
(``engine="auto"``; ``engine="python"`` forces this module's decoder); neither is required.

The writers (:func:`write_dcd`, :func:`write_xtc`, :func:`write_trr`) make files those programs read; the XTC
writer compresses as GROMACS does (the same bit stream for the same integers).

The trajectory files hold coordinates only: atom names, residues and chains come from a topology, a PDB, mmCIF or
GRO file of the same atoms in the same order (:func:`~splinx.chem.protein` reads them).
"""
from __future__ import annotations

import os
import struct
from collections import OrderedDict

import numpy as np

__all__ = ["DCDFile", "TRRFile", "TrajectoryFile", "XTCFile", "box_vectors", "load_topology", "open_trajectory",
           "unwrap", "write_dcd", "write_trr", "write_xtc"]

AKMA_PS = 0.0488882129  # CHARMM's time unit (√(Å² amu / (kcal/mol))) in ps
FORMATS = {".dcd": "dcd", ".xtc": "xtc", ".trr": "trr"}


class TrajectoryFile:
    """A trajectory file opened for reading, the common interface of the DCD, XTC and TRR readers.

    See the module. ``natoms``; ``len()`` frames; ``times`` (F,) ps; ``cells`` (F, 6) or None; :meth:`read` (i) one
    frame, :meth:`frames` many. Close it (or use ``with``)."""

    format = ""
    path = ""
    natoms = 0

    def __len__(self):
        return len(self.times)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def __repr__(self):
        return f"{type(self).__name__}({os.path.basename(self.path)!r}, {len(self)} frames, {self.natoms} atoms)"

    def close(self):
        self._mm = None

    def _index(self, i) -> int:
        n = len(self)
        k = int(i)
        if k < 0:
            k += n
        if not 0 <= k < n:
            raise IndexError(f"frame {i} of a trajectory with {n} frames")
        return k

    def read(self, i: int, atoms=None) -> np.ndarray:
        """Frame ``i`` (negative: from the end) as (natoms, 3) float32 Å, or only the atoms ``atoms`` (indices)."""
        return self.frames([self._index(i)], atoms=atoms)[0]

    def frames(self, start=0, stop=None, stride: int = 1, atoms=None) -> np.ndarray:
        """(F, n, 3) float32 Å: frames ``start`` to ``stop`` (exclusive) every ``stride``, or the frames of a list
        of indices given as ``start``; ``atoms``: only those atom indices."""
        if isinstance(start, (list, tuple, np.ndarray)):
            idx = np.array([self._index(i) for i in np.asarray(start, int).reshape(-1)], int)
        else:
            idx = np.arange(len(self))[slice(start, stop, max(int(stride), 1))]
        sel = None if atoms is None else np.asarray(atoms, int).reshape(-1)
        if sel is not None and len(sel) and (sel.min() < 0 or sel.max() >= self.natoms):
            raise IndexError(f"atom indices must lie in 0 … {self.natoms - 1}")
        return self._frames(idx, sel)

    def _frames(self, idx, sel):  # pragma: no cover - every format has its own
        raise NotImplementedError


# ---------------------------------------------------------------- DCD
class DCDFile(TrajectoryFile):
    """A DCD file opened for reading, memory-mapped so frames are read straight from disk.

    DCD is written by CHARMM, NAMD, OpenMM and X-PLOR. Either byte order, 4- or 8-byte record markers, unit cells
    (``cells``) and fixed atoms (``fixed``: their indices; their positions are frame 0's in every frame) are read.
    ``title``, ``delta`` (ps per step), ``istart`` / ``nsavc`` (the first step, steps between frames)."""

    format = "dcd"

    def __init__(self, path):
        self.path = os.fspath(path)
        mm = np.memmap(self.path, np.uint8, "r") if os.path.getsize(self.path) else np.zeros(0, np.uint8)
        self._mm = mm
        if len(mm) < 92:
            raise ValueError(f"{self.path}: too short for a DCD file")
        head = mm[:16].tobytes()
        e = ms = None
        for end in "<>":
            if struct.unpack(end + "i", head[:4])[0] == 84 and head[4:8] == b"CORD":
                e, ms = end, 4
            elif struct.unpack(end + "q", head[:8])[0] == 84 and head[8:12] == b"CORD":
                e, ms = end, 8
            if e:
                break
        if e is None:
            raise ValueError(f"{self.path}: not a DCD file (no 'CORD' header record)")
        self.endian, self.marker = e, ms
        pos = 0

        def record(pos, what):
            if pos + ms > len(mm):
                raise ValueError(f"{self.path}: the file ends inside the {what} record")
            n = int(np.frombuffer(mm[pos:pos + ms].tobytes(), e + ("i4" if ms == 4 else "i8"))[0])
            end = pos + ms + n
            if n < 0 or end + ms > len(mm) or mm[end:end + ms].tobytes() != mm[pos:pos + ms].tobytes():
                raise ValueError(f"{self.path}: the {what} record is damaged (its length markers disagree)")
            return mm[pos + ms:end].tobytes(), end + ms

        hdr, pos = record(pos, "header")
        ic = np.frombuffer(hdr[4:84], e + "i4")
        charmm = int(ic[19]) != 0
        self.charmm = charmm
        self.nset, self.istart, self.nsavc = int(ic[0]), int(ic[1]), int(ic[2]) or 1
        dt = float(np.frombuffer(hdr[40:44], e + "f4")[0]) if charmm else float(np.frombuffer(hdr[40:48], e + "f8")[0])
        self.delta = dt * AKMA_PS
        has_cell = charmm and int(ic[10]) != 0
        four = charmm and int(ic[11]) != 0
        namnf = int(ic[8])
        tit, pos = record(pos, "title")
        nt = int(np.frombuffer(tit[:4], e + "i4")[0]) if len(tit) >= 4 else 0
        lines = (tit[4 + 80 * k:4 + 80 * (k + 1)].split(b"\0")[0].decode("latin-1") for k in range(max(nt, 0)))
        self.title = "\n".join("".join(c for c in ln if c.isprintable()).rstrip() for ln in lines).strip()
        na, pos = record(pos, "atom count")
        self.natoms = n = int(np.frombuffer(na[:4], e + "i4")[0])
        if namnf:
            fr, pos = record(pos, "free atoms")
            free = np.frombuffer(fr, e + "i4").astype(int) - 1
            if len(free) != n - namnf or (len(free) and (free.min() < 0 or free.max() >= n)):
                raise ValueError(f"{self.path}: the free atom list does not match {n} atoms with {namnf} fixed")
            self.free = free
            self.fixed = np.setdiff1d(np.arange(n), free)
        else:
            self.free, self.fixed = None, np.zeros(0, int)
        nfree = n - namnf
        cell = (2 * ms + 48) if has_cell else 0
        crd0, crd1 = 2 * ms + 4 * n, 2 * ms + 4 * nfree
        self._size0 = cell + crd0 * (4 if four else 3)
        self._size1 = cell + crd1 * (4 if four else 3)
        self._first, self._cell, self._crd0, self._crd1 = pos, cell, crd0, crd1
        rest = len(mm) - pos
        F = 0 if rest < self._size0 else 1 + (rest - self._size0) // self._size1
        self._nframes = F
        if F:  # the first frame's records must be where the header says
            p = pos
            if has_cell:
                _, p = record(p, "unit cell")
            _, p2 = record(p, "x")
            if p2 - p != crd0:
                raise ValueError(f"{self.path}: frame 0 does not hold {n} atoms")
        self.times = (self.istart + np.arange(F) * self.nsavc) * self.delta
        self._has_cell = has_cell
        self._cells = None
        # zero-copy strided views of x, y, z of the frames with nfree atoms (all frames when nothing is fixed)
        self._views = None

    def _view(self):
        if self._views is None:
            e, ms, n = self.endian, self.marker, self.natoms
            fixed = self.free is not None
            F1 = self._nframes - (1 if fixed else 0)
            base = self._first + (self._size0 if fixed else 0)
            nf = len(self.free) if fixed else n
            crd = self._crd1
            V = []
            for d in range(3):
                off = base + self._cell + d * crd + ms
                V.append(np.ndarray((max(F1, 0), nf), e + "f4", self._mm, off, (self._size1, 4)) if F1 > 0 else
                         np.zeros((0, nf), np.float32))
            self._views = V
        return self._views

    def _frame0(self, sel):
        e, ms, n = self.endian, self.marker, self.natoms
        off = self._first + self._cell
        out = np.empty((n if sel is None else len(sel), 3), np.float32)
        for d in range(3):
            a = np.frombuffer(self._mm, e + "f4", n, off + d * self._crd0 + ms)
            out[:, d] = a if sel is None else a[sel]
        return out

    def _frames(self, idx, sel):
        V = self._view()
        m = self.natoms if sel is None else len(sel)
        out = np.empty((len(idx), m, 3), np.float32)
        if self.free is None:
            for a in range(0, len(idx), 64):  # whole rows in blocks, then the atoms: the fastest out of a map
                k = idx[a:a + 64]
                if len(k) > 1 and (np.diff(k) == k[1] - k[0]).all() and k[1] > k[0]:
                    k = slice(int(k[0]), int(k[-1]) + 1, int(k[1] - k[0]))
                for d in range(3):
                    out[a:a + 64, :, d] = V[d][k] if sel is None else V[d][k][:, sel]
            return out
        f0 = self._frame0(None)
        later = idx > 0
        out[~later] = f0 if sel is None else f0[sel]
        if later.any():
            k = idx[later] - 1
            full = np.repeat(f0[None], len(k), 0)
            for d in range(3):
                full[:, self.free, d] = V[d][k]
            out[later] = full if sel is None else full[:, sel]
        return out

    @property
    def cells(self):
        r"""(F, 6) cells $a, b, c$ (Å) and $\alpha, \beta, \gamma$ (degrees) per frame, or None (no unit cells)."""
        if not self._has_cell:
            return None
        if self._cells is None:
            e, ms, F = self.endian, self.marker, self._nframes
            fixed = self.free is not None
            C = np.empty((F, 6))
            if F:
                C[0] = np.frombuffer(self._mm, e + "f8", 6, self._first + ms)
            if F > 1 or (F and not fixed):
                base = self._first + (self._size0 if fixed else 0) + ms
                k0 = 1 if fixed else 0
                C[k0:] = np.ndarray((F - k0, 6), e + "f8", self._mm, base, (self._size1, 8))
            a, g, b, be, al, c = C.T  # CHARMM's order: A, γ, B, β, α, C
            ang = np.c_[al, be, g]
            if np.all(np.abs(ang) <= 1.0):  # newer CHARMM / NAMD store the cosines
                ang = np.degrees(np.arccos(ang))
            self._cells = np.c_[a, b, c, ang]
        return self._cells


def _rec(e, ms, payload: bytes) -> bytes:
    m = struct.pack(e + ("i" if ms == 4 else "q"), len(payload))
    return m + payload + m


def write_dcd(path, frames, cells=None, fixed=None, endian: str = "<", marker: int = 4, timestep: float = 1.0,
              istart: int = 0, nsavc: int = 1, title: str = "splinx"):
    r"""Writes frames (F, n, 3) in Å as a CHARMM-style DCD file.

    ``cells`` (F, 6) are the unit cells $a, b, c, \alpha, \beta, \gamma$ (lengths in Å, angles in degrees);
    ``fixed`` atom indices (written once, in frame 0; their positions in later frames are ignored),
    ``endian`` "<" or ">", ``marker`` 4 or 8 bytes, ``timestep`` ps per MD step, ``istart`` / ``nsavc`` the first
    step and steps between frames."""
    X = np.asarray(frames, np.float32)
    if X.ndim == 2:
        X = X[None]
    F, n = X.shape[:2]
    e, ms = endian, int(marker)
    fx = np.zeros(0, int) if fixed is None else np.unique(np.asarray(fixed, int).reshape(-1))
    free = np.setdiff1d(np.arange(n), fx)
    ic = np.zeros(20, np.int32)
    ic[0], ic[1], ic[2], ic[3] = F, istart, nsavc, istart + nsavc * F
    ic[7] = 3 * len(free)
    ic[8] = len(fx)
    ic[10] = 1 if cells is not None else 0
    ic[19] = 24
    hb = bytearray(b"CORD" + ic.astype(e + "i4").tobytes())
    hb[40:44] = struct.pack(e + "f", timestep / AKMA_PS)
    lines = [t.encode("latin-1", "replace")[:80].ljust(80) for t in (title or " ").splitlines()[:8]] or [b" " * 80]
    out = [_rec(e, ms, bytes(hb)), _rec(e, ms, struct.pack(e + "i", len(lines)) + b"".join(lines)),
           _rec(e, ms, struct.pack(e + "i", n))]
    if len(fx):
        out.append(_rec(e, ms, (free + 1).astype(e + "i4").tobytes()))
    C = None if cells is None else np.asarray(cells, float).reshape(F, 6)
    with open(path, "wb") as fh:
        fh.write(b"".join(out))
        for k in range(F):
            if C is not None:
                a, b, c, al, be, g = C[k]
                fh.write(_rec(e, ms, np.array([a, g, b, be, al, c], e + "f8").tobytes()))
            P = X[k] if (k == 0 or not len(fx)) else X[k, free]
            for d in range(3):
                fh.write(_rec(e, ms, np.ascontiguousarray(P[:, d]).astype(e + "f4").tobytes()))


# ---------------------------------------------------------------- XTC: xdr3dfcoord
MAGICINTS = (0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 10, 12, 16, 20, 25, 32, 40, 50, 64, 80, 101, 128, 161, 203, 256, 322, 406,
             512, 645, 812, 1024, 1290, 1625, 2048, 2580, 3250, 4096, 5060, 6501, 8192, 10321, 13003, 16384, 20642,
             26007, 32768, 41285, 52015, 65536, 82570, 104031, 131072, 165140, 208063, 262144, 330280, 416127, 524287,
             660561, 832255, 1048576, 1321122, 1664510, 2097152, 2642245, 3329021, 4194304, 5284491, 6658042,
             8388607, 10568983, 13316085, 16777216)
FIRSTIDX = 9
LASTIDX = len(MAGICINTS)


def _sizeofint(size: int) -> int:
    num, bits = 1, 0
    while size >= num and bits < 32:
        bits += 1
        num <<= 1
    return bits


def _sizeofints(sizes) -> int:
    p = 1
    for s in sizes:
        p *= int(s)
    return p.bit_length()


def _xtc_decompress(data: bytes, natoms: int, minint, maxint, smallidx: int, precision: float) -> np.ndarray:
    """The integer coordinates (natoms, 3) of an xdr3dfcoord bit stream (GROMACS's ``xdrfile_decompress_coord``),
    scaled by $1/p$ nm with $p$ the ``precision``."""
    buf = data + b"\0" * 16
    frm = int.from_bytes
    out = np.empty(natoms * 3, np.int64)
    m0, m1, m2 = minint
    sz = [int(maxint[d]) - int(minint[d]) + 1 for d in range(3)]
    large = any(s > 0xFFFFFF for s in sz)
    if large:
        bsz = [_sizeofint(s) for s in sz]
        bitsize = 0
    else:
        bitsize = _sizeofints(sz)
    s1, s2 = sz[1], sz[2]
    s12 = s1 * s2
    magic = MAGICINTS
    smaller = magic[max(FIRSTIDX, smallidx - 1)] // 2
    smallnum = magic[smallidx] // 2
    ssz = magic[smallidx]
    pos = 0  # bit position
    run = 0
    i = 0
    o = 0
    while i < natoms:
        # one big number: the three coordinates of an atom, mixed radix (sizes sz), its bytes little-endian
        if bitsize == 0:
            v = []
            for nb in bsz:
                b = pos >> 3
                v.append((frm(buf[b:b + 8], "big") >> (64 - (pos & 7) - nb)) & ((1 << nb) - 1))
                pos += nb
            x, y, z = v
        else:
            nb = bitsize
            m = (nb - 1) >> 3  # full bytes, then the last nb − 8 m bits
            b = pos >> 3
            raw = (frm(buf[b:b + 16], "big") >> (128 - (pos & 7) - nb)) & ((1 << nb) - 1)
            pos += nb
            r = nb - 8 * m
            if m:
                num = frm((raw >> r).to_bytes(m, "big"), "little") | ((raw & ((1 << r) - 1)) << (8 * m))
            else:
                num = raw
            x, rem = divmod(num, s12)
            y, z = divmod(rem, s2)
        x += m0
        y += m1
        z += m2
        i += 1
        # the run flag: the run length and whether the small numbers get smaller or larger
        b = pos >> 3
        flag = (buf[b] >> (7 - (pos & 7))) & 1
        pos += 1
        is_smaller = 0
        if flag:
            b = pos >> 3
            v = ((buf[b] << 8 | buf[b + 1]) >> (11 - (pos & 7))) & 31
            pos += 5
            is_smaller = v % 3
            run = v - is_smaller
            is_smaller -= 1
        if run > 0:
            px, py, pz = x, y, z
            nb = smallidx
            m = (nb - 1) >> 3
            r = nb - 8 * m
            rmask = (1 << r) - 1
            for k in range(0, run, 3):
                b = pos >> 3
                raw = (frm(buf[b:b + 16], "big") >> (128 - (pos & 7) - nb)) & ((1 << nb) - 1)
                pos += nb
                if m == 1:
                    num = (raw >> r) | ((raw & rmask) << 8)
                elif m:
                    num = frm((raw >> r).to_bytes(m, "big"), "little") | ((raw & rmask) << (8 * m))
                else:
                    num = raw
                tx, rem = divmod(num, ssz * ssz)
                ty, tz = divmod(rem, ssz)
                tx += px - smallnum
                ty += py - smallnum
                tz += pz - smallnum
                i += 1
                if k == 0:  # the first two atoms are swapped (water: O after H)
                    out[o] = tx
                    out[o + 1] = ty
                    out[o + 2] = tz
                    o += 3
                    tx, ty, tz, px, py, pz = px, py, pz, tx, ty, tz
                else:
                    px, py, pz = tx, ty, tz
                out[o] = tx
                out[o + 1] = ty
                out[o + 2] = tz
                o += 3
        else:
            out[o] = x
            out[o + 1] = y
            out[o + 2] = z
            o += 3
        if is_smaller:
            smallidx += is_smaller
            if is_smaller < 0:
                smallnum = smaller
                smaller = magic[smallidx - 1] // 2 if smallidx > FIRSTIDX else 0
            else:
                smaller = smallnum
                smallnum = magic[smallidx] // 2
            ssz = magic[smallidx]
    if o != 3 * natoms:
        raise ValueError(f"XTC frame decoded to {o // 3} atoms, its header says {natoms}")
    inv = np.float32(1.0 / float(np.float32(precision)))  # as GROMACS: float(int) × (float)(1 / precision)
    return out.reshape(natoms, 3).astype(np.float32) * inv


class _Bits:
    def __init__(self):
        self.acc, self.n = 0, 0

    def send(self, nbits: int, v: int):
        self.acc = (self.acc << nbits) | (int(v) & ((1 << nbits) - 1))
        self.n += nbits

    def sendints(self, nbits: int, sizes, nums):
        v = (int(nums[0]) * int(sizes[1]) + int(nums[1])) * int(sizes[2]) + int(nums[2])
        m = (nbits - 1) >> 3
        for k in range(m):
            self.send(8, (v >> (8 * k)) & 0xFF)
        self.send(nbits - 8 * m, v >> (8 * m))

    def bytes(self) -> bytes:
        pad = (-self.n) % 8
        return (self.acc << pad).to_bytes((self.n + pad) // 8, "big") if self.n else b""


def _i32(v: int) -> int:
    """v wrapped to a 32-bit signed int, as GROMACS's C arithmetic does (only far-apart atoms get there)."""
    return ((v + 2 ** 31) % 2 ** 32) - 2 ** 31


def _xtc_compress(X, precision: float):
    """GROMACS's ``xdrfile_compress_coord`` of coordinates X (n, 3) nm: (minint, maxint, smallidx, bytes)."""
    lf = np.asarray(X, np.float32) * np.float32(precision)
    if np.abs(lf).max(initial=0) >= 2 ** 31 - 2:
        raise ValueError("XTC: coordinates too large for this precision")
    ip = np.where(lf >= 0, lf + np.float32(0.5), lf - np.float32(0.5)).astype(np.int64)
    n = len(ip)
    minint, maxint = ip.min(0), ip.max(0)
    d = np.abs(np.diff(ip, axis=0)).sum(1)
    mindiff = int(d.min()) if len(d) else 0
    sz = [int(maxint[k] - minint[k] + 1) for k in range(3)]
    large = any(s > 0xFFFFFF for s in sz)
    bitsize = 0 if large else _sizeofints(sz)
    bsz = [_sizeofint(s) for s in sz] if large else None
    magic = MAGICINTS
    smallidx = FIRSTIDX
    while smallidx < LASTIDX and magic[smallidx] < mindiff:
        smallidx += 1
    first_idx = smallidx
    maxidx = min(LASTIDX, smallidx + 8)
    minidx = maxidx - 8
    smaller = magic[max(FIRSTIDX, smallidx - 1)] // 2
    smallnum = magic[smallidx] // 2
    ssz = [magic[smallidx]] * 3
    larger = magic[maxidx] // 2
    P = [list(map(int, r)) for r in ip]
    out = _Bits()
    prev = [int(minint[0]), int(minint[1]), int(minint[2])]
    i, run, prevrun = 0, 0, -1
    while i < n:
        is_small = False
        this = P[i]
        if smallidx < maxidx and i >= 1 and all(abs(this[k] - prev[k]) < larger for k in range(3)):
            is_smaller = 1
        elif smallidx > minidx:
            is_smaller = -1
        else:
            is_smaller = 0
        if i + 1 < n and all(abs(this[k] - P[i + 1][k]) < smallnum for k in range(3)):
            P[i], P[i + 1] = P[i + 1], P[i]  # swap the first two of a run (water: H, then O)
            this = P[i]
            is_small = True
        tmp = [this[k] - int(minint[k]) for k in range(3)]
        if bitsize == 0:
            for k in range(3):
                out.send(bsz[k], tmp[k])
        else:
            out.sendints(bitsize, sz, tmp)
        prev = list(this)
        i += 1
        run = 0
        if not is_small and is_smaller == -1:
            is_smaller = 0
        small = []
        while is_small and run < 24:
            this = P[i]
            d2 = _i32(sum(_i32((this[k] - prev[k]) ** 2) for k in range(3)))
            if is_smaller == -1 and d2 >= _i32(smaller * smaller):
                is_smaller = 0
            small.append([this[k] - prev[k] + smallnum for k in range(3)])
            run += 3
            prev = list(this)
            i += 1
            is_small = i < n and all(abs(P[i][k] - prev[k]) < smallnum for k in range(3))
        if run != prevrun or is_smaller != 0:
            prevrun = run
            out.send(1, 1)
            out.send(5, run + is_smaller + 1)
        else:
            out.send(1, 0)
        for t in small:
            out.sendints(smallidx, ssz, t)
        if is_smaller != 0:
            smallidx += is_smaller
            if is_smaller == -1:
                smallnum = smaller
                smaller = magic[smallidx - 1] // 2
            else:
                smaller = smallnum
                smallnum = magic[smallidx] // 2
            ssz = [magic[smallidx]] * 3
    return minint, maxint, first_idx, out.bytes()


def _fast_xtc(engine: str):
    """An optional compiled XTC reader: ("mdtraj" | "mdanalysis", opener) or None."""
    if engine in ("auto", "mdtraj"):
        try:
            from mdtraj.formats import XTCTrajectoryFile
            return "mdtraj", XTCTrajectoryFile
        except Exception:
            if engine == "mdtraj":
                raise ImportError("engine='mdtraj' but mdtraj is not installed") from None
    if engine in ("auto", "mdanalysis"):
        try:
            from MDAnalysis.lib.formats.libmdaxdr import XTCFile as _X
            return "mdanalysis", _X
        except Exception:
            if engine == "mdanalysis":
                raise ImportError("engine='mdanalysis' but MDAnalysis is not installed") from None
    if engine not in ("auto", "python", "mdtraj", "mdanalysis"):
        raise ValueError(f'engine is "auto", "python", "mdtraj" or "mdanalysis", not {engine!r}')
    return None


class XTCFile(TrajectoryFile):
    """A GROMACS XTC file opened for reading, indexed on opening and decompressed a frame at a time.

    Opening records the offset, step, time and box of every frame; frames are decompressed when asked for and kept (``cache_mb``, default 256 MB of decoded frames). ``engine``: "auto" (``mdtraj`` or
    ``MDAnalysis`` when installed, else Python), "python", "mdtraj" or "mdanalysis"; ``engine_used`` says which.
    ``steps`` (F,), ``times`` (F,) ps, ``cells`` (F, 6) from the boxes, ``boxes`` (F, 3, 3) Å, ``precision``."""

    format = "xtc"

    def __init__(self, path, engine: str = "auto", cache_mb: float = 256.0):
        self.path = os.fspath(path)
        size = os.path.getsize(self.path)
        if size < 56:
            raise ValueError(f"{self.path}: too short for an XTC file")
        mm = self._mm = np.memmap(self.path, np.uint8, "r")
        offs, steps, times, boxes, nat = [], [], [], [], None
        pos = 0
        unpack = struct.unpack_from
        while pos + 56 <= size:
            magic, n, step, t = unpack(">iiif", mm, pos)
            if magic not in (1995, 2023):
                raise ValueError(f"{self.path}: frame {len(offs)} at byte {pos} has no XTC magic number")
            if nat is None:
                nat = n
            elif n != nat:
                raise ValueError(f"{self.path}: frame {len(offs)} has {n} atoms, frame 0 has {nat}")
            box = unpack(">9f", mm, pos + 16)
            if n <= 9:
                end = pos + 56 + 12 * n
            else:
                if magic == 2023:
                    if pos + 96 > size:
                        break
                    nbytes = unpack(">q", mm, pos + 88)[0]
                    end = pos + 96 + nbytes + (-nbytes) % 4
                else:
                    if pos + 92 > size:
                        break
                    nbytes = unpack(">i", mm, pos + 88)[0]
                    end = pos + 92 + nbytes + (-nbytes) % 4
            if end > size:  # a frame cut off (a run still writing): left out
                break
            offs.append(pos)
            steps.append(step)
            times.append(t)
            boxes.append(box)
            pos = end
        self.natoms = int(nat or 0)
        self._offs = np.array(offs, np.int64)
        self.steps = np.array(steps, np.int64)
        self.times = np.array(times, float)
        self.boxes = np.array(boxes, float).reshape(-1, 3, 3) * 10.0
        self._cache: OrderedDict = OrderedDict()
        self._cache_cap = max(int(cache_mb * 2 ** 20 // max(12 * self.natoms, 1)), 1)
        fast = _fast_xtc(engine)
        self.engine_used = fast[0] if fast else "python"
        self._fast = fast
        self._fh = None
        self.precision = None

    @property
    def cells(self):
        if not len(self.boxes) or not np.any(self.boxes):
            return None
        B = self.boxes
        a, b, c = (np.linalg.norm(B[:, k], axis=1) for k in range(3))

        def ang(u, v, nu, nv):
            return np.degrees(np.arccos(np.clip((u * v).sum(1) / np.maximum(nu * nv, 1e-12), -1, 1)))

        return np.c_[a, b, c, ang(B[:, 1], B[:, 2], b, c), ang(B[:, 0], B[:, 2], a, c), ang(B[:, 0], B[:, 1], a, b)]

    def close(self):
        if self._fh is not None:
            try:
                self._fh.close()
            except Exception:
                pass
        self._fh = None
        self._mm = None

    def _decode(self, k: int) -> np.ndarray:
        """Frame k, nm (natoms, 3) float32, from the cache or decompressed."""
        got = self._cache.get(k)
        if got is not None:
            self._cache.move_to_end(k)
            return got
        if self._fast is not None:
            X = self._read_fast(k)
        else:
            X = self._decode_python(k)
        self._cache[k] = X
        if len(self._cache) > self._cache_cap:
            self._cache.popitem(last=False)
        return X

    def _read_fast(self, k):
        kind, opener = self._fast
        if self._fh is None:
            self._fh = opener(self.path, "r")
        fh = self._fh
        fh.seek(int(k))
        if kind == "mdtraj":
            xyz = fh.read(1)[0]
            return np.asarray(xyz[0], np.float32)
        return np.asarray(fh.read().x, np.float32)

    def _decode_python(self, k):
        mm, pos = self._mm, int(self._offs[k])
        magic, n = struct.unpack_from(">ii", mm, pos)
        if n <= 9:
            return np.frombuffer(mm, ">f4", 3 * n, pos + 56).astype(np.float32).reshape(n, 3)
        prec = struct.unpack_from(">f", mm, pos + 56)[0]
        self.precision = prec
        mi = struct.unpack_from(">3i", mm, pos + 60)
        ma = struct.unpack_from(">3i", mm, pos + 72)
        sidx = struct.unpack_from(">i", mm, pos + 84)[0]
        if magic == 2023:
            nb = struct.unpack_from(">q", mm, pos + 88)[0]
            start = pos + 96
        else:
            nb = struct.unpack_from(">i", mm, pos + 88)[0]
            start = pos + 92
        if not FIRSTIDX <= sidx < LASTIDX:
            raise ValueError(f"{self.path}: frame {k} is damaged (small-number index {sidx})")
        return _xtc_decompress(mm[start:start + nb].tobytes(), n, mi, ma, sidx, prec)

    def _frames(self, idx, sel):
        out = np.empty((len(idx), self.natoms if sel is None else len(sel), 3), np.float32)
        for j, k in enumerate(idx.tolist()):
            X = self._decode(k)
            out[j] = (X if sel is None else X[sel]) * np.float32(10.0)
        return out


def write_xtc(path, frames, times=None, steps=None, boxes=None, precision: float = 1000.0, timestep: float = 1.0):
    """Writes frames (F, n, 3) in Å as a compressed GROMACS XTC file.

    Coordinates are rounded to $1/p$ nm with $p$ the ``precision`` (0.01 Å at the default). ``times`` (F,) ps
    (default ``timestep`` times the frame number), ``steps``, ``boxes`` (F, 3, 3) or (F, 3) Å."""
    X = np.asarray(frames, float) / 10.0
    if X.ndim == 2:
        X = X[None]
    F, n = X.shape[:2]
    T = np.arange(F) * timestep if times is None else np.asarray(times, float)
    S = np.arange(F) if steps is None else np.asarray(steps, int)
    if boxes is None:
        B = np.zeros((F, 3, 3))
    else:
        B = np.asarray(boxes, float) / 10.0
        if B.ndim == 2 and B.shape[1] == 3:
            B = np.stack([np.diag(b) for b in B])
        B = B.reshape(F, 3, 3)
    with open(path, "wb") as fh:
        for k in range(F):
            fh.write(struct.pack(">iiif", 1995, n, int(S[k]), float(T[k])))
            fh.write(B[k].astype(">f4").tobytes())
            fh.write(struct.pack(">i", n))
            if n <= 9:
                fh.write(X[k].astype(">f4").tobytes())
                continue
            mi, ma, sidx, data = _xtc_compress(X[k], precision)
            fh.write(struct.pack(">f3i3iii", precision, *map(int, mi), *map(int, ma), sidx, len(data)))
            fh.write(data + b"\0" * ((-len(data)) % 4))


# ---------------------------------------------------------------- TRR
class TRRFile(TrajectoryFile):
    """A GROMACS TRR file opened for reading, single or double precision, memory-mapped.

    Frames without positions (velocities or forces only) are left out. ``steps``, ``times`` (ps), ``boxes`` (F, 3, 3) Å, ``cells``, ``double``."""

    format = "trr"

    def __init__(self, path):
        self.path = os.fspath(path)
        size = os.path.getsize(self.path)
        mm = self._mm = np.memmap(self.path, np.uint8, "r") if size else np.zeros(0, np.uint8)
        pos, rows, nat = 0, [], None
        unpack = struct.unpack_from
        while pos + 24 <= size:
            magic, slen = unpack(">ii", mm, pos)
            if magic != 1993:
                raise ValueError(f"{self.path}: frame {len(rows)} at byte {pos} has no TRR magic number")
            ln = unpack(">i", mm, pos + 8)[0]
            p = pos + 12 + ln + (-ln) % 4
            if p + 52 > size:
                break
            (ir, e_, box, vir, pres, top, sym, xs, vs, fs, n, step, nre) = unpack(">13i", mm, p)
            p += 52
            per = next((s_ for s_ in (xs, vs, fs) if s_), 0)
            real = box // 9 if box else (per // (3 * n) if per and n else 4)
            if real not in (4, 8):
                raise ValueError(f"{self.path}: frame {len(rows)} has an unknown real size {real}")
            fmt = ">d" if real == 8 else ">f"
            if p + 2 * real > size:
                break
            t = unpack(fmt, mm, p)[0]
            p += 2 * real
            boff = p if box else -1
            xoff = p + ir + e_ + box + vir + pres + top + sym if xs else -1
            end = p + ir + e_ + box + vir + pres + top + sym + xs + vs + fs
            if end > size:
                break
            if nat is None:
                nat = n
            elif n != nat:
                raise ValueError(f"{self.path}: frame {len(rows)} has {n} atoms, frame 0 has {nat}")
            if xoff >= 0:
                rows.append((xoff, boff, step, t, real))
            pos = end
        self.natoms = int(nat or 0)
        self._rows = rows
        self.steps = np.array([r[2] for r in rows], np.int64)
        self.times = np.array([r[3] for r in rows], float)
        self.double = bool(rows and rows[0][4] == 8)
        B = np.zeros((len(rows), 3, 3))
        for k, (_, bo, _, _, real) in enumerate(rows):
            if bo >= 0:
                B[k] = np.frombuffer(mm, ">f8" if real == 8 else ">f4", 9, bo).reshape(3, 3)
        self.boxes = B * 10.0

    cells = XTCFile.cells

    def _frames(self, idx, sel):
        out = np.empty((len(idx), self.natoms if sel is None else len(sel), 3), np.float32)
        n = self.natoms
        for j, k in enumerate(idx.tolist()):
            xo, _, _, _, real = self._rows[k]
            X = np.frombuffer(self._mm, ">f8" if real == 8 else ">f4", 3 * n, xo).reshape(n, 3)
            out[j] = (X if sel is None else X[sel]) * 10.0
        return out


def write_trr(path, frames, times=None, steps=None, boxes=None, double: bool = False, timestep: float = 1.0):
    """Writes frames (F, n, 3) in Å as a GROMACS TRR file with positions and boxes.

    ``double`` writes 8-byte reals."""
    X = np.asarray(frames, float) / 10.0
    if X.ndim == 2:
        X = X[None]
    F, n = X.shape[:2]
    T = np.arange(F) * timestep if times is None else np.asarray(times, float)
    S = np.arange(F) if steps is None else np.asarray(steps, int)
    B = None
    if boxes is not None:
        B = np.asarray(boxes, float) / 10.0
        if B.ndim == 2 and B.shape[1] == 3:
            B = np.stack([np.diag(b) for b in B])
        B = B.reshape(F, 3, 3)
    real, fmt = (8, ">f8") if double else (4, ">f4")
    with open(path, "wb") as fh:
        for k in range(F):
            fh.write(struct.pack(">iii", 1993, 13, 12) + b"GMX_trn_file")
            box = 9 * real if B is not None else 0
            fh.write(struct.pack(">13i", 0, 0, box, 0, 0, 0, 0, 3 * n * real, 0, 0, n, int(S[k]), 0))
            fh.write(np.array([T[k], 0.0], fmt).tobytes())
            if B is not None:
                fh.write(B[k].astype(fmt).tobytes())
            fh.write(X[k].astype(fmt).tobytes())


# ---------------------------------------------------------------- opening
def open_trajectory(path, format: str | None = None, engine: str = "auto") -> TrajectoryFile:
    """Opens a DCD, XTC or TRR trajectory file for reading, choosing the reader from the format or the file.

    Returns a :class:`DCDFile`, :class:`XTCFile` or :class:`TRRFile` for ``path``. ``format`` is "dcd", "xtc" or
    "trr"; without it the extension decides, else the first bytes. ``engine`` is the XTC decoder (see
    :class:`XTCFile`)."""
    path = os.path.expanduser(os.fspath(path))
    if not os.path.exists(path):
        raise FileNotFoundError(f"no trajectory file {path!r}")
    kind = (format or FORMATS.get(os.path.splitext(path)[1].lower()) or "").lower()
    if not kind:
        with open(path, "rb") as fh:
            head = fh.read(16)
        if len(head) >= 4 and struct.unpack(">i", head[:4])[0] in (1995, 2023):
            kind = "xtc"
        elif len(head) >= 4 and struct.unpack(">i", head[:4])[0] == 1993:
            kind = "trr"
        elif b"CORD" in head:
            kind = "dcd"
        else:
            raise ValueError(f"{path}: not a DCD, XTC or TRR file (give format=)")
    if kind == "dcd":
        return DCDFile(path)
    if kind == "xtc":
        return XTCFile(path, engine=engine)
    if kind == "trr":
        return TRRFile(path)
    raise ValueError(f'format is "dcd", "xtc" or "trr", not {format!r}')


# ---------------------------------------------------------------- periodic boxes
def box_vectors(cells) -> np.ndarray:
    r"""Converts unit cells given as lengths and angles into box vectors, oriented as GROMACS orients them.

    Cells (…, 6) are $a, b, c$ (Å) and $\alpha, \beta, \gamma$ (degrees); the result (…, 3, 3) holds the box
    vectors as rows in Å, $a$ along $x$ and $b$ in the $xy$ plane."""
    C = np.asarray(cells, float)
    a, b, c = C[..., 0], C[..., 1], C[..., 2]
    al, be, ga = (np.radians(C[..., k]) for k in (3, 4, 5))
    B = np.zeros(C.shape[:-1] + (3, 3))
    B[..., 0, 0] = a
    B[..., 1, 0] = b * np.cos(ga)
    B[..., 1, 1] = b * np.sin(ga)
    cx = c * np.cos(be)
    cy = c * (np.cos(al) - np.cos(be) * np.cos(ga)) / np.where(np.abs(np.sin(ga)) < 1e-9, 1.0, np.sin(ga))
    B[..., 2, 0], B[..., 2, 1] = cx, cy
    B[..., 2, 2] = np.sqrt(np.maximum(c * c - cx * cx - cy * cy, 0.0))
    return B


def unwrap(X, boxes) -> np.ndarray:
    """Makes molecules split across the periodic boundary whole again, moving atoms by whole box vectors.

    Frames X (F, m, 3) (or one frame (m, 3)) come back with each atom moved to the image nearest the atom before it:
    a chain split across the periodic boundary made whole again, provided consecutive atoms are
    closer than half a box (atoms of a molecule in file order). ``boxes`` (F, 3, 3) or (3, 3) rows; zero boxes are
    left alone."""
    X = np.asarray(X, float)
    one = X.ndim == 2
    if one:
        X = X[None]
    B = np.asarray(boxes, float)
    if B.ndim == 2:
        B = np.broadcast_to(B, (len(X), 3, 3))
    ok = np.abs(np.linalg.det(B)) > 1e-6
    if not ok.any() or X.shape[1] < 2:
        return X[0] if one else X
    out = X.copy()
    Bi = np.zeros_like(B)
    Bi[ok] = np.linalg.inv(B[ok])
    d = X[:, 1:] - X[:, :-1]
    s = np.rint(np.einsum("fmi,fij->fmj", d, Bi))
    s[~ok] = 0
    shift = np.einsum("fmj,fjk->fmk", np.cumsum(s, axis=1), B)
    out[:, 1:] -= shift
    return out[0] if one else out


def file_boxes(tf, frames) -> np.ndarray | None:
    """(F, 3, 3) box vectors (Å) of a trajectory file's ``frames``, or None (no boxes)."""
    if getattr(tf, "boxes", None) is not None and len(tf.boxes):
        B = np.asarray(tf.boxes, float)[frames]
        return B if np.any(B) else None
    cells = tf.cells
    if cells is None:
        return None
    return box_vectors(np.asarray(cells, float)[frames])


# ---------------------------------------------------------------- topology
def load_topology(source, natoms: int | None = None):
    """Reads the topology of a trajectory, the atoms, residues and chains, and checks it against the atom count.

    Returns (Protein, keep). ``source`` is a PDB / mmCIF / GRO path (or its text), a PDB ID or a
    :class:`~splinx.chem.Protein`; ``keep`` (the protein's atoms, n) the index of each among the file's atoms (the
    same unless the file has alternate locations). With ``natoms`` (the trajectory's), the file must have exactly
    that many atoms: a trajectory holds the topology's atoms in the topology's order."""
    from .proteins import Protein, _first_altloc, protein, read_structure
    if isinstance(source, Protein):
        p = source
        n_file = int(getattr(p, "_n_file", len(p.coords)))
        keep = getattr(p, "_keep", None)
        keep = np.arange(len(p.coords)) if keep is None else keep
        what = repr(p.name or "protein")
    else:
        src = os.fspath(source)
        what = os.path.basename(src) if "\n" not in src else "the topology text"
        if "\n" in src or os.path.exists(os.path.expanduser(src)):
            atoms, ss, info = read_structure(os.path.expanduser(src) if "\n" not in src else src)
            n_file = len(atoms["name"])
            if info.get("box") is not None:  # a GRO file straight from a run: molecules whole again
                from .proteins import ADDITIVES, WATERS
                mol = ~np.isin(atoms["resn"], list(WATERS | ADDITIVES))
                if mol.sum() > 1:
                    atoms["xyz"] = atoms["xyz"].copy()
                    atoms["xyz"][mol] = unwrap(atoms["xyz"][mol], info["box"])
            keep = np.flatnonzero(_first_altloc(atoms))
            nm = os.path.basename(src).split(".")[0] if "\n" not in src else ""
            p = Protein(atoms, ss, info, nm or info.get("id", ""))
        else:
            p = protein(src)
            n_file, keep = len(p.coords), np.arange(len(p.coords))
        p._n_file, p._keep = n_file, keep
    if natoms is not None and n_file != int(natoms):
        hint = (" (the trajectory may hold fewer atoms, e.g. the protein without water: give a topology of just "
                "those)" if n_file > natoms else "")
        raise ValueError(f"the topology {what} has {n_file} atoms, the trajectory {int(natoms)}: they must be the "
                         f"same atoms in the same order{hint}")
    return p, np.asarray(keep, int)
