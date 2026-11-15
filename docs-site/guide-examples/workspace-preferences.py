from splinx import draw as sx

MM = 72 / 25.4                                           # points per millimetre

with sx.doc("workspace-preferences", 85 * MM, 35 * MM):  # one journal column wide
    s = sx.session()
    # The Units category of Preferences: lengths shown and typed in millimetres
    s.ex("prefs.set", values={"unitsGeneral": "millimeters", "unitsStroke": "points"})
    for p in s.ex("prefs.list"):
        if p["category"] == "Units":
            print(f'{p["label"]:<40} {p["value"]}')

    # Commands take points: convert once
    for i, col in enumerate(["#3B5BDB", "#E8590C", "#2B8A3E"]):
        sx.rect((5 + 27 * i) * MM, 5 * MM, 21 * MM, 25 * MM, radius=1.5 * MM, fill=col, stroke=None)
