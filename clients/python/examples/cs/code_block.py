"""A code block typed character by character, then its result drawn beside it.

Run from the app's Script panel to watch it on the timeline, or: python examples/cs/code_block.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

SRC = '''import numpy as np
from splinx import draw as sx


def spiral(turns=3):
    t = np.linspace(0, 2 * np.pi * turns, 400)
    r = 4 + 9 * t  # grows as it turns
    return np.c_[300 + r * np.cos(t), 105 + r * np.sin(t)]


sx.poly(spiral(), stroke="#0500B5", width=1.6)
'''
block = lambda: sx.code(SRC, 12, 18, 7.2)
t = np.linspace(0, 2 * np.pi * 3, 400)
r = 1.4 + 3.1 * t
P = np.c_[395 + r * np.cos(t), 105 + r * np.sin(t)]
curve = lambda: sx.poly(P, stroke="#0500B5", width=1.6)

sx.play(sx.Type(block), duration=4)
sx.play(sx.Create(curve), duration=1.5)
sx.wait(1)
sx.Anim("code", 470, 210, fps=30).mp4()   # from the app's Script panel: also its timeline
