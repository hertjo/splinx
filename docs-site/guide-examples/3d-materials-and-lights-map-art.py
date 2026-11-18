import numpy as np
from splinx import draw as sx

# a label printed round a revolved bottle, through the solid's UV layout
bottle = [(0, 0), (12, 0), (12, 34), (40, 64), (40, 176), (0, 176)]
label = [([(-46, -22), (46, -22), (46, 22), (-46, 22)], "#FFF6E5"),
         ([(-40, -3), (40, -3), (40, 3), (-40, 3)], "#E8862A")]

with sx.doc("3d-materials-and-lights-map-art", 420, 220):
    # the side's centre is the bottle's left edge as drawn: a quarter turn on (r pi / 2) brings the label to the front
    sx.revolve(bottle, x=90, y=20, fill="#2E6B4F", turn=(-12, 0, 0),
               maps=[sx.decal(label, island="sides", x=40 * np.pi / 2, y=36)])
    # the checker shows the UV layout itself: even squares mean an even unwrap
    sx.revolve(bottle, x=290, y=20, fill="#C9CCDA", turn=(-12, 0, 0), maps=[sx.checker(10)])
