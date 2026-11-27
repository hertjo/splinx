"""3D scenes imported from glTF files (Blender's File › Export › glTF 2.0) as native, editable 3D scenes.

``import_scene`` reads a ``.glb`` or ``.gltf`` file into a live 3D scene (``threeD.importScene``): one member per mesh,
named as in the file, the file's camera as the stage camera, its lights and its animation as keys. Members stay
ordinary scene members, so labels, 3D lines, equations and cards can be added to the same scene:

    from splinx import draw as sx

    with sx.doc("still-life", 1280, 720):
        room = sx.import_scene("still_life.glb")        # fits 360 pt across; scale= sets pt per metre
        cube = room.member("Cube")                     # by the Blender object's name
        cube.set(material="metal", roughness=20)       # its material, as any 3D solid
        cube.key("turn_z", 2.0, 180)                   # a key on the Timeline
        label = sx.session().ex("text.create", x=480, y=250, text="steel", size=14)["id"]
        room.add(label, z=80, face=True)               # a native label among the imported members
        room.camera_view("Camera.001")                 # another camera from the file
        room.refresh()                                 # read the file again; members keep their ids

``Member.set`` takes the model effect's options (``material``, ``roughness``, ``opacity``, ``emission``, ``turn_x``…,
``scale_x``…, ``detail``); ``Member.key`` keys them or ``x``, ``y`` (page offsets from rest) and ``z`` (depth).
"""
from __future__ import annotations

import os

__all__ = ["import_scene", "ImportedScene", "Member"]


def _session():
    from ..draw import session
    return session()


def _camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(w[:1].upper() + w[1:] for w in rest)


# the model effect's numbers a member's key can name (snake_case or camelCase), besides x, y and z
_EFFECT_KEYS = ("turnX", "turnY", "turnZ", "scaleX", "scaleY", "scaleZ", "shearXY", "shearXZ", "shearYZ", "opacity", "roughness", "emission")
_SCENE_KEYS = ("rotateX", "rotateY", "rotateZ", "targetX", "targetY", "targetZ", "zoom", "eyeDistance", "perspective", "focus", "aperture")


