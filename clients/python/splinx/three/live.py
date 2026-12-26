"""Live 3D solids made from a script with the app's own 3D effects, editable afterwards in the document.

This module drives the app's 3D effects (Extrude & Bevel, Revolve, Inflate, 3D Model, Scene) from Python. Unlike
:class:`~splinx.three.scene.Scene3D`, which is computed here in Python, these are the document's live solids. Each
stays an ordinary object with a 3D effect on it, so the 3D panel, the UV Map panel and the agent can edit it
afterwards. It renders as shaded vector faces in every export:

    s = sx.extrude(sx.rect(40, 40, 120, 80, fill="#3b5bdb"), depth=40, bevel="round", turn=(-20, 30, 0))
    s.turn(-20, 45, 0)                       # change it later (one effect.setParams)
    sx.revolve([(0, 0), (30, 0), (24, 60), (8, 90), (0, 90)], x=220, y=40, material="glass")
    sx.model("bunny.obj", 300, 40, 200, 200, maps=[sx.checker(12)])   # OBJ/PLY file, bytes, or an sx.Mesh
    sx.solids(a, b, turn=(-15, 25, 0), lights="studio")   # one camera and light for several solids

The look of a solid is its object's fill. Keyword options are the effect's parameters (``sx.help("three")``). Write
them in snake_case (``bevel_width``, ``light_color``) or in the engine's camelCase. ``turn=(x, y, z)`` sets the
rotation in degrees. ``maps=[…]`` lays art on the surface (:func:`checker`, :func:`decal`) through the solid's UV
layout, which ``unwrap=`` chooses.
"""
from __future__ import annotations

import base64
import os
import re

import numpy as np

from ..client import Pending

__all__ = ["Solid", "Detail", "detail", "extrude", "revolve", "inflate", "model", "plane", "solids",
           "union", "subtract", "intersect", "checker", "decal", "obj_text", "expand_wireframes", "material_presets", "splat_scene", "export_3d",
           "MATERIALS", "LIGHTS", "BEVELS", "UNWRAPS", "ISLANDS", "WIRE_EDGES", "WIRE_HIDDEN", "LOOKS"]

MATERIALS = ("plastic", "matte", "metal", "glass", "jelly", "water")
LIGHTS = ("standard", "studio", "soft", "dramatic")
BEVELS = ("none", "classic", "round", "cove", "steps")
UNWRAPS = ("auto", "smart", "box", "spherical", "cylindrical", "planar")
ISLANDS = ("all", "front", "back", "sides", "surface")
WIRE_EDGES = ("all", "outline")
WIRE_HIDDEN = ("show", "hide", "dash")
LOOKS = ("mesh", "shaded", "source")
_SHADOW = ("shadowPosition", "shadowBounds", "lightSoftness")
_WIRE = ("wireEdges", "wireHidden", "wireCrease", "wireColor", "wireWidth")

# The parameters each effect reads (camelCase, as the engine names them), from its catalog entry (effect.list).
_COMMON = ("rotateX", "rotateY", "rotateZ", "spin", "spinAxis", "perspective", "smooth", "material", "opacity", "roughness", "subsurface", "scatterDistance", "emission", "dispersion", "detail", "offsetZ", "pivotX",
           "pivotY", "pivotZ", "pivotSize", "ambient", "lightAngle", "lightHeight", "lights", "lightColor", "shadow",
           "shadowDistance", "shadowDarkness", "lightIntensity", "highlight", "highlightSize", "maps", "unwrap",
           "render", "quality", "samples", "denoise", "caustics", "environment", "aperture", "focus", "blades", "fog") + _SHADOW + _WIRE
_SIM = ("melt", "time", "gravity", "box", "boxZ", "shelfX0", "shelfX1", "shelfY", "floorY", "waterVolume", "mixing",
        "dropHeight", "jiggle")
