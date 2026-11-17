from splinx import draw as sx
from splinx import spell

INK, DIM, RED = "#16143C", "#6B6F86", "#E03131"
LABELS = ["Mean responce time per trail", "Temprature of the the sample (K)"]

with sx.doc("text-spelling", 470, 210):
    ys = [36, 106]
    for s, y in zip(LABELS, ys):
        sx.text(s, 24, y, 13, INK)
    sx.tex(r"$\tau_{\text{relaxtion}} = 1/k_{\text{off}}$", 24, 176, 13, INK)
    issues = spell.check_drawing()                    # Edit › Spelling › Check Spelling…
    rows = {}
    for i in issues:
        rows.setdefault(i["id"], []).append(i)
    for (oid, found), y in zip(rows.items(), ys + [176]):
        line = []
        for i in found:
            if i["source"] == "text":
                text = next(s for s in LABELS if i["word"] in s)
                pre = text.encode()[:i["start"]].decode()   # start/end are byte offsets
                x0 = 24 + sx.textbox(pre, 13)["w"]
                x1 = 24 + sx.textbox(text.encode()[:i["end"]].decode(), 13)["w"]
                xs = [x0 + k * 2.0 for k in range(int((x1 - x0) / 2.0) + 1)]
                sx.polyline([(x, y + 3.2 + (0.9 if k % 2 else -0.9)) for k, x in enumerate(xs)], color=RED, width=0.8)
            if i["kind"] == "repeated":
                line.append(f"“{i['word']}” twice: remove one")
            else:
                sugg = ", ".join(f"{s['word']} ({s['distance']})" for s in i["suggestions"][:3])
                line.append(f"{i['word']} → {sugg}")
        sx.text("   ·   ".join(line), 24, y + 22, 9.5, DIM)
