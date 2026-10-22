"""Real folding data for examples/chem/md_trajectory.py: 60 ns of an unbiased all-atom simulation of the chignolin
mutant CLN025 (YYDPETGTWY) unfolding and folding again, fetched once into the cache.

Data: V. Rizzi, M. Héritier, S. Aureli, N. Piasentin and F. L. Gervasio, "The Arch from the Stones: Understanding
Protein Folding Energy Landscapes via Bio-inspired Collective Variables", reference unbiased trajectories, Zenodo
(2025), doi:10.5281/zenodo.15583283, licence CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). GROMACS 2023,
CHARMM22* force field; three runs of 100 µs, protein atoms only, a frame every 10 ps.

What is fetched and what changed: the record's archive is 20 GB, so only the start of run 3's compressed XTC is
read (an HTTP range of 101.7 MB, checked against its SHA-256) and decompressed as a stream; of it the frames from
1465 to 1525 ns are kept (6001 frames, 4 MB, byte for byte as recorded), where the hairpin unfolds (from about
1470 ns) and folds again (at about 1518 ns). The archive holds GROMACS run input (.tpr) but no PDB, so the topology
is written here from the CHARMM residue templates GROMACS uses (atom names and order; N-terminal NH3+, C-terminal
COO−), checked against the trajectory: every template bond must have a covalent length and no other atoms may sit
at bonding distance, in several frames. ``fetch()`` returns (topology PDB, trajectory XTC) in the cache.
"""
from __future__ import annotations

import hashlib
import os
import struct
import urllib.request
import zlib

import numpy as np

RECORD = "https://doi.org/10.5281/zenodo.15583283"
URL = "https://zenodo.org/api/records/15583283/files/reference_Chignolin.zip/content"
OFFSET, LENGTH = 6676553237, 101711872  # run3/chn_run3.xtc's local header in the archive, and the bytes read
SHA256 = "f60cd3bbcb41136bcee0f7f07d84ce241020f7bc157f7cc8a37a381659fcaca2"
T0, T1 = 1465000.0, 1525000.0  # ps: the window kept
CREDIT = "data: Rizzi, Héritier, Aureli, Piasentin, Gervasio (2025), Zenodo 10.5281/zenodo.15583283, CC BY 4.0"
SEQUENCE = ("TYR", "TYR", "ASP", "PRO", "GLU", "THR", "GLY", "THR", "TRP", "TYR")

# CHARMM residue templates (GROMACS charmm27 .rtp order): atoms, and bonds within the residue
_SIDE = {
    "TYR": ("CB HB1 HB2 CG CD1 HD1 CE1 HE1 CZ OH HH CD2 HD2 CE2 HE2",
            "CA-CB CB-HB1 CB-HB2 CB-CG CG-CD1 CD1-HD1 CD1-CE1 CE1-HE1 CE1-CZ CZ-OH OH-HH CZ-CE2 CE2-HE2 CE2-CD2 "
            "CD2-HD2 CD2-CG"),
    "ASP": ("CB HB1 HB2 CG OD1 OD2", "CA-CB CB-HB1 CB-HB2 CB-CG CG-OD1 CG-OD2"),
    "GLU": ("CB HB1 HB2 CG HG1 HG2 CD OE1 OE2", "CA-CB CB-HB1 CB-HB2 CB-CG CG-HG1 CG-HG2 CG-CD CD-OE1 CD-OE2"),
    "THR": ("CB HB OG1 HG1 CG2 HG21 HG22 HG23", "CA-CB CB-HB CB-OG1 OG1-HG1 CB-CG2 CG2-HG21 CG2-HG22 CG2-HG23"),
    "TRP": ("CB HB1 HB2 CG CD1 HD1 NE1 HE1 CE2 CD2 CE3 HE3 CZ3 HZ3 CZ2 HZ2 CH2 HH2",
            "CA-CB CB-HB1 CB-HB2 CB-CG CG-CD1 CD1-HD1 CD1-NE1 NE1-HE1 NE1-CE2 CE2-CD2 CD2-CG CE2-CZ2 CZ2-HZ2 "
            "CZ2-CH2 CH2-HH2 CH2-CZ3 CZ3-HZ3 CZ3-CE3 CE3-HE3 CE3-CD2"),
}