_PARAMS = {
    "threeD.extrude": _COMMON + _SIM + ("depth", "cap", "bevel", "bevelWidth", "bevelHeight"),
    "threeD.revolve": _COMMON + _SIM + ("angle", "from", "offset", "segments"),
    "threeD.inflate": _COMMON + _SIM + ("depth", "bothSides", "resolution"),
    "threeD.model": _COMMON + ("key", "detail"),
    # a live Gaussian splat scene: turn=(elevation, azimuth) is its orbit (rotateZ has no effect on it)
    "threeD.splats": ("rotateX", "rotateY", "rotateZ", "distance", "target", "fov", "up", "orthographic", "crop", "minOpacity",
                      "dropLargest", "key", "captureView", "captureCrop"),
    "threeD.rotate": _COMMON,
    "threeD.scene": ("rotateX", "rotateY", "rotateZ", "spin", "spinAxis", "perspective", "ambient", "lightAngle", "lightHeight", "lights",
                     "lightColor", "shadow", "shadowDistance", "shadowDarkness", "lightIntensity", "highlight",
                     "highlightSize", "shadows", "render", "quality", "samples", "denoise", "caustics", "environment", "aperture", "focus", "blades", "fog", "pour", "time", "boolean") + _SHADOW + _WIRE,
}
_CHOICES = {"material": MATERIALS, "lights": LIGHTS, "bevel": BEVELS, "unwrap": UNWRAPS, "from": ("left", "right"),
            "render": ("vector", "wireframe", "raytraced"), "quality": ("draft", "good", "best"),
            "shadowPosition": ("behind", "below"), "wireEdges": WIRE_EDGES, "wireHidden": WIRE_HIDDEN,
            "boolean": ("none", "union", "subtract", "intersect")}


def _camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(w[:1].upper() + w[1:] for w in rest)


def _params(effect: str, turn, opts: dict) -> dict:
    """The effect's parameters from keyword options: snake_case names to camelCase, ``turn`` to rotateX/Y/Z, names
    and choices checked here (the engine ignores a key it doesn't know, so a typo would pass silently)."""
    known = _PARAMS[effect]
    out = {}
    if turn is not None:
        rx, ry, rz = (tuple(turn) + (0, 0, 0))[:3]
        out.update(rotateX=float(rx), rotateY=float(ry), rotateZ=float(rz))
    for k, v in opts.items():
        if v is None:
            continue
        key = _camel(k)
        if key not in known:
            near = [n for n in known if n.lower().startswith(key.lower()[:3])]
            hint = f" (did you mean {', '.join(near)}?)" if near else ""
            raise TypeError(f"{effect.split('.')[1]}: no option {k!r}{hint}")
        if key in _CHOICES and v not in _CHOICES[key]:
            raise ValueError(f"{k}={v!r}: one of {', '.join(_CHOICES[key])}")
        if isinstance(v, np.generic):
            v = v.item()
        out[key] = v
    return out


def _session():
    from ..draw import session
    return session()


