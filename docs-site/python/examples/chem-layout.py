# Examples for splinx.chem.layout. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% neighbours
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


m = chem.example("caffeine")
heavy = np.array([e != "H" for e in m.elements])
nb = layout.neighbours(len(m), m.bonds)  # per atom, the atoms bonded to it
P = m.layout2d()
i = int(np.flatnonzero(np.array(m.elements) == "N")[0])
with sx.doc("chem-layout-neighbours", 420, 220):
    page = sketch(P, m.bonds, heavy, 10, 10, 200)
    for j in nb[i]:
        if heavy[j]:
            sx.circle(*page(P[j]), 6, fill="#1EAAF3")
    sx.circle(*page(P[i]), 7, fill="#6B67EE")
    sx.text(f"neighbours of atom {i} ({m.elements[i]}):", 230, 90, 10, color="#6B67EE")
    sx.text(", ".join(f"{j} ({m.elements[j]})" for j in nb[i]), 230, 110, 10, color="#1EAAF3")

# %% ring_through
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


m = chem.example("caffeine")
heavy = np.array([e != "H" for e in m.elements])
nb = layout.neighbours(len(m), m.bonds)
P = m.layout2d()
# the bond shared by caffeine's two rings: the smallest ring through it is the five-membered one
shared = next((i, j) for i, j in m.bonds if heavy[i] and heavy[j] and
              sum(i in r and j in r for r in layout.small_rings(nb, m.bonds, heavy)) == 2)
ring = layout.ring_through(nb, *shared, heavy)
with sx.doc("chem-layout-ring_through", 420, 220):
    page = sketch(P, m.bonds, heavy, 10, 10, 200)
    sx.poly([page(P[k]) for k in ring], closed=True, fill="#C9C6FF", stroke="#6B67EE", width=1.5, opacity=70)
    sx.line(*page(P[shared[0]]), *page(P[shared[1]]), stroke="#1EAAF3", width=4)
    sx.text(f"bond {shared[0]}–{shared[1]} (blue)", 230, 90, 10, color="#1EAAF3")
    sx.text(f"smallest ring through it: {len(ring)} atoms", 230, 110, 10, color="#6B67EE")

# %% small_rings
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


hexa = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "hexahelicene.sdf")  # test data, 3D
heavy = np.array([e != "H" for e in hexa.elements])
nb = layout.neighbours(len(hexa), hexa.bonds)
rings = layout.small_rings(nb, hexa.bonds, heavy)
P = hexa.layout2d()
fills = ["#DDEFFA", "#9FD3F5", "#1EAAF3", "#6B67EE", "#9C9AE8", "#C9C6FF"]
with sx.doc("chem-layout-small_rings", 420, 220):
    page = sketch(P, hexa.bonds, heavy, 10, 10, 200)
    for k, ring in enumerate(rings):
        sx.poly([page(P[a]) for a in ring], closed=True, fill=fills[k % len(fills)], opacity=80)
    sketch(P, hexa.bonds, heavy, 10, 10, 200)
    sx.text(f"hexahelicene: {len(rings)} smallest rings", 230, 100, 10, color="#16143C")
    sx.text("sizes " + ", ".join(str(len(r)) for r in rings), 230, 120, 10, color="#6C6A8E")

# %% crossings
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


hexa = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "hexahelicene.sdf")  # test data, 3D
heavy = np.array([e != "H" for e in hexa.elements])
P = hexa.coords[:, 1:]  # the helix seen side on: a flat projection that overlaps itself
pairs, t = layout.crossings(P, hexa.bonds[heavy[hexa.bonds].all(1)])
hb = hexa.bonds[heavy[hexa.bonds].all(1)]
with sx.doc("chem-layout-crossings", 420, 220):
    page = sketch(P, hexa.bonds, heavy, 10, 10, 200)
    for (a, b), (ta, _) in zip(pairs, t):
        i, j = hb[a]
        p = P[i] + ta * (P[j] - P[i])
        sx.circle(*page(p), 6, stroke="#1EAAF3", width=1.8)
    sx.text(f"{len(pairs)} bond crossings (circled)", 230, 100, 10, color="#1EAAF3")
    sx.text("hexahelicene projected side on", 230, 120, 9.5, color="#6C6A8E")

