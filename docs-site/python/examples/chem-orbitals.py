# Examples for splinx.chem.orbitals. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% orbital
from splinx import chem
from splinx import draw as sx

names = ["1s", "2p_z", "3d_xy", "3d_z2"]
with sx.doc("chem-orbitals-orbital", 560, 170):
    sx.rect(0, 0, 560, 170, fill="#08072A")
    for i, name in enumerate(names):
        o = chem.orbital(name, points=40)
        o.surface().draw(10 + 137 * i, 5, 130, camera=sx.Camera(-60, 25), molecule=False)
        sx.text(name, 75 + 137 * i, 158, 11, anchor="center", color="#ECE9FF")

# %% AtomicOrbital
from splinx import chem
from splinx import draw as sx

o = chem.AtomicOrbital(3, 1, 0, name="3p_z", points=48)  # n, l, m: a radial node as well as the nodal plane
with sx.doc("chem-orbitals-AtomicOrbital", 420, 200):
    sx.rect(0, 0, 420, 200, fill="#08072A")
    o.surface(level=0.3 * o.level).draw(10, 10, 180, camera=sx.Camera(-60, 15), molecule=False)
    sx.text(f"{o.name}: n={o.n}, l={o.l}, m={o.m}", 210, 80, 11, color="#ECE9FF")
    sx.text(f"ψ at the nucleus: {float(o([[0, 0, 0]])[0]):.3f}", 210, 102, 10, color="#9C9AE8")
    sx.text("a lower level shows the inner lobes", 210, 122, 10, color="#9C9AE8")

# %% huckel
from splinx import chem
from splinx import draw as sx

h = chem.huckel(chem.example("butadiene"))  # its π orbitals, lowest energy first
with sx.doc("chem-orbitals-huckel", 520, 260):
    sx.rect(0, 0, 520, 260, fill="#08072A")
    for k, mo in enumerate(h.mos):
        y = 215 - 55 * k  # lowest energy at the bottom
        mo.surface().draw(150, y - 28, 56, camera=sx.Camera(-90, 60), molecule=False)
        # lint-ok: electron arrows sit on their level line, the standard MO-diagram notation
        sx.line(40, y, 120, y, stroke="#ECE9FF", width=1.5)
        for e in range(mo.occupation):
            sx.text("↑" if e == 0 else "↓", 72 + 14 * e, y + 5, 12, anchor="center", color="#1EAAF3")
        sx.text(f"ψ{k + 1}   E = α {'+' if mo.x >= 0 else '−'} {abs(mo.x):.2f}β", 220, y + 4, 10, color="#ECE9FF")
        sx.text("HOMO" if mo is h.homo else "LUMO" if mo is h.lumo else "", 380, y + 4, 10, color="#9C9AE8")

# %% Huckel
from splinx import chem
from splinx import draw as sx

h = chem.Huckel(chem.example("benzene"))
with sx.doc("chem-orbitals-Huckel", 520, 200):
    sx.rect(0, 0, 520, 200, fill="#08072A")
    h.homo.surface().draw(10, 10, 170, camera=sx.Camera(-60, 55))
    sx.text(f"benzene: {len(h.atoms)} π atoms, {h.electrons} π electrons", 200, 50, 11, color="#ECE9FF")
    sx.text("energies (x in E = α + xβ):", 200, 76, 10, color="#9C9AE8")
    sx.text("  ".join(f"{x:+.0f}" for x in h.energies), 200, 96, 11, color="#ECE9FF", font="JetBrains Mono")
    sx.text("left: the HOMO, one of a degenerate pair", 200, 124, 10, color="#9C9AE8")

# %% MolecularOrbital
from splinx import chem
from splinx import draw as sx

h = chem.huckel(chem.example("butadiene"))
lumo = h.lumo  # a MolecularOrbital: its energy, coefficients on the π atoms, nodes
with sx.doc("chem-orbitals-MolecularOrbital", 460, 210):
    sx.rect(0, 0, 460, 210, fill="#08072A")
    lumo.surface().draw(10, 10, 180, camera=sx.Camera(-90, 60))
    sx.text(f"LUMO: x = {lumo.x:+.3f}, {lumo.nodes} nodes", 210, 50, 11, color="#ECE9FF")
    for k, a in enumerate(lumo.atoms):
        c = lumo.coefficient(int(a))
        y = 80 + 22 * k
        sx.text(f"atom {int(a)}", 210, y + 4, 10, color="#9C9AE8")
        sx.rect(320, y - 6, 80 * abs(c), 12, fill="#1EAAF3" if c > 0 else "#9C9AE8")
        sx.text(f"{c:+.2f}", 410, y + 4, 10, color="#ECE9FF")
