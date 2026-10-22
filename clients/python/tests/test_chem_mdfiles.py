"""splinx.chem.mdfiles: DCD, XTC and TRR readers and writers in pure numpy (lazy, memory-mapped), the XTC
compression against a reference stream written by GROMACS's xdrfile library, topologies (PDB / GRO) and MD files in
chem.trajectory."""
import os
import struct

import numpy as np
import pytest

from splinx import chem
from splinx.chem import mdfiles

DATA = os.path.join(os.path.dirname(__file__), "data")
TRPCAGE = os.path.join(DATA, "1l2y.pdb.gz")

# two frames of four waters and a four-atom chain (nm), as the xdrfile library (GROMACS's) compresses them at
# precision 1000: the stream exercises runs, the swapped first pair of a run (water) and a large jump
REF_XTC = bytes.fromhex(
    "000007cb00000010000000000000000040400000000000000000000000000000404000000000000000000000000000004040000000000010"
    "447a0000fffffeeefffffb50ffffffce00000b540000067c000005dc0000001400000047f8ce94482118ecf8612223fb3d4222543b939a0e"
    "8b1ef6644fece792845c5db79025101004101bad021d5b63e4c4f42ce41ffd9664dba6ab0b84110feb162320186d15a023f23e00000007cb"
    "00000010000003e84000000040400000000000000000000000000000404000000000000000000000000000004040000000000010447a0000"
    "fffffefafffffb5cffffffda00000b6000000688000005e80000001400000047f8ce94482118ecf8612223fb3d4222543b939a0e8b1ef664"
    "4fece792845c5db79025101004101bad021d5b63e4c4f42ce41ffd9664dba6ab0b84110feb162320186d15a023f23e00")


def _ref_coords():
    O = np.array([[0.0, 0.0, 0.0], [0.31, 0.02, -0.05], [0.12, 0.29, 0.1], [-0.25, 0.1, 0.33]])
    W = []
    for o in O:
        W += [o, o + [0.0957, 0, 0], o + [-0.024, 0.0927, 0]]
    C = [[1.5, 1.5, 1.5], [1.65, 1.52, 1.49], [1.71, 1.66, 1.47], [2.9, -1.2, 0.4]]
    X = np.array(W + C, np.float32)[None]
    return np.concatenate([X, X + np.float32(0.0123)])  # nm


def _ints(X):  # GROMACS's rounding to integers at precision 1000
    lf = np.asarray(X, np.float32) * np.float32(1000)
    return np.where(lf >= 0, lf + np.float32(0.5), lf - np.float32(0.5)).astype(np.int64)


def _chain(F=6, n=40, seed=0):
    rng = np.random.default_rng(seed)
    X = np.cumsum(rng.normal(size=(1, n, 3)) * 1.5, axis=1) + rng.normal(size=(F, n, 3)) * 0.3
    return (X * 10).astype(np.float32)  # Å, a spread like a protein's


# ---------------------------------------------------------------- DCD
@pytest.mark.parametrize("endian,marker", [("<", 4), (">", 4), ("<", 8)])
def test_dcd_round_trip_both_byte_orders_and_cells(tmp_path, endian, marker):
    X = _chain()
    C = np.c_[np.full((6, 3), 41.5), np.full((6, 3), 90.0)]
    C[:, 3] = 109.47  # α: a triclinic cell
    p = tmp_path / "t.dcd"
    mdfiles.write_dcd(p, X, cells=C, endian=endian, marker=marker, timestep=0.002, istart=10, nsavc=5,
                      title="a test\nsecond line")
    with chem.open_trajectory(p) as t:
        assert isinstance(t, mdfiles.DCDFile) and (t.endian, t.marker) == (endian, marker)
        assert len(t) == 6 and t.natoms == 40 and t.title == "a test\nsecond line"
        assert np.array_equal(t.frames(), X)
        assert np.array_equal(t.read(-1), X[-1])
        assert np.allclose(t.cells, C)
        assert np.allclose(t.times, (10 + 5 * np.arange(6)) * 0.002, rtol=1e-6)
        # lazy: a stride and a few atoms come straight out of the map
        assert np.array_equal(t.frames(1, None, 2, atoms=[3, 0, 39]), X[1::2][:, [3, 0, 39]])
        assert np.array_equal(t.frames([5, 0]), X[[5, 0]])
        with pytest.raises(IndexError):
            t.read(6)