# %% bond_length
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


m = chem.example("caffeine")
heavy = np.array([e != "H" for e in m.elements])
P = m.layout2d()
b = layout.bond_length(P, m.bonds, heavy)  # the median heavy-atom bond length of a drawing
with sx.doc("chem-layout-bond_length", 420, 220):
    page = sketch(P, m.bonds, heavy, 10, 10, 200)
    i, j = next((i, j) for i, j in m.bonds if heavy[i] and heavy[j])
    sx.line(*page(P[i]), *page(P[j]), stroke="#1EAAF3", width=4)
    sx.text(f"median bond length: {b:.3f}", 230, 100, 10, color="#16143C")
    sx.text("(the drawing's own units; blue: one bond)", 230, 120, 9.5, color="#6C6A8E")

# %% layout_problems
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


hexa = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "hexahelicene.sdf")  # test data, 3D
heavy = np.array([e != "H" for e in hexa.elements])
side = hexa.coords[:, 1:]
drawn = hexa.layout2d()
with sx.doc("chem-layout-layout_problems", 460, 250):
    for k, (P, title) in enumerate([(side, "projected side on"), (drawn, "layout2d()")]):
        sketch(P, hexa.bonds, heavy, 10 + 230 * k, 10, 200)
        pr = layout.layout_problems(P, hexa.bonds, heavy)
        sx.text(title, 110 + 230 * k, 216, 10, anchor="center", color="#16143C")
        sx.text(f"close {pr['close']}  ·  inside {pr['inside']}  ·  crossings {pr['crossings']}", 110 + 230 * k,
                234, 9, anchor="center", color="#6C6A8E")

# %% is_bad
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


hexa = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "hexahelicene.sdf")  # test data, 3D
heavy = np.array([e != "H" for e in hexa.elements])
views = [(hexa.coords[:, 1:], "side on"), (hexa.coords[:, [0, 2]], "edge on"), (hexa.layout2d(), "layout2d()")]
with sx.doc("chem-layout-is_bad", 600, 230):
    for k, (P, title) in enumerate(views):
        bad = layout.is_bad(layout.layout_problems(P, hexa.bonds, heavy))
        sketch(P, hexa.bonds, heavy, 10 + 195 * k, 10, 180, color="#9C9AE8" if bad else "#16143C")
        sx.text(title, 100 + 195 * k, 200, 10, anchor="center", color="#16143C")
        sx.text("bad: redraw" if bad else "fine", 100 + 195 * k, 218, 10, anchor="center",
                color="#6B67EE" if bad else "#1EAAF3")

# %% better
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


hexa = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "hexahelicene.sdf")  # test data, 3D
heavy = np.array([e != "H" for e in hexa.elements])
old = layout.layout_problems(hexa.coords[:, 1:], hexa.bonds, heavy)
P = layout.relaxed_layout(hexa.coords, hexa.bonds, heavy)
new = layout.layout_problems(P, hexa.bonds, heavy)
keep = layout.better(new, old)  # take the redrawn layout only if it has fewer problems
with sx.doc("chem-layout-better", 460, 240):
    sketch(hexa.coords[:, 1:], hexa.bonds, heavy, 10, 10, 200, color="#9C9AE8")
    sketch(P, hexa.bonds, heavy, 240, 10, 200)
    sx.text(f"old: {sum(old.values())} problems", 110, 220, 10, anchor="center", color="#6C6A8E")
    sx.text(f"new: {sum(new.values())} problems", 340, 220, 10, anchor="center", color="#16143C")
    sx.text(f"better(new, old) = {keep}", 230, 236, 10, anchor="center", color="#1EAAF3")

