import numpy as np
from splinx import chem
from splinx import draw as sx

# Ubiquitin (PDB 1UBQ): choose the view from quick Cα traces before any ray tracing
p = chem.protein("1ubq.cif.gz")
print(len(p), "residues;", "".join(p.ss.tolist()))
SS = {"H": "#E8590C", "G": "#E8590C", "E": "#3B5BDB", "C": "#ADB5BD"}
SITES = {47: "#C2255C", 62: "#7048E8", 7: "#2B8A3E", 43: "#2B8A3E", 69: "#2B8A3E", 75: "#495057"}


def turn(P, az, el):
    """Turn coordinates (Å, about the protein's centre) to a view: azimuth about y, then elevation about x."""
    a, e = np.radians(az), np.radians(el)
    Ry = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
    Rx = np.array([[1, 0, 0], [0, np.cos(e), -np.sin(e)], [0, np.sin(e), np.cos(e)]])
    return (P - p.ca.mean(0)) @ (Rx @ Ry).T


with sx.doc("tut-molecule-1-view", 540, 156):
    for j, (az, el) in enumerate([(-60, 20), (75, 30), (165, 10)]):
        Q = turn(p.ca, az, el)
        cx, cy, s = 95 + 175 * j, 84, 4.0                    # 4 pt per Å, y up the page
        xy = np.c_[cx + s * Q[:, 0], cy - s * Q[:, 1]]
        for k in np.argsort(Q[:-1, 2] + Q[1:, 2]):            # back to front, each bond in its residue's colour
            sx.line(*xy[k], *xy[k + 1], color=SS[p.ss[k]], width=2.2, cap="round")
        for k, col in SITES.items():
            sx.dot(*xy[k], 2.6, col=col, stroke="#FFFFFF", width=0.6)
        sx.tex(rf"azimuth ${az}^\circ$, elevation ${el}^\circ$", cx, 148, 7, anchor="center", color="#495057")
