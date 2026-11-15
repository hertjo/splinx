# Examples for splinx.chem.flat. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Flat
from splinx import chem
from splinx import draw as sx
from splinx.chem.flat import Flat, paint

# one molecule's flat drawing in bond lengths; .state places it on the page, paint draws it
F = Flat(chem.example("caffeine"))
with sx.doc("chem-flat-Flat", 460, 220):
    paint(F.state(110, 110, 34))                       # bond length 34 pt, origin at (110, 110)
    paint(F.state(320, 110, 22, ink="#6B67EE", color=False))
    x0, y0, x1, y1 = F.box()
    sx.text(f"{F.n} atoms, {int((~F.hidden).sum())} shown, box {x1 - x0:.1f} × {y1 - y0:.1f} bond lengths", 230,
            205, 9.5, anchor="center", color="#6C6A8E")

# %% State
from splinx import chem
from splinx import draw as sx
from splinx.chem.flat import Flat, State, paint

# two molecules' states merged into one, then drawn half faded: what a reaction frame is made of
a = Flat(chem.example("acetic acid")).state(90, 100, 30, lone_pairs=True)
b = Flat(chem.example("ethanol")).state(300, 100, 30, lone_pairs=True)
S = State.merge([a, b])
S.alpha[len(a.a):] *= 0.3  # the second molecule's bonds faint
with sx.doc("chem-flat-State", 420, 190):
    paint(S)
    sx.text(f"merged: {len(S.P)} atoms, {len(S.a)} bonds", 210, 175, 9.5, anchor="center", color="#6C6A8E")

# %% paint
from splinx import chem
from splinx import draw as sx
from splinx.chem.flat import Flat, paint

F = Flat(chem.example("acetate"))
with sx.doc("chem-flat-paint", 460, 150):
    for k, op in enumerate([1.0, 0.6, 0.25]):  # the same drawing at three opacities
        paint(F.state(80 + 150 * k, 75, 30, lone_pairs=True), opacity=op)
        sx.text(f"opacity {op:g}", 80 + 150 * k, 140, 9.5, anchor="center", color="#6C6A8E")

# %% sizes
from splinx import draw as sx
from splinx.chem.flat import sizes

Bs = [12, 24, 40, 60]
with sx.doc("chem-flat-sizes", 460, 150):
    for k, B in enumerate(Bs):  # line width, letter size and double-bond spacing grow with the bond length
        z = sizes(B)
        x, y = 30 + 110 * k, 70
        sx.line(x, y, x + B, y, stroke="#16143C", width=z["w0"])
        sx.line(x + 0.1 * B, y - z["sp"], x + 0.9 * B, y - z["sp"], stroke="#16143C", width=z["w0"])
        sx.text("O", x + B + 0.45 * z["lt"], y + 0.35 * z["lt"], z["lt"], anchor="center", color="#6B67EE")
        sx.text(f"B = {B} pt", x + 30, 112, 9, anchor="center", color="#16143C")
        sx.text(f"w {z['w0']:.1f}  letter {z['lt']:.0f}  gap {z['sp']:.1f}", x + 30, 128, 8, anchor="center",
                color="#6C6A8E")

# %% bond_lines
from splinx import chem
from splinx import draw as sx
from splinx.chem.flat import Flat, bond_lines, paint

F = Flat(chem.example("benzene"))
S = F.state(110, 100, 40)
with sx.doc("chem-flat-bond_lines", 440, 200):
    paint(S)
    for k in range(len(F.bonds)):
        lines = bond_lines(F, S.P, k)  # [(offset × spacing, shortened), …]
        if len(lines) > 1:
            i, j = F.bonds[k]
            x, y = (S.P[i] + S.P[j]) / 2
            sx.circle(x, y, 3, fill="#1EAAF3")
    sx.text("double bonds (dots): the second line", 220, 90, 10, color="#16143C")
    sx.text("sits inside the ring and is shortened", 220, 108, 10, color="#16143C")

# %% text
from splinx import draw as sx
from splinx.chem.flat import text

with sx.doc("chem-flat-text", 420, 90):
    for k, a in enumerate([1.0, 0.6, 0.3, 0.1]):  # a label at an opacity, as reaction frames fade letters
        text(r"\textsf{NH}$_2$", 60 + 100 * k, 40, 22, "#6B67EE", alpha=a)
        sx.text(f"alpha {a:g}", 60 + 100 * k, 78, 9, anchor="center", color="#6C6A8E")

# %% trim
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.chem.flat import Flat, paint, trim

S = Flat(chem.example("acetic acid")).state(120, 90, 50)
o = next(i for i, e in enumerate(S.el) if e == "O" and S.nh[i] == 0)  # the carbonyl oxygen
with sx.doc("chem-flat-trim", 420, 180):
    paint(S)
    for ang in np.radians(np.arange(0, 360, 30)):  # how far a line leaving O stops short of its letter
        u = np.array([np.cos(ang), np.sin(ang)])
        r = trim(S, o, u)
        x, y = S.P[o] + r * u
        sx.circle(x, y, 1.6, fill="#1EAAF3")
    sx.text("dots: trim(S, O, u) along 12 directions", 230, 90, 9.5, color="#1EAAF3")

# %% segment
from splinx import chem
from splinx import draw as sx
from splinx.chem.flat import Flat, paint, segment

S = Flat(chem.example("acetic acid")).state(130, 100, 50)
with sx.doc("chem-flat-segment", 440, 190):
    paint(S, opacity=0.35)
    for q in range(len(S.a)):  # each drawn bond's ends on the page, stopped short of letters
        if S.alpha[q] == 0:
            continue
        A, B, u, n, L, ti, tj = segment(S, q)
        sx.line(*A, *B, stroke="#1EAAF3", width=1.2)
        for p in (A, B):
            sx.circle(*p, 2.2, fill="#1EAAF3")
    sx.text("blue: segment(S, q) for every bond", 260, 95, 9.5, color="#1EAAF3")

# %% charge_place
from splinx import chem
from splinx import draw as sx
from splinx.chem.flat import Flat, charge_place, paint

S = Flat(chem.example("acetate")).state(130, 100, 50, lone_pairs=True)
with sx.doc("chem-flat-charge_place", 440, 190):
    paint(S)
    for i in range(len(S.P)):
        if S.chg[i]:
            x, y, anchor, size, col = charge_place(S, i)  # where the charge is written
            sx.circle(x + 0.3 * size, y, 0.6 * size, stroke="#1EAAF3", width=1.2)
    sx.text("circled: the place charge_place gives", 260, 95, 9.5, color="#1EAAF3")

# %% pair_distance
import numpy as np

from splinx import draw as sx
from splinx.chem.flat import pair_distance

lt = 30  # the letter size (pt)
with sx.doc("chem-flat-pair_distance", 380, 170):
    sx.text(r"O", 90, 95, lt, anchor="center", color="#6B67EE")
    for ang in np.radians(np.arange(0, 360, 20)):  # lone pairs sit a little further out at the letter's sides
        d = pair_distance(lt, ang)
        sx.circle(90 + d * np.cos(ang), 85 - d * np.sin(ang), 2, fill="#1EAAF3")
    sx.text("pair_distance(30, angle)", 190, 80, 10, color="#16143C")
    sx.text(f"{pair_distance(lt, 0):.1f} pt at the sides, {pair_distance(lt, np.pi / 2):.1f} pt above", 190, 98, 9.5,
            color="#6C6A8E")