class Solid:
    """A live 3D solid in the document, that is an object (or a group, for :func:`solids`) with a 3D effect on it.

    ``s.id`` is the object's id, ``s.effect`` the effect's id, ``s.params`` what was set. ``s.set(**opts)`` changes
    any option and ``s.turn(x, y, z)`` the rotation, both as one ``effect.setParams``.
    """

    __slots__ = ("effect", "params", "_applied", "_index")

    def __init__(self, effect: str, params: dict, applied: Pending, index: int | None = None):
        self.effect, self.params, self._applied, self._index = effect, params, applied, index

    @property
    def id(self) -> int | None:
        r = self._applied.result or {}
        ids = r.get("ids") or ([r["id"]] if "id" in r else [])
        return ids[0] if ids else None

    @property
    def index(self) -> int:
        """The effect's place in the object's effect list."""
        if self._index is not None:
            return self._index
        return int((self._applied.result or {}).get("index", 0))

    def set(self, turn=None, **opts) -> "Solid":
        p = _params(self.effect, turn, opts)
        if p:
            self.params.update(p)
            _session().queue("effect.setParams", ids=[self.id], index=self.index, params=p)
        return self

    def preset(self, name: str) -> "Solid":
        """Give it a material preset (:func:`material_presets`): for a scene, every solid in it."""
        _session().queue("threeD.applyMaterial", preset=name, ids=[self.id])
        return self

    def change_kind(self, kind: str, **opts) -> "Solid":
        """Make it a ``"plane"``, ``"extrude"``, ``"revolve"`` or ``"inflate"`` in place (``threeD.setKind``).

        The rotation, lighting, material and render stay; only the old kind's own options (depth, bevel, angle…)
        go. Keyword options are set as well, as in :meth:`set`."""
        kinds = {"plane": "threeD.rotate", "extrude": "threeD.extrude", "revolve": "threeD.revolve", "inflate": "threeD.inflate"}
        if kind not in kinds:
            raise ValueError(f"kind={kind!r}: one of {', '.join(kinds)}")
        p = _params(kinds[kind], None, opts)
        _session().queue("threeD.setKind", kind=kind, params=p, ids=[self.id])
        self.effect, self.params = kinds[kind], {**self.params, **p}
        return self

    def turn(self, x: float, y: float = 0.0, z: float = 0.0) -> "Solid":
        """Turn it to ``x``, ``y``, ``z`` degrees (about its centre, or the scene's)."""
        return self.set(turn=(x, y, z))

    def map_art(self, symbol: str | None = None, art=None, island: str = "front", x: float | None = None,
                y: float | None = None, scale: float | None = None, rotate: float | None = None,
                align: str | None = None, shade: bool | None = None, keep: bool = False) -> Pending:
        """Print a document symbol, or drawn objects, onto the solid's faces through its UV layout (``threeD.mapArt``).

        ``symbol``: a symbol's name (``sx.symbol``…), centred on the faces; or ``art``: drawn objects (handles or
        ids), which land on the front where they were drawn and are removed from the page unless ``keep``.
        ``island``: "front", "back", "sides" (an extrusion's walls, a revolve's side: wrapped round it), "surface"
        or "all"; ``x``, ``y`` move it in the faces' own coordinates, ``scale`` and ``rotate`` (degrees) size and
        turn it. Filled shapes keep their colours and opacity; strokes and images are left out."""
        if island not in ISLANDS:
            raise ValueError(f"island={island!r}: one of {', '.join(ISLANDS)}")
        if (symbol is None) == (art is None):
            raise ValueError("map_art: give a symbol or art, one of the two")
        params = {"ids": [self.id], "island": island, "keep": keep}
        if symbol is not None:
            params["symbol"] = symbol
        else:
            items = art if isinstance(art, (list, tuple)) else [art]
            params["art"] = [it.id if isinstance(it, (Solid, Pending)) else int(it) for it in items]
        for k, v in (("x", x), ("y", y), ("scale", scale), ("rotate", rotate), ("align", align), ("shade", shade)):
            if v is not None:
                params[k] = v
        return _session().queue("threeD.mapArt", **params)

    def follow(self, source, rotation: bool | None = None, lights: bool | None = None, camera: bool | None = None,
               material: bool | None = None) -> "Solid":
        """Take another 3D object's rotation, lights, camera and material, always as they are now (``threeD.link``).

        ``source``: a :class:`Solid` or an object id. A new link follows the rotation, the lights and the camera
        (perspective and depth of field) and leaves the material; set each with True or False. The app keeps the objects
        together, whether the source is changed by a script, by hand on the canvas or by an animation, and an option set
        on this object that it follows is set on the source. A link that would lead back here is refused."""
        p = {"ids": [self.id], "to": source.id if isinstance(source, (Solid, Pending)) else int(source)}
        for k, v in (("rotation", rotation), ("lights", lights), ("camera", camera), ("material", material)):
            if v is not None:
                p[k] = bool(v)
        _session().queue("threeD.link", **p)
        return self

    def unlink(self) -> "Solid":
        """Stop following: it keeps the settings it has now (``threeD.unlink``)."""
        _session().queue("threeD.unlink", ids=[self.id])
        return self

    def detail(self, **opts) -> "Detail":
        """Add a detail view of it: a frame showing part of it enlarged, turned and lit with it (:func:`detail`)."""
        return detail(self, **opts)

    def expand_wireframes(self, edges: str | None = None, hidden: str | None = None, color=None,
                          width: float | None = None, crease: float | None = None) -> Pending:
        """Replace the solid with the edges of its faces as plain stroked paths (:func:`expand_wireframes`)."""
        return expand_wireframes(self, edges=edges, hidden=hidden, color=color, width=width, crease=crease)

    def __repr__(self):
        return f"<Solid {self.effect.split('.')[1]} {self.id}>"


class Detail:
    """A detail view made by :func:`detail`: a frame that shows part of a 3D object enlarged, linked to the object.

    ``d.id`` is the frame's object id. The app draws it from the source as it is at that moment, so nothing has to be
    redrawn from the script when the source turns or its light moves."""

    __slots__ = ("_made",)

    def __init__(self, made: Pending):
        self._made = made

    @property
    def id(self) -> int | None:
        return (self._made.result or {}).get("id")

    def look_at(self, x: float | None = None, y: float | None = None, anchor: bool | None = None, zoom: float | None = None) -> "Detail":
        """Show the part of the source at page point (``x``, ``y``), or change the ``zoom``; ``anchor`` pins the region
        to the surface there or leaves it at that place on the page (``threeD.detailRegion``)."""
        p = {"id": self.id}
        if (x is None) != (y is None):
            raise ValueError("look_at: give x and y together")
        if x is not None:
            p["at"] = [float(x), float(y)]
        if anchor is not None:
            p["anchor"] = bool(anchor)
        if zoom is not None:
            p["zoom"] = float(zoom)
        _session().queue("threeD.detailRegion", **p)
        return self

    def unlink(self) -> "Detail":
        """Keep it as it looks now and stop following the source (``threeD.unlink``)."""
        _session().queue("threeD.unlink", ids=[self.id])
        return self

    def __repr__(self):
        return f"<Detail {self.id}>"


