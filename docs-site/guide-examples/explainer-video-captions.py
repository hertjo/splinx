import numpy as np
from splinx import draw as sx

x = np.linspace(40, 360, 200)
axis = lambda: sx.line(40, 140, 360, 140, stroke="#C9CCDA", width=1.5)
bell = lambda: sx.poly(np.c_[x, 140 - 100 * np.exp(-((x - 200) / 50) ** 2)], stroke="#3B5BDB", width=2.5)
mean = lambda: sx.line(200, 40, 200, 140, stroke="#E8862A", width=2, dash=[4, 3])

sx.add(axis)
with sx.voiceover(text="The normal distribution has the shape of a bell."):
    sx.play(sx.Create(bell), duration=1.5)
with sx.voiceover(text="It's symmetric about its mean."):
    sx.play(sx.Create(mean), duration=0.8)
sx.wait(0.4)

anim = sx.Anim("explainer-video-captions", 400, 225, fps=24,
               captions={"size": 13, "plate": "#16143C"})   # the spoken words, burnt in at the bottom
print(open(anim.srt()).read())                             # and as a SubRip file for players
anim.mp4()                                                 # the MP4 also carries them as a subtitle track
