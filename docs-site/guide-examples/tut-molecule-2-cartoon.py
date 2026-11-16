import numpy as np
from splinx import chem
from splinx import draw as sx
from splinx.chem.cartoon import Ribbon

# Ubiquitin (PDB 1UBQ): the cartoon as one mesh, coloured by secondary structure, ray traced
p = chem.protein("1ubq.cif.gz")
AZ, EL = 75, 30                                   # the view chosen in step 1
X, Y, W = 20, 20, 300                             # the render's place and width on the page
SS = {"H": (232, 89, 12), "G": (232, 89, 12), "E": (59, 91, 219), "C": (191, 197, 204)}


def turn(P, az=AZ, el=EL):
    """Turn coordinates (Å, about the protein's centre) to the view: azimuth about y, then elevation about x."""
    a, e = np.radians(az), np.radians(el)
    Ry = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
    Rx = np.array([[1, 0, 0], [0, np.cos(e), -np.sin(e)], [0, np.sin(e), np.cos(e)]])
    return (P - p.ca.mean(0)) @ (Rx @ Ry).T


# the cartoon's mesh: a ribbon swept along the backbone, every vertex coloured by its residue's structure
rib = Ribbon(p, S=10, K=16)
res = np.clip(np.rint(rib.vt).astype(int), 0, len(p) - 1)
V, F = turn(rib.V), rib.F
C = np.array([SS[s] for s in p.ss[res]])
print(len(V), "vertices,", len(F), "triangles")

lo, hi = V.min(0), V.max(0)
H = (hi[1] - lo[1]) / (hi[0] - lo[0]) * W                 # a box of the mesh's own proportions

with sx.doc("tut-molecule-2-cartoon", W + 2 * X, H + 2 * Y):
    sx.model((V, F, C), X, Y, W, H, turn=(0, 0, 0), perspective=0, render="raytraced", samples=64, denoise=True)
