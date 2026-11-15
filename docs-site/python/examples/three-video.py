# Examples for splinx.three.video. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% render_video
from splinx import draw as sx
from splinx.three import render_video


def frame(t):                                            # the scene at time t (0 … 1)
    box = sx.extrude(sx.rect(60, 50, 80, 80, fill="#3B5BDB", stroke=None), depth=80, material="plastic")
    sx.solids(box, turn=(-20 - 30 * t, 30 + 90 * t, 0), render="raytraced", samples=8)


render_video(frame, 200, 180, seconds=1.0, fps=8, scale=2, name="render-video", loop=False)

# %% turntable
from splinx import draw as sx
from splinx.three import turntable


# a vase cut open (so the turn shows), spun `angle` degrees about its vertical axis
def build(angle):
    vase = sx.revolve([(0, 0), (30, 0), (38, 30), (22, 75), (30, 100), (0, 100)], angle=270, x=70, y=40, fill="#E8862A",
                      material="plastic", segments=48)
    sx.solids(vase, turn=(-15, 0, 0), spin=angle, render="raytraced", samples=8)


turntable(build, 200, 180, seconds=1.5, fps=8, scale=2)
