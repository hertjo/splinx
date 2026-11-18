from splinx import draw as sx

INK, DIM = "#16143C", "#6B6F86"

with sx.doc("text-touch-type", 420, 200):
    s = sx.session()
    s.ex("text.create", x=60, y=70, text="Splinx", size=44, color=INK)
    t = s.ex("text.create", x=60, y=160, text="Splinx", size=44, color="#3B5BDB")["id"]
    # Touch Type: the i lifted, the n made larger, the x turned (one text object throughout)
    s.ex("type.touch", id=t, index=3, dy=-10)
    s.ex("type.touch", id=t, index=4, scaleX=1.25, scaleY=1.25)
    s.ex("type.touch", id=t, index=5, rotate=-25, dx=4)
    s.ex("select.none")
    sx.text("as typed", 330, 64, 10, DIM)
    sx.text("after Touch Type", 330, 154, 10, DIM)
