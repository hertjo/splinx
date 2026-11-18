from splinx import draw as sx
from splinx import spell

INK, DIM, RED = "#16143C", "#6B6F86", "#C92A2A"

with sx.doc("text-spelling", 520, 230):
    s = sx.session()
    # three labels as text objects, one of them an equation with a text part
    s.ex("text.create", x=24, y=40, text="Mean responce time per trail", size=15, color=INK)
    s.ex("text.create", x=24, y=110, text="Temprature of the the sample (K)", size=15, color=INK)
    s.ex("equation.create", latex=r"$\tau_{\text{relaxtion}} = 1/k_{\text{off}}$", x=24, y=180, size=15)
    s.ex("select.none")
    rows = {40: [], 110: [], 180: []}
    for i in spell.check_drawing(suggestions=3):          # Edit › Spelling › Check Spelling…
        y = 180 if i["source"] == "equation" else (40 if "trail" in i["context"] or "responce" in i["context"] else 110)
        if i["kind"] == "repeated":
            rows[y].append(f"“{i['word']}” twice → remove one")
        else:
            rows[y].append(i["word"] + " → " + ", ".join(f"{g['word']} ({g['distance']})" for g in i["suggestions"]))
    for y, notes in rows.items():
        sx.text("     ".join(notes), 24, y + 22, 10, RED)
    sx.text("suggestion (edit distance)", 496, 222, 9, DIM, anchor="right")
