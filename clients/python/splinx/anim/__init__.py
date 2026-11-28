"""The animation pack, with a timeline of transitions, morphs, a camera, live values and the exports of an animation.

``splinx.anim`` turns drawings into animations. A scene is written as a timeline (``play``, ``wait``, ``add``) of
transitions (fades, writing, growth, moves, highlights), morphs between drawings, camera moves and values that drive
drawings. The finished animation is exported as PDF frames, MP4, GIF, WebP, a web player or the app's timeline; the
other packs supply the drawings it animates.

Everything here is also ``sx.<name>`` (``from splinx import draw as sx``); ``sx.help("anim")`` lists it.
"""
from . import export as _export
from .equations import *  # noqa: F401,F403  (EquationSteps, match_equations)
from .export import *  # noqa: F401,F403  (Anim, MAX_PREVIEW_FRAMES)
from .insets import Inset  # noqa: F401
from .labels import callout, keep_clear, label_plan, plan_labels, LabelPlan  # noqa: F401
from .motion import check_motion  # noqa: F401
from .morphs import *  # noqa: F401,F403
from .profiler import *  # noqa: F401,F403  (profile, Profile)
from .timeline import *  # noqa: F401,F403
from .updaters import *  # noqa: F401,F403

# Earlier versions had all of this pack's export code in the module splinx.anim: its private helpers stay here.
globals().update({k: v for k, v in vars(_export).items() if k.startswith("_") and not k.startswith("__")})
