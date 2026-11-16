import numpy as np
from splinx import chem
from splinx import draw as sx
from splinx.chem.cartoon import Ribbon

# Ubiquitin (PDB 1UBQ), ray traced, with the residues its biology turns on called out
p = chem.protein("1ubq.cif.gz")
AZ, EL = 75, 30                                   # the view chosen in step 1
X, Y, W = 122, 44, 270                            # the render's place and width on the page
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

# the page position of a point: sx.model fits the mesh's x–y extent into its box, centred, with y up the page;
# a box of the mesh's own proportions leaves no margin
lo, hi = V.min(0), V.max(0)
s = W / (hi[0] - lo[0])                                        # points per Å
H = (hi[1] - lo[1]) * s
mid = (lo + hi) / 2
page = lambda q: (X + W / 2 + (q[0] - mid[0]) * s, Y + H / 2 - (q[1] - mid[1]) * s)
depth = lambda q: (q[2] - mid[2]) * s                          # points towards the viewer

with sx.doc("tut-molecule-5-figure", 540, Y + H + 40):
    sx.model((V, F, C), X, Y, W, H, turn=(0, 0, 0), perspective=0, render="raytraced", samples=128, denoise=True,
             material="plastic", roughness=35, lights="studio", ambient=35, aperture=16,
             focus=depth(centres["Ile44 patch"].mean(0)), blades=7)

    sx.tex(r"\textbf{Ubiquitin}", 24, 18, 9)
    sx.tex(r"PDB 1UBQ, 76 residues, 1.8 \AA", 24, 29, 6.5, color="#868E96")

    # callouts: a label beside the render, a thin leader to each residue of the site
    notes = {"Gly76": ("Gly76", "the C terminus, joined to a", "lysine of the target"),
             "Ile44 patch": ("Leu8, Ile44, Val70", "the hydrophobic patch that", "most partners bind"),
             "Lys48": ("Lys48", "chains linked here mark a", "protein for the proteasome"),
             "Lys63": ("Lys63", "chains linked here signal in", "DNA repair and immunity")}
    for name, residues, colour in SITES:
        title, line1, line2 = notes[name]
        hexc = "#%02X%02X%02X" % colour
        ends = [page(turn(p.coords[p.res_atoms[k]]).mean(0)) for k in residues]   # each residue's centre
        cx, cy = np.mean(ends, 0)
        left = name == "Lys63"                               # Lys63 sits at the left edge: its label goes left
        jx = X - 6 if left else X + W + 6
        lx, ly = (X - 26 if left else X + W + 26), cy + 3
        for ex, ey in ends:
            sx.polyline([(ex + (-3 if left else 3), ey), (jx, cy), (lx + (4 if left else -4), cy)], color=hexc,
                        width=0.6)
        for ex, ey in ends:
            sx.dot(ex, ey, 1.4, col="#FFFFFF", stroke=hexc, width=0.6)
        side = "right" if left else "left"
        sx.tex(rf"\textbf{{{title}}}", lx, ly, 7.5, color=hexc, anchor=side)
        sx.tex(line1, lx, ly + 10, 6.5, color="#495057", anchor=side)
        sx.tex(line2, lx, ly + 19, 6.5, color="#495057", anchor=side)

    # secondary structure key and a 10 Å scale bar (the view is orthographic, so one scale holds everywhere)
    yb = Y + H + 28
    sx.legend([(r"$\alpha$ helix", "#E8590C", "box"), (r"$\beta$ strand", "#3B5BDB", "box"),
               ("loop", "#BFC5CC", "box")], X, yb, row=True)
    bx = X + W - 10 * s
    sx.line(bx, yb - 6, bx + 10 * s, yb - 6, color="#212529", width=1.2)
    sx.tex(r"$10$ \AA", bx + 5 * s, yb + 6, 6.5, anchor="center")