# %% relaxed_layout
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


hexa = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "hexahelicene.sdf")  # test data, 3D
heavy = np.array([e != "H" for e in hexa.elements])
P = layout.relaxed_layout(hexa.coords, hexa.bonds, heavy)  # projected, then relaxed to textbook geometry
with sx.doc("chem-layout-relaxed_layout", 460, 230):
    chem.draw(hexa, 10, 10, 200, camera=sx.Camera(-60, 30))
    sketch(P, hexa.bonds, heavy, 240, 10, 200)
    sx.text("the 3D conformer", 110, 220, 10, anchor="center", color="#6C6A8E")
    sx.text("relaxed_layout: regular rings", 340, 220, 10, anchor="center", color="#16143C")

# %% fit_to_drawing
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


m = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "endo-adduct.sdf")  # test data
heavy = np.array([e != "H" for e in m.elements])
L = m.layout2d()
turned, drawn, mirrored = layout.fit_to_drawing(m.coords, L, heavy)  # the conformer turned onto the drawing
with sx.doc("chem-layout-fit_to_drawing", 460, 230):
    page = sketch(drawn[:, :2], m.bonds, heavy, 10, 10, 210, color="#C9C6FF")
    for i, j in m.bonds:
        if heavy[i] and heavy[j]:
            sx.line(*page(turned[i, :2]), *page(turned[j, :2]), stroke="#1EAAF3", width=1.4)
    sx.text("lavender: the drawing", 240, 90, 10, color="#6B67EE")
    sx.text("blue: the turned conformer, from above", 240, 110, 10, color="#1EAAF3")
    sx.text(f"y-scale of the drawing: {mirrored:+.0f} ({'mirrored' if mirrored < 0 else 'as drawn'})", 240, 130,
            9.5, color="#6C6A8E")

# %% stereocentres
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


m = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "endo-adduct.sdf")  # test data
centres = layout.stereocentres(m.elements, m.bonds, m.orders)
d = chem.drawing(m, 10, 10, 220)
with sx.doc("chem-layout-stereocentres", 460, 240):
    d.draw()
    for i in centres:
        sx.circle(*d.positions[i], 9, stroke="#1EAAF3", width=1.6)
    sx.text(f"{len(centres)} stereocentres (circled)", 250, 110, 10, color="#1EAAF3")
    sx.text("the endo Diels–Alder adduct", 250, 130, 9.5, color="#6C6A8E")

# %% stereo_bonds
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem import layout


def sketch(P, bonds, keep, x, y, size, color="#16143C"):
    """The bonds between kept atoms of a 2D layout P, fitted into the square (x, y, size); returns the page map."""
    Q = P[keep]
    c, r = (Q.max(0) + Q.min(0)) / 2, max(np.ptp(Q, 0).max() / 2, 1e-9)
    page = lambda p: (x + size / 2 + (p[0] - c[0]) / r * size * 0.45, y + size / 2 - (p[1] - c[1]) / r * size * 0.45)
    for i, j in bonds:
        if keep[i] and keep[j]:
            sx.line(*page(P[i]), *page(P[j]), stroke=color, width=1.2)
    return page


m = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "endo-adduct.sdf")  # test data
wedges = layout.stereo_bonds(m.elements, m.bonds, m.orders, m.layout2d(), m.coords)
d = chem.drawing(m, 10, 10, 220)  # its wedges and hashes come from this function
with sx.doc("chem-layout-stereo_bonds", 480, 240):
    d.draw()
    for k, (bond, narrow, kind) in enumerate(wedges):
        sx.circle(*d.positions[narrow], 5, fill="#1EAAF3")
        sx.text(f"bond {bond}: {'solid' if kind == 1 else 'hashed'} wedge, narrow at atom {narrow}", 250,
                90 + 18 * k, 9.5, color="#16143C")
    sx.text("dots: the narrow ends", 250, 90 + 18 * len(wedges) + 6, 9, color="#1EAAF3")
