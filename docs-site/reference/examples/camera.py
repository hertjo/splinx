"""Examples for the camera.* commands. The picture shows the scene as framed."""

FIXTURES = {
    "camera-stage": [
        (None, "file.new", {"width": 480, "height": 270}),
        ("a", "shape.rectangle", {"x": 90, "y": 110, "width": 70, "height": 70, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("b", "shape.rectangle", {"x": 200, "y": 110, "width": 70, "height": 70, "appearance": {"fill": "#E8590C", "stroke": None}}),
        ("c", "shape.rectangle", {"x": 310, "y": 110, "width": 70, "height": 70, "appearance": {"fill": "#2F9E44", "stroke": None}}),
        (None, "select.all", {}),
        (None, "effect.apply", {"effect": "threeD.extrude", "params": {"depth": 50}}),
        ("stage", "object.group", {}),
        (None, "effect.apply", {"effect": "threeD.scene", "params": {"rotateX": 50, "rotateY": 0, "rotateZ": 20}}),
        (None, "select.none", {}),
    ],
}
FIXTURE_NOTES = {"camera-stage": "three extruded blocks in a 3D scene, tilted 50° and turned 20°"}

EXAMPLES = {
    "camera.frame": {"title": "Fill the artboard with the middle block", "fixture": "camera-stage", "calls": [
        ("camera.frame", {"ids": ["$b"], "margin": 0.1})]},
}
