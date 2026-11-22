# Examples for splinx.anim.export. Each cell starts with "# %% <name>" and runs on its own; the video it writes is
# shown.

# %% Anim
import numpy as np
from splinx import draw as sx


def scene(t):                                               # an animation is a scene of t in [0, 1] ...
    a = 2 * np.pi * t
    sx.circle(150, 80, 50, fill=None, stroke="#C9CCDA", width=1.5)
    sx.circle(150 + 50 * np.cos(a), 80 + 50 * np.sin(a), 8, fill="#3B5BDB", stroke=None)


anim = sx.Anim("orbit", 300, 160, scene=scene, duration=2.0, fps=12)
print(anim.n_frames(), "frames")
anim.gif(scale=0.5)                                         # ... exported as GIF, WebP, PNG frames, a web player ...
anim.mp4()                                                  # ... or an H.264 MP4 (2x the size in pt)
anim.stills(times=[0, 0.5, 1.0, 1.5])                       # ... and a contact sheet of chosen moments

# %% parse_frames
from splinx.anim.export import parse_frames

print(parse_frames("1,120,240", 240))   # [1, 120, 240]
print(parse_frames("1-240:60", 240))    # every 60th: [1, 61, 121, 181]
print(parse_frames("last", 240))        # [240]

# %% contact_sheet
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim.export import contact_sheet

frames = [Image.new("RGB", (90, 60), c) for c in ("#3B5BDB", "#E8862A", "#2E9E5B", "#8A63D2")]
sheet = contact_sheet(frames, labels=["0 s", "1 s", "2 s", "3 s"], cols=4)   # one Pillow image
im = np.asarray(sheet.convert("RGB"))
with sx.doc("contact-sheet", 400, 400 * im.shape[0] / im.shape[1]):
    sx.image(im, 0, 0, 400, 400 * im.shape[0] / im.shape[1], smooth=True)