def detail(source, at=None, rect=None, zoom: float = 6, look: str = "mesh", shape: str = "rectangle", anchor: bool = True,
           edge_color=None, edge_width: float | None = None, outline: bool = True, leaders: bool = True, halo: bool = True,
           label=True, label_size: float | None = None, line_color=None, line_width: float | None = None, fill=None,
           stroke=None, width: float | None = None) -> Detail:
    """Add a detail view: a frame that shows part of a live 3D object enlarged, always as the object is now.

    The app draws the frame from the source itself, with the same mesh, camera, lights and material. When the source is
    turned, relit or animated, from a script or by hand on the canvas, the detail changes in the same frame.

    ``source``: a :class:`Solid`, a scene from :func:`solids`, or an object id. ``at=(x, y)``: the page point on the
    source to show (default: near its middle). ``anchor=True`` pins the region to the surface there, so it follows the
    same patch as the source turns; ``False`` keeps it at that place. ``rect=(x, y, w, h)``: the frame (default: beside
    the source), a ``shape`` "rectangle" or "circle". ``zoom``: how many times enlarged (1 to 200).

    ``look``: "mesh" (the faces with their edges, ``edge_width`` points wide at any zoom), "shaded" (the faces alone),
    both vector and lit as the source is, or "source" (drawn as the source is, ray traced when it is). ``outline``,
    ``leaders`` and ``halo`` draw the region on the source and the lines to the frame; ``label``: the zoom (True), your
    own text, or False. ``fill``, ``stroke`` and ``width`` paint the frame.

        s = sx.model("bunny.obj", 40, 40, 300, 300, material="metal", render="raytraced", lights="studio")
        s.detail(at=(150, 160), rect=(380, 60, 160, 160), zoom=6)
    """
    if look not in LOOKS:
        raise ValueError(f"look={look!r}: one of {', '.join(LOOKS)}")
    if shape not in ("rectangle", "circle"):
        raise ValueError(f"shape={shape!r}: rectangle or circle")
    i = source.id if isinstance(source, (Solid, Pending)) else int(source)
    p = {"source": i, "zoom": float(zoom), "look": look, "shape": shape, "anchor": bool(anchor), "outline": bool(outline),
         "leaders": bool(leaders), "halo": bool(halo), "label": label if isinstance(label, (bool, str)) else str(label)}
    if at is not None:
        p["at"] = [float(at[0]), float(at[1])]
    if rect is not None:
        p["rect"] = [float(v) for v in rect]
    for k, v in (("edgeColor", edge_color), ("edgeWidth", edge_width), ("labelSize", label_size), ("lineColor", line_color),
                 ("lineWidth", line_width), ("fill", fill), ("stroke", stroke), ("width", width)):
        if v is not None:
            p[k] = v
    return Detail(_session().queue("threeD.detail", **p))


def _shape(shape, x: float, y: float, fill, closed: bool) -> Pending | int:
    """The object a solid is made of: an object drawn already (a handle or an id) or points / an SVG path, drawn here
    at ``x``, ``y``."""
    from ..draw import _d, _look
    if isinstance(shape, Pending):
        return shape.id
    if isinstance(shape, (int, np.integer)):
        return int(shape)
    if isinstance(shape, str):
        d = shape
    else:
        P = np.asarray(shape, float)
        if P.ndim != 2 or P.shape[1] != 2 or len(P) < 2:
            raise ValueError("a solid's shape: a drawn object, its id, an SVG path or n×2 points")
        d = _d(P + (x, y), closed)
    return _session().queue("path.create", d=d, closed=closed, appearance=_look(fill=fill, stroke=None))


def _apply(effect: str, shape, x, y, fill, closed, turn, opts) -> Solid:
    preset = opts.pop("preset", None)
    p = _params(effect, turn, opts)
    s = _session()
    made = _shape(shape, x, y, fill, closed)
    if isinstance(made, Pending):
        # a new object is the selection: the effect (and a preset) go on it in the same batch
        applied = s.queue("effect.apply", effect=effect, params=p)
        if preset:
            s.queue("threeD.applyMaterial", preset=preset)
    else:
        applied = s.queue("effect.apply", effect=effect, params=p, ids=[made])
        if preset:
            s.queue("threeD.applyMaterial", preset=preset, ids=[made])
    return Solid(effect, p, applied)


