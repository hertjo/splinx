import os

import numpy as np

from splinx import draw as sx
from splinx.anim import space

# A bookmark skinned to four bones and a drop of water with two shape keys (bookmark.glb, made in Blender beside the
# still life) imported into the still life's scene: the ribbon swings over the edge of the top book and the drop
# squashes and stretches, each bent from its keyed joint matrices and shape-key weights on every frame (4 s).

def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

with sx.doc("3d-import-blender-bend", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb", animation=False)
    # the same scale and origin, so the bookmark lands on the book it was modelled on
    extra = sx.import_scene("bookmark.glb", into=room, scale=room.scale, at=room.origin)
    print([m.name for m in extra.members], f"{extra.animation['duration']:.2f} s,", extra.animation["keys"], "keys")
    space.frame([room.member("Book Notes Binding"), extra.member("Bookmark"), extra.member("Drop")], margin=0.06)
    s = sx.session()
    s.ex("anim.settings", duration=4, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-bend.mp4"), scale=2)
