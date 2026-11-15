from splinx import draw as sx

# Three batches of five calls with stopOnError on (the default). Top: every call succeeds and the batch is one undo
# step. Middle: the third call is refused before it changes anything; the first two keep their effect and the
# batch stops. Bottom: the third call fails partway through an edit; the transaction is rolled back and none of
# the five calls keeps its effect.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, W, G = 200, 46, 8

def row(y, label, states, note, note_col):
    sx.text(label, X0 - 16, y + 13, 13, INK, anchor="right", valign="middle")
    for i, st in enumerate(states):
        x = X0 + i * (W + G)
        if st == "ok":
            sx.rect(x, y, W, 26, radius=3, fill="#EEF1FB", stroke=BLUE, width=1.1)
        elif st == "undone":
            sx.rect(x, y, W, 26, radius=3, fill=None, stroke=BLUE, width=1.1, dash=[3, 2])
        elif st in ("refused", "broke"):
            sx.rect(x, y, W, 26, radius=3, fill="#FDF0E7", stroke=ORANGE, width=1.3)
        else:  # not run
            sx.rect(x, y, W, 26, radius=3, fill=None, stroke="#C9CCDA", width=1.0, dash=[2, 3])
        sx.text(str(i + 1), x + W / 2, y + 13, 13, INK if st != "skip" else DIM, anchor="center", valign="middle")
    sx.text(note, X0 + 5 * (W + G) + 10, y + 13, 13, note_col, valign="middle")

with sx.doc("bg-batch-outcomes", 680, 190):
    row(20, "all succeed", ["ok"] * 5, "completed 5, one undo step", INK)
    row(78, "3 refused", ["ok", "ok", "refused", "skip", "skip"], "completed 3, calls 1 and 2 kept", INK)
    row(136, "3 fails mid-edit", ["undone", "undone", "broke", "skip", "skip"], "rolledBack: nothing kept", ORANGE)