def material_presets() -> list:
    """List the 3D material presets, such as chrome, gold, glass, oak and marble, with their parameters.

    The presets serve ``preset=`` on :func:`extrude`, :func:`revolve`, :func:`inflate`, :func:`plane`,
    :func:`model` and :func:`solids`; ``Solid.preset``): ``[{id, name, group, color, params}]``, e.g. "chrome",
    "gold", "brushed-steel", "hammered-copper", "clear-glass", "frosted-glass", "crystal", "oak", "marble", "jade",
    "neon". A preset sets the material options (the others back to defaults) and its colour where it has one."""
    return _session().ex("threeD.materialPresets")["presets"]


def extrude(shape, depth: float = 50, bevel: str | None = None, x: float = 0, y: float = 0, fill=None, turn=None,
            **opts) -> Solid:
    """Extrude a flat shape into a live solid with caps and an optional bevel on their edges.

    Extrude & Bevel: ``shape`` pushed back ``depth`` points into a solid with caps (``cap=False``: a hollow tube)
    and an optional ``bevel`` on the caps' edges (``bevel_width``, ``bevel_height``). ``shape`` is a drawn object
    (``sx.rect(…)``, its id) or points / an SVG path drawn here at ``x``, ``y`` with ``fill``."""
    return _apply("threeD.extrude", shape, x, y, fill, True, turn, dict(opts, depth=depth, bevel=bevel))


def revolve(profile, angle: float = 360, axis: str = "left", x: float = 0, y: float = 0, fill=None, turn=None,
            **opts) -> Solid:
    """Turn a profile about a vertical axis into a live solid of revolution, as on a lathe.

    Revolve: ``profile`` turned ``angle`` degrees about a vertical axis along its ``axis`` ("left" or "right")
    edge (``offset``: the axis that far out), like a lathe (``segments`` round). An open profile (a polyline from the
    axis out and back) makes a closed body: a vase, a bottle, a glass."""
    closed = isinstance(profile, (Pending, int, str))
    return _apply("threeD.revolve", profile, x, y, fill, closed, turn, dict(opts, angle=angle, **{"from": axis}))


def plane(shape, x: float = 0, y: float = 0, fill=None, turn=None, **opts) -> Solid:
    """Turn a flat shape in space without giving it depth.

    Plane: ``shape`` turned in space without depth. Vector (default): the art itself, keeping its fills and
    strokes. ``render="raytraced"``: a flat surface of its outline in its fill colour, lit, with ``material``,
    ``roughness``, ``emission``, ``maps`` and the other ray-tracing options; in a ray-traced :func:`solids` scene it
    keeps its material."""
    return _apply("threeD.rotate", shape, x, y, fill, True, turn, dict(opts))


def inflate(shape, depth: float = 20, x: float = 0, y: float = 0, fill=None, turn=None, **opts) -> Solid:
    """Puff a flat shape up into a rounded live solid, like a balloon.

    Inflate: ``shape`` puffed up ``depth`` points like a balloon (``both_sides=False`` keeps the back flat;
    ``resolution`` cells across)."""
    return _apply("threeD.inflate", shape, x, y, fill, True, turn, dict(opts, depth=depth))


def obj_text(vertices, faces, colors=None) -> str:
    r"""Write a triangle (or polygon) mesh as the text of a Wavefront OBJ file, with optional vertex colours.

    ``vertices`` is $n \times 3$, ``faces`` rows of vertex indices from 0; ``colors`` is $n \times 3$ per vertex (0 to
    255, or 0 to 1), written as ``v x y z r g b``."""
    V = np.asarray(vertices, float)
    if colors is not None:
        C = np.asarray(colors, float).reshape(len(V), 3)
        C = np.clip(C / 255.0 if C.max() > 1.0 else C, 0, 1)
        lines = ["v %.6g %.6g %.6g %.4f %.4f %.4f" % (*v, *c) for v, c in zip(V.tolist(), C.tolist())]
    else:
        lines = ["v %.6g %.6g %.6g" % tuple(v) for v in V.tolist()]
    lines += ["f " + " ".join(str(int(i) + 1) for i in f) for f in np.asarray(faces).tolist()]
    return "\n".join(lines) + "\n"


# A model file larger than this goes to the engine as a file rather than inline (base64 grows it by a third).
_INLINE_MAX = 1_000_000


