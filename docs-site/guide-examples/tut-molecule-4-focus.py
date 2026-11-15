import numpy as np
from splinx import chem
from splinx import draw as sx
from splinx.chem.cartoon import Ribbon

# Depth of field: the hydrophobic patch in focus, the parts nearer and farther softened
p = chem.protein("1ubq.cif.gz")
AZ, EL = 75, 30                                   # the view chosen in step 1
W = 250                                           # each render's width
SS = {"H": (232, 89, 12), "G": (232, 89, 12), "E": (59, 91, 219), "C": (191, 197, 204)}
SITES = [("Lys48", [47], (194, 37, 92)), ("Lys63", [62], (112, 72, 232)),
         ("Ile44 patch", [7, 43, 69], (43, 138, 62)), ("Gly76", [75], (73, 80, 87))]


def turn(P, az=AZ, el=EL):
    """Turn coordinates (Å, about the protein's centre) to the view: azimuth about y, then elevation about x."""
    a, e = np.radians(az), np.radians(el)
    Ry = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
    Rx = np.array([[1, 0, 0], [0, np.cos(e), -np.sin(e)], [0, np.sin(e), np.cos(e)]])
    return (P - p.ca.mean(0)) @ (Rx @ Ry).T


def sphere(c, r, n=16):
    """A UV sphere: vertices and triangles."""
    u, v = np.meshgrid(np.linspace(0, np.pi, n // 2 + 1), np.linspace(0, 2 * np.pi, n, endpoint=False), indexing="ij")
    P = np.stack([np.sin(u) * np.cos(v), np.cos(u), np.sin(u) * np.sin(v)], -1).reshape(-1, 3) * r + c
    i, j = np.meshgrid(np.arange(n // 2), np.arange(n), indexing="ij")
    a, b = i * n + j, i * n + (j + 1) % n
    return P, np.concatenate([np.stack([a, a + n, b], -1), np.stack([b, a + n, b + n], -1)]).reshape(-1, 3)


# one mesh: the cartoon coloured by secondary structure, the side chains of the sites as balls
rib = Ribbon(p, S=10, K=16)
res = np.clip(np.rint(rib.vt).astype(int), 0, len(p) - 1)
Vs, Fs, Cs, centres = [turn(rib.V)], [rib.F], [np.array([SS[s] for s in p.ss[res]])], {}
for name, residues, colour in SITES:
    atoms = [i for k in residues for i in range(p.res_atoms[k].start, p.res_atoms[k].stop)
             if p.names[i] not in ("N", "C") and (p.names[i] != "O" or name == "Gly76")]
    centres[name] = turn(p.coords[atoms])
    for q in centres[name]:
        P, F = sphere(q, 1.0)
        Fs.append(F + sum(len(v) for v in Vs)), Vs.append(P), Cs.append(np.tile(colour, (len(P), 1)))
V, F, C = np.vstack(Vs), np.vstack(Fs), np.vstack(Cs)

# the mesh's x–y extent fills the box; its depth, in points towards the viewer, is what focus= measures
lo, hi = V.min(0), V.max(0)
s = W / (hi[0] - lo[0])                                        # points per Å
H = (hi[1] - lo[1]) * s
patch = centres["Ile44 patch"].mean(0)
focus = (patch[2] - (lo[2] + hi[2]) / 2) * s
print(f"scale {s:.2f} pt/Å, depth {(hi[2] - lo[2]) * s:.0f} pt, focus {focus:.0f} pt")

with sx.doc("tut-molecule-4-focus", 2 * W + 60, H + 44):
    look = dict(turn=(0, 0, 0), perspective=0, render="raytraced", samples=128, denoise=True, material="plastic",
                roughness=35, lights="studio", ambient=35)
    sx.model((V, F, C), 20, 14, W, H, **look)
    sx.model((V, F, C), W + 40, 14, W, H, aperture=16, focus=focus, blades=7, **look)
    sx.tex("aperture 0: all in focus", 20 + W / 2, H + 36, 7, anchor="center", color="#495057")
    sx.tex(rf"aperture 16, focus ${focus:.0f}$ pt on the Ile44 patch", W + 40 + W / 2, H + 36, 7, anchor="center",
           color="#495057")
