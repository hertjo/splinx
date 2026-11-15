from splinx import draw as sx

with sx.doc("reference-python-api", 360, 200):
    # the drawing API: shapes, LaTeX labels, layout
    sx.circle(100, 95, 55, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
    sx.tex(r"$x^2 + y^2 = r^2$", 100, 178, 12, anchor="center")

    # the engine underneath: any command, with its parameters as keywords
    s = sx.session()
    star = s.ex("shape.star", cx=260, cy=95, radius1=55, radius2=24, points=5,
                appearance={"fill": "#FFE8CC", "stroke": "#E8590C", "width": 1.5})
    s.ex("object.rotate", angle=18, ids=[star["id"]])
    sx.tex(r"\texttt{shape.star}", 260, 178, 12, anchor="center")
