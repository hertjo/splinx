from splinx import draw as sx

# Numbering in reading order, set by the engine. Left: three text objects on one artboard, read top to bottom by
# their top-left corners (the order marked), each with its citation as the numeric style prints it. Right: the
# keys in reading order, a citation's keys in the order they were given; each work is numbered at its first
# occurrence (n is its rank by first citation), and a citation's numbers are sorted, with a run of three or more
# collapsed into a range.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
REFS = r"""
@misc{ho2020, author = {Ho, Jonathan and Jain, Ajay and Abbeel, Pieter},
  title = {Denoising Diffusion Probabilistic Models}, year = 2020, eprint = {2006.11239}, archivePrefix = {arXiv}}
@misc{song2021, author = {Song, Yang and Sohl-Dickstein, Jascha and Kingma, Diederik P. and Kumar, Abhishek and
  Ermon, Stefano and Poole, Ben}, title = {Score-Based Generative Modeling through Stochastic Differential Equations},
  year = 2021, eprint = {2011.13456}, archivePrefix = {arXiv}}
@misc{karras2022, author = {Karras, Tero and Aittala, Miika and Aila, Timo and Laine, Samuli},
  title = {Elucidating the Design Space of Diffusion-Based Generative Models}, year = 2022, eprint = {2206.00364},
  archivePrefix = {arXiv}}
@article{jumper2021, author = {Jumper, John and Evans, Richard and Pritzel, Alexander and Hassabis, Demis},
  title = {Highly accurate protein structure prediction with {AlphaFold}}, journal = {Nature},
  year = 2021, volume = 596, pages = {583--589}, doi = {10.1038/s41586-021-03819-2}}
@article{watson2023, author = {Watson, Joseph L. and Juergens, David and Bennett, Nathaniel R. and Baker, David},
  title = {De novo design of protein structure and function with {RFdiffusion}}, journal = {Nature},
  year = 2023, volume = 620, pages = {1089--1100}, doi = {10.1038/s41586-023-06415-8}}
"""
# (x, y, text, keys): created in this order, which is not the reading order
OBJECTS = [
    (44, 88, "Faster samplers need far fewer steps.", ["karras2022", "song2021", "jumper2021"]),
    (44, 146, "All of these build on one idea.", ["ho2020", "song2021", "karras2022", "watson2023"]),
    (172, 44, "Denoising learns to reverse noise.", ["ho2020"]),
]
AB = (20, 20, 282, 164)
FONT, SIZE, TW = "Source Serif 4", 11, 116

with sx.doc("bg-cite-order", 660, 204):
    s = sx.session()
    s.ex("bib.import", text=REFS)
    s.ex("bib.setStyle", style="numeric")
    sx.rect(*AB, fill=None, stroke=FAINT, width=0.8)
    ids = {}
    for x, y, text, keys in OBJECTS:
        t = s.ex("text.create", x=x, y=y, text=text, size=SIZE, font=FONT, color=INK, area={"width": TW, "height": 34})
        s.ex("text.insertCitation", id=t["id"], keys=keys, at=len(text) - 1)
        ids[(x, y)] = t["id"]
    # what the engine printed in each object
    printed = {n["id"]: n.get("text", "") for n in s.ex("document.inspect")["layers"][0]["children"]}
    order = sorted(OBJECTS, key=lambda o: (o[1], o[0]))
    M = [(x - 13, y + 7) for x, y, _, _ in order]           # the order marks, at the left of each top-left corner (the sort key)
    for k, (x, y, _, _) in enumerate(order):
        if k:
            (ax, ay), (bx, by) = M[k - 1], M[k]
            d = ((bx - ax) ** 2 + (by - ay) ** 2) ** 0.5
            u = ((bx - ax) / d, (by - ay) / d)
            sx.arrow((ax + 9 * u[0], ay + 9 * u[1]), (bx - 9 * u[0], by - 9 * u[1]), col=DIM, w=0.7, head=3.5,
                     dash=[3, 2])
        sx.circle(*M[k], 6.5, fill=ORANGE, stroke=None)
        sx.text(str(k + 1), *M[k], 9, "#FFFFFF", anchor="center", valign="middle")

    # the keys in reading order, grouped by citation
    names = {"ho2020": "Ho", "song2021": "Song", "karras2022": "Karras", "jumper2021": "Jumper", "watson2023": "Watson"}
    seq = [(ci, key) for ci, o in enumerate(order) for key in o[3]]
    X0, CW, Y0 = 346, 36, 76
    n, x = {}, X0
    sx.tex("$i$", X0 - 12, Y0 - 30, 12, DIM, anchor="right")
    sx.tex("$k_i$", X0 - 12, Y0, 12, DIM, anchor="right", valign="middle")
    sx.tex("$n$", X0 - 12, Y0 + 30, 12, DIM, anchor="right")
    for i, (ci, key) in enumerate(seq):
        if i and ci != seq[i - 1][0]:
            x += 10
        first = key not in n
        if first:
            n[key] = len(n) + 1
        sx.tex(f"${i + 1}$", x + CW / 2, Y0 - 30, 11, DIM, anchor="center")
        sx.rect(x + 1, Y0 - 11, CW - 2, 22, radius=2, fill="#EEF1FB" if first else "#FFFFFF",
                stroke=BLUE if first else FAINT, width=0.7)
        sx.text(names[key], x + CW / 2, Y0, 8.5, INK if first else DIM, anchor="center", valign="middle")
        if first:
            sx.tex(f"${n[key]}$", x + CW / 2, Y0 + 30, 12, BLUE, anchor="center")
        x += CW
    # what each citation prints
    x = X0
    for ci, o in enumerate(order):
        w = CW * len(o[3])
        sx.line(x + 2, Y0 + 44, x + w - 2, Y0 + 44, stroke=DIM, width=0.7)
        sx.tex(f"$c_{ci + 1}$", x + w / 2, Y0 + 62, 12, INK, anchor="center")
        label = printed[ids[(o[0], o[1])]]
        sx.text(label[label.rindex("["):label.rindex("]") + 1], x + w / 2, Y0 + 84, 11, DIM, anchor="center",
                font=FONT)
        x += w + 10
