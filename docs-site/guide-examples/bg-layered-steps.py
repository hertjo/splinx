from splinx import draw as sx

# Splinx's layered layout (a line-by-line port of crates/doc/src/autolayout.rs) on a small graph, in three steps:
# layers by longest path with a point on the long edge, the first depth-first order; the order after the
# barycentre sweeps; and the positions after packing each layer towards its neighbours' mean.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
LONG = 8.0
LONG=8.0
def acyclic(n,edges):
    out=[[] for _ in range(n)]
    for a,b in edges: out[a].append(b)
    state=[0]*n; back=set()
    for root in range(n):
        if state[root]: continue
        stack=[[root,0]]; state[root]=1
        while stack:
            v,i=stack[-1]
            if i<len(out[v]):
                stack[-1][1]+=1; w=out[v][i]
                if state[w]==0: state[w]=1; stack.append([w,0])
                elif state[w]==1: back.add((v,w))
            else: state[v]=2; stack.pop()
    return [(b,a) if (a,b) in back else (a,b) for a,b in edges]
def ranks(n,edges):
    indeg=[0]*n; out=[[] for _ in range(n)]
    for a,b in edges: out[a].append(b); indeg[b]+=1
    rank=[0]*n; q=[v for v in range(n) if indeg[v]==0]
    while q:
        v=q.pop(0)
        for w in out[v]:
            rank[w]=max(rank[w],rank[v]+1); indeg[w]-=1
            if indeg[w]==0: q.append(w)
    return rank
def pack(order,w,want,weight,gap):
    off=[0.0]*len(order)
    for i in range(1,len(order)): off[i]=off[i-1]+w[order[i-1]]/2+gap+w[order[i]]/2
    pools=[]
    for i in range(len(order)):
        k=weight[order[i]]; pools.append([(want[i]-off[i])*k,k,1])
        while len(pools)>=2 and pools[-2][0]/pools[-2][1]>pools[-1][0]/pools[-1][1]:
            s1,k1,c1=pools.pop(); s0,k0,c0=pools.pop(); pools.append([s0+s1,k0+k1,c0+c1])
    out=[]
    for s,k,c in pools:
        for _ in range(c): out.append(s/k+off[len(out)])
    return out
def layered(sizes,edges,gap=40,layer_gap=60,stages=None):
    n=len(sizes); dag=acyclic(n,edges); rank=ranks(n,dag)
    w=[s[0] for s in sizes]; links=[]; chain=[None]*n
    for a,b in dag:
        prev=a
        for r in range(rank[a]+1,rank[b]):
            v=len(w); w.append(0.0); rank.append(r); chain.append((a,b)); links.append((prev,v)); prev=v
        links.append((prev,b))
    m=len(w); L=max(rank)+1
    up=[[] for _ in range(m)]; down=[[] for _ in range(m)]
    for a,b in links: down[a].append(b); up[b].append(a)
    layers=[[] for _ in range(L)]; seen=[False]*m
    def visit(root):
        st=[root]
        while st:
            v=st.pop()
            if seen[v]: continue
            seen[v]=True; layers[rank[v]].append(v); st.extend(reversed(down[v]))
    for v in range(m):
        if not up[v]: visit(v)
    for v in range(m): visit(v)
    def crossings(layers):
        pos=[0]*m
        for l in layers:
            for i,v in enumerate(l): pos[v]=i
        t=0
        for l in layers:
            es=[(pos[v],pos[u]) for v in l for u in down[v]]
            for i in range(len(es)):
                for j in range(i+1,len(es)):
                    a,b=es[i],es[j]
                    if (a[0]<b[0] and a[1]>b[1]) or (a[0]>b[0] and a[1]<b[1]): t+=1
        return t
    if stages is not None: stages['initial']=([list(l) for l in layers],crossings(layers))
    best=[list(l) for l in layers]; bx=crossings(layers)
    for sweep in range(16):
        dn=sweep%2==0
        order=list(range(1,L)) if dn else list(range(L-2,-1,-1))
        for l in order:
            pos=[0.0]*m; near=l-1 if dn else l+1
            for i,v in enumerate(layers[near]): pos[v]=i
            keyed=[]
            for i,v in enumerate(layers[l]):
                nb=up[v] if dn else down[v]
                b=i if not nb else sum(pos[u] for u in nb)/len(nb)
                keyed.append((b,i,v))
            keyed.sort(key=lambda k:(k[0],k[1])); layers[l]=[k[2] for k in keyed]
        x=crossings(layers)
        if x<bx: bx=x; best=[list(l) for l in layers]
    layers=best
    if stages is not None: stages['ordered']=([list(l) for l in layers],bx)
    tall=[max([sizes[v][1] for v in l if v<n],default=0) for l in layers]
    depth=[0.0]*L
    for l in range(1,L): depth[l]=depth[l-1]+tall[l-1]/2+layer_gap+tall[l]/2
    weight=[LONG if c else 1.0 for c in chain]
    x=[0.0]*m
    for l in layers:
        xs=pack(l,w,[0.0]*len(l),weight,gap)
        for v,xv in zip(l,xs): x[v]=xv
    if stages is not None: stages['packed']=list(x)
    for sweep in range(48):
        dn=sweep%2==0
        order=list(range(1,L)) if dn else list(range(L-2,-1,-1))
        for l in order:
            want=[]
            for v in layers[l]:
                nb=up[v]+down[v] if sweep>=8 else (up[v] if dn else down[v])
                k=lambda u:LONG if (chain[u] or chain[v]) else 1.0
                tot=sum(k(u) for u in nb)
                want.append(x[v] if not nb else sum(k(u)*x[u] for u in nb)/tot)
            xs=pack(layers[l],w,want,weight,gap)
            for v,xv in zip(layers[l],xs): x[v]=xv
    return x,[depth[r] for r in rank],layers,links,rank,chain

