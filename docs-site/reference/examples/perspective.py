"""Examples for the perspective.* commands. Two-point grid; art drawn on its planes shows the perspective."""

import os

os.makedirs("/tmp/sx-docs/perspective", exist_ok=True)

LEFT = {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 1.5}
RIGHT = {"fill": "#A5D8FF", "stroke": "#3B5BDB", "width": 1.5}


def wall(name, x, y, w, h, plane):
    """A square drawn flat, then projected onto a plane of the grid."""
    return [(name, "shape.rectangle", {"x": x, "y": y, "width": w, "height": h,
                                       "appearance": LEFT if plane == "left" else RIGHT}),
            (None, "perspective.attach", {"ids": [f"${name}"], "plane": plane})]


FIXTURES = {
    "perspective-grid": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "perspective.grid.preset", {"kind": 2}),
    ],
    "perspective-box": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "perspective.grid.preset", {"kind": 2}),
        *wall("leftWall", 100, 76, 60, 80, "left"),
        *wall("rightWall", 160, 71, 60, 55, "right"),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"perspective-grid": "a new document with the two-point perspective grid",
                 "perspective-box": "a document with a two-point grid and a square drawn on its left and right planes"}

EXAMPLES = {
    "perspective.grid.set": {"title": "Raise the horizon, then draw on the grid", "fixture": "perspective-grid",
                             "calls": [
        ("perspective.grid.set", {"horizon": 60}),
        *wall("leftWall", 100, 76, 60, 80, "left"),
        *wall("rightWall", 160, 71, 60, 55, "right")]},
    "perspective.grid.preset": {"title": "A three-point grid", "calls": [
        ("perspective.grid.preset", {"kind": 3}),
        *wall("leftWall", 90, 60, 70, 80, "left"),
        *wall("rightWall", 160, 60, 70, 80, "right")]},
    "perspective.grid.show": {"title": "Hide the grid", "fixture": "perspective-grid", "picture": False, "calls": [
        ("perspective.grid.show", {"visible": False})]},
    "perspective.plane.set": {"title": "Make the ground plane active", "fixture": "perspective-grid",
                              "picture": False, "calls": [
        ("perspective.plane.set", {"plane": "ground"})]},
    "perspective.draw": {"title": "Draw a rectangle straight onto the left plane", "fixture": "perspective-grid", "calls": [
        ("perspective.draw", {"command": "shape.rectangle",
                              "params": {"x": 60, "y": 60, "width": 120, "height": 90,
                                         "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 2}},
                              "plane": "left"})]},
    "perspective.attach": {"title": "Put a flat star on the right plane", "fixture": "perspective-grid", "calls": [
        ("star", "shape.star", {"cx": 200, "cy": 100, "radius1": 40, "radius2": 18, "points": 5,
                                "appearance": RIGHT}),
        ("perspective.attach", {"ids": ["$star"], "plane": "right"})]},
    "perspective.release": {"title": "Detach art from the grid", "fixture": "perspective-box", "picture": False,
                            "calls": [
        ("perspective.release", {"ids": ["$leftWall"]})]},
    "perspective.move": {"title": "Slide a copy along its plane", "fixture": "perspective-box", "calls": [
        ("perspective.move", {"ids": ["$rightWall"], "from": [190, 100], "to": [240, 100], "copy": True,
                              "snap": False})]},
    "perspective.transform": {"title": "Scale art within its plane", "fixture": "perspective-box", "calls": [
        ("perspective.transform", {"ids": ["$rightWall"], "matrix": [1, 0, 0, 1.6, 0, 0]})]},
    "perspective.nudge": {"title": "Nudge a copy ten steps right", "fixture": "perspective-box", "calls": [
        ("select.set", {"ids": ["$rightWall"]}),
        ("perspective.nudge", {"dx": 1, "dy": 0, "big": True, "copy": True})]},
    "perspective.plane.move": {"title": "Move the right plane with its art", "fixture": "perspective-box", "calls": [
        ("perspective.plane.move", {"plane": "right", "by": 40, "objects": "move"})]},
    "perspective.plane.matchObject": {"title": "Move the plane onto an object", "fixture": "perspective-box",
                                      "picture": False, "calls": [
        ("perspective.plane.matchObject", {"id": "$rightWall"})]},
    "perspective.editText": {"title": "Edit type that sits in perspective", "fixture": "perspective-grid",
                             "calls": [
        ("sign", "text.create", {"x": 100, "y": 100, "text": "OPEN", "size": 28}),
        ("perspective.attach", {"ids": ["$sign"], "plane": "left"}),
        ("perspective.editText", {"id": "$sign"}),
        ("text.setText", {"id": "$sign", "text": "CLOSED"}),
        ("object.exitIsolation", {})]},
    "perspective.grid.get": {"title": "Read the grid", "fixture": "perspective-grid", "picture": False, "calls": [
        ("perspective.grid.get", {})]},
    "perspective.grid.define": {"title": "A wider viewing angle", "fixture": "perspective-grid", "calls": [
        ("perspective.grid.define", {"angle": 30}),
        *wall("leftWall", 100, 76, 60, 80, "left"),
        *wall("rightWall", 160, 71, 60, 55, "right")]},
    "perspective.presets.list": {"title": "The grid presets", "fixture": "perspective-grid", "picture": False,
                                 "calls": [("perspective.presets.list", {})]},
    "perspective.presets.save": {"title": "Save the grid as a preset", "fixture": "perspective-grid",
                                 "picture": False, "calls": [
        ("perspective.presets.save", {"name": "Street corner", "angle": 40})]},
    "perspective.presets.delete": {"title": "Delete a saved preset", "fixture": "perspective-grid",
                                   "picture": False, "calls": [
        ("perspective.presets.save", {"name": "Street corner"}),
        ("perspective.presets.delete", {"name": "Street corner"})]},
    "perspective.presets.export": {"title": "Export saved presets to a file", "fixture": "perspective-grid",
                                   "picture": False, "calls": [
        ("perspective.presets.save", {"name": "Street corner"}),
        ("perspective.presets.export", {"names": ["Street corner"],
                                        "path": "/tmp/sx-docs/perspective/presets.sxperspective"})]},
    "perspective.presets.import": {"title": "Import presets from a file", "fixture": "perspective-grid",
                                   "picture": False, "calls": [
        ("perspective.presets.save", {"name": "Street corner"}),
        ("perspective.presets.export", {"names": ["Street corner"],
                                        "path": "/tmp/sx-docs/perspective/presets.sxperspective"}),
        ("perspective.presets.import", {"path": "/tmp/sx-docs/perspective/presets.sxperspective"})]},
    "perspective.widget.options": {"title": "Move the plane widget to the top right", "fixture": "none",
                                   "picture": False, "calls": [
        ("perspective.widget.options", {"show": True, "position": "topRight"})]},
    "perspective.grid.lock": {"title": "Lock the grid", "fixture": "perspective-grid", "picture": False, "calls": [
        ("perspective.grid.lock", {"on": True})]},
    "perspective.grid.lockStation": {"title": "Lock the station point", "fixture": "perspective-grid",
                                     "picture": False, "calls": [
        ("perspective.grid.lockStation", {"on": True})]},
    "perspective.grid.snap": {"title": "Turn grid snapping off", "fixture": "perspective-grid", "picture": False,
                              "calls": [("perspective.grid.snap", {"on": False})]},
    "perspective.grid.rulers": {"title": "Show the grid's rulers", "fixture": "perspective-grid", "picture": False,
                                "calls": [("perspective.grid.rulers", {"on": True})]},
}
