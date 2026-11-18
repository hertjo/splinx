from splinx import draw as sx

# feTurbulence as the app's filter interpreter computes it: the red channel of the noise shown in grey, over the
# same square, for fractal noise with one to four octaves and for turbulence with four. Base frequency 0.035 per pt,
# seed 2, the user space starting at each square's corner (so all five show the same noise); every octave doubles the
# frequency and halves the amplitude.
INK, DIM = "#16143C", "#6B6F86"
P, GAP, TOP = 122, 20, 40
GREY = '<feColorMatrix type="matrix" values="1 0 0 0 0  1 0 0 0 0  1 0 0 0 0  0 0 0 0 1"/>'
CASES = [("fractalNoise", 1), ("fractalNoise", 2), ("fractalNoise", 3), ("fractalNoise", 4), ("turbulence", 4)]

W = 5 * P + 4 * GAP + 40
with sx.doc("bg-svgfilter-turbulence", W, 222):
    for k, (kind, n) in enumerate(CASES):
        x0 = 20 + k * (P + GAP)
        xml = (f'<filter id="t{k}" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB">'
               f'<feTurbulence type="{kind}" baseFrequency="0.035" numOctaves="{n}" seed="2"/>{GREY}</filter>')
        sx.rect(x0, TOP, P, P, fill="#FFFFFF", stroke=None, effects=[sx.svg_filter(f"t{k}", xml=xml, origin=(x0, TOP))])
        sx.rect(x0, TOP, P, P, fill=None, stroke="#C9CCDA", width=1.2)
        title = "fractal noise" if kind == "fractalNoise" else "turbulence"
        sx.text(title, x0 + P / 2, TOP - 13, 12.5, INK, anchor="center")
        sx.tex(f"$n = {n}$", x0 + P / 2, TOP + P + 28, 14, INK, anchor="center")
