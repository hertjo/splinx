from splinx import draw as sx

# (a) The range selector's six shapes over the whole text, made visible by the engine's own text animator: each
# letter is raised 22 pt times its selection, so the line of letters traces the profile. (b) A type-on: the same
# animator (letters after `start` transparent and 12 pt low, a soft edge one letter wide) with start at 0, 28, 66,
# 84 and 100 % of the 16 letters: at 28, 66 and 84 the range edge crosses a letter, which is half faded and half risen.
INK, DIM, BLUE = "#16143C", "#6B6F86", "#3B5BDB"
WORD = "selectionprofile"

with sx.doc("bg-text-selectors", 700, 330):
    s = sx.session()
    sx.text("(a)", 20, 24, 13, INK)
    for row, shape in enumerate(("square", "rampUp", "rampDown", "triangle", "round", "smooth")):
        y = 70 + 46 * row
        sx.line(110, y + 2, 300, y + 2, stroke="#E7E9F4", width=0.8)
        t = s.ex("text.create", x=112, y=y, text=WORD, size=18, color=BLUE)["id"]
        params = {"shape": shape, "y": -22}
        if shape == "square":
            params.update(start=25, end=75)
        s.ex("effect.apply", effect="type.animate", ids=[t], params=params)
        sx.text(shape, 100, y, 11, DIM, anchor="right")
    sx.text("square: start 25 %, end 75 %", 205, 322, 10, DIM, anchor="center")

    sx.text("(b)", 380, 24, 13, INK)
    for row, start in enumerate((0, 28, 66, 84, 100)):
        y = 78 + 52 * row
        sx.line(420, y + 4, 600, y + 4, stroke="#E7E9F4", width=0.8)
        t = s.ex("text.create", x=420, y=y, text="Gradient descent", size=20, color=INK)["id"]
        s.ex("effect.apply", effect="type.animate", ids=[t],
             params={"start": start, "opacity": 0, "y": 12, "smoothness": 100})
        sx.text(f"start {start} %", 690, y, 10, DIM, anchor="right")