def test_dcd_fixed_atoms_keep_frame_zero(tmp_path):
    X = _chain(F=5, n=12, seed=2)
    fixed = [0, 1, 7]
    p = tmp_path / "fixed.dcd"
    mdfiles.write_dcd(p, X, fixed=fixed)
    want = X.copy()
    want[1:, fixed] = X[0, fixed]
    with chem.open_trajectory(p) as t:
        assert list(t.fixed) == fixed and len(t.free) == 9 and len(t) == 5
        assert np.array_equal(t.frames(), want)
        assert np.array_equal(t.frames(0, None, 2, atoms=[7, 2]), want[::2][:, [7, 2]])
    assert os.path.getsize(p) < os.path.getsize(_write_plain(tmp_path, X))  # fixed atoms are stored once


def _write_plain(tmp_path, X):
    q = tmp_path / "plain.dcd"
    mdfiles.write_dcd(q, X)
    return q


def test_dcd_reads_a_hand_made_xplor_file(tmp_path):
    """An X-PLOR DCD (no CHARMM version: the time step a double), built byte by byte here, not by our writer."""
    e = ">"

    def rec(b):
        return struct.pack(e + "i", len(b)) + b + struct.pack(e + "i", len(b))

    ic = [2, 0, 1, 2, 0, 0, 0, 9, 0] + [0] * 11
    hdr = bytearray(b"CORD" + struct.pack(e + "20i", *ic))
    hdr[40:48] = struct.pack(e + "d", 1.0 / mdfiles.AKMA_PS)  # 1 ps per step
    body = rec(bytes(hdr)) + rec(struct.pack(e + "i", 1) + b"hand made".ljust(80)) + rec(struct.pack(e + "i", 3))
    frames = [[[1, 2, 3], [4, 5, 6], [7, 8, 9]], [[-1, 0.5, 2], [0, 0, 0], [10, 20, 30]]]
    for fr in frames:
        A = np.array(fr, ">f4")
        body += b"".join(rec(A[:, d].tobytes()) for d in range(3))
    p = tmp_path / "xplor.dcd"
    p.write_bytes(body + b"\0" * 7)  # a cut-off frame at the end is left out
    t = chem.open_trajectory(p)
    assert not t.charmm and t.cells is None and t.title == "hand made"
    assert np.array_equal(t.frames(), np.array(frames, np.float32)) and np.allclose(t.times, [0, 1])


def test_dcd_damaged_files_say_so(tmp_path):
    p = tmp_path / "bad.dcd"
    p.write_bytes(b"\x54\0\0\0" + b"XXXX" + b"\0" * 100)
    with pytest.raises(ValueError, match="not a DCD"):
        chem.open_trajectory(p)
    good = tmp_path / "g.dcd"
    mdfiles.write_dcd(good, _chain(F=2, n=5))
    raw = bytearray(good.read_bytes())
    raw[84 + 4] ^= 0xFF  # the header's end marker
    p.write_bytes(bytes(raw))
    with pytest.raises(ValueError, match="damaged"):
        chem.open_trajectory(p)


def test_dcd_is_memory_mapped_not_loaded(tmp_path):
    X = _chain(F=40, n=500)
    p = tmp_path / "big.dcd"
    mdfiles.write_dcd(p, X)
    t = chem.open_trajectory(p)
    V = t._view()[0]
    assert not V.flags.owndata  # a view into the file
    assert np.array_equal(t.frames(atoms=[499]), X[:, [499]])