def template():
    """(atoms [(residue number, residue name, atom name)], bonds [(i, j)]) of CLN025 as the simulation's topology
    orders them (166 atoms)."""
    atoms, bonds = [], []
    n_res = len(SEQUENCE)
    prev_c = None
    for r, rn in enumerate(SEQUENCE, start=1):
        first, last = r == 1, r == n_res
        names, pairs = [], []
        if rn == "PRO":
            names += "N CD HD1 HD2 CA HA CB HB1 HB2 CG HG1 HG2".split()
            pairs += "N-CD CD-HD1 CD-HD2 N-CA CA-HA CA-CB CB-HB1 CB-HB2 CB-CG CG-HG1 CG-HG2 CG-CD".split()
        elif rn == "GLY":
            names += ["N"] + (["H1", "H2", "H3"] if first else ["HN"]) + ["CA", "HA1", "HA2"]
            pairs += [f"N-{h}" for h in (["H1", "H2", "H3"] if first else ["HN"])] + ["N-CA", "CA-HA1", "CA-HA2"]
        else:
            side, sb = _SIDE[rn]
            names += ["N"] + (["H1", "H2", "H3"] if first else ["HN"]) + ["CA", "HA"] + side.split()
            pairs += [f"N-{h}" for h in (["H1", "H2", "H3"] if first else ["HN"])] + ["N-CA", "CA-HA"] + sb.split()
        names += ["C", "OT1", "OT2"] if last else ["C", "O"]
        pairs += ["CA-C"] + (["C-OT1", "C-OT2"] if last else ["C-O"])
        base = len(atoms)
        at = {nm: base + k for k, nm in enumerate(names)}
        atoms += [(r, rn, nm) for nm in names]
        bonds += [(at[a], at[b]) for a, b in (p.split("-") for p in pairs)]
        if prev_c is not None:
            bonds.append((prev_c, at["N"]))
        prev_c = at["C"]
    return atoms, bonds


def element(name: str) -> str:
    return name[0]


def check_bonds(atoms, bonds, X, tol: float = 0.25):
    """Raise unless, in coordinates X (n, 3) Å, every template bond has a covalent length (within ``tol`` of the
    pair's covalent radii sum) and no other pair of atoms is that close: the names fit the atoms."""
    rad = {"H": 0.31, "C": 0.76, "N": 0.71, "O": 0.66, "S": 1.05}
    el = [element(a[2]) for a in atoms]
    r = np.array([rad[e] for e in el])
    D = np.linalg.norm(X[:, None] - X[None], axis=2)
    lim = r[:, None] + r[None] + tol
    want = np.zeros(D.shape, bool)
    for i, j in bonds:
        want[i, j] = want[j, i] = True
    near = (D < lim) & ~np.eye(len(X), dtype=bool)
    bad_missing = [(atoms[i], atoms[j], round(float(D[i, j]), 2)) for i, j in zip(*np.nonzero(want & ~near)) if i < j]
    bad_extra = [(atoms[i], atoms[j], round(float(D[i, j]), 2)) for i, j in zip(*np.nonzero(near & ~want)) if i < j]
    if bad_missing or bad_extra:
        raise ValueError(f"the topology doesn't fit the trajectory: bonds too long {bad_missing[:5]}, atoms too "
                         f"close {bad_extra[:5]}")


def write_pdb(path, atoms, X):
    lines = ["REMARK   CLN025 chignolin, topology from the CHARMM residue templates (atom order of the simulation)"]
    for k, ((r, rn, nm), x) in enumerate(zip(atoms, X)):
        nmf = f" {nm:<3s}" if len(nm) < 4 else nm
        lines.append(f"ATOM  {k + 1:5d} {nmf} {rn:>3s} A{r:4d}    {x[0]:8.3f}{x[1]:8.3f}{x[2]:8.3f}  1.00  0.00"
                     f"          {element(nm):>2s}")
    with open(path, "w") as fh:
        fh.write("\n".join(lines) + "\nEND\n")


