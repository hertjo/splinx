import re
from splinx import chem
from splinx import draw as sx

# caffeine in the four ways a paper shows a molecule, side by side
m = chem.molecule("caffeine")
cam = sx.Camera(-25, 62)                  # tilted towards the viewer: the rings face us, the methyls stand out
panels = [("skeletal", "Skeletal formula", {}),
          ("ball-and-stick", "Ball and stick", {"color": "cpk"}),
          ("sticks", "Sticks, nitrogens marked", {"color": "cpk", "highlight": m.select("N")}),
          ("spacefill", "Space filling", {"color": "cpk"})]
formula = re.sub(r"(\d+)", r"_{\1}", m.formula())          # C8H10N4O2 → C_{8}H_{10}…

with sx.doc("science-figures-chemistry-molecules", 560, 170):
    for k, (style, title, kw) in enumerate(panels):
        x = 10 + 138 * k
        if style == "skeletal":
            chem.draw(m, x + 8, 26, 112, style=style)
        else:
            chem.draw(m, x, 18, 128, style=style, camera=cam, **kw)
        sx.tex(title, x + 64, 162, 7.5, anchor="center")
    sx.tex(rf"$\mathrm{{{formula}}}$", 550, 14, 7.5, color="#868E96", anchor="right")
