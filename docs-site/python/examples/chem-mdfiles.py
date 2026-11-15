# Examples for splinx.chem.mdfiles. Trp-cage (1L2Y) is the structure shipped with the source tree's tests
# (clients/python/tests/data); chem.protein("1L2Y") fetches the same entry. The frames are made here (the protein
# turning), written to a file in the working folder and read back.

# %% write_dcd
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
chem.write_dcd("turn.dcd", X, timestep=2.0)      # CHARMM-style DCD

with chem.open_trajectory("turn.dcd") as t:
    back = t.frames(atoms=ca)
with sx.doc("chem-write-dcd", 300, 240):
    traces(back, 150, 130)
    sx.text(f"turn.dcd: {len(back)} frames read back", 150, 228, 10, "#16143C", "center")

# %% write_xtc
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
chem.write_xtc("turn.xtc", X, times=np.arange(24) * 10.0)   # compressed to 0.01 Å

with chem.open_trajectory("turn.xtc") as t:
    back = t.frames(atoms=ca)
err = np.abs(back - X[:, ca]).max()
with sx.doc("chem-write-xtc", 300, 240):
    traces(back, 150, 130)
    sx.text(f"read back, largest error {err:.3f} Å", 150, 228, 10, "#16143C", "center")

# %% write_trr
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
boxes = np.tile(np.diag([40.0, 40.0, 40.0]), (24, 1, 1))
chem.write_trr("turn.trr", X, boxes=boxes)          # full precision with a 40 Å box

with chem.open_trajectory("turn.trr") as t:
    back, cells = t.frames(atoms=ca), t.cells
with sx.doc("chem-write-trr", 300, 240):
    traces(back, 150, 130)
    sx.text(f"turn.trr: box {cells[0][0]:.0f} × {cells[0][1]:.0f} × {cells[0][2]:.0f} Å", 150, 228, 10, "#16143C",
            "center")

# %% open_trajectory
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
chem.write_xtc("run.xtc", X)

with chem.open_trajectory("run.xtc") as t:          # the format from the extension (or format="xtc")
    every4 = t.frames(0, None, 4, atoms=ca)          # every 4th frame, the Cα only
    with sx.doc("chem-open-trajectory", 300, 240):
        traces(every4, 150, 130)
        sx.text(f"{len(t)} frames of {t.natoms} atoms; every 4th shown", 150, 228, 10, "#16143C", "center")

# %% TrajectoryFile
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
chem.write_dcd("a.dcd", X)
chem.write_trr("b.trr", X[::2])

with sx.doc("chem-trajectory-file", 520, 240):
    for j, path in enumerate(["a.dcd", "b.trr"]):
        with chem.open_trajectory(path) as t:      # a TrajectoryFile, whatever the format
            assert isinstance(t, chem.TrajectoryFile)
            traces([t.read(i, atoms=ca) for i in range(len(t))], 130 + 260 * j, 120)
            sx.text(f"{type(t).__name__}: {len(t)} frames", 130 + 260 * j, 228, 10, "#16143C", "center")

# %% DCDFile
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
chem.write_dcd("turn.dcd", X, timestep=2.0, cells=np.tile([40, 40, 40, 90, 90, 90], (24, 1)))

t = chem.DCDFile("turn.dcd")                         # memory-mapped: frames read when asked for
first, last = t.read(0, atoms=ca), t.read(len(t) - 1, atoms=ca)
with sx.doc("chem-dcd-file", 300, 240):
    traces([first, last], 150, 120)
    sx.text(f"{len(t)} frames, {t.natoms} atoms, cell {t.cells[0][0]:.0f} Å", 150, 228, 10, "#16143C", "center")
t.close()

# %% XTCFile
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
chem.write_xtc("turn.xtc", X, times=np.arange(24) * 5.0)

with chem.XTCFile("turn.xtc", engine="python") as t:   # indexed on opening, frames decompressed on demand
    picked = [t.read(i, atoms=ca) for i in (0, 8, 16, 23)]
    times = t.times
with sx.doc("chem-xtc-file", 300, 240):
    traces(picked, 150, 120)
    sx.text(f"frames at {', '.join(f'{times[i]:.0f}' for i in (0, 8, 16, 23))} ps", 150, 228, 10, "#16143C",
            "center")

