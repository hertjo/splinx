from splinx import draw as sx

times = [0.0, 0.3, 0.6, 2.0]

with sx.doc("3d-materials-and-lights-simulation", 600, 150):
    for k, t in enumerate(times):
        x = 20 + 145 * k
        # a cube of water melting into a box 120 pt wide; the water stays inside the box's outline
        box = [(x, 10), (x + 120, 10), (x + 120, 120), (x, 120)]
        sx.extrude(sx.rect(x + 35, 15, 50, 50, fill="#4DABF7", stroke=None), depth=50, melt=True, time=t,
                   box=box, turn=(0, 0, 0), lights="studio")
        sx.polyline(box[1:] + box[:1], stroke="#868E96", width=1.5, fill=None)
        sx.text(f"t = {t:g} s", x + 60, 142, 12, "#16143C", anchor="center")
