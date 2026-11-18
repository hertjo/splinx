"""Examples for the threeD.* commands. Solids are drawn shapes with a 3D effect (effect.apply threeD.extrude)."""

import os

os.makedirs("/tmp/sx-docs/threeD", exist_ok=True)

FIXTURES = {
    "threeD-block": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("block", "shape.rectangle", {"x": 110, "y": 60, "width": 100, "height": 80}),
        (None, "paint.setFill", {"color": "#3B5BDB"}),
        (None, "effect.apply", {"effect": "threeD.extrude", "params": {"depth": 50}}),
    ],
}
FIXTURE_NOTES = {"threeD-block": "a document with a blue extruded block, selected"}

EXAMPLES = {
    "threeD.export": {"title": "Write a solid as a glTF file", "fixture": "threeD-block", "picture": False, "calls": [
        ("threeD.export", {"path": "/tmp/sx-docs/threeD/block.glb", "ids": ["$block"]})]},
    "threeD.boolean": {"title": "Drill a round hole through a block", "calls": [
        ("block", "shape.rectangle", {"x": 100, "y": 70, "width": 120, "height": 80}),
        ("paint.setFill", {"color": "#3B5BDB"}),
        ("effect.apply", {"effect": "threeD.extrude", "params": {"depth": 40}}),
        ("drill", "shape.ellipse", {"x": 135, "y": 85, "width": 50, "height": 50}),
        ("effect.apply", {"effect": "threeD.extrude", "params": {"depth": 80, "offsetZ": 20}}),
        ("threeD.boolean", {"op": "subtract", "ids": ["$block", "$drill"]})]},
    "threeD.materialPresets": {"title": "The material presets", "fixture": "none", "picture": False, "calls": [
        ("threeD.materialPresets", {})]},
    "threeD.expandWireframes": {"title": "A block as a line drawing with dashed hidden edges", "fixture": "threeD-block",
                                "calls": [
        ("threeD.expandWireframes", {"edges": "outline", "hidden": "dash", "color": "#16143C", "width": 1.2})]},
    "threeD.mapArt": {"title": "A symbol printed on the front of a block", "fixture": "threeD-block", "calls": [
        ("dot", "shape.ellipse", {"x": 10, "y": 10, "width": 30, "height": 30}),
        ("paint.setFill", {"color": "#F2C6A8"}),
        ("symbol.new", {"name": "Dot", "ids": ["$dot"]}),
        ("edit.clear", {}),
        ("threeD.mapArt", {"symbol": "Dot", "island": "front", "scale": 1.5, "ids": ["$block"]})]},
    "threeD.applyMaterial": {"title": "A block in polished gold", "fixture": "threeD-block", "calls": [
        ("threeD.applyMaterial", {"preset": "gold", "ids": ["$block"]})]},
    "threeD.setKind": {"title": "Turn the block into a puffed cushion, keeping its view", "fixture": "threeD-block", "calls": [
        ("threeD.setKind", {"kind": "inflate", "params": {"depth": 24}, "ids": ["$block"]})]},
}
