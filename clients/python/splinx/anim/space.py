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

:func:`frame` aims and zooms the scene's camera at some of its members (``targetX/Y/Z``, ``zoom``), keyed at a time,
so a camera moves from one framing to the next. :func:`line` joins points at different heights, members of the scene
or fixed points, with a line that follows the members as they move. The engine commands are ``object.place3d``,
``effect.apply`` of ``threeD.scene``, ``camera.frame`` and ``threeD.addLine``.
"""
from __future__ import annotations

__all__ = ["place", "scene", "frame", "focus", "line", "import_scene"]


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def import_scene(path: str, **opts):
    """A glTF file (Blender's File › Export › glTF 2.0) built as a 3D scene: :func:`splinx.three.gltf.import_scene`.

    Its members are ordinary scene members (``scene.member("Cube")``), so :func:`place`, :func:`frame`,
    :func:`focus` and :func:`line` take them and the scene like any other."""
    from ..three.gltf import import_scene as _import
    return _import(path, **opts)


def place(obj, z: float | None = None, face: bool | None = None) -> dict:
    """Place ``obj`` (an object, id or list) in its 3D scene (``object.place3d``): ``z`` points off the page, and
    ``face=True`` keeps it upright facing the camera at its projected centre (labels). Extruded solids run into
    the page from their front face, so a small positive ``z`` sits just above a block's top and a label beside or
    behind its walls takes a negative ``z`` (down to minus the block's depth). The depth animates as
    the property ``"z"``. Returns ``{placed}``."""
    p = {k: v for k, v in (("z", z), ("face", face)) if v is not None}
    return _session().ex("object.place3d", ids=_ids(obj), **p)


def scene(objs, tilt: float = 55.0, turn: float = 20.0, roll: float = 0.0, perspective: float = 0.0, **params) -> int:
    """Group ``objs`` into a 3D scene (``object.group`` and the 3D Scene effect) with its camera tilted ``tilt``
    degrees back, turned ``turn`` degrees and rolled ``roll`` degrees, and ``perspective`` (0: orthographic);
    further keywords are the effect's parameters (``lights``, ``shadows``…). The scene is a stage: the page is its
    floor, solids stand on it (their front face on top) and the turn orbits the camera round the floor's vertical;
    ``stage=False`` keeps the convention of scenes made before (solids run into the page, the turn spins the
    picture). Returns the group's id; animate the camera as ``effect:threeD.scene:rotateX`` (tilt), ``…:rotateZ``
    (turn) and ``…:rotateY`` (roll)."""
    s = _session()
    s.ex("select.set", ids=_ids(objs))
    g = s.ex("object.group")["id"]
    p = {"rotateX": tilt, "rotateZ": turn, "rotateY": roll, "perspective": perspective, **params}
    s.ex("effect.apply", effect="threeD.scene", ids=[g], params=p)
    s.ex("select.none")
    return g


def frame(obj, t: float | dict | None = None, margin: float | None = None, scene: int | None = None,
          ease: str | None = None) -> dict:
    """Aim and zoom a 3D scene's camera so that ``obj`` (members of the scene, groups of them, or a list) fills the
    artboard the scene stands on, centred, less ``margin`` (a share on each side, 0.08) (``camera.frame``). With
    ``t`` the camera is keyed there (``ease``, smooth; ``t`` may be :func:`splinx.anim.markers.at`, a time tied to a
    spoken word that moves with it): frame several times to move it from one view to the next; without, it is set.
    The scene is the one holding the first object unless ``scene`` is given. The camera's numbers are the effect's
    ``targetX``, ``targetY``, ``targetZ`` (what it looks at and turns about), ``zoom`` (%) and ``viewX``, ``viewY``
    (where the target is shown). Returns ``{scene, target, zoom, view, t}``."""
    p = {k: v for k, v in (("t", t), ("margin", margin), ("scene", scene), ("ease", ease)) if v is not None}
    return _session().ex("camera.frame", ids=_ids(obj), **p)


def focus(obj, aperture: float | None = None, t: float | dict | None = None, scene: int | None = None,
          ease: str | None = None) -> dict:
    """Depth of field on a 3D scene: keep ``obj`` (members of the scene) sharp and blur what lies in front of or
    behind it with distance (``camera.focus``). ``aperture`` (pt) is how far something one scene size off the focus
    spreads (the scene's own, else 20; 0 turns it off). With ``t`` the focus is keyed there: focus on one member,
    then another, to pull focus. Returns ``{scene, focus, aperture, t}``."""
    p = {k: v for k, v in (("aperture", aperture), ("t", t), ("scene", scene), ("ease", ease)) if v is not None}
    return _session().ex("camera.focus", ids=_ids(obj), **p)


def line(points, width: float | None = None, color: str | None = None, dash: list | None = None, scene: int | None = None,
         follow: bool | None = None) -> int:
    """A line in space through ``points`` (``threeD.addLine``): each an ``(x, y, z)`` scene point (x, y on the page,
    z off it, as :func:`place` sets) or a member of a 3D scene (an object or id), the line going through where it is.
    The line joins the scene (the one holding the first member, else ``scene``), is projected through its camera
    point by point and drawn among the members by depth; its stroke (``width`` pt, 1; ``color``; ``dash``) keeps its
    width on the page. A point given as a member follows it as it moves (``follow=False``: stays where it is now).
    Each number of the line is keyable as ``effect:threeD.line:/points/<i>/<0|1|2>``. Returns the line's id::

        for n in neighbours:
            space.line([query, n], width=1.2, color="#3B5BDB")
    """
    pts = []
    for q in points:
        if isinstance(q, (list, tuple)):
            pts.append([float(v) for v in q])
        else:
            pts.append(_ids(q)[0])
    p = {k: v for k, v in (("width", width), ("color", color), ("dash", dash), ("scene", scene), ("follow", follow))
         if v is not None}
    return _session().ex("threeD.addLine", points=pts, **p)["id"]
