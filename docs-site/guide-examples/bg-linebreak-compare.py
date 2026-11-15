from splinx import draw as sx

# One paragraph justified to the same measure twice, with the real word widths: on the left by filling each line
# as far as it goes (greedy), on the right by the every-line composer, which minimises the summed demerits of all
# lines. The number after each line is its adjustment ratio r (spaces stretch by r times half their width).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
from splinx.plaintext import textw
S=11.0
TXT=("In justified text every line is set to the same width, and the room left over is spread across its word "
     "spaces. A breaker that fills each line as far as it can and only then looks at the next one is quick, but a "
     "long word that just fails to fit leaves a line full of wide gaps. Choosing all the breaks of the paragraph "
     "together trades a little room on several lines for the loss of one very loose line.")
words=TXT.split(); wid=[textw(w,S) for w in words]; sp=textw("n n",S)-textw("nn",S)
def ratio(i,j,W,last):
    nat=sum(wid[i:j])+sp*(j-i-1); spaces=sp*(j-i-1)
    if nat<W:
        if last: return 0.0
        return (W-nat)/(spaces*0.5) if spaces>0 else float('inf')
    if nat>W: return (W-nat)/(spaces*0.2) if spaces>0 else float('-inf')
    return 0.0
def greedy(W):
    out=[];i=0
    while i<len(words):
        j=i+1
        while j<len(words) and sum(wid[i:j+1])+sp*(j-i)<=W: j+=1
        out.append((i,j)); i=j
    return out
def kp(W,tol):
    n=len(words); best={0:(0.0,None)}  # node per position (single line class per pos is fine for uniform widths)
    nodes=[(0,0.0,None)]; active=[0]
    for e in range(1,n+1):
        last=e==n; keep=[]; cand=None
        for ai in active:
            p,d,_=nodes[ai]; r=ratio(p,e,W,last)
            if r<-1: continue
            keep.append(ai)
            if r>tol: continue
            b=min(100*abs(r)**3,10000) if r!=float('inf') else 10000
            tot=d+(10+b)**2
            if cand is None or tot<cand[0]: cand=(tot,ai)
        active=keep
        if cand: nodes.append((e,cand[0],cand[1])); active.append(len(nodes)-1)
        if not active: return None
    ends=[i for i,nd in enumerate(nodes) if nd[0]==n and nd[2] is not None]
    if not ends: return None
    end=min((i for i,nd in enumerate(nodes) if nd[0]==n and nd[2] is not None), key=lambda i:nodes[i][1])
    br=[];c=end
    while nodes[c][2] is not None: br.append(nodes[c][0]); c=nodes[c][2]
    br=br[::-1]; out=[];i=0
    for b in br: out.append((i,b)); i=b
    return out
def lines_kp(W): return kp(W,1.0) or kp(W,4.0)

W, LEAD = 236.0, 15.0

def column(x0, lines, title, y0=48):
    sx.text(title, x0, 24, 13, DIM)
    for li, (i, j) in enumerate(lines):
        y = y0 + li * LEAD
        last = j == len(words)
        r = ratio(i, j, W, last)
        gap = sp * (1 + (0.5 * r if r > 0 else 0.2 * r))
        x = x0
        for k in range(i, j):
            sx.text(words[k], x, y, S, INK)
            x += wid[k] + gap
        if not last:
            sx.text(f"{r:.2f}", x0 + W + 10, y, 12, ORANGE if r > 1 else DIM)

with sx.doc("bg-linebreak-compare", 640, 200):
    column(16, greedy(W), "line by line (greedy)")
    column(334, lines_kp(W), "whole paragraph (every-line)")