def _model_file(data: bytes, fname: str) -> str:
    """``data`` written once to a scratch folder named by its hash, as ``fname``: the path to place."""
    import hashlib
    import tempfile

    folder = os.path.join(tempfile.gettempdir(), "splinx-models", hashlib.sha1(data).hexdigest()[:16])
    path = os.path.join(folder, os.path.basename(fname) or "model.obj")
    if not os.path.exists(path):
        os.makedirs(folder, exist_ok=True)
        tmp = path + ".part"
        with open(tmp, "wb") as f:
            f.write(data)
        os.replace(tmp, path)
    return path


def model(source, x: float, y: float, w: float, h: float, detail: int | None = None, unwrap: str = "auto", fill=None,
          turn=None, name: str | None = None, preset: str | None = None, **opts) -> Solid:
    r"""Place a 3D model from a file, bytes or a mesh, fitted inside a box and drawn as shaded vector faces.

    The model fits inside the box ``x``, ``y``, ``w``, ``h`` with its aspect kept.

    ``source``: an OBJ or PLY file's path, its bytes, an ``sx.Mesh`` (``sx.isosurface``…), ``(vertices, faces)`` or
    ``(vertices, faces, colors)``: a colour per vertex ($n \times 3$, 0 to 255 or 0 to 1; ``sm.curvature_colors`` gives them) that
    colours the model instead of its fill, ray traced too (a curvature map in marble or ceramic).
    The file goes into the document once (placing it again reuses it; a large one goes by a file, not inline).
    ``detail``: at most this many triangles (default 8000, up to 20000, as vector faces; ray traced, the whole model
    up to 500000 unless ``maps`` lay art on it; a finer model is simplified). ``unwrap``: its UV layout for ``maps`` ("auto": the file's own UVs,
    else "smart")."""
    if isinstance(source, (bytes, bytearray)):
        data, fname = bytes(source), name or "model.obj"
    elif isinstance(source, tuple) and len(source) in (2, 3):
        data, fname = obj_text(*source).encode(), name or "mesh.obj"
    elif hasattr(source, "V") and hasattr(source, "F"):
        data, fname = obj_text(source.V, source.F).encode(), name or "mesh.obj"
    else:
        path = str(source)
        if not re.search(r"\.(obj|ply)$", path, re.I):
            raise ValueError(f"{path}: a 3D model is an .obj or .ply file")
        with open(path, "rb") as f:
            data = f.read()
        fname = name or path.replace("\\", "/").rsplit("/", 1)[-1]
    p = _params("threeD.model", turn, dict(opts, unwrap=unwrap, **({} if detail is None else {"detail": detail})))
    s = _session()
    if len(data) > _INLINE_MAX:
        # large: the engine reads it from a file (it runs on this machine) rather than as base64 in the request, a
        # third smaller; the file is named by its content, so placing it again finds the same file
        placed = s.queue("file.place", path=_model_file(data, fname), rect=[x, y, w, h])
    else:
        placed = s.queue("file.place", name=fname, dataBase64=base64.b64encode(data).decode(), rect=[x, y, w, h])
    if fill is not None:
        s.queue("paint.setFill", color=fill)
    # the placed object carries the model effect: its options go on it (the selection, still)
    s.queue("effect.setParams", index=0, params=p)
    if preset:
        s.queue("threeD.applyMaterial", preset=preset)
    return Solid("threeD.model", p, placed, index=0)


# A splat file's key in the document, by (path, size, modification time): placing it again sends only the key.
_SPLAT_KEYS: dict = {}


