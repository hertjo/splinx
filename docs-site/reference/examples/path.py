"""Examples for the path.* commands."""

LOOK = {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 2}
LINE = {"fill": None, "stroke": "#3B5BDB", "width": 3}
OPEN = [{"x": 40, "y": 150}, {"x": 120, "y": 50}, {"x": 200, "y": 150}, {"x": 280, "y": 50}]
HEX = [{"x": 160, "y": 30}, {"x": 220, "y": 65}, {"x": 220, "y": 135}, {"x": 160, "y": 170},
       {"x": 100, "y": 135}, {"x": 100, "y": 65}]
ZIGZAG = [{"x": 40, "y": 100}, {"x": 70, "y": 70}, {"x": 100, "y": 130}, {"x": 130, "y": 70}, {"x": 160, "y": 130},
          {"x": 190, "y": 70}, {"x": 220, "y": 130}, {"x": 250, "y": 70}, {"x": 280, "y": 100}]

EXAMPLES = {
    "path.create": {"title": "A curved closed path", "calls": [
        ("path.create", {"anchors": [{"x": 60, "y": 150}, {"x": 160, "y": 40, "in": [100, 40], "out": [220, 40]},
                                     {"x": 260, "y": 150}], "closed": True, "appearance": LOOK})]},
    "path.appendAnchor": {"title": "Add an anchor to the end of an open path", "calls": [
        ("line", "path.create", {"anchors": OPEN[:3], "appearance": LINE}),
        ("path.appendAnchor", {"id": "$line", "x": 280, "y": 50})]},
    "path.close": {"title": "Close an open path", "calls": [
        ("line", "path.create", {"anchors": OPEN[:3], "appearance": LOOK}),
        ("path.close", {"id": "$line"})]},
    "path.moveAnchors": {"title": "Move one selected anchor", "calls": [
        ("hex", "path.create", {"anchors": HEX, "closed": True, "appearance": LOOK}),
        ("select.anchors", {"id": "$hex", "anchors": [[0, 0]], "mode": "set"}),
        ("path.moveAnchors", {"dx": 0, "dy": 40})]},
    "path.setHandle": {"title": "Pull out a direction handle", "calls": [
        ("line", "path.create", {"anchors": [{"x": 40, "y": 150}, {"x": 160, "y": 60}, {"x": 280, "y": 150}],
                                 "appearance": LINE}),
        ("path.setHandle", {"id": "$line", "subpath": 0, "anchor": 1, "which": "out", "x": 240, "y": 20})]},
    "path.setAnchors": {"title": "Replace a path's geometry with a triangle", "calls": [
        ("p", "path.create", {"anchors": HEX, "closed": True, "appearance": LOOK}),
        ("path.setAnchors", {"id": "$p", "subpaths": [
            {"anchors": [{"x": 160, "y": 30}, {"x": 250, "y": 170}, {"x": 70, "y": 170}], "closed": True}]})]},
    "path.reverse": {"title": "Reverse the direction of a path", "fixture": "shapes", "picture": False, "calls": [
        ("path.reverse", {"ids": ["$rect"]})]},
    "path.join": {"title": "Join a blue and an orange arch: one path, in the blue look", "calls": [
        ("a", "path.create", {"anchors": [{"x": 40, "y": 150}, {"x": 95, "y": 50}, {"x": 140, "y": 150}],
                              "appearance": LINE}),
        ("b", "path.create", {"anchors": [{"x": 180, "y": 150}, {"x": 225, "y": 50}, {"x": 280, "y": 150}],
                              "appearance": {"fill": None, "stroke": "#F08C00", "width": 3}}),
        ("select.set", {"ids": ["$a", "$b"]}),
        ("path.join", {})]},
    "path.average": {"title": "Average four anchors onto one line", "calls": [
        ("line", "path.create", {"anchors": OPEN, "appearance": LINE}),
        ("select.anchors", {"id": "$line", "anchors": [[0, 0], [0, 1], [0, 2], [0, 3]], "mode": "set"}),
        ("path.average", {"axis": "horizontal"})]},
    "path.convertAnchors": {"title": "Make every anchor of a hexagon smooth", "calls": [
        ("hex", "path.create", {"anchors": HEX, "closed": True, "appearance": LOOK}),
        ("select.set", {"ids": ["$hex"]}),
        ("select.object.directionHandles", {}),
        ("path.convertAnchors", {"to": "smooth"})]},
    "path.deleteAnchors": {"title": "Delete one anchor, opening the path", "calls": [
        ("hex", "path.create", {"anchors": HEX, "closed": True, "appearance": LINE}),
        ("select.anchors", {"id": "$hex", "anchors": [[0, 0]], "mode": "set"}),
        ("path.deleteAnchors", {})]},
    "path.reshape": {"title": "Drag the middle of a straight path upwards", "calls": [
        ("line", "path.create", {"anchors": [{"x": 40, "y": 140}, {"x": 280, "y": 140}], "appearance": LINE}),
        ("path.reshape", {"id": "$line", "x": 160, "y": 140, "dx": 0, "dy": -90, "radius": 120})]},
    "path.insertAnchor": {"title": "Add an anchor halfway along a segment", "picture": False, "calls": [
        ("line", "path.create", {"anchors": OPEN[:2], "appearance": LINE}),
        ("path.insertAnchor", {"id": "$line", "subpath": 0, "segment": 0, "t": 0.5})]},
    "path.cutAtAnchors": {"title": "Cut a path at a selected anchor", "picture": False, "calls": [
        ("hex", "path.create", {"anchors": HEX, "closed": True, "appearance": LOOK}),
        ("select.anchors", {"id": "$hex", "anchors": [[0, 0]], "mode": "set"}),
        ("path.cutAtAnchors", {})]},
    "path.freehand": {"title": "A freehand pencil stroke", "calls": [
        ("path.freehand", {"points": [[40, 120], [70, 80], [100, 70], [130, 100], [160, 130], [190, 130],
                                      [220, 100], [250, 70], [280, 80]]})]},
    "path.curvature": {"title": "A path curving through four points", "calls": [
        ("path.curvature", {"points": [{"x": 40, "y": 150}, {"x": 120, "y": 50}, {"x": 200, "y": 150},
                                       {"x": 280, "y": 50}]})]},
    "path.removeAnchor": {"title": "Remove one anchor of a hexagon", "calls": [
        ("hex", "path.create", {"anchors": HEX, "closed": True, "appearance": LOOK}),
        ("path.removeAnchor", {"id": "$hex", "subpath": 0, "anchor": 0})]},
    "path.removeAnchors": {"title": "Remove two selected anchors", "calls": [
        ("hex", "path.create", {"anchors": HEX, "closed": True, "appearance": LOOK}),
        ("select.anchors", {"id": "$hex", "anchors": [[0, 0], [0, 3]], "mode": "set"}),
        ("path.removeAnchors", {})]},
    "path.convertAnchor": {"title": "Make one corner smooth", "calls": [
        ("tri", "path.create", {"anchors": [{"x": 160, "y": 30}, {"x": 250, "y": 170}, {"x": 70, "y": 170}],
                                "closed": True, "appearance": LOOK}),
        ("path.convertAnchor", {"id": "$tri", "subpath": 0, "anchor": 0, "to": "smooth", "x": 230, "y": 30})]},
    "path.reshapeSegment": {"title": "Bend a straight segment", "calls": [
        ("line", "path.create", {"anchors": [{"x": 40, "y": 140}, {"x": 280, "y": 140}], "appearance": LINE}),
        ("path.reshapeSegment", {"id": "$line", "subpath": 0, "segment": 0, "t": 0.5, "dx": 0, "dy": -90})]},
    "path.split": {"title": "Split an open path in two", "picture": False, "calls": [
        ("line", "path.create", {"anchors": OPEN, "appearance": LINE}),
        ("path.split", {"id": "$line", "subpath": 0, "anchor": 2})]},
    "path.knife": {"title": "Cut the rectangle in two", "fixture": "shapes", "calls": [
        ("path.knife", {"points": [[60, 30], [120, 140]]})]},
    "path.eraseRegion": {"title": "Erase a stroke across the shapes", "fixture": "shapes", "calls": [
        ("path.eraseRegion", {"points": [[30, 90], [100, 80], [180, 95], [270, 85]], "size": 14})]},
    "path.eraseSegments": {"title": "Erase the middle of a path", "calls": [
        ("line", "path.create", {"anchors": [{"x": 40, "y": 100}, {"x": 280, "y": 100}], "appearance": LINE}),
        ("select.set", {"ids": ["$line"]}),
        ("path.eraseSegments", {"points": [[140, 90], [180, 110]], "width": 12})]},
    "path.smoothRegion": {"title": "Smooth a zigzag", "calls": [
        ("zz", "path.create", {"anchors": ZIGZAG, "appearance": LINE}),
        ("select.set", {"ids": ["$zz"]}),
        ("path.smoothRegion", {"points": [[40, 100], [160, 100], [280, 100]], "radius": 40, "fidelity": 30})]},
    "path.joinScrub": {"title": "Join two endpoints by scrubbing over them", "calls": [
        ("a", "path.create", {"anchors": [{"x": 40, "y": 150}, {"x": 150, "y": 60}], "appearance": LINE}),
        ("b", "path.create", {"anchors": [{"x": 170, "y": 60}, {"x": 280, "y": 150}], "appearance": LINE}),
        ("select.set", {"ids": ["$a", "$b"]}),
        ("path.joinScrub", {"points": [[140, 70], [160, 55], [180, 70]], "tolerance": 15})]},
    "path.blob": {"title": "A blob brush stroke", "calls": [
        ("path.blob", {"points": [[50, 140], [100, 70], [160, 120], [220, 60], [270, 110]], "size": 20})]},
    "path.setFillRule": {"title": "Even-odd fill leaves the centre of a star empty", "calls": [
        ("star", "path.create", {"anchors": [{"x": 160, "y": 20}, {"x": 207, "y": 165}, {"x": 84, "y": 75},
                                             {"x": 236, "y": 75}, {"x": 113, "y": 165}], "closed": True,
                                 "appearance": LOOK}),
        ("path.setFillRule", {"rule": "evenOdd", "ids": ["$star"]})]},
    "path.mirrorCut": {"title": "Mirror the left half of a shape", "calls": [
        ("p", "path.create", {"anchors": [{"x": 80, "y": 40}, {"x": 240, "y": 70}, {"x": 220, "y": 170},
                                          {"x": 100, "y": 150}], "closed": True, "appearance": LOOK}),
        ("select.set", {"ids": ["$p"]}),
        ("path.mirrorCut", {"axis": "vertical", "from": [160, 100], "keep": "left"})]},
    "path.lineCut": {"title": "Split both shapes along a line", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("path.lineCut", {"from": [20, 40], "to": [300, 140]})]},
    "path.rectCut": {"title": "Crop the circle to a rectangle", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("path.rectCut", {"rect": [180, 50, 50, 80]})]},
    "path.tangentCircle": {"title": "The circles touching three circles (Apollonius)", "calls": [
        ("a", "shape.ellipse", {"x": 92, "y": 72, "width": 40, "height": 40, "appearance": LOOK}),
        ("b", "shape.ellipse", {"x": 182, "y": 60, "width": 52, "height": 52, "appearance": LOOK}),
        ("c", "shape.ellipse", {"x": 148, "y": 128, "width": 24, "height": 24, "appearance": LOOK}),
        ("select.none", {}),
        ("paint.setFill", {"none": True}),
        ("paint.setStroke", {"color": "#E8590C"}),
        ("path.tangentCircle", {"ids": ["$a", "$b", "$c"]})]},
    "path.commonTangents": {"title": "Outer and inner tangents of two circles", "calls": [
        ("a", "shape.ellipse", {"x": 50, "y": 70, "width": 60, "height": 60, "appearance": LOOK}),
        ("b", "shape.ellipse", {"x": 190, "y": 50, "width": 100, "height": 100, "appearance": LOOK}),
        ("path.commonTangents", {"ids": ["$a", "$b"], "centerline": True})]},
    "path.trimAtCrossings": {"title": "Remove the stretch of a line between two crossings", "calls": [
        ("h", "path.create", {"anchors": [{"x": 30, "y": 100}, {"x": 290, "y": 100}], "appearance": LINE}),
        ("u", "path.create", {"anchors": [{"x": 120, "y": 40}, {"x": 120, "y": 160}], "appearance": LINE}),
        ("v", "path.create", {"anchors": [{"x": 200, "y": 40}, {"x": 200, "y": 160}], "appearance": LINE}),
        ("path.trimAtCrossings", {"at": [160, 100]})]},
    "path.crossings": {"title": "Where a bow tie crosses itself", "picture": False, "calls": [
        ("bow", "path.create", {"anchors": [{"x": 60, "y": 40}, {"x": 260, "y": 160}, {"x": 260, "y": 40},
                                            {"x": 60, "y": 160}], "appearance": LINE}),
        ("path.crossings", {"ids": ["$bow"]})]},
}
