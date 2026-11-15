# Examples for splinx.chem.react3d. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% reaction3d
from splinx import chem
from splinx import draw as sx

# the Diels–Alder reaction atom for atom in 3D: the partners approach, the two σ bonds form, the ring closes
R3 = chem.reaction3d(chem.reaction("butadiene + ethylene -> cyclohexene"))
us = [0.0, 0.45, 0.65, 1.0]
with sx.doc("chem-react3d-reaction3d", 600, 180):
    for i, u in enumerate(us):
        chem.draw(R3.molecule_at(u), 10 + 148 * i, 10, 140, camera=sx.Camera(-80, 25), extent=4.8,
                  center=R3.positions(1.0).mean(0))
        sx.text(f"u = {u:g}", 80 + 148 * i, 168, 10, anchor="center", color="#16143C")

# %% Reaction3D
import numpy as np

from splinx import chem
from splinx import draw as sx

# SN2 from molecules, the atom mapping found automatically
R3 = chem.Reaction3D([chem.example("hydroxide"), chem.example("bromomethane")],
                     [chem.example("methanol"), chem.example("bromide")])
u = np.linspace(0, 1, 120)
c = [i for i, e in enumerate(R3.elements) if e == "C"][0]
o = [i for i, e in enumerate(R3.elements) if e == "O"][0]
br = [i for i, e in enumerate(R3.elements) if e == "Br"][0]
d_co = [np.linalg.norm(R3.positions(t)[c] - R3.positions(t)[o]) for t in u]
d_cbr = [np.linalg.norm(R3.positions(t)[c] - R3.positions(t)[br]) for t in u]
with sx.doc("chem-react3d-Reaction3D", 560, 225):
    # lint-ok: chem.draw prints each heavy atom's symbol on its own sphere; the side view keeps O and Br apart
    chem.draw(R3.molecule_at(0.6), 10, 10, 200, camera=sx.Camera(90, 15), labels="heavy")
    P = sx.Plot(250, 20, 290, 160, (0, 1), (0, 10))
    sx.poly([(P.X(t), P.Y(d)) for t, d in zip(u, d_co)], stroke="#1EAAF3", width=1.8)
    sx.poly([(P.X(t), P.Y(d)) for t, d in zip(u, d_cbr)], stroke="#6B67EE", width=1.8)
    sx.line(P.X(0), P.Y(0), P.X(1), P.Y(0), stroke="#16143C", width=0.8)
    sx.line(P.X(0), P.Y(0), P.X(0), P.Y(10), stroke="#16143C", width=0.8)
    sx.text("C–O (Å)", P.X(0.03), P.Y(9.3), 9.5, color="#1EAAF3")
    sx.text("C–Br (Å)", P.X(0.7), P.Y(6.5), 9.5, color="#6B67EE")
    sx.text("u →", P.X(0.5), P.Y(0) + 26, 9, anchor="center", color="#6C6A8E")
    for d in (0, 5, 10):
        sx.text(f"{d}", P.X(0) - 5, P.Y(d) + 3, 8.5, anchor="right", color="#6C6A8E")
    for t in (0, 0.5, 1):
        sx.text(f"{t:g}", P.X(t), P.Y(0) + 12, 8.5, anchor="center", color="#6C6A8E")
    sx.text("left: the atoms at u = 0.6", 100, 215, 9, anchor="center", color="#6C6A8E")
