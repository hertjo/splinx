//! Starting points for TikZ figures: clean, well-made snippets in Splinx's colours (File › Import
//! TikZ… › Examples, `sx.tikz_example`, the docs). Each compiles as it is.

/// One example: its id, its label and its code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TikzExample {
    pub id: &'static str,
    pub label: &'static str,
    pub code: &'static str,
}

/// The examples, in menu order.
pub const EXAMPLES: &[TikzExample] = &[
    TikzExample {
        id: "transformer",
        label: "Transformer (encoder–decoder)",
        code: r#"\definecolor{ink}{HTML}{16143C}
\definecolor{blockfill}{HTML}{EEF1FB}\definecolor{blockline}{HTML}{C9CCDA}
\definecolor{attnfill}{HTML}{E4E7FF}\definecolor{attnline}{HTML}{7C8CFF}
\definecolor{normfill}{HTML}{F5F5FA}\definecolor{normline}{HTML}{6B6F86}
\definecolor{fffill}{HTML}{FDF0E7}\definecolor{ffline}{HTML}{E8590C}
\definecolor{embfill}{HTML}{E6F4FD}\definecolor{embline}{HTML}{1EAAF3}
\begin{tikzpicture}[font=\sffamily\small, color=ink, >={Stealth[length=5pt]},
  layer/.style={draw, rounded corners=3pt, line width=0.8pt, minimum width=41mm, text=ink},
  attn/.style={layer, draw=attnline, fill=attnfill, minimum height=7.5mm},
  norm/.style={layer, draw=normline, fill=normfill, minimum height=5mm},
  ff/.style={layer, draw=ffline, fill=fffill, minimum height=7mm},
  emb/.style={layer, draw=embline, fill=embfill, minimum height=6mm},
  block/.style={draw=blockline, fill=blockfill, rounded corners=8pt, line width=0.8pt},
  flow/.style={->, line width=0.7pt},
  sum/.style={circle, draw, fill=white, line width=0.7pt, inner sep=0pt, minimum size=4.2mm},
  pe/.style={circle, draw, fill=white, line width=0.7pt, minimum size=5.6mm}]
  \def\dx{6.6}
  % The two stacks, behind everything.
  \draw[block] (-2.6,3.2) rectangle (2.6,7.3);
  \draw[block] (\dx-2.6,1.2) rectangle (\dx+2.6,7.3);
  \node at (-3.1,5.25) {$N\times$};
  \node at (\dx+3.1,4.25) {$N\times$};
  % Encoder.
  \node[emb]  (ein)  at (0,-0.4) {Input Embedding};
  \node[below=1mm] at (ein.south) {Inputs};
  \node[sum]  (esum) at (0,0.6) {};
  \draw (esum.north) -- (esum.south) (esum.west) -- (esum.east);
  \node[pe]   (epe)  at (-1.0,0.6) {};
  \draw[shift={(epe.center)}, line width=0.6pt] plot[domain=-0.18:0.18, samples=30, smooth] (\x, {0.09*sin(\x*17.45 r)});
  \node[anchor=east] at (-1.4,0.78) {Positional};
  \node[anchor=east] at (-1.4,0.42) {Encoding};
  \node[attn] (emha) at (0,4.1)  {Multi-Head Attention};
  \node[norm] (en1)  at (0,4.85) {Add \& Norm};
  \node[ff]   (eff)  at (0,5.85) {Feed Forward};
  \node[norm] (en2)  at (0,6.75) {Add \& Norm};
  \draw[flow] (ein.north) -- (esum.south);
  \draw[flow] (epe.east) -- (esum.west);
  \draw[line width=0.7pt] (esum.north) -- (0,3.4);
  \draw[flow] (0,3.4) -- (emha.south);
  \draw[flow] (0,3.4) -| ([xshift=-9mm]emha.south);
  \draw[flow] (0,3.4) -| ([xshift=9mm]emha.south);
  \draw[flow] (0,3.4) -- (-2.3,3.4) |- (en1.west);
  \draw[flow] (emha.north) -- (en1.south);
  \draw[line width=0.7pt] (en1.north) -- (0,5.3);
  \draw[flow] (0,5.3) -- (eff.south);
  \draw[flow] (0,5.3) -- (-2.3,5.3) |- (en2.west);
  \draw[flow] (eff.north) -- (en2.south);
  % Decoder.
  \node[emb]  (din)  at (\dx,-0.4) {Output Embedding};
  \node[below=1mm] at (din.south) {Outputs (shifted right)};
  \node[sum]  (dsum) at (\dx,0.6) {};
  \draw (dsum.north) -- (dsum.south) (dsum.west) -- (dsum.east);
  \node[pe]   (dpe)  at (\dx+1.0,0.6) {};
  \draw[shift={(dpe.center)}, line width=0.6pt] plot[domain=-0.18:0.18, samples=30, smooth] (\x, {0.09*sin(\x*17.45 r)});
  \node[anchor=west] at (\dx+1.4,0.78) {Positional};
  \node[anchor=west] at (\dx+1.4,0.42) {Encoding};
  \node[attn] (dmm)  at (\dx,2.0)  {Masked Multi-Head Attention};
  \node[norm] (dn1)  at (\dx,2.8)  {Add \& Norm};
  \node[attn] (dmha) at (\dx,4.1)  {Multi-Head Attention};
  \node[norm] (dn2)  at (\dx,4.85) {Add \& Norm};
  \node[ff]   (dff)  at (\dx,5.85) {Feed Forward};
  \node[norm] (dn3)  at (\dx,6.75) {Add \& Norm};
  \node[emb]  (lin)  at (\dx,7.95) {Linear};
  \node[attn, minimum height=6mm] (soft) at (\dx,8.85) {Softmax};
  \node (prob) at (\dx,9.75) {Output Probabilities};
  \draw[flow] (din.north) -- (dsum.south);
  \draw[flow] (dpe.west) -- (dsum.east);
  \draw[line width=0.7pt] (dsum.north) -- (\dx,1.4);
  \draw[flow] (\dx,1.4) -- (dmm.south);
  \draw[flow] (\dx,1.4) -| ([xshift=-9mm]dmm.south);
  \draw[flow] (\dx,1.4) -| ([xshift=9mm]dmm.south);
  \draw[flow] (\dx,1.4) -- (\dx+2.3,1.4) |- (dn1.east);
  \draw[flow] (dmm.north) -- (dn1.south);
  \draw[line width=0.7pt] (dn1.north) -- (\dx,3.3);
  \draw[flow] (\dx,3.3) -| ([xshift=9mm]dmha.south);
  \draw[flow] (\dx,3.3) -- (\dx+2.3,3.3) |- (dn2.east);
  \draw[flow] (dmha.north) -- (dn2.south);
  \draw[line width=0.7pt] (dn2.north) -- (\dx,5.3);
  \draw[flow] (\dx,5.3) -- (dff.south);
  \draw[flow] (\dx,5.3) -- (\dx+2.3,5.3) |- (dn3.east);
  \draw[flow] (dff.north) -- (dn3.south);
  \draw[flow] (dn3.north) -- (lin.south);
  \draw[flow] (lin.north) -- (soft.south);
  \draw[flow] (soft.north) -- (prob.south);
  % The encoder's output feeds two of the decoder's attention inputs.
  \draw[line width=0.7pt] (en2.north) -- (0,7.65) -| (3.3,3.55);
  \draw[flow] (3.3,3.55) -| ([xshift=-9mm]dmha.south);
  \draw[flow] ([xshift=-9mm]dmha.south |- 0,3.55) -| (dmha.south);
\end{tikzpicture}"#,
    },
    TikzExample {
        id: "function",
        label: "Axes with a function plot",
        code: r#"\definecolor{ink}{HTML}{16143C}
\definecolor{accent}{HTML}{7C8CFF}
\definecolor{accentfill}{HTML}{E4E7FF}
\definecolor{warm}{HTML}{E8590C}
\definecolor{warmfill}{HTML}{FDF0E7}
\definecolor{sky}{HTML}{1EAAF3}
\definecolor{skyfill}{HTML}{E6F4FD}
\begin{tikzpicture}[>=Stealth, color=ink, font=\small]
  \draw[step=0.5, line width=0.3pt, draw=accentfill] (-2.2,-1.2) grid (2.2,2.2);
  \draw[->, thick] (-2.4,0) -- (2.6,0) node[right] {$x$};
  \draw[->, thick] (0,-1.4) -- (0,2.6) node[above] {$y$};
  \foreach \t in {-2,-1,1,2} \draw (\t,2pt) -- (\t,-2pt) node[below] {$\t$};
  \foreach \t in {-1,1,2} \draw (2pt,\t) -- (-2pt,\t) node[left] {$\t$};
  \draw[accent, very thick, domain=-1.58:1.58, samples=80, smooth] plot (\x, {\x*\x - 0.5});
  \draw[warm, very thick, domain=-2.2:2.2, samples=100, smooth] plot (\x, {sin(\x r)});
  \node[accent, left] at (-1.65,1.95) {$f(x) = x^2 - \tfrac{1}{2}$};
  \node[warm, right] at (2.2,0.8) {$\sin x$};
\end{tikzpicture}"#,
    },
    TikzExample {
        id: "pgfplots",
        label: "Plot with a legend (pgfplots)",
        code: r#"\definecolor{ink}{HTML}{16143C}
\definecolor{accent}{HTML}{7C8CFF}
\definecolor{accentfill}{HTML}{E4E7FF}
\definecolor{warm}{HTML}{E8590C}
\definecolor{warmfill}{HTML}{FDF0E7}
\definecolor{sky}{HTML}{1EAAF3}
\definecolor{skyfill}{HTML}{E6F4FD}
\begin{tikzpicture}
\begin{axis}[width=8cm, height=5.5cm, axis lines=left, xmin=0, xmax=10, ymin=0, ymax=3.4,
  xlabel={Epoch}, ylabel={Loss}, legend pos=north east, legend cell align=left,
  grid=major, grid style={line width=0.2pt, draw=accentfill},
  every axis plot/.append style={very thick}, axis line style={draw=ink}, tick style={draw=ink}]
\addplot[color=accent, domain=0:10, samples=60] {2.4*exp(-0.45*x) + 0.2};
\addlegendentry{Training}
\addplot[color=warm, dashed, domain=0:10, samples=60] {2.4*exp(-0.32*x) + 0.45};
\addlegendentry{Validation}
\end{axis}
\end{tikzpicture}"#,
    },
    TikzExample {
        id: "tikzcd",
        label: "Commutative diagram (tikz-cd)",
        code: r#"\begin{tikzcd}[row sep=large, column sep=large]
A \arrow[r, "f"] \arrow[d, "g"'] & B \arrow[d, "h"] \\
C \arrow[r, "k"'] \arrow[ur, dashed, "\varphi" description] & D
\end{tikzcd}"#,
    },
    TikzExample {
        id: "flowchart",
        label: "Flowchart",
        code: r#"\definecolor{ink}{HTML}{16143C}
\definecolor{accent}{HTML}{7C8CFF}
\definecolor{accentfill}{HTML}{E4E7FF}
\definecolor{warm}{HTML}{E8590C}
\definecolor{warmfill}{HTML}{FDF0E7}
\definecolor{sky}{HTML}{1EAAF3}
\definecolor{skyfill}{HTML}{E6F4FD}
\begin{tikzpicture}[node distance=8mm and 14mm, font=\sffamily\small, >=Stealth, color=ink,
  box/.style={rectangle, rounded corners=3pt, draw=accent, fill=accentfill, line width=0.8pt, minimum width=28mm, minimum height=8mm},
  check/.style={diamond, aspect=2.2, draw=warm, fill=warmfill, line width=0.8pt, inner sep=1.5pt},
  ends/.style={rectangle, rounded corners=4mm, draw=ink, fill=white, line width=0.8pt, minimum width=24mm, minimum height=7mm},
  flow/.style={->, line width=0.7pt}]
  \node[ends] (start) {Start};
  \node[box, below=of start] (load) {Load data};
  \node[check, below=of load] (valid) {Valid?};
  \node[box, right=of valid] (clean) {Clean data};
  \node[box, below=of valid] (train) {Train model};
  \node[ends, below=of train] (done) {Done};
  \draw[flow] (start) -- (load);
  \draw[flow] (load) -- (valid);
  \draw[flow] (valid) -- node[right] {yes} (train);
  \draw[flow] (valid) -- node[above] {no} (clean);
  \draw[flow] (clean) |- (load);
  \draw[flow] (train) -- (done);
\end{tikzpicture}"#,
    },
    TikzExample {
        id: "network",
        label: "Neural network",
        code: r#"\definecolor{ink}{HTML}{16143C}
\definecolor{accent}{HTML}{7C8CFF}
\definecolor{accentfill}{HTML}{E4E7FF}
\definecolor{warm}{HTML}{E8590C}
\definecolor{warmfill}{HTML}{FDF0E7}
\definecolor{sky}{HTML}{1EAAF3}
\definecolor{skyfill}{HTML}{E6F4FD}
\begin{tikzpicture}[x=2.2cm, y=1.1cm, >=Stealth, color=ink, font=\small,
  neuron/.style={circle, draw, line width=0.8pt, minimum size=7mm, inner sep=0pt},
  input/.style={neuron, draw=sky, fill=skyfill},
  hidden/.style={neuron, draw=accent, fill=accentfill},
  output/.style={neuron, draw=warm, fill=warmfill}]
  \foreach \i in {1,...,3} \node[input] (I\i) at (0,-\i) {$x_\i$};
  \foreach \j in {1,...,4} \node[hidden] (H\j) at (1,-\j+0.5) {$h_\j$};
  \foreach \k in {1,2} \node[output] (O\k) at (2,-\k-0.5) {$y_\k$};
  \foreach \i in {1,...,3} \foreach \j in {1,...,4} \draw[->, draw=ink!45] (I\i) -- (H\j);
  \foreach \j in {1,...,4} \foreach \k in {1,2} \draw[->, draw=ink!45] (H\j) -- (O\k);
  \node[font=\sffamily\small] at (0,0) {Input};
  \node[font=\sffamily\small] at (1,0.5) {Hidden};
  \node[font=\sffamily\small] at (2,-0.5) {Output};
\end{tikzpicture}"#,
    },
    TikzExample {
        id: "cube",
        label: "3D cube and axes",
        code: r#"\definecolor{ink}{HTML}{16143C}
\definecolor{accent}{HTML}{7C8CFF}
\definecolor{accentfill}{HTML}{E4E7FF}
\definecolor{warm}{HTML}{E8590C}
\definecolor{warmfill}{HTML}{FDF0E7}
\definecolor{sky}{HTML}{1EAAF3}
\definecolor{skyfill}{HTML}{E6F4FD}
\begin{tikzpicture}[x={(-0.6cm,-0.42cm)}, y={(1cm,0cm)}, z={(0cm,1cm)}, >=Stealth, line join=round, color=ink]
  \draw[->, thick] (0,0,0) -- (3.2,0,0) node[below left] {$x$};
  \draw[->, thick] (0,0,0) -- (0,3.2,0) node[right] {$y$};
  \draw[->, thick] (0,0,0) -- (0,0,3.0) node[above] {$z$};
  \draw[dashed, draw=ink!40] (0,0,0) -- (2,0,0) (0,0,0) -- (0,2,0) (0,0,0) -- (0,0,2);
  \filldraw[fill=accentfill, line width=0.8pt] (0,0,2) -- (2,0,2) -- (2,2,2) -- (0,2,2) -- cycle;
  \filldraw[fill=skyfill, line width=0.8pt] (2,0,0) -- (2,2,0) -- (2,2,2) -- (2,0,2) -- cycle;
  \filldraw[fill=warmfill, line width=0.8pt] (0,2,0) -- (2,2,0) -- (2,2,2) -- (0,2,2) -- cycle;
  \fill[ink] (2,2,2) circle (1.5pt) node[anchor=south west, inner sep=3pt] {$(2,2,2)$};
\end{tikzpicture}"#,
    },
    TikzExample {
        id: "circuit",
        label: "RC circuit (circuitikz)",
        code: r#"\definecolor{ink}{HTML}{16143C}
\definecolor{accent}{HTML}{7C8CFF}
\definecolor{accentfill}{HTML}{E4E7FF}
\definecolor{warm}{HTML}{E8590C}
\definecolor{warmfill}{HTML}{FDF0E7}
\definecolor{sky}{HTML}{1EAAF3}
\definecolor{skyfill}{HTML}{E6F4FD}
\begin{circuitikz}[american, line width=0.8pt, color=ink]
  \draw (0,0) to[V, l=$V_s$] (0,3)
        to[R, l=$R$, -*] (3,3)
        to[C, l=$C$, -*] (3,0) -- (0,0);
  \draw (3,3) to[short, -o] (5,3) node[right] {$v_\mathrm{out}$};
  \draw (3,0) to[short, -o] (5,0);
\end{circuitikz}"#,
    },
];

/// The example `id` names.
pub fn example(id: &str) -> Option<&'static TikzExample> {
    EXAMPLES.iter().find(|e| e.id == id)
}
