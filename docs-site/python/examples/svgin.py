# Examples for splinx.svgin. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% svg
from splinx import draw as sx

with open("badge.svg", "w") as f:
    f.write('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">'
            '<circle cx="50" cy="50" r="45" fill="#3B5BDB"/>'
            '<path d="M30 52 L45 67 L72 36" fill="none" stroke="#FFFFFF" stroke-width="8"/>'
            '<rect x="5" y="5" width="90" height="90" rx="12" fill="none" stroke="#16143C" stroke-width="3" opacity="0.4"/>'
            '</svg>')
badge = sx.svg("badge.svg", 20, 20, w=100)         # a drawing function, 100 pt wide
with sx.doc("svgin-svg", 320, 140):
    badge()
    sx.svg("badge.svg", 150, 45, h=50)()           # the same file, 50 pt tall
    sx.svg("badge.svg", 225, 60, w=30)()
