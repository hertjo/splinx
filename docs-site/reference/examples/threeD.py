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
    "threeD-pair": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("a", "shape.rectangle", {"x": 50, "y": 60, "width": 80, "height": 80, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "effect.apply", {"effect": "threeD.extrude", "params": {"depth": 40}}),
        ("b", "shape.ellipse", {"x": 195, "y": 60, "width": 80, "height": 80, "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "effect.apply", {"effect": "threeD.extrude", "params": {"depth": 24, "rotateX": 0, "rotateY": 0, "rotateZ": 0}}),
    ],
    "threeD-ball": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("ball", "shape.ellipse", {"x": 25, "y": 35, "width": 130, "height": 130, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "effect.apply", {"effect": "threeD.inflate", "params": {"depth": 60, "rotateX": -20, "rotateY": 0, "rotateZ": 0, "resolution": 28}}),
    ],
    "threeD-cloud": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("q", "shape.ellipse", {"x": 140, "y": 80, "width": 16, "height": 16, "appearance": {"fill": "#E8590C", "stroke": None}}),
        ("a", "shape.ellipse", {"x": 70, "y": 60, "width": 12, "height": 12, "appearance": {"fill": "#62667E", "stroke": None}}),
        ("b", "shape.ellipse", {"x": 230, "y": 70, "width": 12, "height": 12, "appearance": {"fill": "#62667E", "stroke": None}}),
        ("c", "shape.ellipse", {"x": 160, "y": 150, "width": 12, "height": 12, "appearance": {"fill": "#62667E", "stroke": None}}),
        (None, "object.place3d", {"ids": ["$q"], "z": 60, "face": True}),
        (None, "object.place3d", {"ids": ["$a"], "z": 0, "face": True}),
        (None, "object.place3d", {"ids": ["$b"], "z": 90, "face": True}),
        (None, "object.place3d", {"ids": ["$c"], "z": -40, "face": True}),
        (None, "select.set", {"ids": ["$q", "$a", "$b", "$c"]}),
        ("cloud", "object.group", {}),
        (None, "effect.apply", {"effect": "threeD.scene", "ids": ["$cloud"], "params": {"rotateX": 55, "rotateZ": 20}}),
        (None, "select.none", {}),
    ],
}
FIXTURE_NOTES = {"threeD-block": "a document with a blue extruded block, selected",
                 "threeD-pair": "a document with a blue block and a disc, each with its own turn",
                 "threeD-ball": "a document with a blue cushion of small faces, selected",
                 "threeD-cloud": "a query (orange) and three points at different heights in a 3D scene"}

_VIEW = {"source": "$ball", "at": [115, 80], "rect": [190, 40, 110, 110], "stroke": "#16143C"}

EXAMPLES = {
    "threeD.detail": {"title": "The mesh round one point of a cushion, five times larger", "fixture": "threeD-ball", "calls": [
        ("threeD.detail", {**_VIEW, "zoom": 5})]},
    "threeD.detailRegion": {"title": "Look at a point lower on the left, closer", "fixture": "threeD-ball", "calls": [
        ("view", "threeD.detail", {**_VIEW, "zoom": 3}),
        ("threeD.detailRegion", {"id": "$view", "at": [70, 125], "zoom": 8})]},
    "threeD.link": {"title": "Two blocks turned as one", "fixture": "threeD-pair", "calls": [
        ("threeD.link", {"ids": ["$b"], "to": "$a"}),
        ("effect.setParams", {"ids": ["$a"], "index": 0, "params": {"rotateY": 40, "rotateX": -30}})]},
    "threeD.unlink": {"title": "Keep a detail as it is, then turn the solid", "fixture": "threeD-ball", "calls": [
        ("view", "threeD.detail", {**_VIEW, "zoom": 4, "shape": "circle", "look": "shaded"}),
        ("threeD.unlink", {"ids": ["$view"]}),
        ("effect.setParams", {"ids": ["$ball"], "index": 0, "params": {"rotateY": 50, "lightAngle": 300}})]},
    "threeD.links": {"title": "What each detail view looks at", "fixture": "threeD-ball", "picture": False, "calls": [
        ("threeD.detail", {**_VIEW, "zoom": 5}),
        ("threeD.links", {})]},
    "threeD.export": {"title": "Write a solid as a glTF file", "fixture": "threeD-block", "picture": False, "calls": [
        ("threeD.export", {"path": "/tmp/sx-docs/threeD/block.glb", "ids": ["$block"]})]},
    "threeD.importScene": {"title": "Import a glTF scene: a block written as GLB, removed, and read back as a 3D scene framed on the artboard", "fixture": "threeD-block", "calls": [
        ("threeD.export", {"path": "/tmp/sx-docs/threeD/import-block.glb", "ids": ["$block"], "turned": False}),
        ("edit.clear", {"ids": ["$block"]}),
        ("threeD.importScene", {"path": "/tmp/sx-docs/threeD/import-block.glb"})]},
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
    "threeD.addLine": {"title": "Join the query to a point higher up and one lower down", "fixture": "threeD-cloud", "calls": [
        ("threeD.addLine", {"points": ["$q", "$b"], "width": 1.5, "color": "#3B5BDB"}),
        ("threeD.addLine", {"points": ["$q", "$c"], "width": 1.5, "color": "#3B5BDB"})]},
    "threeD.setKind": {"title": "Turn the block into a puffed cushion, keeping its view", "fixture": "threeD-block", "calls": [
        ("threeD.setKind", {"kind": "inflate", "params": {"depth": 24}, "ids": ["$block"]})]},
}