def splat_scene(source, x: float, y: float, w: float, h: float, camera: dict | None = None, crop="robust", turn=None,
                name: str | None = None, **opts) -> Solid:
    """Place a live 3D Gaussian splatting capture in a frame, seen through an orbit camera that scripts can turn.

    The capture (a .ply, compressed .ply, .splat, .spz or .sog file) is drawn in the frame ``x``, ``y``, ``w``,
    ``h`` through an orbit camera, re-rendered as it changes (on the GPU on the canvas): turn it with the canvas's orbit
    puck, the 3D panel or from a script (``.set(turn=(elevation, azimuth), distance=…)`` every frame animates it).

    ``camera``: ``{azimuth, elevation, distance, target: [x, y, z], fov, up}`` (scene units and degrees; missing ones
    fitted: the middle of the cropped scene, all of it in view). ``turn=(elevation, azimuth)`` sets the orbit too.
    ``crop``: "robust" (default: the scene's core box, floaters round its edges dropped), "none" or
    ``{"min": [x, y, z], "max": [x, y, z]}``. Clean-up: ``min_opacity`` (%: drop fainter splats), ``drop_largest``
    (%: drop this share of the splats, the biggest: soft blobs in the sky and at the edges; 2–5 is a good start).
    The file goes into the document once; placing it again (an animation's every frame) reuses it."""
    if isinstance(source, (bytes, bytearray)):
        data, fname, path, stamp = bytes(source), name or "scene.splat", None, None
    else:
        path = str(source)
        if not re.search(r"\.(ply|splat|spz|sog)$", path, re.I):
            raise ValueError(f"{path}: a Gaussian splat scene is a .ply, .splat, .spz or .sog file")
        st = os.stat(path)
        data, fname, stamp = None, name or path.replace("\\", "/").rsplit("/", 1)[-1], (os.path.abspath(path), st.st_size, st.st_mtime_ns)
    params = {"style": "live", "width": float(w), "height": float(h), "at": [x + w / 2, y + h / 2]}
    if camera:
        params["camera"] = dict(camera)
    if crop is not None:
        params["crop"] = crop
    s = _session()
    key = _SPLAT_KEYS.get(stamp) if stamp else None
    if key:
        params["key"] = key
    if path is not None:
        params["path"] = path
    elif len(data) > _INLINE_MAX:
        params["path"] = _model_file(data, fname)
    else:
        params.update(name=fname, dataBase64=base64.b64encode(data).decode())
    placed = s.queue("splats.import", **params)
    if stamp and not key:
        # the first time: its key, so the next placements don't send the file again
        _SPLAT_KEYS[stamp] = (placed.result or {}).get("key")
    p = _params("threeD.splats", turn, opts)
    if p:
        s.queue("effect.setParams", index=0, params=p)
    return Solid("threeD.splats", p, placed, index=0)


def export_3d(path: str, *items, units: str = "m", turned: bool = True, format: str | None = None) -> dict:
    """Write 3D solids and scenes to one glTF or OBJ file for use in other 3D applications.

    The formats are glTF (``.glb``, ``.gltf``) or OBJ (with its
    ``.mtl`` beside it), the format from the path's extension unless ``format`` names it. ``items``: the
    :class:`Solid` objects to write (from :func:`extrude`, :func:`model`, :func:`solids` …); none, the selection.
    Models keep the ray tracer's detail, materials carry over (metal, roughness, glass and water with their index of
    refraction, glow), ``turned`` keeps the turn the page shows, ``units``: "m" (default), "cm", "mm", "in" or "pt".
    Returns ``{path, format, files, solids, triangles}``."""
    s = _session()
    params = {"path": os.path.abspath(path), "units": units, "turned": turned}
    if format:
        params["format"] = format
    ids = []
    for it in items:
        i = it.id if isinstance(it, (Solid, Pending)) else int(it)
        if i is None:
            raise ValueError(f"{it!r}: not an object")
        ids.append(i)
    if ids:
        params["ids"] = ids
    s.flush()
    return s.ex("threeD.export", **params)


def solids(*items, turn=None, preset: str | None = None, **opts) -> Solid:
    """Group solids and flat art into one scene under a single camera and light.

    The solids (and flat art) ``items`` are grouped under one camera and light. They turn together about
    the centre of them all, nearer ones cover farther ones, and with ``shadows`` (on by default) they shadow the
    largest face behind them. Options: the camera and light ones (``turn``, ``perspective``, ``lights``,
    ``light_color``, ``ambient``…)."""
    if len(items) == 1 and isinstance(items[0], (list, tuple)):
        items = tuple(items[0])
    ids = []
    for it in items:
        i = it.id if isinstance(it, (Solid, Pending)) else int(it)
        if i is None:
            raise ValueError(f"{it!r}: not an object")
        ids.append(i)
    p = _params("threeD.scene", turn, opts)
    s = _session()
    s.queue("select.set", ids=ids)
    s.queue("object.group")
    applied = s.queue("effect.apply", effect="threeD.scene", params=p)
    if preset:
        s.queue("threeD.applyMaterial", preset=preset)
    return Solid("threeD.scene", p, applied)


def union(*items, **opts) -> Solid:
    """Merge several solids into one live solid, their union.

    The solids ``items`` become one (a scene with ``boolean="union"``). Live: move or reshape a
    solid and the union follows. It takes the backmost solid's material and colour. Options as for :func:`solids`."""
    return solids(*items, boolean="union", **opts)


def subtract(base, *cutters, **opts) -> Solid:
    """Cut solids out of a base solid, making holes, slots and notches that stay live.

    The solid ``base`` has ``cutters`` cut out of it (a scene with ``boolean="subtract"``). ``base`` must be the
    backmost in the stacking order (drawn first). Live; options as for :func:`solids`."""
    return solids(base, *cutters, boolean="subtract", **opts)


