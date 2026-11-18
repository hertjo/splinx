import numpy as np
from splinx import draw as sx

# feComposite's operators on the same two discs, computed by the app's filter interpreter: A (`in`) is the object, a
# blue disc; B (`in2`) is A moved right and recoloured orange inside the filter. Each panel runs
# offset, colour matrix, composite with one operator; arithmetic uses k2 = k3 = 0.7.
INK, DIM, CHECK = "#16143C", "#6B6F86", "#EEF0F6"
B = ('<feOffset dx="22" dy="0"/><feColorMatrix type="matrix" values="0 0 0 0 0.91  0 0 0 0 0.35  0 0 0 0 0.05  0 0 0 1 0" result="B"/>')
OPS = [
    ("over", 'operator="over"', r"$A + (1 - \alpha_A)\,B$"),
    ("in", 'operator="in"', r"$A\,\alpha_B$"),
    ("out", 'operator="out"', r"$A\,(1 - \alpha_B)$"),
    ("atop", 'operator="atop"', r"$A\,\alpha_B + (1 - \alpha_A)\,B$"),
    ("xor", 'operator="xor"', r"$A(1 - \alpha_B) + (1 - \alpha_A)B$"),
    ("arithmetic", 'operator="arithmetic" k2="0.7" k3="0.7"', r"$k_2 A + k_3 B$"),
]
P, GAP, TOP = 122, 20, 40

W = 6 * P + 5 * GAP + 40
with sx.doc("bg-svgfilter-composite", W, 222):
    for k, (name, op, maths) in enumerate(OPS):
        x0 = 20 + k * (P + GAP)
        cells, c = 10, P / 10
        sx.rect(x0, TOP, P, P, fill="#FFFFFF", stroke=None)
        for i in range(cells):
            for j in range(cells):
                if (i + j) % 2 == 0:
                    sx.rect(x0 + i * c, TOP + j * c, c, c, fill=CHECK, stroke=None)
        sx.rect(x0, TOP, P, P, fill=None, stroke="#C9CCDA", width=0.7)
        xml = (f'<filter id="{name}" x="-10%" y="-10%" width="180%" height="120%" color-interpolation-filters="sRGB">'
               f'{B}<feComposite in="SourceGraphic" in2="B" {op}/></filter>')
        sx.circle(x0 + P / 2 - 11, TOP + P / 2, 30, fill="#3B5BDB", stroke=None, effects=[sx.svg_filter(name, xml=xml)])
        sx.text(name, x0 + P / 2, TOP - 13, 12.5, INK, anchor="center")
        sx.tex(maths, x0 + P / 2, TOP + P + 28, 12.5, INK, anchor="center")
