from splinx import draw as sx

BODY = ("Cells were imaged every two minutes for six hours. Nuclei closer than four micrometres were merged "
        "before tracking, and tracks shorter than ten frames were discarded. Speeds are the mean of each track. "
        "Treated cells moved more slowly but turned as often.")

with sx.doc("text-text-flow-footnotes", 470, 175):
    s = sx.session()
    t = s.ex("text.create", x=20, y=20, text=BODY, size=10, color="#16143C", area={"width": 300, "height": 140})["id"]
    # Type › Insert Footnote… at the caret: numbered marks, the notes at the foot of the frame
    s.ex("text.insertFootnote", id=t, at=BODY.index(" Speeds"), note="About 3 % of all tracks.")
    s.ex("text.insertFootnote", id=t, at=BODY.index(" Nuclei"), note="Spinning-disk confocal, 20× objective.")
    sx.rect(340, 20, 110, 140, fill="#EEF1F8", stroke=None)
