# Examples for splinx.headless. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% run_script
import os
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.headless import run_script

with open("orbit.py", "w") as f:              # a small animation script
    f.write('''from splinx import draw as sx
ball = lambda: sx.circle(40, 60, 14, fill="#3B5BDB", stroke=None)
sx.add(lambda: sx.rect(0, 0, 240, 120, fill="#F5F5FA", stroke=None))
sx.play(sx.MoveTo(ball, (200, 60)), duration=1)
sx.Anim("orbit", 240, 120, fps=30).mp4()
''')
done = run_script("orbit.py", {"format": "stills", "frames": "1,15,30", "sheet": os.path.abspath("orbit-sheet.png")})
im = np.asarray(Image.open(done["sheet"]).convert("RGB"))
with sx.doc("headless-run-script", 420, 420 * im.shape[0] / im.shape[1] + 24):
    sx.image(im, 0, 0, 420, 420 * im.shape[0] / im.shape[1], smooth=True)
    sx.text(f"frames {done['frames']} of {done['of']}, rendered without the app", 210, 420 * im.shape[0] / im.shape[1] + 16,
            9, anchor="center", color="#6C6A8E")

# %% main
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.headless import main

with open("grow.py", "w") as f:
    f.write('''from splinx import draw as sx
bar = lambda: sx.rect(20, 40, 200, 40, radius=8, fill="#E8862A", stroke=None)
sx.play(sx.Grow(bar, about="left"), duration=1)
sx.Anim("grow", 240, 120, fps=30).mp4()
''')
main(["render", "grow.py", "--frames", "1,10,20,30", "--sheet", "grow-sheet.png", "--cols", "4"])   # python -m splinx render …
im = np.asarray(Image.open("grow-sheet.png").convert("RGB"))
with sx.doc("headless-main", 640, 640 * im.shape[0] / im.shape[1]):
    sx.image(im, 0, 0, 640, 640 * im.shape[0] / im.shape[1], smooth=True)
