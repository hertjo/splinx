from splinx import draw as sx

with sx.doc("arranging-video-safe-areas", 640, 360):
    # A 16:9 title card: the title kept inside the title-safe area, the corner mark inside the action-safe area.
    a = sx.safe_areas()
    sx.rect(0, 0, 640, 360, fill="#16143C", stroke=None)
    for key, dash in (("action", [5, 3]), ("title", None)):          # the guides the video rulers show
        x, y, w, h = a[key]
        sx.rect(x, y, w, h, fill=None, stroke="#6B6F86", width=0.8, dash=dash)
    tx, ty, tw, th = a["title"]
    cx, cy = a["center"]
    sx.text("Fourier series", tx, cy - 22, 40, "#FFFFFF")                # above the centre mark
    sx.text("Part 2: convergence at a jump", tx, cy + 32, 18, "#A5B4FC")  # below it
    ax, ay, aw, ah = a["action"]
    sx.circle(ax + aw - 14, ay + ah - 14, 10, fill="#E8590C", stroke=None)  # a channel mark in the corner
    sx.line((cx - 8, cy), (cx + 8, cy), stroke="#6B6F86", width=0.8)
    sx.line((cx, cy - 8), (cx, cy + 8), stroke="#6B6F86", width=0.8)
