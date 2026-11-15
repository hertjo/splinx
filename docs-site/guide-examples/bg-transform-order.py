import numpy as np
from splinx import draw as sx

# Order matters: a letter F rotated by 30 degrees then stretched 1.8 times horizontally (left) is a sheared shape;
# stretched first, then rotated (right), it is a stretched F turned as a whole. Both use the same two matrices.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
F = np.array([(0, 0), (34, 0), (34, 10), (10, 10), (10, 22), (28, 22), (28, 32), (10, 32), (10, 56), (0, 56)], float)
F = (F - (17, 28)) * 1.5
t = np.radians(30)
R = np.array([[np.cos(t), np.sin(t)], [-np.sin(t), np.cos(t)]])
S = np.diag([1.8, 1.0])


def draw(Mx, cx, name, formula):
    c = np.array([cx, 100.0])
    sx.poly(F + c, closed=True, fill=None, stroke="#C9CCDA", width=1.0, dash=[3, 2])
    sx.poly(F @ Mx.T + c, closed=True, fill="#EEF1FB", stroke=BLUE, width=1.4)
    sx.dot(c[0], c[1], 2.4, INK)
    sx.text(name, cx, 222, 13, DIM, anchor="center")
    sx.tex(formula, cx, 200, 14, INK, anchor="center")


with sx.doc("bg-transform-order", 640, 234):
    draw(S @ R, 180, "rotate, then stretch", r"$S\,R_{30^\circ}$")
    draw(R @ S, 460, "stretch, then rotate", r"$R_{30^\circ}\,S$")
