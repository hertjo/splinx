from splinx import draw as sx

with sx.doc("3d-perspective-two-point", 480, 300):
    s = sx.session()
    s.ex("perspective.grid.preset", kind=2)               # a two-point grid fitted to the page
    g = s.ex("perspective.grid.get")["grid"]
    cx, horizon = g["origin"][0], g["horizon"]            # the corner line and the eye level

    def wall(plane, x0, x1, top, bottom, fill):
        """A rectangle on a plane between page x0 and x1; top and bottom are its heights on the corner line."""
        vx = g["vpLeft"] if plane == "left" else g["vpRight"]
        y = lambda x, y0: horizon + (y0 - horizon) * (x - vx) / (cx - vx)    # a line to the vanishing point
        # attaching keeps the corners of the flat rectangle's bounds: top left and bottom right
        r = s.ex("shape.rectangle", x=x0, y=y(x0, top), width=x1 - x0, height=y(x1, bottom) - y(x0, top),
                 appearance={"fill": fill, "stroke": "#16143C", "width": 1})
        s.ex("perspective.attach", ids=[r["id"]], plane=plane)

    wall("left", 120, cx, 60, 234, "#DDEFFA")            # two walls meeting at the corner
    wall("right", cx, 380, 60, 234, "#A5D8FF")
    for top in (80, 140):                                 # two rows of windows
        for x0 in (135, 180):
            wall("left", x0, x0 + 30, top, top + 40, "#3B5BDB")
        for x0 in (255, 305):
            wall("right", x0, x0 + 30, top, top + 40, "#3B5BDB")
    wall("left", 220, 236, 196, 234, "#E8862A")          # a door
