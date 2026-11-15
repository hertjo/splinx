# Examples for splinx.anim.insets. Each cell starts with "# %% <name>" and runs on its own; the figure or video it
# writes is shown.

# %% Inset
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 1500)
X, Y = 75 + 55 * np.cos(t) + 3 * np.cos(23 * t), 90 + 55 * np.sin(t) + 3 * np.sin(23 * t)
sx.add(lambda: sx.poly(np.c_[X, Y], stroke="#3B5BDB", width=0.8))
sx.add(lambda: sx.text("fine print", 75, 92, 3, "#E8862A", anchor="center"))
z = sx.inset((115, 70, 140, 95), (175, 30, 115, 115), color="#E8862A", fill="#FFFFFF", shown=False)   # an Inset
sx.play(z.show(), duration=0.8)                             # the window grows out of the region
sx.play(z.move((75, 90)), z.zoom(8), duration=1.4)          # pan to the print and magnify it
sx.wait(0.6)
sx.Anim("inset-class", 300, 170, fps=12).mp4()

# %% clip_polygon
import numpy as np
from splinx import draw as sx
from splinx.anim.insets import clip_polygon

a = np.linspace(0, 2 * np.pi, 11)[:-1]
star = np.c_[100 + np.where(np.arange(10) % 2, 30, 75) * np.cos(a), 90 + np.where(np.arange(10) % 2, 30, 75) * np.sin(a)]
box = (90, 30, 220, 140)
cut = clip_polygon(star, *box)                              # the star cut to the box
with sx.doc("clip-polygon", 260, 180):
    sx.poly(star, closed=True, fill=None, stroke="#C9CCDA", width=1, dash=[3, 2])
    sx.rect(box[0], box[1], box[2] - box[0], box[3] - box[1], fill=None, stroke="#E8862A", width=1)
    sx.poly(cut, closed=True, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
