from splinx import draw as sx

STEPS = "Prepare the sample\n\tThaw on ice\n\tSpin down briefly\nLoad the gel\nRun at 120 V\n\tCheck the ladder"
NOTES = "Keep reagents cold\n\tEnzymes on ice\nLabel every tube\nRecord the lot numbers"

with sx.doc("text-styles-lists", 470, 170):
    s = sx.session()
    a = s.ex("text.create", x=20, y=30, text=STEPS, size=11, color="#16143C", area={"width": 210, "height": 130})["id"]
    s.ex("text.list.set", ids=[a], kind="number", numbers=["1.", "a)", "i."])   # Paragraph panel › Numbered list
    b = s.ex("text.create", x=250, y=30, text=NOTES, size=11, color="#16143C", area={"width": 200, "height": 130})["id"]
    s.ex("text.list.set", ids=[b], kind="bullet")                              # Paragraph panel › Bulleted list
    for t in (a, b):
        s.ex("text.setFormat", ids=[t], spaceAfter=3)
