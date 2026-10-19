"""z-order on a dark background: the back card slides out, is raised over the others and slides back on top.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/z_order.py (writes figs/*.mp4).
"""
from splinx import draw as sx

sx.background("#0B1020")
front = lambda: sx.rect(150, 50, 110, 80, radius=8, fill="#E8862A", stroke=None)
middle = lambda: sx.rect(110, 70, 110, 80, radius=8, fill="#B9C3F7", stroke=None)
back = lambda: sx.rect(70, 90, 110, 80, radius=8, fill="#3B5BDB", stroke=None)
sx.add(back, z=1)
sx.add(middle, z=2)
sx.add(front, z=3)
sx.wait(0.6)
sx.play(sx.MoveTo(back, by=(-60, 0)), duration=0.8)
sx.add(back, z=4)
sx.play(sx.MoveTo(back, by=(60, 0)), duration=0.8)
sx.wait(0.6)
sx.play(sx.MoveTo(back, by=(-60, 0)), duration=0.8)
sx.add(back, z=1)
sx.play(sx.MoveTo(back, by=(60, 0)), duration=0.8)
sx.wait(0.3)
sx.Anim("zorder", 330, 210, fps=30).mp4()   # from the app's Script panel: also its timeline
