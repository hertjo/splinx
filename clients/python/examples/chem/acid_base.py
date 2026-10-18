"""Acid–base: hydroxide takes acetic acid's proton. One curly arrow from hydroxide's lone pair to the proton, one
from the O–H bond onto oxygen; then acetate and water form.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/acid_base.py (writes
figs/*.mp4).
"""
from splinx import chem
from splinx import draw as sx

ab = chem.textbook("acid-base").place(20, 50, 560, ink="#ECE9FF")

sx.background("#08072A")
ab.play(arrows=0.8, hold=1.2, react=4.5, end=1.0)      # about eight seconds
sx.Anim("acid_base", 600, 240, fps=30).mp4()            # from the app's Script panel: also its timeline
