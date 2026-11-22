"""Examples for the camera.* commands. The picture shows the scene before (left) and as framed (right)."""

_BLOCKS = [("#3B5BDB", 0), ("#E8590C", 110), ("#2F9E44", 220)]


def _stage(prefix: str, x0: float) -> list:
    """Three extruded blocks in a 3D scene, tilted 50° and turned 20°, from x0."""
    steps = [(f"{prefix}{k}", "shape.rectangle", {"x": x0 + dx, "y": 105, "width": 70, "height": 70,
                                                 "appearance": {"fill": c, "stroke": None}})
             for k, (c, dx) in enumerate(_BLOCKS)]
    ids = [f"${prefix}{k}" for k in range(3)]
    steps += [
        (None, "effect.apply", {"effect": "threeD.extrude", "ids": ids, "params": {"depth": 50}}),
        (None, "select.set", {"ids": ids}),
        (f"{prefix}stage", "object.group", {}),
        (None, "effect.apply", {"effect": "threeD.scene", "ids": [f"${prefix}stage"], "params": {"rotateX": 50, "rotateY": 0, "rotateZ": 20}}),
    ]
    return steps


FIXTURES = {
    "camera-stage": [
        (None, "file.new", {"width": 960, "height": 320}),
        *_stage("a", 75),
        *_stage("b", 565),
        # the right panel clips its scene, so the framed view stays inside it
        ("mask", "shape.rectangle", {"x": 490, "y": 20, "width": 460, "height": 260}),
        (None, "select.set", {"ids": ["$bstage", "$mask"]}),
        (None, "object.clippingMask.make", {}),
        # the panels' outlines and what each shows
        (None, "shape.rectangle", {"x": 10, "y": 20, "width": 460, "height": 260, "appearance": {"fill": None, "stroke": "#C9CCDA", "width": 1}}),
        (None, "shape.rectangle", {"x": 490, "y": 20, "width": 460, "height": 260, "appearance": {"fill": None, "stroke": "#C9CCDA", "width": 1}}),
        # the member to frame, marked in the scene before
        (None, "shape.rectangle", {"x": 163, "y": 74, "width": 114, "height": 120, "appearance": {"fill": None, "stroke": "#C4701F", "width": 1.5, "dash": [5, 3]}}),
        (None, "text.create", {"x": 10, "y": 305, "text": "before: the whole scene, the orange block marked", "size": 13}),
        (None, "text.create", {"x": 490, "y": 305, "text": "after camera.frame: the orange block fills the panel", "size": 13}),
        (None, "select.none", {}),
    ],
    "camera-depth": [
        (None, "file.new", {"width": 480, "height": 240}),
        ("back", "shape.rectangle", {"x": 40, "y": 50, "width": 120, "height": 76, "appearance": {"fill": "#7048E8", "stroke": None}}),
        ("mid", "shape.rectangle", {"x": 180, "y": 85, "width": 120, "height": 76, "appearance": {"fill": "#0C8599", "stroke": None}}),
        ("front", "shape.rectangle", {"x": 320, "y": 120, "width": 120, "height": 76, "appearance": {"fill": "#E8590C", "stroke": None}}),
        (None, "object.place3d", {"ids": ["$back"], "z": -80, "face": True}),
        (None, "object.place3d", {"ids": ["$front"], "z": 80, "face": True}),
        (None, "select.set", {"ids": ["$back", "$mid", "$front"]}),
        ("stage", "object.group", {}),
        (None, "effect.apply", {"effect": "threeD.scene", "ids": ["$stage"], "params": {"rotateX": 0, "rotateY": 0, "rotateZ": 0}}),
        (None, "select.none", {}),
    ],
}
FIXTURE_NOTES = {"camera-stage": "the same 3D scene of three blocks twice, in two panels; the right one is clipped to its panel",
                 "camera-depth": "three cards at depths −80, 0 and 80 pt in a 3D scene"}

EXAMPLES = {
    "camera.frame": {"title": "Fill the right panel with the orange block", "fixture": "camera-stage", "calls": [
        ("camera.frame", {"ids": ["$b1"], "area": [490, 20, 460, 260], "margin": 0.1})]},
    "camera.focus": {"title": "Keep the back card sharp, the nearer ones blurred", "fixture": "camera-depth", "calls": [
        ("camera.focus", {"ids": ["$back"], "aperture": 60})]},
}
