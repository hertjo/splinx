# Examples for splinx.chem.foldview. Trp-cage (1L2Y, 20 residues) is the structure shipped with the source tree's
# tests (clients/python/tests/data); chem.protein("1L2Y") fetches the same entry. A short run (60 frames) folds it
# in a few seconds.

# %% FoldItem
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))

world = chem.World(background=BG, fog=(1e6, 2e6))
items = []
for j, u in enumerate([0.0, 0.5, 1.0]):
    it = chem.FoldItem(f, at=(-26 + 26 * j, 0, 0), color="ss")   # what world.add(f) makes
    world.proteins.append(it)
    it.show(u)                                                   # u in [0, 1]: first frame to last
    items.append(it)


with sx.doc("chem-fold-item", 600, 240):
    sx.rect(0, 0, 600, 240, fill=BG, stroke=None)
    world.draw(0, 20, 600, 200, chem.Eye(tuple(f.native.mean(0)), -90, 15, 7.0))
    for j, it in enumerate(items):
        sx.text(f"show({it.u:.1f}): frame {it.frame:.0f}", 120 + 180 * j, 228, 10, INK, "center")

# %% NativeGhost
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))


with sx.doc("chem-native-ghost", 600, 250):
    sx.rect(0, 0, 600, 250, fill=BG, stroke=None)
    sx.text("The native fold as a faint ghost over the folding chain", 20, 22, 11, INK)
    pw = 600 / 3
    for j, (k, label) in enumerate(zip([10, 30, 59], ["frame 10", "frame 30", "frame 59"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f, ghost=0.3)
        item.show(k / (len(f) - 1))
        world.draw(pw * j, 30, pw, 200, eye(item, k, min(pw, 200)))
        sx.text(label, pw * j + pw / 2, 238, 10, INK, "center")

# %% HBondMarks
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))


with sx.doc("chem-hbond-marks", 600, 250):
    sx.rect(0, 0, 600, 250, fill=BG, stroke=None)
    sx.text("Backbone hydrogen bonds snapping in as the helix forms", 20, 22, 11, INK)
    pw = 600 / 3
    for j, (k, label) in enumerate(zip([20, 40, 59], ["frame 20", "frame 40", "frame 59"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f, hbonds=dict(width=0.2, opacity=1.0))
        item.show(k / (len(f) - 1))
        world.draw(pw * j, 30, pw, 200, eye(item, k, min(pw, 200)))
        sx.text(label, pw * j + pw / 2, 238, 10, INK, "center")

# %% ContactLines
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))


with sx.doc("chem-contact-lines", 600, 250):
    sx.rect(0, 0, 600, 250, fill=BG, stroke=None)
    sx.text("Native contacts lighting up as they form", 20, 22, 11, INK)
    pw = 600 / 3
    for j, (k, label) in enumerate(zip([5, 30, 59], ["frame 5", "frame 30", "frame 59"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f, contacts=dict(width=0.12, opacity=0.9), opacity=0.6)
        item.show(k / (len(f) - 1))
        world.draw(pw * j, 30, pw, 200, eye(item, k, min(pw, 200)))
        sx.text(label, pw * j + pw / 2, 238, 10, INK, "center")

# %% BurialGlow
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))


with sx.doc("chem-burial-glow", 440, 250):
    sx.rect(0, 0, 440, 250, fill=BG, stroke=None)
    sx.text("Hydrophobic residues glowing as the chain buries them", 20, 22, 11, INK)
    pw = 440 / 2
    for j, (k, label) in enumerate(zip([0, 59], ["frame 0: exposed", "frame 59: buried"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f, glow=dict(opacity=1.0), color="hydropathy")
        item.show(k / (len(f) - 1))
        world.draw(pw * j, 30, pw, 200, eye(item, k, min(pw, 200)))
        sx.text(label, pw * j + pw / 2, 238, 10, INK, "center")

# %% WaterCloud
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))


with sx.doc("chem-water-cloud", 440, 262):
    sx.rect(0, 0, 440, 262, fill=BG, stroke=None)
    sx.text("Water pushed out of the core as the chain collapses (illustrative)", 20, 22, 11, INK)
    pw = 440 / 2
    for j, (k, label) in enumerate(zip([0, 59], ["frame 0", "frame 59"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f, water=dict(n=220, opacity=0.6))
        item.show(k / (len(f) - 1))
        world.draw(pw * j, 30, pw, 200, eye(item, k, min(pw, 200)))
        sx.text(label, pw * j + pw / 2, 250, 10, INK, "center")  # below the panel, clear of the water

# %% LockInGlow
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))
ts = chem.fold_transition(f)                     # the glow peaks at the end of the transition