# %% TRRFile
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))
ca = p.select("name CA")
c = p.coords.mean(0)
a = np.radians(np.arange(24) * 2.0)            # 24 frames: the protein turning 46° about z
R = np.stack([np.stack([np.cos(a), -np.sin(a), 0 * a], 1), np.stack([np.sin(a), np.cos(a), 0 * a], 1),
              np.tile([0.0, 0.0, 1.0], (24, 1))], 1)
X = (p.coords - c) @ R.transpose(0, 2, 1) + c   # (24, atoms, 3) Å


def traces(F, x0, y0, s=7.0):  # the Cα trace of up to four frames seen from above, early frames light
    F = list(F)
    F = [F[i] for i in sorted({round(x) for x in np.linspace(0, len(F) - 1, min(4, len(F)))})]
    for k, P in enumerate(F):
        q = (P[:, :2] - c[:2]) * s
        sx.polyline(np.c_[x0 + q[:, 0], y0 - q[:, 1]], stroke="#3B5BDB", width=0.8, opacity=25 + 75 * k / max(len(F) - 1, 1))
chem.write_trr("turn.trr", X, double=True)

with chem.TRRFile("turn.trr") as t:                    # full precision, memory-mapped
    back = t.frames(atoms=ca)
    with sx.doc("chem-trr-file", 300, 240):
        traces(back, 150, 120)
        sx.text(f"double precision: {t.double}, {len(t)} frames", 150, 228, 10, "#16143C", "center")

# %% load_topology
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
top, keep = chem.load_topology(str(DATA / "1l2y.pdb.gz"))   # the Protein, and each atom's index in the file

with sx.doc("chem-load-topology", 320, 320):
    sx.rect(0, 0, 320, 320, fill="#08072A", stroke=None)
    top.draw(20, 30, 280, sticks="all")
    sx.text(f"{len(top)} residues, {len(keep)} atoms in file order", 20, 22, 11, "#ECE9FF")

# %% box_vectors
import numpy as np

from splinx import chem
from splinx import draw as sx

cells = np.array([[30, 30, 30, 90, 90, 90], [30, 30, 30, 90, 90, 60], [30, 30, 30, 60, 60, 90]], float)
V = chem.box_vectors(cells)                         # (3, 3, 3): rows a, b, c in Å

with sx.doc("chem-box-vectors", 600, 200):
    for j, (cell, (a, b, c)) in enumerate(zip(cells, V)):
        o = np.array([60 + 180 * j, 150])
        P = lambda v: o + np.array([v[0] + 0.5 * v[2], -v[1] - 0.3 * v[2]]) * 2.4  # noqa: E731  an oblique view
        for u in (a, b, c):
            sx.arrow(tuple(P(0 * u)), tuple(P(u)), col="#3B5BDB", w=1.2)
        for u, v in ((a, b), (a, c), (b, c)):
            sx.poly([P(0 * u), P(u), P(u + v), P(v)], closed=True, fill=None, stroke="#9C9AE8", width=0.6)
        sx.text(f"α β γ = {cell[3]:.0f}° {cell[4]:.0f}° {cell[5]:.0f}°", o[0] + 30, 188, 9, "#16143C", "center")

# %% unwrap
import numpy as np

from splinx import chem
from splinx import draw as sx

L = 20.0                                            # a 20 Å box; a chain longer than the box wraps round it
t = np.linspace(0, 4 * np.pi, 40)
chain = np.c_[4 + 1.2 * t * 2.2, 10 + 6 * np.sin(t), np.zeros_like(t)]
wrapped = chain % L                                 # as the simulation wrote it: every atom back in the box
whole = chem.unwrap(wrapped, np.diag([L, L, L]))    # moved by whole box vectors: the chain made whole


def draw(P, x0, title):
    sx.rect(x0, 40, 8 * L, 8 * L, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 3])
    for k in range(len(P) - 1):
        if np.linalg.norm(P[k + 1] - P[k]) < L / 2:
            sx.line(x0 + 8 * P[k, 0], 40 + 8 * P[k, 1], x0 + 8 * P[k + 1, 0], 40 + 8 * P[k + 1, 1],
                    stroke="#3B5BDB", width=1.4)
    for q in P:
        sx.circle(x0 + 8 * q[0], 40 + 8 * q[1], 2.2, fill="#3B5BDB", stroke=None)
    sx.text(title, x0, 30, 10, "#16143C")


with sx.doc("chem-unwrap", 660, 220):
    draw(wrapped, 20, "wrapped into the box")
    draw(whole, 230, "unwrap: whole again")
