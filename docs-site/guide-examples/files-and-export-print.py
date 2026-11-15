import os
from splinx import Session

s = Session()                                        # a headless engine
s.ex("file.new", width=420, height=297, name="poster-panel")
s.ex("document.setup", bleed=9)                      # 9 pt (about 3 mm) of bleed on every side
s.ex("shape.rectangle", x=-9, y=-9, width=438, height=110,
     appearance={"fill": "#3B5BDB", "stroke": None})  # a band that runs into the bleed
s.ex("text.create", x=30, y=62, text="Diffusion on a lattice", size=28, color="#FFFFFF")
s.ex("shape.ellipse", x=300, y=150, width=90, height=90, appearance={"fill": "#E8590C", "stroke": None})

s.ex("print.setup", settings={
    "media": "a3", "orientation": "landscape", "scaling": "none",
    "marks": {"trim": True, "registration": True, "colorBars": True, "pageInfo": True},
    "bleed": {"useDocument": True},
})
job = s.ex("file.print", path=os.path.abspath("poster-print.pdf"))  # a print-ready PDF
print(job["pages"], "page(s),", job["bytes"], "bytes")
