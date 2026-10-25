# Examples

Runnable scripts, by pack (see the Packs section of `clients/python/README.md`). The short ones in the pack
folders are the demos of each feature: run them from the app's Script panel to watch them on its timeline, or
with `python examples/<pack>/<name>.py` to write an MP4 into `figs/`. Scripts at the top level are the larger
figures and showcases (several make the README's images).

## core and showcases

- [`maurer_rose.py`](maurer_rose.py): A Maurer rose: the rose r = sin 6θ walked in steps of 71° (the README's click-to-source recording).
- [`readme_figures.py`](readme_figures.py): The README's figures, drawn with Splinx: python examples/readme_figures.py [out_dir] (default docs/images).
- [`readme_hero.py`](readme_hero.py): The README's hero figure: four panels on one artboard (two plots, two 3D figures), drawn with Splinx.
- [`readme_packs.py`](readme_packs.py): The README's grid of packs: one tile per pack of the Python package, each with a small animation drawn by Splinx.
- [`readme_math.py`](readme_math.py): The README's tour of the math pack (`splinx.math`): five panels playing at once, each a few lines of the pack.
- [`readme_banner.py`](readme_banner.py): README banner drawn in Splinx: Hopf fibers, a heat-colored cobordism, an Enneper surface, and a trefoil.

## anim

- [`anim/create_uncreate.py`](anim/create_uncreate.py): Create, Uncreate, Write and Unwrite.
- [`anim/easings.py`](anim/easings.py): Easings: each dot runs the same 2 s with a different easing.
- [`anim/grow.py`](anim/grow.py): Grow, GrowArrow, SpinIn and Shrink.
- [`anim/highlights.py`](anim/highlights.py): Highlights: a passing flash, a wiggle, a burst, broadcast rings, a spotlight and a circled formula.
- [`anim/inset.py`](anim/inset.py): A magnifying inset: a point traces a curve with fine detail; the inset shows the detail enlarged.
- [`anim/layout.py`](anim/layout.py): Layout: a row of cards arranged around the centre, labels placed under them, a tag that follows a moving dot.
- [`anim/plain_text.py`](anim/plain_text.py): Plain text in ordinary fonts: a title written in Inter SemiBold, an anagram morph in Source Serif 4, a line typed in JetBrains Mono.
- [`anim/rotate_scale.py`](anim/rotate_scale.py): Rotate and Scale: a wheel spins at even speed, a square turns about its corner, a disc pulses.
- [`anim/transparent.py`](anim/transparent.py): Transparent video: a lower third exported with an alpha channel as ProRes 4444 (.mov) and VP9 WebM (.webm).
- [`anim/swap_type_speed.py`](anim/swap_type_speed.py): Swap and Cycle trade places on arcs, Type writes a line behind a caret, ChangeSpeed slows a dot mid-way.
- [`anim/z_order.py`](anim/z_order.py): z-order on a dark background: the back card slides out, is raised over the others and slides back on top.
- [`morph_demo.py`](morph_demo.py): Equation morphs, the classic three: python examples/morph_demo.py [out_dir] (default figs).
- [`readme_transitions.py`](readme_transitions.py): The README's transitions animation: python examples/readme_transitions.py [out_dir] [mp4_path]
- [`fourier_portrait.py`](fourier_portrait.py): A portrait drawn by a Fourier series: python examples/fourier_portrait.py photo.png [out_dir] [mp4_path]
- [`fourier_lines.py`](fourier_lines.py): A photo of a person as one closed curve: the line drawing behind examples/fourier_portrait.py.
- [`fourier_explainer.py`](fourier_explainer.py): From a photo to one closed curve to its Fourier series, every step animated:

## plot

- [`plot/matrix_table.py`](plot/matrix_table.py): A matrix product, entry by entry, and a table filled cell by cell.
- [`plot/number_line_polar_implicit.py`](plot/number_line_polar_implicit.py): A number line with a riding dot, a polar grid with a rose, and an implicit curve that changes shape.

## geo

- [`geo/booleans.py`](geo/booleans.py): Booleans: two discs and their union, intersection, difference and exclusion, morphing one into the next.
- [`geo/marks.py`](geo/marks.py): Marks on a derivation: underline, strike out, a backdrop, a blink, on a labelled complex plane.
- [`geo/shapes.py`](geo/shapes.py): Shapes: polygons, a star, a pie of sectors, a ring, arrows with options and angle marks on a triangle.

## three

- [`three/arrows3d.py`](three/arrows3d.py): 3D arrows: a vector field of shaded arrows (shaft and cone, z-buffered) around a sphere, under an orbiting camera.
- [`three/axes3d.py`](three/axes3d.py): 3D axes with ticks (ThreeDAxes): numbered axes with cone tips and an xy grid plane through a sphere with a helix.
- [`three/solids.py`](three/solids.py): Shaded solids seen from an orbiting camera: a sphere, a torus, a cylinder, a cone and a cube.
- [`klein_heat.py`](klein_heat.py): Heat flow on a Klein bottle: a shaded, meshed bottle coloured by the heat kernel from a point source, with a
- [`alexander.py`](alexander.py): The Alexander horned sphere, grown level by level: a wireframe that fills in as the camera dives into the clasps.
- [`readme_cobordism.py`](readme_cobordism.py): A meshed one-to-three cobordism with a finite-element heat field.

## cs

- [`cs/code_block.py`](cs/code_block.py): A code block typed character by character, then its result drawn beside it.
- [`cs/graph_layouts.py`](cs/graph_layouts.py): A graph drawn vertex by vertex, then laid out as a circle, a tree and back to its springs.

## physics

- [`physics/phase_flow.py`](physics/phase_flow.py): Stream lines of a damped oscillator's phase plane, and a flow running along them.

## chem

- [`chem/caffeine.py`](chem/caffeine.py): Caffeine, ball and stick, turning once in six seconds (a seamless loop); its nitrogens haloed.
- [`chem/caffeine_2d_to_3d.py`](chem/caffeine_2d_to_3d.py): Caffeine's skeletal formula unfolds into the 3D molecule, which then turns once.
- [`chem/sn2_to_3d.py`](chem/sn2_to_3d.py): The SN2 textbook reaction plays, then the scheme it ends on unfolds into 3D without a cut: methanol and bromide turn in place.
- [`chem/protein_cartoon.py`](chem/protein_cartoon.py): Ubiquitin (PDB 1UBQ) built as a cartoon from the N terminus to the C terminus, turning once, then its translucent surface fading in.
- [`chem/protein_pocket.py`](chem/protein_pocket.py): HIV-1 protease (PDB 1HSG) grown by chain, then a flight into its binding pocket: indinavir in ball and stick, the pocket as sticks, both catalytic Asp25 lit and labelled, an orbit.
- [`chem/protein_folding.py`](chem/protein_folding.py): Protein G B1 (PDB 1PGA) folding from a random coil in a Cα structure-based model (`chem.fold`): the cartoon forms over a faint native ghost while backbone hydrogen bonds snap in, native contacts light up (flashing with the contact map), buried hydrophobics glow and water is pushed out; a time remap slows down through the transition state, the fold glows as it locks in, and the closing shot colours each residue by when it settled (the folding nucleus).
- [`chem/folding_funnel.py`](chem/folding_funnel.py): the same folding beside its energy surface in 3D: the run's energies smoothed over (Q, RMSD) on 3D axes (not a free-energy surface), the path it took, and the state now as a glowing ball rolling down while the camera orbits.

## math

- [`math/fplot_poles.py`](math/fplot_poles.py): Adaptive function plots with clean cuts: tan x, 1/x and sin(1/x), drawn left to right on the dark palette.
- [`math/linear_map.py`](math/linear_map.py): A linear map of the plane: the grid bends under [[2, 1], [1, 1]] with î, ĵ and the unit cell (area det = 1), a rigid quarter turn composes on top, a reflection turns the cell violet, then home.
- [`math/eigen_probe.py`](math/eigen_probe.py): Eigenvectors, seen: a ring of unit vectors and their images under a shear (one line survives), a symmetric matrix (two, stretched 3 and 1) and a rotation (none).
- [`math/matvec_basis.py`](math/matvec_basis.py): A matrix times a vector built column by column, tip to tail, then a change of basis played as B, A, B⁻¹.
- [`math/space3d.py`](math/space3d.py): A linear map of space: the unit cube shears into a parallelepiped, stretches, and a reflection turns it inside out (violet) while the camera swings round.
- [`math/matrix_plane.py`](math/matrix_plane.py): A matrix that drives the plane: its entries tick from the identity to a shear, a stretch and a rotation while the grid follows live; a lit column glows its basis vector.
- [`math/gauss_jordan.py`](math/gauss_jordan.py): Gauss–Jordan step by step: [A | I], row operations with their arithmetic shown, pivots lit, A⁻¹ sliding out, then transposed.
- [`math/products_determinants.py`](math/products_determinants.py): A matrix product entry by entry, then determinants: the 2×2 cross rule, Sarrus' diagonals and a cofactor expansion with each minor lit.
- [`math/factorizations.py`](math/factorizations.py): A = P D P⁻¹ and A = U Σ Vᵀ told on the plane, each factor lit while it acts; the unit circle becomes the ellipse of singular values.
- [`math/conformal_grid.py`](math/conformal_grid.py): A conformal grid: z^(1+u) fans the plane open and closes it at z², right-angle marks stay square except at 0, where the angle doubles; then 1/z, cut cleanly at the pole.
- [`math/domain_coloring.py`](math/domain_coloring.py): A phase portrait in motion: a simple and a double zero swirl about each other as a coefficient goes round a circle; modulus lines |f| = 2^k on top.
- [`math/domain_vector.py`](math/domain_vector.py): One function as a raster and as crisp vector phase sectors side by side, then its phase net (isochromatic rays and modulus lines at right angles) over the raster.
- [`math/riemann_sphere.py`](math/riemann_sphere.py): The plane lifts onto the Riemann sphere along its projection rays, its grid lines becoming circles through ∞; then a loxodromic Möbius flow spirals from −1 into 1.
- [`math/contour_integral.py`](math/contour_integral.py): A contour integral traced: I(s) runs from 0 to 2πi·Res as the circle round i is walked; sliding the circle down, the value jumps by 2πi·Res each time it sweeps over a pole.
- [`math/riemann_z_squared.py`](math/riemann_z_squared.py): The complex analysis flagship: the grid bends under z² (the angle at 0 doubles), its phase colouring fades in, the plane lifts onto the Riemann sphere along its projection rays, an orbit shows the colour loop twice round 0 and ∞, and a contour picks up the residue of e^z/z².
- [`math/secant_tangent.py`](math/secant_tangent.py): A secant turns into the tangent as h → 0 and slides along the curve; then ε shrinks, the computed δ follows, and a lens zooms in as the graph straightens.
- [`math/taylor_poles.py`](math/taylor_poles.py): Taylor polynomials of 1/(1 + x²) fail beyond |x| = 1; the complex plane shows the poles at ±i on the unit circle, T_n's colouring settling inside the disc and swirling outside, the equation following by matching glyphs.
- [`math/ftc_darboux.py`](math/ftc_darboux.py): Lower and upper Darboux sums close in on the area as every cell splits in two; then the signed area from 0 to x is traced as F(x), its tangent always of slope f(x).
- [`math/series_sums.py`](math/series_sums.py): 1/2 + 1/4 + … fills a square while partial sums hop along number lines to 1 and, swinging back and forth, to ln 2; then 1/4 + 1/16 + … shares the square in three colours.
- [`math/gradient_langevin.py`](math/gradient_langevin.py): Dots slide down a two-well landscape along −∇f across its level sets; then Langevin particles follow the score of a Gaussian mixture into its modes, beside the density as a surface with lifted contours.

## math.prob

- [`math/prob/gaussian_ring.py`](math/prob/gaussian_ring.py): The 8-Gaussian ring as vector iso-bands with 3000 samples on top; the ring turns and breathes and the samples move with it coherently.
- [`math/prob/exact_matching.py`](math/prob/exact_matching.py): A Gaussian cloud matched exactly to a ring (the assignment problem, re-solved as the ring turns and slides over it), with W₂ live.
- [`math/prob/mccann.py`](math/prob/mccann.py): A crescent flows into a ring: the exact plan's coupling lines grow, then McCann's displacement interpolation moves every point straight, never crossing.
- [`math/prob/sinkhorn_anneal.py`](math/prob/sinkhorn_anneal.py): Sinkhorn's annealing between two 1D histograms: the plan's matrix sharpens into the exact staircase while the Kantorovich gaps close and the cost falls to W₂² (a slider sets the final ε).
- [`math/prob/quantiles.py`](math/prob/quantiles.py): OT on a line is sorting: quantile functions, the area between them is W₁, and their mix is the displacement interpolation.
- [`math/prob/gaussian_brenier.py`](math/prob/gaussian_brenier.py): A Gaussian pushed onto another by a stretch-and-turn A versus the Brenier map (cost W₂²), then an exact empirical plan landing where the map sends each sample.
- [`math/prob/beckmann_graph.py`](math/prob/beckmann_graph.py): Beckmann's problem on a network: the optimal flux (widths ∝ |J|, chevrons), packets of mass on its routes, conservation and Σ w|J| = W₁ checked; then the entropic flux, spread and dearer.
- [`math/prob/dirichlet_ternary.py`](math/prob/dirichlet_ternary.py): Dirichlet(α) on a ternary plot as vector bands: concentrated, uniform at α = 1, pushed to the edges and corners for α < 1, then lopsided.
- [`math/prob/simplex_3d.py`](math/prob/simplex_3d.py): The tetrahedron Δ³ turning while the slice {p₄ = c} sweeps up through Dirichlet samples, then the prism Δ² × Δ¹ with its product skeleton.
- [`math/prob/coarse_to_fine.py`](math/prob/coarse_to_fine.py): Coarse-to-fine Beckmann transport on the duoprism Δ² × Δ² (nine words, three clusters): prior particles follow the exact autonomous field, entering a cluster's word triangle before resolving a word, beside the per-level posterior entropy and commitment times.
- [`math/prob/fisher_rao.py`](math/prob/fisher_rao.py): The ternary grid bends into the Fisher–Rao grid; the straight mixture path against the Fisher–Rao geodesic, and the square-root lift onto the sphere's octant (arc = Fisher–Rao, chord = Hellinger).
- [`math/prob/categorical_diffusion.py`](math/prob/categorical_diffusion.py): Wright–Fisher particles relax to Dir(α); an absorbing chain slides distributions over three tokens into the mask vertex of Δ³; the Dirichlet flow-matching path concentrates on the vertices.
- [`math/prob/forward_noising.py`](math/prob/forward_noising.py): Two moons noised under a variance-preserving and a variance-exploding schedule side by side, exact marginals as bands under coherent particles.
- [`math/prob/reverse_generation.py`](math/prob/reverse_generation.py): The same noise draws carried back to two moons by the reverse SDE (jittery) and the probability-flow ODE (smooth), over the exact marginals and score arrows; both split the mass alike.
- [`math/prob/reflow.py`](math/prob/reflow.py): Flow matching to the 8-Gaussian ring bends its paths; two rounds of rectification (with a kernel velocity, approximate) straighten them while the path energy falls towards W₂².
- [`math/prob/schrodinger_bridge.py`](math/prob/schrodinger_bridge.py): The Schrödinger bridge tightens into the OT plan and straight paths as σ falls; then the I2SB toy restores degraded observations by short bridges to exact posterior draws, against long paths from noise.
- [`math/prob/flagship_mit.py`](math/prob/flagship_mit.py): Flagship, noise and back: a spiral melts under VP noise, returns by the reverse SDE and the probability-flow ODE from the same draws, then flow matching with independent against optimal-transport pairs (straighter is cheaper).
- [`math/prob/flagship_dartmouth.py`](math/prob/flagship_dartmouth.py): Flagship, transport on simplices: Dirichlet laws, the Fisher–Rao geodesic, the exact coarse-to-fine Beckmann flow on the prism and on the duoprism of nine words, the interpolant committing at t*₁ then t*₂.
- [`math/prob/flagship_eth.py`](math/prob/flagship_eth.py): Flagship, restoring from a degraded observation: an I2SB toy's short bridges against long paths from noise, then the Schrödinger bridge tightening into the OT plan (inset coupling matrix).