# ---------------------------------------------------------------- XTC
def test_xtc_decodes_the_reference_stream_exactly(tmp_path):
    p = tmp_path / "ref.xtc"
    p.write_bytes(REF_XTC)
    t = mdfiles.XTCFile(p, engine="python")
    assert len(t) == 2 and t.natoms == 16
    assert list(t.steps) == [0, 1000] and np.allclose(t.times, [0, 2])
    assert np.allclose(t.boxes, np.eye(3) * 30) and np.allclose(t.cells[0], [30, 30, 30, 90, 90, 90])
    want = _ints(_ref_coords())
    got = np.stack([t._decode(k) for k in range(2)])  # nm, as stored
    assert np.array_equal(np.rint(got * 1000).astype(np.int64), want)
    assert np.allclose(t.frames(), want / 100.0, atol=1e-5)  # Å


def test_xtc_compression_matches_gromacs_bit_for_bit(tmp_path):
    p = tmp_path / "mine.xtc"
    boxes = np.repeat(np.eye(3)[None] * 30.0, 2, 0)
    mdfiles.write_xtc(p, _ref_coords().astype(np.float64) * 10, times=[0.0, 2.0], steps=[0, 1000], boxes=boxes)
    assert p.read_bytes() == REF_XTC


@pytest.mark.parametrize("scale", [0.03, 0.5, 4.0, 60.0])
def test_xtc_round_trip_within_precision(tmp_path, scale):
    rng = np.random.default_rng(int(scale * 100))
    X = (rng.normal(size=(3, 300, 3)) * scale * 10).astype(np.float32)  # Å
    X[:, 100:130] = X[:, 100:101] + rng.normal(size=(3, 30, 3)) * 0.4  # a tight cluster: long runs
    p = tmp_path / "r.xtc"
    mdfiles.write_xtc(p, X, precision=1000)
    t = mdfiles.XTCFile(p, engine="python")
    Y = t.frames()
    assert Y.shape == X.shape and np.abs(Y - X).max() <= 0.0051 + 1e-6 * np.abs(X).max()
    want = _ints(np.asarray(X, float) / 10).astype(np.float32) * np.float32(1 / 1000)
    assert np.array_equal(np.stack([t._decode(k) for k in range(3)]), want)


def test_xtc_small_frames_are_uncompressed_and_2023_magic(tmp_path):
    X = _chain(F=3, n=7)
    p = tmp_path / "s.xtc"
    mdfiles.write_xtc(p, X)
    assert np.allclose(mdfiles.XTCFile(p, engine="python").frames(), X, atol=1e-5)
    # the large-system variant (GROMACS 2023: magic 2023, a 64-bit byte count)
    Y = _chain(F=1, n=50)
    q = tmp_path / "a.xtc"
    mdfiles.write_xtc(q, Y)
    raw = q.read_bytes()
    nb = struct.unpack(">i", raw[88:92])[0]
    big = struct.pack(">i", 2023) + raw[4:88] + struct.pack(">q", nb) + raw[92:]
    q.write_bytes(big)
    t = mdfiles.XTCFile(q, engine="python")
    assert np.abs(t.read(0) - Y[0]).max() <= 0.0051


def test_xtc_index_cache_and_cut_off_frames(tmp_path):
    X = _chain(F=5, n=30)
    p = tmp_path / "c.xtc"
    mdfiles.write_xtc(p, X)
    raw = p.read_bytes()
    p.write_bytes(raw[:-20])  # a run still writing: the last frame is incomplete
    t = mdfiles.XTCFile(p, engine="python", cache_mb=0.0)
    assert len(t) == 4 and t._cache_cap == 1
    a = t.read(2)
    assert t._decode(2) is t._cache[2]
    t.read(3)
    assert list(t._cache) == [3] and np.array_equal(t.read(2), a)
    with pytest.raises(ValueError, match="magic"):
        bad = tmp_path / "bad.xtc"
        bad.write_bytes(b"\0" * 100)
        mdfiles.XTCFile(bad, engine="python")
    with pytest.raises(ValueError, match="engine"):
        mdfiles.XTCFile(p, engine="fast")


