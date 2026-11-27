import os

from splinx import draw as sx
import splinx.math as sm

# The inscribedAngle proof template: a live construction on the right, its statements on the left as one live equation whose
# steps add a line each, every reveal, mark and highlight a key. No narration: the steps follow one another.
W, H = 960, 540
with sx.doc("guide-maths-proof-inscribed-angle", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    r = sm.proof_template("inscribedAngle", x=0, y=0, width=W, height=H)
    s = sx.session()
    s.ex("anim.settings", duration=r["end"] + 2.0, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-proof-inscribed-angle.mp4"), scale=2, audio=False)
