from splinx import draw as sx

# Eight of the script eases, each as the share of the way (up) against the share of the time (across).
# The grey box is the range from 0 to 1; back, elastic and running_start leave it on purpose.
NAMES = ["smooth", "in", "out", "back", "elastic", "out_bounce", "there_and_back", "running_start"]

with sx.doc("animation-easing", 520, 290):
    for k, name in enumerate(NAMES):
        x0, y0 = 20 + 125 * (k % 4), 30 + 135 * (k // 4)
        w, h = 90, 55
        e = sx.ease(name)                                  # the same function sx.play(..., ease=name) uses
        sx.rect(x0, y0, w, h, fill="#F4F3F8", stroke=None)
        sx.line(x0, y0 + h, x0 + w, y0, stroke="#C9C7D6", width=0.6, dash=[2, 2])   # linear
        pts = [(x0 + w * i / 80, y0 + h - h * e(i / 80)) for i in range(81)]
        sx.polyline(pts, stroke="#3B5BDB", width=1.6)
        sx.text(name, x0 + w / 2, y0 + h + 34, 10, "#16143C", anchor="center")
