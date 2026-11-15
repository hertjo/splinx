"""Examples for the effect.* commands (live effects in an object's appearance)."""

CARD = {"x": 70, "y": 45, "width": 180, "height": 110, "radius": 12, "appearance": {"fill": "#1EAAF3", "stroke": None}}
SHADOW = {"x": 8, "y": 8, "blur": 6, "opacity": 60}

FIXTURES = {
    "effect-shadow": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("card", "shape.rectangle", CARD),
        (None, "effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
    ],
}
FIXTURE_NOTES = {"effect-shadow": "a sky card with a drop shadow, selected"}

EXAMPLES = {
    "effect.apply": {"title": "A drop shadow", "calls": [
        ("shape.rectangle", CARD),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW})]},
    "effect.list": {"title": "The effects, and those applied", "fixture": "effect-shadow", "picture": False, "calls": [
        ("effect.list", {})]},
    "effect.remove": {"title": "Remove the shadow, keep the roughening", "fixture": "effect-shadow", "calls": [
        ("effect.apply", {"effect": "distort.roughen", "params": {"size": 3, "detail": 12}}),
        ("effect.remove", {"index": 0})]},
    "effect.setParams": {"title": "Move the shadow and make it softer", "fixture": "effect-shadow", "calls": [
        ("effect.setParams", {"index": 0, "params": {"x": -12, "y": 14, "blur": 12, "color": "#3B5BDB"}})]},
    "effect.duplicate": {"title": "Twist twice", "calls": [
        ("shape.star", {"cx": 160, "cy": 100, "radius1": 80, "radius2": 40, "points": 6,
                        "appearance": {"fill": "#FAB005", "stroke": "#E8590C", "width": 2}}),
        ("effect.apply", {"effect": "distort.twist", "params": {"angle": 25}}),
        ("effect.duplicate", {"index": 0})]},
    "effect.move": {"title": "Put the shadow after the warp", "fixture": "effect-shadow", "calls": [
        ("effect.apply", {"effect": "warp.arc", "params": {"bend": 40}}),
        ("effect.move", {"from": 0, "to": 1})]},
    "effect.expandAppearance": {"title": "Turn a roughened outline into paths", "calls": [
        ("shape.ellipse", {"x": 90, "y": 30, "width": 140, "height": 140,
                           "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 4}}),
        ("effect.apply", {"effect": "distort.roughen", "params": {"size": 4, "detail": 8}}),
        ("effect.expandAppearance", {})]},
}
