import math

from splinx import draw as sx

# One circle per Liquify tool, each brushed once by the tool over its outline.
TOOLS = ["warp", "twirl", "pucker", "bloat", "scallop", "crystallize", "wrinkle"]

with sx.doc("arranging-transforming-liquify", 560, 150):
    s = sx.session()
    for i, tool in enumerate(TOOLS):
        cx, cy, r = 42 + i * 79, 62, 28
        cid = s.ex("shape.ellipse", x=cx - r, y=cy - r, width=2 * r, height=2 * r,
                   appearance={"fill": "#DDEFFA", "stroke": "#3B5BDB"})["id"]
        if tool == "warp":       # pushed sideways along a short drag across the right edge
            points, size = [[cx + r - 4, cy - 6], [cx + r + 14, cy + 4]], 34
        elif tool in ("twirl", "pucker", "bloat"):   # held still on the right edge
            points, size = [[cx + r - 6, cy]] * 12, 40
        else:                    # dragged once round the outline
            points = [[cx + r * math.cos(a / 8 * math.tau), cy + r * math.sin(a / 8 * math.tau)] for a in range(9)]
            size = 30
        strong = tool in ("warp", "twirl", "pucker", "bloat")
        s.ex("object.liquify", tool=tool, points=points, ids=[cid], width=size, height=size,
             intensity=0.9 if strong else 0.7, detail=1, complexity=2)
        sx.text(tool.capitalize(), cx, 128, 9, "#55536e", anchor="center")
