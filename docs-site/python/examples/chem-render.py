# Examples for splinx.chem.render. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% draw
from splinx import chem
from splinx import draw as sx

m = chem.example("caffeine")
styles = ["ball-and-stick", "sticks", "spacefill", "wireframe", "skeletal"]
with sx.doc("chem-render-draw", 660, 160):
    for i, style in enumerate(styles):
        chem.draw(m, 10 + 130 * i, 10, 120, style=style, camera=sx.Camera(-60, 55),
                  highlight=m.select("N") if i == 0 else None)
        sx.text(style, 70 + 130 * i, 150, 9.5, anchor="center", color="#16143C")
