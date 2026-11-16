from splinx import draw as sx

# The Transformer encoder–decoder (File › Import TikZ… › Examples), compiled with LaTeX and placed as one group.
# Its plain labels come in as editable type in LaTeX's font, its maths as live equations.
TRANSFORMER = sx.tikz_examples()["transformer"]

with sx.doc("files-and-export-tikz", 600, 380):
    fig = sx.tikz(TRANSFORMER, 14, 14, w=420)          # top-left corner at (14, 14), 420 pt wide
    labels = fig.result["labels"]                      # what became of the figure's labels
    sx.text("Imported from TikZ", 452, 170, 11, weight="bold")
    sx.text(f"{labels['text']} labels as editable type", 452, 190, 9.5, color=sx.MUTED)
    sx.text(f"{labels['equations']} live equations", 452, 205, 9.5, color=sx.MUTED)
