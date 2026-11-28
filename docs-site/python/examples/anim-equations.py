# Examples for splinx.anim.equations. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% EquationSteps
from splinx import draw as sx

D = sx.EquationSteps([r"2x + 3 = 7", r"2x = 7 - 3", r"2x = 4", r"x = 2"], 150, 44, 22)
sx.background("#FFFFFF")
D.play(duration=1.1, wait=0.4)        # line under line, lined up on =; the 3 crosses with its sign turning
sx.Anim("equationsteps", 300, 230, fps=12).mp4()

# %% match_equations  [no picture]
from splinx import draw as sx

r = sx.match_equations("2x + 3 = 7", "2x = 7 - 3")
for p in r["pairs"]:
    print(p["aText"], "->", p["bText"], p["motion"], p["reason"], "transposed" if p["transposed"] else "")
print("carry", r["carry"], "replace", r["replace"])
