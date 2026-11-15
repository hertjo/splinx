from splinx import draw as sx

# A first figure: if this writes figs/get-started-install.pdf, the package and its engine work.
with sx.doc("get-started-install", 260, 110):
    sx.circle(55, 55, 32, fill="#3B5BDB", stroke=None)
    sx.rect(105, 25, 60, 60, radius=8, fill="#E8590C", stroke=None)
    sx.poly([(195, 85), (225, 25), (255, 85)], closed=True, fill="#2F9E44", stroke=None)