E = [(0, 2), (0, 3), (0, 4), (0, 5), (1, 3), (2, 5), (2, 6), (2, 7), (3, 5), (5, 8), (6, 8)]
NAMES = "abcdefghi"
BW, BH = 30, 20
st = {}
x, y, layers, links, rank, chain = layered([(BW, BH)] * 9, E, gap=22, layer_gap=40, stages=st)
n = 9

def draw_panel(px, pos, title, crossings):
    # pos: node -> (x, y) in the panel
    for a, b in links:
        (xa, ya), (xb, yb) = pos[a], pos[b]
        ya2 = ya + (BH / 2 if a < n else 0)
        yb2 = yb - (BH / 2 if b < n else 0)
        long_ = chain[a] is not None or chain[b] is not None
        sx.line(xa, ya2, xb, yb2, stroke=ORANGE if long_ else DIM, width=1.0)
    for v, (vx, vy) in pos.items():
        if v < n:
            sx.rect(vx - BW / 2, vy - BH / 2, BW, BH, radius=3, fill="#EEF1FB", stroke=BLUE, width=1.0)
            sx.text(NAMES[v], vx, vy + 5.5, 16, INK, anchor="center")
        else:
            sx.poly([(vx + 3.2 * c, vy + 3.2 * s) for c, s in
                     [(1, 0), (0.71, 0.71), (0, 1), (-0.71, 0.71), (-1, 0), (-0.71, -0.71), (0, -1), (0.71, -0.71)]],
                    closed=True, fill="#FDF0E7", stroke=ORANGE, width=1.0)
    sx.text(title, px, 258, 16, INK, anchor="center")
    sx.text(f"{crossings} crossings", px, 280, 16, DIM, anchor="center")

Y0 = 28
def slots(order_layers, cx):
    pos = {}
    for l, layer in enumerate(order_layers):
        k = len(layer)
        for i, v in enumerate(layer):
            pos[v] = (cx + (i - (k - 1) / 2) * 46, Y0 + l * 64)
    return pos

with sx.doc("bg-layered-steps", 660, 290):
    draw_panel(110, slots(st["initial"][0], 110), "layers, first order", st["initial"][1])
    draw_panel(330, slots(st["ordered"][0], 330), "after barycentre sweeps", st["ordered"][1])
    xs = [x[v] for v in range(len(x))]
    mid = (min(xs) + max(xs)) / 2
    pos = {v: (550 + (x[v] - mid), Y0 + rank[v] * 64) for v in range(len(x))}
    draw_panel(550, pos, "packed towards neighbours", st["ordered"][1])