class Member:
    """One imported mesh: an object in the scene with an anchored ``threeD.model`` effect.

    ``id``, ``name`` (the file's), ``source`` (its path of names in the file, unique: a name the file repeats under
    one parent gets `` (2)``), ``triangles``, ``texture``
    (``"image"``: the texture laid on the surface, ``"colors"``: averaged into vertex colours, ``None``)."""

    __slots__ = ("id", "name", "source", "triangles", "texture")

    def __init__(self, r: dict):
        self.id, self.name, self.source = r["id"], r["name"], r.get("source", r["name"])
        self.triangles, self.texture = r.get("triangles", 0), r.get("texture")

    def set(self, **opts) -> "Member":
        """Change the member's model options (``material``, ``roughness``, ``opacity``, ``emission``, ``turn_x``,
        ``scale_y``, ``detail``, ``smooth``…; snake_case or camelCase) as one ``effect.setParams``."""
        s = _session()
        s.flush()
        s.ex("effect.setParams", ids=[self.id], index=0, params={_camel(k): v for k, v in opts.items()})
        return self

    def at(self) -> tuple:
        """Where the member's origin is now, ``(x, y, z)``: x, y on the page (its frame's centre), z its depth: the
        point to pin a label to (:meth:`ImportedScene.add`) or to start a 3D line from."""
        s = _session()
        s.flush()
        n = s.ex("document.node", id=self.id)
        pts = [a["p"] for sp in n["kind"]["path"]["subpaths"] for a in sp["anchors"]]
        xs, ys = [p[0] for p in pts], [p[1] for p in pts]
        return ((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, (n.get("place3d") or {}).get("z", 0.0))

    def key(self, prop: str, t: float, value=None, ease: str | None = None) -> dict:
        """Key ``prop`` at ``t`` seconds: ``"x"``, ``"y"`` (points from rest), ``"z"`` (depth), or a model option
        (``"turn_z"``, ``"scale_x"``, ``"opacity"``…). ``value`` left out: what it has now."""
        from ..anim import keys
        name = _camel(prop)
        if name in _EFFECT_KEYS:
            name = f"effect:threeD.model:{name}"
        elif name not in ("x", "y", "z", "rotation", "scale", "opacity", "fill"):
            raise ValueError(f"{prop!r}: x, y, z or one of {', '.join(_EFFECT_KEYS)}")
        return keys.key(self.id, name, t, value, ease)

    def __repr__(self):
        return f"<Member {self.name!r} #{self.id}>"


class ImportedScene:
    """A glTF file built as a 3D scene: ``id`` (the scene group), ``members`` (in the file's order; :meth:`member`
    finds one by name), ``groups`` (by name), ``camera`` (the
    camera used, with the scene parameters it set), ``cameras``, ``lights``, ``animations``, ``animation`` (what was
    keyed), ``scale`` (pt per metre), ``origin`` (where the file's origin lies on the page), ``warnings``."""

    def __init__(self, result: dict, path: str | None):
        self._load(result)
        self.path = path

    def _load(self, r: dict):
        self.result = r
        self.id = r["scene"]
        self.members = [Member(m) for m in r.get("members", [])]
        self.groups = {g["name"]: g["id"] for g in r.get("groups", [])}
        self.camera = r.get("camera")
        self.cameras = r.get("cameras", [])
        self.lights = r.get("lights", [])
        self.animations = r.get("animations", [])
        self.animation = r.get("animation")
        self.scale, self.origin = r.get("scale"), r.get("origin")
        self.warnings = r.get("warnings", [])

    def member(self, name: str) -> Member:
        """The member named ``name`` (the Blender object's name), or whose path of names in the file is ``name``."""
        for m in self.members:
            if m.name == name:
                return m
        for m in self.members:
            if m.source == name or m.source.endswith("/" + name):
                return m
        raise KeyError(f"no member {name!r} (members: {', '.join(m.name for m in self.members)})")

    def __getitem__(self, name: str) -> Member:
        return self.member(name)

    def __iter__(self):
        return iter(self.members)

    def add(self, *objs, z: float | None = None, face: bool | None = None) -> "ImportedScene":
        """Put native objects (labels, cards, equations, solids) into the scene beside the imported members
        (``layer.move`` inside the scene), at depth ``z`` off the floor; ``face=True`` keeps flat art upright, facing
        the camera (a label pinned to a point)."""
        s = _session()
        s.flush()
        ids = [o.id if hasattr(o, "id") else int(o) for o in objs]
        s.ex("layer.move", ids=ids, target=self.id, place="inside")
        if z is not None or face is not None:
            p = {k: v for k, v in (("z", z), ("face", face)) if v is not None}
            s.ex("object.place3d", ids=ids, **p)
        return self

    def set(self, **opts) -> "ImportedScene":
        """Change the scene's options (camera ``rotate_x``…, ``target_x``…, ``zoom``, ``perspective``,
        ``eye_distance``, lights, ``render="raytraced"``…) as one ``effect.setParams``."""
        s = _session()
        s.flush()
        s.ex("effect.setParams", ids=[self.id], index=0, params={_camel(k): v for k, v in opts.items()})
        return self

    def key(self, prop: str, t: float, value=None, ease: str | None = None) -> dict:
        """Key a scene option (the camera: ``"rotate_z"``, ``"target_x"``, ``"zoom"``, ``"eye_distance"``…) at ``t``."""
        from ..anim import keys
        name = _camel(prop)
        if name not in _SCENE_KEYS:
            raise ValueError(f"{prop!r}: one of {', '.join(_SCENE_KEYS)}")
        return keys.key(self.id, f"effect:threeD.scene:{name}", t, value, ease)

    def refresh(self, **opts) -> "ImportedScene":
        """Read the file again into this scene: members keep their ids where the file still has them, ones it no
        longer has go, new ones come; members added in Splinx stay. Options as :func:`import_scene`'s."""
        s = _session()
        s.flush()
        params = {"into": self.id, "refresh": True, **_options(opts)}
        if self.path:
            params["path"] = self.path
        self._load(s.ex("threeD.importScene", **params))
        return self

    def camera_view(self, name: str | int) -> "ImportedScene":
        """See the scene through another of the file's cameras (by name or index): the file is read again for it."""
        return self.refresh(cameras=name, lights=False, animation=False)

    def __repr__(self):
        return f"<ImportedScene #{self.id}: {len(self.members)} members>"


def _options(opts: dict) -> dict:
    out = {}
    for k, v in opts.items():
        if v is None:
            continue
        if k == "at":
            v = [float(v[0]), float(v[1])]
        out[_camel(k)] = v
    return out


def import_scene(path: str, scale: float | None = None, into=None, at=None, faces: int | None = None,
                 detail: int | None = None, cameras=None, lights: bool | None = None, animation=None,
                 textures: str | None = None) -> ImportedScene:
    """Import a glTF 2.0 file (``.glb``, or ``.gltf`` with its buffers and textures beside it) as a live 3D scene.

    ``scale``: points per metre (default: the scene fits 360 pt across). ``into``: an existing scene (its id or an
    ``ImportedScene``) to add the members to. ``at``: where the file's origin lands. ``faces``: most triangles kept
    per member (200,000; larger meshes are simplified, their texture then averaged into colours). ``detail``:
    triangles drawn as vector faces (8000). ``cameras``: True (the first), False, a camera's name or index.
    ``lights``: the brightest light as the key light. ``animation``: True (every clip together), False, a clip's
    name or index. ``textures``: ``"image"`` (laid on the surface) or ``"colors"``."""
    s = _session()
    s.flush()
    if isinstance(into, ImportedScene):
        into = into.id
    params = _options(dict(scale=scale, into=into, at=at, faces=faces, detail=detail, cameras=cameras, lights=lights,
                           animation=animation, textures=textures))
    params["path"] = os.path.abspath(path)
    return ImportedScene(s.ex("threeD.importScene", **params), params["path"])
