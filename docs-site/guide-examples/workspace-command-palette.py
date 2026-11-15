from splinx import draw as sx

with sx.doc("workspace-command-palette", 320, 120):
    s = sx.session()

    # What the palette searches: every command, with its menu path, shortcut and parameters
    for c in s.call("engine.commands"):
        if "distribute" in c["label"].lower():
            print(c["id"], "|", " › ".join(c["menu"] + [c["label"]]), "|", c["params"][:60])

    # Run commands with parameters, several as one undo step
    s.ex("command.batch", label="Three markers", commands=[
        {"command": "shape.ellipse", "params": {"x": 30, "y": 40, "width": 40, "height": 40,
                                                "appearance": {"fill": "#3B5BDB", "stroke": None}}},
        {"command": "shape.ellipse", "params": {"x": 110, "y": 25, "width": 40, "height": 40,
                                                "appearance": {"fill": "#E8590C", "stroke": None}}},
        {"command": "shape.ellipse", "params": {"x": 250, "y": 55, "width": 40, "height": 40,
                                                "appearance": {"fill": "#2B8A3E", "stroke": None}}},
        {"command": "select.all", "params": {}},
        {"command": "object.align", "params": {"vertical": "center"}},
        {"command": "object.distribute", "params": {"horizontal": "center"}},
    ])
