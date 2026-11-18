import base64

from splinx import draw as sx

VALUES = {"Mon": 12, "Tue": 18, "Wed": 9, "Thu": 22, "Fri": 15}

with sx.doc("files-and-export-svg-interactivity", 360, 200):
    s = sx.session()
    sx.svg_scripts("bars.js")                                   # defines show(name, value) for the page
    for k, (day, v) in enumerate(VALUES.items()):
        x, h = 40 + 60 * k, 6 * v
        bar = sx.rect(x, 170 - h, 40, h, fill="#3B5BDB", stroke=None)
        # a tooltip, and a handler the page's script answers
        sx.interactive(bar, title=f"{day}: {v} samples", onclick=f"show('{day}', {v})",
                       onmouseover="evt.target.style.opacity = 0.7", onmouseout="evt.target.style.opacity = 1")
        sx.text(day, x + 20, 186, 10, "#16143C", anchor="center")
    svg = base64.b64decode(s.ex("document.export", format="svg")["dataBase64"]).decode()
    # the first bar as the SVG writes it
    start = svg.index("<g onclick")
    print(svg[start:svg.index("</g>", start) + 4])