def cache_dir() -> str:
    from splinx.chem.sources import cache_dir as cd
    return os.path.join(cd(), "md-data")


def fetch(progress=print):
    """(topology .pdb, trajectory .xtc) in the cache, downloaded and checked the first time (see the module)."""
    d = cache_dir()
    top, xtc = os.path.join(d, "cln025_top.pdb"), os.path.join(d, "cln025_run3_1465-1525ns.xtc")
    if os.path.exists(top) and os.path.exists(xtc):
        return top, xtc
    os.makedirs(d, exist_ok=True)
    progress(f"fetching {LENGTH / 2 ** 20:.0f} MB of the CLN025 reference run 3 from {RECORD} (once) …")
    req = urllib.request.Request(URL, headers={"Range": f"bytes={OFFSET}-{OFFSET + LENGTH - 1}",
                                               "User-Agent": "splinx-example"})
    h = hashlib.sha256()
    z, head, buf, kept, got = None, b"", b"", [], 0
    with urllib.request.urlopen(req, timeout=60) as resp:
        if resp.status != 206:
            raise ConnectionError(f"the server ignored the byte range (HTTP {resp.status})")
        while True:
            chunk = resp.read(1 << 20)
            if not chunk:
                break
            h.update(chunk)
            got += len(chunk)
            if z is None:  # the zip entry's local header, then raw deflate
                head += chunk
                if len(head) < 30:
                    continue
                if head[:4] != b"PK\x03\x04":
                    raise ValueError("not the archive entry expected (the record may have changed)")
                nl, el = struct.unpack("<HH", head[26:30])
                if len(head) < 30 + nl + el:
                    continue
                if not head[30:30 + nl].endswith(b"chn_run3.xtc"):
                    raise ValueError(f"unexpected archive entry {head[30:30 + nl]!r}")
                z = zlib.decompressobj(-15)
                chunk = head[30 + nl + el:]
            buf += z.decompress(chunk)
            pos = 0
            while pos + 92 <= len(buf):  # whole XTC frames: keep those in the window
                magic, n, step, t = struct.unpack_from(">iiif", buf, pos)
                if magic != 1995:
                    raise ValueError("the stream is not an XTC trajectory")
                nb = struct.unpack_from(">i", buf, pos + 88)[0]
                end = pos + 92 + nb + (-nb) % 4
                if end > len(buf):
                    break
                if T0 <= t <= T1:
                    kept.append(buf[pos:end])
                pos = end
            buf = buf[pos:]
            if got % (16 << 20) < (1 << 20):
                progress(f"  {got / 2 ** 20:.0f} / {LENGTH / 2 ** 20:.0f} MB")
    if got != LENGTH or h.hexdigest() != SHA256:
        raise ValueError(f"download check failed ({got} bytes, sha256 {h.hexdigest()[:12]}…): try again")
    if not kept:
        raise ValueError("no frames in the window")
    with open(xtc + ".part", "wb") as fh:
        fh.write(b"".join(kept))
    # the topology, from the templates, checked against the frames
    from splinx.chem import mdfiles
    atoms, bonds = template()
    t = mdfiles.XTCFile(xtc + ".part", engine="python")
    if t.natoms != len(atoms):
        raise ValueError(f"the trajectory has {t.natoms} atoms, the CLN025 template {len(atoms)}")
    for k in (0, len(t) // 2, len(t) - 1):  # (molecules whole again across the periodic box first)
        check_bonds(atoms, bonds, mdfiles.unwrap(t.read(k).astype(float), t.boxes[k]))
    write_pdb(top + ".part", atoms, mdfiles.unwrap(t.read(len(t) - 1).astype(float), t.boxes[-1]))
    t.close()
    os.replace(xtc + ".part", xtc)
    os.replace(top + ".part", top)
    progress(f"kept {len(kept)} frames ({T0 / 1000:.0f}–{T1 / 1000:.0f} ns) in {d}")
    return top, xtc
