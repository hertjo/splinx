# Examples for splinx.anim.updaters. Each cell starts with "# %% <name>" and runs on its own; the video it writes is
# shown.

# %% updated
import numpy as np
from splinx import draw as sx

# a damped pendulum, (angle, angular speed), stepped every 2 ms from the start of the timeline
swing = sx.updated((1.1, 0.0), lambda s, dt: s + dt * np.array([s[1], -9.0 * np.sin(s[0]) - 0.3 * s[1]]), dt=0.002)


def pendulum():
    a = swing()[0]
    x, y = 150 + 100 * np.sin(a), 20 + 100 * np.cos(a)
    sx.line(150, 20, x, y, stroke="#16143C", width=1.5)
    sx.circle(x, y, 10, fill="#3B5BDB", stroke=None)


sx.add(pendulum)
sx.wait(3.0)
sx.Anim("updated", 300, 160, fps=12).mp4()

# %% Updated
import numpy as np
from splinx import draw as sx

target = sx.Value((60.0, 80.0))


def follow(s, dt):                                          # a follower easing towards the target
    return s + (np.asarray(target(), float) - s) * min(1.0, 5 * dt)


chaser = sx.Updated((60.0, 80.0), follow, dt=0.01)
sx.add(lambda: sx.circle(*target(), 6, fill="#E8862A", stroke=None))
sx.add(lambda: sx.circle(*chaser(), 12, fill=None, stroke="#3B5BDB", width=2))
sx.play(target.to((240, 50)), duration=0.8)
sx.play(target.to((200, 130)), duration=0.8)
sx.wait(1.0)
print("state at 1 s:", chaser.at(1.0))
sx.Anim("updated-class", 300, 160, fps=12).mp4()

# %% now
import numpy as np
from splinx import draw as sx

xs = np.linspace(30, 270, 160)


def wave():
    t = sx.now()                                            # seconds into the timeline of this frame
    sx.poly(np.c_[xs, 80 + 30 * np.sin(xs / 20 - 4 * t) * np.exp(-((xs - 150) / 90) ** 2)], stroke="#3B5BDB",
            width=2)
    sx.text(f"t = {t:.2f} s", 150, 150, 11, "#6C6A8E", anchor="center")


sx.add(wave)
sx.wait(2.5)
sx.Anim("now", 300, 160, fps=12).mp4()

# %% always_redraw
import numpy as np
from splinx import draw as sx

a = sx.Value(0.0)


def tangent():                                              # reads a() each frame, so it follows
    x = a()
    px, py = 150 + 90 * np.cos(x), 80 + 60 * np.sin(x)
    dx, dy = -90 * np.sin(x), 60 * np.cos(x)
    n = np.hypot(dx, dy)
    sx.line(px - 50 * dx / n, py - 50 * dy / n, px + 50 * dx / n, py + 50 * dy / n, stroke="#E8862A", width=1.5)
    sx.circle(px, py, 4, fill="#E8862A", stroke=None)


th = np.linspace(0, 2 * np.pi, 120)
sx.add(lambda: sx.poly(np.c_[150 + 90 * np.cos(th), 80 + 60 * np.sin(th)], closed=True, stroke="#3B5BDB", width=1.5))
sx.add(sx.always_redraw(tangent))
sx.play(a.to(2 * np.pi), duration=2.8, ease="linear")
sx.Anim("always-redraw", 300, 160, fps=12).mp4()
