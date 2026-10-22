"""Pack ``splinx.anim``: animation — the timeline (``play``, ``wait``, ``add``), transitions (fades, writing,
growth, moves, highlights), morphs between drawings, the camera, values that drive drawings, and the exports of an
animation (PDF frames, MP4, GIF, WebP, a web player, the app's timeline).

Everything here is also ``sx.<name>`` (``from splinx import draw as sx``); ``sx.help("anim")`` lists it.
"""
from . import export as _export
from .export import *  # noqa: F401,F403  (Anim, MAX_PREVIEW_FRAMES)
from .insets import Inset  # noqa: F401
from .morphs import *  # noqa: F401,F403
from .profiler import *  # noqa: F401,F403  (profile, Profile)
from .timeline import *  # noqa: F401,F403
from .updaters import *  # noqa: F401,F403

# Earlier versions had all of this pack's export code in the module splinx.anim: its private helpers stay here.
globals().update({k: v for k, v in vars(_export).items() if k.startswith("_") and not k.startswith("__")})
