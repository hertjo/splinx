from splinx import draw as sx
from splinx.client import Session

# A narration line said in 3 s, then re-voiced slower (4.5 s). Two dots should rise when the narrator says "tool"
# and "answers". (a) Keys at the first take's times stay where they are; (b) expressions written against the word
# markers, since('tool') and since('answers'), follow the new take. Everything is evaluated by the engine.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#D9D7E2"
TEXT = "The agent calls a tool, waits, and then it answers."
CUES = (("tool", BLUE), ("answers", ORANGE))
T1 = 5.0


def run(take, keyed_at):
    s = Session()
    try:
        s.ex("file.new", width=100, height=100)
        s.ex("narration.add", text=TEXT)
        line = s.ex("narration.list")["lines"][0]["id"]
        s.ex("anim.marker.fromNarration", lengths={str(line): take})
        words = s.ex("anim.marker.list", words=True)["markers"]
        curves = {}
        for word, _ in CUES:
            d = s.ex("shape.ellipse", x=0, y=0, width=10, height=10)["id"]
            if keyed_at:
                at = keyed_at[word]
                s.ex("anim.setKey", ids=[d], prop="y", t=at, value=0, ease="smooth")
                s.ex("anim.setKey", ids=[d], prop="y", t=at + 0.5, value=-1)
            else:
                s.ex("anim.setExpression", ids=[d], prop="y", expr=f"-smoothstep(0, 0.5, since('{word}'))")
            curves[word] = [(k / 60, -s.ex("anim.valueAt", id=d, prop="y", t=k / 60)) for k in range(int(T1 * 60) + 1)]
        return words, curves
    finally:
        s.close()


first, _ = run(3.0, None)
keyed_at = {w: next(m["t"] for m in first if m["name"] == w) for w, _ in CUES}
panels = [("(a) keys at the first take's times", *run(4.5, keyed_at)), ("(b) since(word): follows the narration", *run(4.5, None))]

X0, W = 40, 600
X = lambda t: X0 + W * t / T1
with sx.doc("bg-marker-follow", 700, 340):
    for i, (title, words, curves) in enumerate(panels):
        oy = 20 + 155 * i
        sx.text(title, X0, oy + 10, 12, INK)
        # the re-voiced line's words, as markers
        for k, m in enumerate(words):
            hit = next((c for w, c in CUES if w == m["name"]), None)
            sx.line(X(m["t"]), oy + 44, X(m["t"]), oy + 52, stroke=hit or PALE, width=1.2 if hit else 0.8)
            sx.text(m["name"], X(m["t"]), oy + 40 - 11 * (k % 2), 9, hit or DIM)
        base, top = oy + 128, oy + 72
        sx.line(X(0), base, X(T1), base, stroke=INK, width=0.8)
        for s_ in range(int(T1) + 1):
            sx.text(f"{s_} s", X(s_), base + 14, 9, DIM, anchor="center")
        for (word, col) in CUES:
            pts = curves[word]
            sx.poly([(X(t), base - (base - top) * v * (0.55 if word == "tool" else 1.0)) for t, v in pts], stroke=col, width=1.6)
