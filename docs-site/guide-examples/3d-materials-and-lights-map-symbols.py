import numpy as np
from splinx import draw as sx

with sx.doc("3d-materials-and-lights-map-symbols", 520, 240):
    # a mark made a symbol: a disc with a rising arrow
    sx.circle(30, 30, 26, fill="#F2C6A8")
    sx.poly(np.array([[-14, 12], [2, -4], [2, 4], [14, -10], [8, -12], [16, -16], [14, -6], [10, -12], [0, -1],
                      [0, -8], [-16, 8]]) + 30, closed=True, fill="#16143C")
    s = sx.session()
    s.flush()
    s.ex("select.all")
    s.ex("symbol.new", name="Mark")
    s.ex("edit.clear")
    # on the front of a box
    box = sx.extrude(sx.rect(60, 70, 120, 100, fill="#3B5BDB"), depth=70, turn=(-18, 28, 0))
    box.map_art(symbol="Mark", island="front", scale=2.2)
    # wrapped round a can's side
    can = sx.revolve([(0, 0), (52, 0), (52, 150), (0, 150)], x=360, y=40, fill="#E9ECEF", turn=(-16, 0, 0))
    # the side's u runs round from the back: a quarter turn (r pi / 2) on brings the mark to the front
    can.map_art(symbol="Mark", island="sides", scale=2, x=52 * np.pi / 2)