with sx.doc("chem-lock-in-glow", 600, 250):
    sx.rect(0, 0, 600, 250, fill=BG, stroke=None)
    sx.text("A brief glow as the fold locks in", 20, 22, 11, INK)
    pw = 600 / 3
    for j, (k, label) in enumerate(zip([ts.start, ts.end, 59], ["before", "lock-in", "after"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f, lockin=dict(strength=0.8))
        item.show(k / (len(f) - 1))
        world.draw(pw * j, 30, pw, 200, eye(item, k, min(pw, 200)))
        sx.text(label, pw * j + pw / 2, 238, 10, INK, "center")

# %% nucleus_colors
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))
heat = chem.nucleus_colors(f)                   # (residues, 3) RGB: early settlers sky, late ones violet


with sx.doc("chem-nucleus-colors", 320, 260):
    sx.rect(0, 0, 320, 260, fill=BG, stroke=None)
    sx.text("Each residue coloured by when it settled into place", 20, 22, 11, INK)
    pw = 320 / 1
    for j, (k, label) in enumerate(zip([59], ["first settled: sky  ·  last: violet"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f)
        item.show(k / (len(f) - 1))
        item.overlay = (heat, np.ones(len(heat)))
        world.draw(pw * j, 30, pw, 210, eye(item, k, min(pw, 210)))
        sx.text(label, pw * j + pw / 2, 248, 10, INK, "center")
    w = 280 / len(heat)
    for i, c in enumerate(heat):
        sx.rect(20 + i * w, 36, w, 8, fill="#%02X%02X%02X" % tuple(int(v) for v in c), stroke=None)

# %% nucleus_reveal
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG, INK = "#08072A", "#ECE9FF"


def eye(item, k, size):  # look at the chain in frame k, fitted to a panel of this size
    X = item.frames[int(k)]
    r = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
    return chem.Eye(tuple(X.mean(0)), -90, 15, size / (2 * r + 6))
heat = chem.nucleus_colors(f)


with sx.doc("chem-nucleus-reveal", 600, 250):
    sx.rect(0, 0, 600, 250, fill=BG, stroke=None)
    sx.text("Residues taking their nucleus colour in the order they settled", 20, 22, 11, INK)
    pw = 600 / 3
    for j, (k, label) in enumerate(zip([59, 59, 59], ["u = 0.3", "u = 0.6", "u = 1.0"])):
        world = chem.World(background=BG, fog=(1e6, 2e6))
        item = world.add(f)
        item.show(k / (len(f) - 1))
        item.overlay = (heat, chem.nucleus_reveal(f, [0.3, 0.6, 1.0][j]))
        world.draw(pw * j, 30, pw, 200, eye(item, k, min(pw, 200)))
        sx.text(label, pw * j + pw / 2, 238, 10, INK, "center")

# %% MDAtoms
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
top = str(DATA / "1l2y.pdb.gz")
p = chem.protein(top)
# a stand-in all-atom trajectory: every residue moved with its Cα along a short Gō folding run
f = chem.fold(p, frames=40)
X = np.repeat(p.coords[None].astype(np.float32), len(f), 0)
for r, atoms in enumerate(p.res_atoms):
    X[:, atoms] += (f.ca[:, r] - f.native[r])[:, None]
chem.write_dcd("run.dcd", X)
md = chem.md(top, "run.dcd")

world = chem.World(background="#08072A", fog=(1e6, 2e6))
item = world.add(md, sticks=True)          # item.md_atoms: an MDAtoms, every side chain following the cartoon
item.show(1.0)
X = item.frames[-1]
with sx.doc("chem-md-atoms", 360, 320):
    sx.rect(0, 0, 360, 320, fill="#08072A", stroke=None)
    world.draw(0, 30, 360, 290, chem.Eye(tuple(X.mean(0)), -90, 15, 15.0))
    sx.text(f"side chains as sticks: {len(item.md_atoms.items)} items", 20, 22, 11, "#ECE9FF")