def intersect(*items, **opts) -> Solid:
    """Keep only the part that all the given solids fill, their intersection.

    The solids ``items`` are intersected (a scene with ``boolean="intersect"``). Live; options as for
    :func:`solids`."""
    return solids(*items, boolean="intersect", **opts)


def checker(size: float = 20, colors=None, island: str = "all", shade: bool = True) -> dict:
    """Make a UV checker texture for ``maps=``, the usual test pattern for judging a surface's unwrap.

    It lays squares of ``size`` points in two colours (default ink and paper) over the UV
    layout. It is the 3D artist's test texture: even squares show an even unwrap, and stretched ones show
    distortion."""
    if island not in ISLANDS:
        raise ValueError(f"island={island!r}: one of {', '.join(ISLANDS)}")
    c = {"size": float(size)}
    if colors:
        c["colors"] = list(colors)
    return {"checker": c, "island": island, "shade": shade}


def decal(art, island: str = "front", scale: float = 1.0, rotate: float = 0.0, x: float = 0.0, y: float = 0.0,
          align: str = "center", shade: bool = True) -> dict:
    r"""Make flat art for ``maps=`` that is printed onto a solid's surface through its UV layout.

    Typical uses are a label on a bottle or a logo on a box.

    ``art``: a list of ``(shape, fill)`` or ``(shape, fill, opacity %)``, where a shape is an SVG path or $n \times 2$ points
    in points about its own centre. It is centred on the ``island``, then scaled, turned ``rotate`` degrees and
    moved ``x``, ``y`` (points, in the island's UV space). ``align="art"`` instead keeps front or back art where its
    coordinates put it on the page, which suits art traced over the drawn shape."""
    from ..draw import _d
    if island not in ISLANDS:
        raise ValueError(f"island={island!r}: one of {', '.join(ISLANDS)}")
    shapes = []
    for item in art:
        shape, fill, *rest = item
        d = shape if isinstance(shape, str) else _d(np.asarray(shape, float), True)
        a = {"d": d, "fill": fill}
        if rest:
            a["opacity"] = float(rest[0])
        shapes.append(a)
    m = {"art": shapes, "island": island, "scale": scale, "rotate": rotate, "x": x, "y": y, "shade": shade}
    if align not in ("center", "art"):
        raise ValueError(f"align={align!r}: \"center\" or \"art\"")
    m["align"] = align
    return m


def expand_wireframes(*items, edges: str | None = None, hidden: str | None = None, color=None, width: float | None = None,
                      crease: float | None = None) -> Pending:
    """Turn 3D solids into the edges of their faces as plain stroked paths: a vector line drawing of the solid.

    Each of ``items`` (a :class:`Solid`, a scene from :func:`solids` or an object id; none: the selection) is replaced
    by a group of its edges, seen as the page shows it, one path per line of edges that meet end to end.
    ``edges``: "all" (every edge of every face) or "outline" (the outline where the surface turns away, creases
    sharper than ``crease`` degrees (30) and open borders: a cylinder becomes its rims and two side lines).
    ``hidden``: "show" (hidden edges drawn like the others), "hide" (left out) or "dash" (dashed, in a group of
    their own named "Hidden edges"). ``color`` and ``width`` (points) style the lines; options not given are the
    solid's own (``wire_edges``, ``wire_hidden``…). The hidden parts are found exactly, in vector, so the figure
    stays sharp at any size. Returns the pending result ``{ids, paths}``.

        cube = sx.extrude(sx.rect(60, 60, 80, 80), depth=80, turn=(-28, 38, 0))
        sx.expand_wireframes(cube, hidden="dash", width=1)
    """
    params = {}
    if edges is not None:
        if edges not in WIRE_EDGES:
            raise ValueError(f"edges={edges!r}: one of {', '.join(WIRE_EDGES)}")
        params["edges"] = edges
    if hidden is not None:
        if hidden not in WIRE_HIDDEN:
            raise ValueError(f"hidden={hidden!r}: one of {', '.join(WIRE_HIDDEN)}")
        params["hidden"] = hidden
    if color is not None:
        params["color"] = color
    if width is not None:
        params["width"] = float(width)
    if crease is not None:
        params["crease"] = float(crease)
    ids = []
    for it in items:
        i = it.id if isinstance(it, (Solid, Pending)) else int(it)
        if i is None:
            raise ValueError(f"{it!r}: not an object")
        ids.append(i)
    if ids:
        params["ids"] = ids
    return _session().queue("threeD.expandWireframes", **params)
