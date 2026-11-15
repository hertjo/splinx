import numpy as np
from splinx import chem
from splinx import draw as sx

# ubiquitin (PDB 1UBQ): the cartoon coloured by secondary structure, its Cα contact map and the sequence track
p = chem.protein("1ubq.cif.gz")
ca = p.ca
D = np.linalg.norm(ca[:, None] - ca[None], axis=-1)
n = len(p)
SS = {"H": "#E8590C", "G": "#E8590C", "E": "#3B5BDB", "C": "#ADB5BD"}

with sx.doc("science-figures-chemistry-protein", 520, 250):
    p.draw(0, 6, 236, camera=sx.Camera(-75, 15), color={"H": "#E8590C", "G": "#E8590C", "E": "#3B5BDB", "C": "#ADB5BD"},
           background="#FFFFFF", ink="#212529")
    sx.legend([(r"$\alpha$ helix", "#E8590C", "box"), (r"$\beta$ strand", "#3B5BDB", "box"),
               ("loop", "#ADB5BD", "box")], 30, 240, row=True)

    # contacts closer than 8 Å, the distance shaded below the diagonal
    c = sx.Plot(290, 20, 170, 170, xlim=(0.5, n + 0.5), ylim=(n + 0.5, 0.5))
    lower = np.where(np.tri(n, k=-1, dtype=bool), np.minimum(D, 24), np.nan)
    upper = np.where(np.tri(n, k=0, dtype=bool).T & (D < 8), 1.0, np.nan)
    c.heat(np.nan_to_num(lower, nan=24)[::-1], 0, 24, [(0, "#1B1F5E"), (0.35, "#3B5BDB"), (1, "#FFFFFF")])
    c.cells(upper[::-1], 0, 1, [(0, "#212529"), (1, "#212529")])
    c.frame(xt=[(k, f"${k}$") for k in (1, 25, 50, 76)], yt=[(k, f"${k}$") for k in (1, 25, 50, 76)],
            grid=False, box=True)
    c.text(r"contacts, $d < 8$ \AA", 74, 10, size=6.5, anchor="right", bg="#FFFFFF")
    c.text(r"$C_\alpha$ distance $d$", 3, 72, size=6.5, bg="#FFFFFF")
    sx.colorbar(470, 20, 6, 170, 0, 24, [(0, "#1B1F5E"), (0.35, "#3B5BDB"), (1, "#FFFFFF")],
                ticks=[(0, "$0$"), (8, "$8$"), (16, "$16$"), (24, r"$\geq 24$")], label=r"$d$ (\AA)")

    # secondary structure along the chain, aligned with the map's columns
    for k, s in enumerate(p.ss):
        x = float(c.X(k + 0.5))
        sx.rect(x, 200, float(c.X(k + 1.5)) - x + 0.2, 8, fill=SS.get(s, "#ADB5BD"), stroke=None)
    sx.tex("Residue", 375, 226, 7, anchor="center")
