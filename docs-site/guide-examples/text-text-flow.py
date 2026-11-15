from splinx import draw as sx

WORDS = ("Cells were imaged every two minutes for six hours at 37 degrees. Each field was segmented, "
         "and nuclei closer than four micrometres were merged before tracking. Tracks shorter than ten "
         "frames were discarded, leaving 412 cells over three repeats. Speeds are given as the mean of "
         "each track, and the error bars show the standard error across repeats. Cells on the edge of a "
         "field were kept only while their centre stayed inside it, so that a cell leaving the field did "
         "not end its track with a jump. Turning angles were measured between steps of four frames, which "
         "averages out the jitter of the segmentation without hiding real turns. The persistence time was "
         "fitted to the mean squared displacement of each repeat, and the three fits agree within their "
         "errors. Treated cells moved more slowly but turned as often, which points to a change in speed "
         "rather than in steering.")

with sx.doc("text-text-flow", 470, 165):
    s = sx.session()
    # two columns threaded into one story: the text fills the left frame, then flows on into the right one
    left = s.ex("text.create", x=20, y=20, text=WORDS, size=9, color="#16143C", area={"width": 200, "height": 125})
    right = s.ex("text.create", x=250, y=20, text="", size=9, color="#16143C", area={"width": 200, "height": 125})
    s.ex("select.set", ids=[left["id"], right["id"]])
    s.ex("text.thread.create")                        # Type › Threaded Text › Create
    # a figure over the right column, with the text wrapped around it
    disc = sx.circle(350, 72, 28, fill="#DDE6FF", stroke="#3B5BDB", width=1.4)
    s.ex("select.set", ids=[disc.id])
    s.ex("object.textWrap.make", offset=8)            # Object › Text Wrap › Make
    s.ex("select.none")
