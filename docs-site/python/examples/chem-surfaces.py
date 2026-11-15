# Examples for splinx.chem.surfaces. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% surface
from splinx import chem
from splinx import draw as sx

m = chem.example("benzene")
kinds = [("vdw", "van der Waals"), ("sas", "solvent accessible"), ("density", "density 0.002 e/bohr³")]
with sx.doc("chem-surfaces-surface", 540, 200):
    sx.rect(0, 0, 540, 200, fill="#08072A")
    for i, (kind, label) in enumerate(kinds):
        s = chem.surface(m, kind, resolution=0.35)
        s.draw(10 + 177 * i, 5, 165, camera=sx.Camera(-60, 40), extent=5.5)
        sx.text(label, 92 + 177 * i, 186, 9.5, anchor="center", color="#ECE9FF")

# %% Surface
from splinx import chem
from splinx import draw as sx

s = chem.surface(chem.example("caffeine"), "vdw", resolution=0.35)  # a Surface: closed meshes and their molecule
with sx.doc("chem-surfaces-Surface", 420, 200):
    sx.rect(0, 0, 420, 200, fill="#08072A")
    s.draw(10, 10, 180, camera=sx.Camera(-60, 50), colors="#9A93F5", alpha=0.3)
    sx.text(f"kind: {s.kind}", 210, 70, 11, color="#ECE9FF")
    sx.text(f"parts: {len(s.parts)}", 210, 92, 11, color="#ECE9FF")
    sx.text(f"area: {s.area():.0f} Å²", 210, 114, 11, color="#ECE9FF")
    sx.text(f"volume: {s.volume():.0f} Å³", 210, 136, 11, color="#ECE9FF")

# %% density
import numpy as np

from splinx import chem
from splinx import draw as sx

m = chem.example("water")
g = chem.density(m, spacing=0.1, pad=2.5)  # a Grid of the promolecular density (e/bohr³), in Å
# sample it (g(P) interpolates) on the plane of the three atoms, on a log scale, as an image
O, H1, H2 = m.coords
e1 = (H1 + H2) / 2 - O
e1 /= np.linalg.norm(e1)
e2 = (H1 - H2) - ((H1 - H2) @ e1) * e1
e2 /= np.linalg.norm(e2)
s = np.linspace(-2.2, 2.2, 160)
A, B = np.meshgrid(s, s[::-1])
P = O + 0.3 * e1 + A.reshape(-1, 1) * e2 + B.reshape(-1, 1) * e1
rho = np.log10(np.clip(g(P).reshape(A.shape), 1e-3, 1.0))  # clipped: the shape, not the nucleus spike
t = (rho - rho.min()) / (rho.max() - rho.min())
dark, light = np.array([8, 7, 42]), np.array([236, 233, 255])
img = np.ascontiguousarray((dark + t[..., None] * (light - dark)).astype(np.uint8))
with sx.doc("chem-surfaces-density", 480, 260):
    sx.image(img, 10, 10, 240, 240, smooth=True)
    sx.text("promolecular density of water", 270, 100, 11, color="#16143C")
    sx.text("in the plane of its three atoms", 270, 120, 9.5, color="#6C6A8E")
    sx.text(f"log₁₀ ρ from {rho.min():.1f} to {rho.max():.1f} e/bohr³", 270, 140, 9.5, color="#6C6A8E")

# %% cube
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

# a Gaussian .cube file (here hydrogen's 2p_z from the source tree's test data) → a Volume
v = chem.cube(str(Path(splinx.__file__).parents[1] / "tests" / "data" / "h-2pz.cube"))
with sx.doc("chem-surfaces-cube", 420, 200):
    sx.rect(0, 0, 420, 200, fill="#08072A")
    v.isosurface(0.02).draw(10, 10, 180, camera=sx.Camera(-60, 15))
    sx.text("h-2pz.cube", 210, 70, 12, color="#ECE9FF")
    sx.text(f"grid {'×'.join(map(str, v.grid.shape))}", 210, 94, 10, color="#9C9AE8")
    sx.text("isosurface at ±0.02: two lobes", 210, 114, 10, color="#9C9AE8")

# %% Volume
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.three.iso import Grid

# a Volume is a field on a grid with its molecule: here a made-up field, two Gaussians of opposite sign
m = chem.Molecule(["H", "H"], np.array([[-0.37, 0, 0], [0.37, 0, 0]]))
g = Grid.of(lambda X, Y, Z: np.exp(-((X - 1) ** 2 + Y ** 2 + Z ** 2)) - np.exp(-((X + 1) ** 2 + Y ** 2 + Z ** 2)),
            (-4, -3, -3), (4, 3, 3), spacing=0.15)
v = chem.Volume(g, m)
level = v.enclosing(0.8)  # the level whose isosurface holds 80 % of the field squared
with sx.doc("chem-surfaces-Volume", 420, 200):
    sx.rect(0, 0, 420, 200, fill="#08072A")
    v.isosurface(level).draw(10, 10, 180, camera=sx.Camera(-70, 25))
    sx.text("Volume(grid, molecule)", 210, 80, 11, color="#ECE9FF", font="JetBrains Mono")
    sx.text(f"level enclosing 80 %: {level:.3f}", 210, 104, 10, color="#9C9AE8")

# %% write_cube
from splinx import chem
from splinx import draw as sx

m = chem.example("water")
path = chem.write_cube("water-density.cube", chem.density(m, spacing=0.25), m, comment="promolecular density")
v = chem.cube(path)  # read back: the same grid and molecule
with sx.doc("chem-surfaces-write_cube", 420, 200):
    sx.rect(0, 0, 420, 200, fill="#08072A")
    v.isosurface(0.05).draw(10, 10, 180, camera=sx.Camera(-70, 25), colors="#9A93F5")
    sx.text(f"wrote {path}", 210, 80, 10, color="#ECE9FF", font="JetBrains Mono")
    sx.text(f"read back: {len(v.molecule)} atoms, grid {'×'.join(map(str, v.grid.shape))}", 210, 102, 10,
            color="#9C9AE8")
    sx.text("isosurface at 0.05 e/bohr³", 210, 122, 10, color="#9C9AE8")