# ---------------------------------------------------------------- TRR
@pytest.mark.parametrize("double", [False, True])
def test_trr_round_trip(tmp_path, double):
    X = _chain(F=4, n=25)
    B = np.repeat(np.diag([40.0, 41.0, 42.0])[None], 4, 0)
    p = tmp_path / "t.trr"
    mdfiles.write_trr(p, X, boxes=B, double=double, times=[0, 1.5, 3, 4.5], steps=[0, 10, 20, 30])
    t = chem.open_trajectory(p)
    assert isinstance(t, mdfiles.TRRFile) and t.double == double and len(t) == 4
    assert np.allclose(t.frames(), X, atol=1e-4) and np.allclose(t.times, [0, 1.5, 3, 4.5])
    assert list(t.steps) == [0, 10, 20, 30] and np.allclose(t.cells[:, :3], [40, 41, 42])
    assert np.allclose(t.frames(1, 3, atoms=[24]), X[1:3, [24]], atol=1e-4)


def test_open_trajectory_sniffs_the_format(tmp_path):
    X = _chain(F=2, n=12)
    for fmt, w in (("dcd", mdfiles.write_dcd), ("xtc", mdfiles.write_xtc), ("trr", mdfiles.write_trr)):
        p = tmp_path / f"noext_{fmt}"
        w(p, X)
        assert chem.open_trajectory(p).format == fmt
    with pytest.raises(FileNotFoundError):
        chem.open_trajectory(tmp_path / "missing.xtc")


# ---------------------------------------------------------------- topologies and chem.trajectory
def _trpcage_gro(tmp_path, p):
    lines = ["Trp-cage", f"{len(p.coords):5d}"]
    for k, (rn, nm, ri, x) in enumerate(zip(p.resn, p.names, p.resi, p.coords / 10)):
        lines.append(f"{ri:5d}{rn:<5s}{nm:>5s}{k + 1:5d}{x[0]:8.3f}{x[1]:8.3f}{x[2]:8.3f}")
    lines.append("   5.00000   5.00000   5.00000")
    g = tmp_path / "trpcage.gro"
    g.write_text("\n".join(lines) + "\n")
    return g


def test_gro_topology_reads_like_the_pdb(tmp_path):
    p = chem.protein(TRPCAGE)
    g = chem.protein(str(_trpcage_gro(tmp_path, p)))
    assert len(g) == len(p) == 20 and g.sequence()[""] == p.sequence()["A"]
    assert g.elements == p.elements and np.allclose(g.coords, p.coords, atol=6e-3)
    assert "".join(g.ss) == "".join(p.assign_ss())


def test_md_file_with_topology_in_trajectory(tmp_path):
    p = chem.protein(TRPCAGE)
    rng = np.random.default_rng(1)
    X = (p.coords[None] + rng.normal(size=(8, len(p.coords), 3)) * 0.2).astype(np.float32)
    d = tmp_path / "trp.dcd"
    mdfiles.write_dcd(d, X)
    tr = chem.trajectory(str(d), topology=TRPCAGE, stride=2, select="name CA")
    assert len(tr) == 4 and tr.elements == ["C"] * 20 and tr.name == "trp"
    assert np.allclose(tr.frames, X[::2][:, p.select("name CA")], atol=1e-5)
    x = tmp_path / "trp.xtc"
    mdfiles.write_xtc(x, X)
    tx = chem.trajectory(str(x), topology=chem.protein(TRPCAGE), select="not element H", start=1, stop=5)
    assert len(tx) == 4 and np.abs(tx.raw - X[1:5][:, p.select("not element H")]).max() <= 0.0051
    with pytest.raises(ValueError, match="topology="):
        chem.trajectory(str(d))
    mdfiles.write_dcd(d, X[:, :100])
    with pytest.raises(ValueError, match="has 304 atoms, the trajectory 100"):
        chem.trajectory(str(d), topology=TRPCAGE)
