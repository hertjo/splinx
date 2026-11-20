"""Flat objects and labels placed in a 3D scene, under one camera that can move.

A 3D scene is a group with the 3D Scene effect: its solids and its flat art share a camera and a light, and the
scene draws them far to near on every frame. :func:`place` gives a flat member a depth off the page and can make it
face the camera, a label that stays upright and crisp at the point it is pinned to; :func:`scene` groups objects
into a scene with a camera. The camera's turn and tilt are the effect's numbers, so they key and take expressions:

    from splinx import draw as sx
    from splinx.anim import keys, space

    with sx.doc("stage", 300, 220):
        card = sx.rect(100, 80, 100, 60, fill="#3B5BDB")
        label = sx.session().ex("text.create", x=138, y=114, text="card", size=12)["id"]
        space.place(label, z=40, face=True)
        stage = space.scene([card, label], tilt=55, turn=20)
        keys.expression(stage, "effect:threeD.scene:rotateZ", "20 + 20 * t")

The engine commands are ``object.place3d`` and ``effect.apply`` of ``threeD.scene``.
"""
from __future__ import annotations

__all__ = ["place", "scene"]


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def place(obj, z: float | None = None, face: bool | None = None) -> dict:
    """Place ``obj`` (an object, id or list) in its 3D scene (``object.place3d``): ``z`` points off the page, and
    ``face=True`` keeps it upright facing the camera at its projected centre (labels). Extruded solids run into
    the page from their front face, so a small positive ``z`` sits just above a block's top. The depth animates as
    the property ``"z"``. Returns ``{placed}``."""
    p = {k: v for k, v in (("z", z), ("face", face)) if v is not None}
    return _session().ex("object.place3d", ids=_ids(obj), **p)


def scene(objs, tilt: float = 55.0, turn: float = 20.0, roll: float = 0.0, perspective: float = 0.0, **params) -> int:
    """Group ``objs`` into a 3D scene (``object.group`` and the 3D Scene effect) with its camera tilted ``tilt``
    degrees back, turned ``turn`` degrees and rolled ``roll`` degrees, and ``perspective`` (0: orthographic);
    further keywords are the effect's parameters (``lights``, ``shadows``…). Returns the group's id; animate the
    camera as ``effect:threeD.scene:rotateX`` (tilt), ``…:rotateZ`` (turn) and ``…:rotateY`` (roll)."""
    s = _session()
    s.ex("select.set", ids=_ids(objs))
    g = s.ex("object.group")["id"]
    p = {"rotateX": tilt, "rotateZ": turn, "rotateY": roll, "perspective": perspective, **params}
    s.ex("effect.apply", effect="threeD.scene", ids=[g], params=p)
    s.ex("select.none")
    return g
