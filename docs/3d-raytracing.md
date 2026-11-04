# Ray-traced 3D rendering: design and plan

Status: in progress (branch `three/raytrace`). This page is the plan; it is updated as each part lands.

## Goal

A second way to draw every live 3D solid and scene: **ray traced**. It gives real shadows (soft, from area lights,
cast between solids and onto the floor or wall), real reflections (metal), real refraction (glass, water and
jelly bend and tint what is behind them, with Fresnel and absorption), soft light bouncing between surfaces, and
textures (`maps`) sampled on the surface. It is as close as we can get to a photograph of the solid.

The vector mode stays the default and stays as it is: it is editable, exact at any zoom and tiny in a PDF. Ray
tracing is chosen per solid or scene (`render: "raytraced"`) and gives pixels.

Principles, as everywhere in Splinx:

- **Never lag.** The canvas shows a first, noisy frame at once and refines it over the next frames while the
  view is still. Turning a solid restarts the refinement from a cheap preview. Rendering runs on every core.
- **Deterministic.** The same document gives the same pixels on every machine and every run: a seeded
  low-discrepancy sampler, no time or thread-order dependence. Exports are reproducible.
- **Same look.** The ray tracer reads the same camera, lights, materials and colours as the vector mode. Switching
  modes changes the realism, not the composition.
- **Pure and portable.** The core is plain Rust maths with no I/O and no platform code, so the desktop app, the
  web build, the CLI, the exporters and Python all render alike on macOS, Windows and Linux. Threads are
  `std::thread::scope` (a single thread on wasm32).

## Where the code goes

| Part | Crate and file | What it does |
|---|---|---|
| Ray tracer core | `crates/three/src/trace/` (module of `splinx-three`) | everything that is maths: BVH, rays, materials as BSDFs, lights, sampler, integrator, film |
| ↳ `bvh.rs` | | triangles to a binned-SAH bounding volume hierarchy; closest hit and any hit |
| ↳ `sampler.rs` | | deterministic per pixel, sample and dimension (hashed, Owen-scrambled R2) |
| ↳ `scene.rs` | | `TraceScene`: the solids' triangles in a shared space, each with shading normals, UVs, a material and a colour; built from `Mesh`es |
| ↳ `view.rs` | | the camera as rays: the exact inverse of `Projector` (orthographic or perspective), so a pixel's ray lands where the vector mode draws the face |
| ↳ `light.rs` | | the `Lighting` presets as lights with a size (soft shadows) and an environment (the sky and floor the vector mode's `environment` already sketches) |
| ↳ `bsdf.rs` | | plastic (diffuse + GGX coat), matte, metal (GGX conductor tinted by the colour), glass and water (smooth dielectrics, IOR 1.5 / 1.33, Beer absorption from the colour), jelly (rough dielectric with strong absorption and scattering) |
| ↳ `integrator.rs` | | a path tracer: next-event estimation with multiple importance sampling, Russian roulette, a bounce limit |
| ↳ `film.rs` | | progressive accumulation (linear, premultiplied f32), tone mapping matched to the vector colours, sRGB, alpha (transparent background) |
| ↳ `texture.rs` | | `maps` art rasterised once per island into textures (even-odd, anti-aliased) and sampled at a hit's UV |
| 3D effect → ray scene | `crates/effects/src/three/trace.rs` (`three.rs` becomes `three/mod.rs` with the existing code; it is already long) | `trace_scene(node)`: the solid or scene's meshes, camera, lights and materials, from the same `build` / `scene_members` / `view` the vector mode uses; the BVH cached per mesh signature like the solids are |
| Canvas drawing | `crates/render/src/trace.rs` | a ray-traced object drawn at device resolution: only its visible pixels, refined frame by frame within a time budget; the accumulation kept per (scene signature, view); `FrameStats::refining` tells the canvas to draw again |
| Canvas loop | `crates/ui-egui/src/canvas.rs` | while the last frame was refining, repaint (a `refine` count in the canvas key) |
| Export | `crates/effects/src/bake.rs` | a ray-traced object becomes an image in the exported copy (PDF, SVG, EPS, clipboard), rendered to convergence at the document's raster effects resolution (Effect › Document Raster Effects Settings, at least 150 ppi) |
| Options and UI | effect catalog (`crates/effects/src/lib.rs`), 3D panel (`crates/ui-egui/src/panels/three_d.rs`) | `render: "vector"\|"raytraced"`, `quality: "draft"\|"good"\|"best"`, `bounces`; a Render toggle, a Quality menu and progress in the panel |
| Script and agent | `clients/python/splinx/three/live.py`, `crates/engine/src/agent/skills/splinx-3d.md` | the new options on `sx.extrude` and friends; the skill says when ray tracing is worth its pixels |

## Parts, one PR each

1. **Core: geometry and light.** `trace/` with the BVH, sampler, camera rays, lights with soft shadows, plastic and
   matte, film and threads. Tests check the BVH against brute force, determinism, that the camera matches
   `Projector` exactly, and energy conservation (a white furnace). A bench shows the bunny at 800×800 px.
2. **Materials.** Metal, glass, water and jelly as physical BSDFs, and the environment.
3. **In the app.** The effect option, the canvas's progressive drawing, the refinement loop and export as an
   image.
4. **Scenes and textures.** Shared scenes (solids shadowing one another, the floor and wall planes) and `maps`
   sampled as textures.
5. **UI, script and agent.** The 3D panel controls, Python options and agent docs.
6. **Speed and polish.** An edge-aware denoiser, adaptive sampling and a wider BVH where profiling says so.

## Numbers to hold

- First frame of a turning solid on the canvas: within the frame budget (about 16 ms at preview resolution).
- The bunny (8000 triangles) at 800×800 px: 1 sample per pixel well under 50 ms on 4 threads.
- Export at 300 ppi: converged and deterministic.

## On the GPU

`crates/gpu` (`splinx-gpu`) runs the same path tracer in a compute shader (`trace.wgsl`, wgpu: Metal, Vulkan,
DirectX 12), step for step as `integrator.rs`, in single precision. `trace::flat` lays a scene, its lights and view out
as flat arrays (no GPU code in `splinx-three`, so the web build is unchanged); the kernel writes per-pixel sums that
`Film::add_sums` adds to the same film, so tone mapping and the denoiser are shared.

- **What it renders:** every opaque material, glass, water and jelly (smooth or frosted, absorbing, nested by
  priority), vertex colours, suns, the sky and softboxes or an environment (importance sampled), glowing solids (MIS),
  the lens, and fog and smoke (free flights, Henyey–Greenstein scattering, equiangular sampling of glowing solids:
  light shafts and glows in haze; smoke's density marched as on the CPU; the parameters go with each pass). Scenes with caustics, dispersion, translucency,
  surface detail, maps or a shadow catcher go to the CPU (`flat::supported`), as does a machine without a usable GPU.
- **Exports, when asked:** by default the CPU renders exports, the reference, bit for bit the same everywhere. With
  `SPLINX_GPU_EXPORT=1` the headless engine (`splinx-cli`, and so `render_video` and `turntable`) registers the GPU
  too (`trace::set_gpu_exports`): an export's samples go to it in calls of about 0.4 s each (timed as they go, so no
  call keeps the GPU long at 4K and the film isn't read back after every sample), within noise of the CPU's pixels
  and many times faster. Exports render up to 16 million pixels per solid (the canvas 3 million), so a 4K frame isn't
  coarser.
- **On the canvas:** the app registers `splinx_gpu::Accel` (`trace::set_accelerator`); `crates/render/src/trace.rs`
  asks it first while refining (progressive only), as many samples a call as fit the frame budget, and renders on the
  CPU when it says no. A scene's arrays are uploaded once and kept while the view turns (the suns, which turn with
  it, are sent each pass); its measured cost per sample sets how coarse a turning view renders, so on the GPU a turn
  stays sharper. `SPLINX_NO_GPU=1` turns it off.
- **Traversal, two ways:** where the GPU has ray tracing hardware and wgpu offers it (its experimental ray queries:
  Apple silicon's Metal, recent Vulkan and DirectX 12 GPUs), rays are traced by it (`walk_rq.wgsl`: one acceleration
  structure of the scene's triangles in their order, so a hit's primitive index is the triangle's). The only `unsafe`
  in Splinx opts into those experimental features, in `crates/gpu` alone; if they are missing or any step fails, the
  kernel walks its own hierarchy in software (`walk_bvh.wgsl`: both children's boxes in each 64-byte node, leaves
  tested from their parent, the stack in threadgroup memory). `SPLINX_GPU_SOFTWARE=1` forces the software walk. A
  shadow ray through see-through solids is one walk in any order: going in at t₁ and out at t₂ of a body absorbing a
  passes exp(−a (t₂ − t₁)) = exp(a t₁) · exp(−a t₂), one factor per surface (exact for bodies apart).
- **Numbers** (Apple M5, 880 × 560 px, 45k triangles, plastic, metal, glass, frosted glass and a glowing ball;
  `cargo run --release -p splinx-gpu --example bench`): a full path sample (3 bounces, MIS) takes 5.6 ms with the ray
  tracing hardware, **71× all CPU cores together** (about 180 samples a pixel a second); 88 ms with the software walk
  (4×). Opaque scenes render the same pixels either way; with glass the hardware's shadows come out about 0.3 % darker.

## The maths

Everything below is what the code in `crates/three/src/trace/` computes, written out. Vectors are bold
($\mathbf{n}$ a unit normal, $\boldsymbol{\omega}$ a unit direction), $\langle \mathbf{a}, \mathbf{b} \rangle$ is the
dot product, and all colours are linear light per channel (R, G, B) unless they say sRGB.

### 1. What a pixel shows: the rendering equation

The light leaving a surface point $\mathbf{x}$ towards the eye, $\boldsymbol{\omega}_o$, is the light arriving from
every direction $\boldsymbol{\omega}_i$ of the hemisphere $\Omega$ above it, weighted by how the material scatters it
(the BSDF $f$) and by the cosine of the angle of arrival (light at a grazing angle spreads over more surface):

$$
L_o(\mathbf{x}, \boldsymbol{\omega}_o) = \int_{\Omega} f(\mathbf{x}, \boldsymbol{\omega}_i, \boldsymbol{\omega}_o)\,
L_i(\mathbf{x}, \boldsymbol{\omega}_i)\, \langle \mathbf{n}, \boldsymbol{\omega}_i \rangle \, d\boldsymbol{\omega}_i
$$

$L_i$ is itself the $L_o$ of whatever the ray from $\mathbf{x}$ in direction $\boldsymbol{\omega}_i$ meets first, so
the equation is recursive. A pixel's value is the average of $L_o$ over the pixel's area.

### 2. Monte Carlo: estimating the integral by sampling

No closed form exists, so we estimate it. Pick a direction $\boldsymbol{\omega}_i$ at random with probability density
$p(\boldsymbol{\omega}_i)$; then

$$
\hat{L}_o = \frac{f(\boldsymbol{\omega}_i, \boldsymbol{\omega}_o)\, L_i(\boldsymbol{\omega}_i)\,
\langle \mathbf{n}, \boldsymbol{\omega}_i \rangle}{p(\boldsymbol{\omega}_i)}
$$

has the right average ($\mathbb{E}[\hat{L}_o] = L_o$). Averaging $N$ such samples, the noise (standard deviation)
falls as $1/\sqrt{N}$: four times the samples, half the noise. That is why the canvas refines progressively.

Following one sampled direction per bounce gives a **path**. Along it we keep the **throughput**
$\boldsymbol{\beta}$, the product of the factors so far:

$$
\boldsymbol{\beta}_{k+1} = \boldsymbol{\beta}_k \cdot \frac{f\, \langle \mathbf{n}, \boldsymbol{\omega}_i \rangle}{p(\boldsymbol{\omega}_i)}
$$

(`Sample::weight` in `bsdf.rs` is exactly that fraction).

### 3. The camera: a ray for each point of the art plane

The vector drawing projects a point $\mathbf{p}$ of the solid with the camera's rotation $M$ (rows: the view's axes)
about the centre $\mathbf{c}$:

$$
\mathbf{q} = M(\mathbf{p} - \mathbf{c}), \qquad
\text{screen} = \mathbf{c}_{xy} + s\,\mathbf{q}_{xy}, \qquad
s = \begin{cases} 1 & \text{orthographic} \\ \dfrac{d}{d - q_z} & \text{perspective, eye at distance } d \end{cases}
$$

with $d = \dfrac{\text{size}/2}{\tan(\text{fov}/2)} + \dfrac{\text{size}}{2}$. The ray tracer inverts it. $M$ is a
rotation, so $M^{-1} = M^{\top}$. For a screen point $(x, y)$, in view space:

- orthographic: origin $(x - c_x,\; y - c_y,\; 2\,\text{size})$, direction $(0, 0, -1)$;
- perspective: origin $(0, 0, d)$ (the eye), direction
  $\dfrac{(x - c_x,\; y - c_y,\; -d)}{\lVert (x - c_x,\; y - c_y,\; -d) \rVert}$.

Both are taken back into the scene's space with $\mathbf{o} = \mathbf{c} + M^{\top}\mathbf{o}_{\text{view}}$ and
$\boldsymbol{\omega} = M^{\top}\boldsymbol{\omega}_{\text{view}}$. The perspective ray passes through
$(x - c_x, y - c_y, 0)$ at $q_z = 0$, where $s = 1$, so it meets the surface exactly where the vector drawing paints
it (a test checks this to $10^{-6}$).

Each sample's ray goes through a random point of its pixel (the first sample pair, `pair(0)`), which anti-aliases
edges for free.

### 4. Finding what a ray hits

**Ray–triangle (Möller–Trumbore).** A point on ray $\mathbf{o} + t\boldsymbol{\omega}$ equals a point of triangle
$(\mathbf{v}_0, \mathbf{v}_1, \mathbf{v}_2)$ when

$$
\mathbf{o} + t\boldsymbol{\omega} = (1 - u - v)\,\mathbf{v}_0 + u\,\mathbf{v}_1 + v\,\mathbf{v}_2 .
$$

With $\mathbf{e}_1 = \mathbf{v}_1 - \mathbf{v}_0$, $\mathbf{e}_2 = \mathbf{v}_2 - \mathbf{v}_0$, $\mathbf{s} = \mathbf{o} - \mathbf{v}_0$,
$\mathbf{P} = \boldsymbol{\omega} \times \mathbf{e}_2$, $\mathbf{Q} = \mathbf{s} \times \mathbf{e}_1$ and
$\det = \langle \mathbf{e}_1, \mathbf{P} \rangle$ (Cramer's rule):

$$
u = \frac{\langle \mathbf{s}, \mathbf{P} \rangle}{\det}, \qquad
v = \frac{\langle \boldsymbol{\omega}, \mathbf{Q} \rangle}{\det}, \qquad
t = \frac{\langle \mathbf{e}_2, \mathbf{Q} \rangle}{\det}.
$$

It is a hit when $u \ge 0$, $v \ge 0$, $u + v \le 1$ and $t_{\min} < t < t_{\max}$. $u, v$ also interpolate the
corners' smooth normals and UVs:
$\mathbf{n}_s = \text{normalise}\big((1 - u - v)\mathbf{n}_0 + u\,\mathbf{n}_1 + v\,\mathbf{n}_2\big)$.

**Ray–box (slabs).** A box is the overlap of three slabs $lo_k \le x_k \le hi_k$. The ray is inside slab $k$ for $t$
between $(lo_k - o_k)/\omega_k$ and $(hi_k - o_k)/\omega_k$; it meets the box if the three intervals overlap:

$$
t_{\text{enter}} = \max_k \min(t_{k,lo}, t_{k,hi}), \qquad t_{\text{exit}} = \min_k \max(t_{k,lo}, t_{k,hi}), \qquad
\text{hit} \iff t_{\text{enter}} \le t_{\text{exit}} .
$$

**The hierarchy (BVH, surface area heuristic).** Triangles are grouped into nested boxes, so a ray tests a few
dozen boxes instead of every triangle. To split a box's $N$ triangles in two, we pick the cut (out of 12 bins of
the centroids, on each axis) with the lowest expected cost. The chance that a random ray through the parent box also
crosses a child box is the ratio of their surface areas $A$, so

$$
C(\text{split}) = A(B_L)\, N_L + A(B_R)\, N_R, \qquad \text{kept as a leaf when } C(\text{split}) \ge A(B)\, N
$$

(for $N \le 16$; larger sets always split). Traversal visits the nearer child first and skips any box farther than
the closest hit found so far.

### 5. Deterministic sampling: the R2 sequence

Random numbers would make every render different. Instead, sample $i$ of a pixel uses the R2 low-discrepancy
sequence (Roberts 2018), built on the plastic number $g \approx 1.3247$ (the real root of $x^3 = x + 1$):

$$
\mathbf{u}_i = \big(\{ s_1 + i\,a_1 \},\; \{ s_2 + i\,a_2 \}\big), \qquad a_1 = \frac{1}{g}, \quad a_2 = \frac{1}{g^2},
$$

where $\{\cdot\}$ is the fractional part. Successive points fill the unit square evenly, much more evenly than random
points, so the noise drops faster than $1/\sqrt{N}$ in practice. The shift $(s_1, s_2)$ (a Cranley–Patterson rotation)
comes from a hash of the pixel, the seed and the "dimension" (which decision in the path the pair is for: pixel
jitter, light 1, light 2, the bounce direction, …), so neighbouring pixels don't share a pattern. It depends only on
those numbers, never on time or threads: the same pixels on every machine.

### 6. The lights

**A light is a distant disc** (like the sun) of angular radius $\theta_{\max} = 3.5°$, so shadows have soft edges.
A direction towards it is picked uniformly within the cone (uniform in $\cos\theta$):

$$
\cos\theta = 1 - u\,(1 - \cos\theta_{\max}), \qquad \varphi = 2\pi v, \qquad
\boldsymbol{\omega} = \sin\theta\cos\varphi\,\mathbf{t} + \sin\theta\sin\varphi\,\mathbf{b} + \cos\theta\,\boldsymbol{\ell},
$$

with $(\mathbf{t}, \mathbf{b}, \boldsymbol{\ell})$ an orthonormal frame around the light's direction $\boldsymbol{\ell}$ (built
branch-free, Duff et al. 2017).

**Brightness matches the vector mode.** The vector mode shades plastic as
$\text{colour} \cdot \big(a + (1 - a)\, I \langle \mathbf{n}, \boldsymbol{\ell} \rangle\big)$ with ambient $a$ and light
intensity $I$. A matte surface of colour $\rho$ has BSDF $\rho/\pi$; under a light of irradiance $E$ it shows
$\frac{\rho}{\pi} E \langle \mathbf{n}, \boldsymbol{\ell} \rangle$. So each light gets

$$
E = \pi\, (1 - a)\, I \cdot \text{colour}_{\text{light}} ,
$$

and the sky (below) has radiance about $a$: under a uniform sky of radiance $a$ a matte surface shows
$\frac{\rho}{\pi} \cdot \pi a = \rho\,a$, the vector mode's ambient term, now with real occlusion in corners and under
objects.

**The sky** (ambient light, and what shiny surfaces reflect): with $h = -\omega_y^{\text{view}}$ how far the direction
points up (y points down on the page),

$$
L_{\text{sky}}(\boldsymbol{\omega}) = a \cdot \begin{cases}
\text{lerp}\big(\text{horizon}, \text{sky}, h^{0.6}\big) & h \ge 0 \\
\text{lerp}\big(\text{horizon}, \text{floor}, (-h)^{0.5}\big) & h < 0
\end{cases}
$$

with sky $= 1$, horizon $\approx 0.87$, floor $\approx 0.32$: bright above, dark below, like a studio.

With the `studio` lights the surroundings also hold two **softboxes**, as in a product shot: in view space, with
azimuth $\phi = \operatorname{atan2}(\omega_x, \omega_z)$ and elevation $\vartheta = \arcsin(-\omega_y)$,

$$
L_{\text{sky}} \mathrel{+}= 2.4\, b(\phi; -75°, -25°)\, b(\vartheta; 20°, 60°) + 1.8\, b(\phi; 55°, 70°)\, b(\vartheta; -10°, 45°),
\qquad b(x; l, h) = \operatorname{clamp}\!\left(\tfrac{\min(x - l,\; h - x)}{3°}, 0, 1\right),
$$

a large panel above to the left and a tall strip to the right, their edges soft over three degrees. Glass and metal
reflect them as the long highlights that make them read as glass and metal.

**Light from the lights (next-event estimation).** At each opaque surface, every light gets one shadow ray to a
sampled point of its disc. Its contribution is

$$
\boldsymbol{\beta} \cdot f(\boldsymbol{\omega}_\ell, \boldsymbol{\omega}_o)\,\langle \mathbf{n}, \boldsymbol{\omega}_\ell \rangle \cdot E \cdot T(\boldsymbol{\omega}_\ell),
$$

where $T$ is the transmittance along the shadow ray: $0$ behind anything opaque, and through see-through solids the
light their bodies let pass (section 9). Sampling the lights directly rather than hoping a bounce hits one is what
makes soft shadows clean at a few samples.

### 7. Materials (BSDFs)

**Diffuse (Lambert):** $f_d = \rho / \pi$ (the $\pi$ makes it reflect at most all the light it gets).

**Glossy (GGX microfacets).** The surface is modelled as tiny mirrors whose normals $\mathbf{h}$ follow the GGX
distribution with roughness $\alpha$:

$$
D(\mathbf{h}) = \frac{\alpha^2}{\pi\big(\langle \mathbf{n}, \mathbf{h} \rangle^2 (\alpha^2 - 1) + 1\big)^2}, \qquad
\mathbf{h} = \frac{\boldsymbol{\omega}_i + \boldsymbol{\omega}_o}{\lVert \boldsymbol{\omega}_i + \boldsymbol{\omega}_o \rVert}.
$$

Some mirrors hide others (masking and shadowing, Smith's form for GGX):

$$
G_1(\boldsymbol{\omega}) = \frac{2\,\langle \mathbf{n}, \boldsymbol{\omega} \rangle}{\langle \mathbf{n}, \boldsymbol{\omega} \rangle
+ \sqrt{\alpha^2 + (1 - \alpha^2)\,\langle \mathbf{n}, \boldsymbol{\omega} \rangle^2}}, \qquad
G = G_1(\boldsymbol{\omega}_i)\, G_1(\boldsymbol{\omega}_o).
$$

How much a mirror reflects depends on the angle (Fresnel, Schlick's approximation) with $F_0$ the reflectance
head-on:

$$
F(\theta) = F_0 + (1 - F_0)(1 - \cos\theta)^5, \qquad \cos\theta = \langle \boldsymbol{\omega}_o, \mathbf{h} \rangle .
$$

The glossy BSDF is then

$$
f_s = \frac{D\, G\, F}{4\, \langle \mathbf{n}, \boldsymbol{\omega}_i \rangle \langle \mathbf{n}, \boldsymbol{\omega}_o \rangle} .
$$

**Plastic** is a diffuse base under a clear coat of strength $k$ (the light's "highlight", 0–1), $F_0 = 0.04$:
$f = \frac{\rho}{\pi}(1 - kF) + k\, f_s$. **Matte** is $k = 0$. **Metal** is all coat, tinted: $F_0 = \rho$ (gold
reflects yellow), sharper ($\alpha$ scaled by 0.35).

**Roughness from the vector mode's highlight size.** The vector mode uses a Blinn–Phong exponent
$s = 4 + 400(1 - \text{size})^2 + 40(1 - \text{size})$. The usual equivalence between Phong exponents and GGX gives

$$
\alpha = \sqrt{\frac{2}{s + 2}} .
$$

**Choosing the next direction (importance sampling).** Diffuse bounces are drawn proportional to the cosine,
which cancels it out of the estimator:

$$
p_d(\boldsymbol{\omega}) = \frac{\langle \mathbf{n}, \boldsymbol{\omega} \rangle}{\pi}, \qquad
\boldsymbol{\omega} = \big(\sqrt{u}\cos 2\pi v,\; \sqrt{u}\sin 2\pi v,\; \sqrt{1 - u}\big) \text{ in the frame of } \mathbf{n}.
$$

Glossy bounces draw a mirror normal from $D$ and reflect about it:

$$
\cos\theta_h = \sqrt{\frac{1 - u}{1 + (\alpha^2 - 1)\,u}}, \quad \varphi = 2\pi v, \qquad
\boldsymbol{\omega}_i = 2\langle \boldsymbol{\omega}_o, \mathbf{h} \rangle\,\mathbf{h} - \boldsymbol{\omega}_o, \qquad
p_s(\boldsymbol{\omega}_i) = \frac{D(\mathbf{h})\,\langle \mathbf{n}, \mathbf{h} \rangle}{4\,\langle \boldsymbol{\omega}_o, \mathbf{h} \rangle}.
$$

A plastic surface picks the glossy lobe with probability $q = \min(k/2, 0.9)$ (metal: always), and the density of
the choice is the mixture $p = q\,p_s + (1 - q)\,p_d$, which keeps the estimator unbiased whichever lobe was drawn.

### 8. Glass, water and jelly (smooth dielectrics)

**Refractive index** $\eta$: glass 1.5, water 1.333, jelly 1.38. Going from a medium of index $\eta_1$ into $\eta_2$
the ratio is $e = \eta_1/\eta_2$ ($1/\eta$ entering the body, $\eta$ leaving it).

**Snell's law** bends the ray: $\sin\theta_t = e\,\sin\theta_i$. With $c_i = \langle \mathbf{n}, \boldsymbol{\omega}_o \rangle$
and $\sin^2\theta_t = e^2(1 - c_i^2)$:

- if $\sin^2\theta_t \ge 1$, no refracted ray exists: **total internal reflection** (why a glass edge looks bright);
- otherwise $c_t = \sqrt{1 - \sin^2\theta_t}$ and the refracted direction is
  $$\boldsymbol{\omega}_t = -e\,\boldsymbol{\omega}_o + (e\,c_i - c_t)\,\mathbf{n}.$$

**How much reflects (exact Fresnel, unpolarised light):**

$$
r_s = \frac{e\,c_i - c_t}{e\,c_i + c_t}, \qquad r_p = \frac{c_i - e\,c_t}{c_i + e\,c_t}, \qquad
F = \tfrac{1}{2}\big(r_s^2 + r_p^2\big).
$$

Head-on, glass reflects $F \approx 4\%$ per surface; at grazing angles nearly everything, which is why glass looks
like a mirror at its silhouette. A path reflects with probability $F$ and refracts with $1 - F$; since that choice
is drawn with the very probability the physics gives, the throughput stays unchanged ($\boldsymbol{\beta}$ is
multiplied by $F/F = 1$).

### 9. Colour through the body: Beer–Lambert absorption

Light travelling a distance $d$ through a tinted body loses a fixed fraction per unit length, channel by channel:

$$
T(d) = e^{-\sigma d}.
$$

We choose $\sigma$ so the body shows its colour $\rho$ (linear) over a set length $\ell$, a quarter of the scene's
size, more strongly the more opaque the material ($o$ its opacity: glass 0.14, water 0.22, jelly 0.72):

$$
\sigma = \frac{-\ln \rho \cdot (0.5 + 4\,o)}{\ell} \qquad (\rho \text{ clamped to } [0.02, 1]).
$$

A white body ($\rho = 1$) absorbs nothing; thick parts get deeper in colour than thin parts, as real glass does.
A path inside a body multiplies its throughput by $T(t)$ for each stretch $t$ it travels there. A shadow ray through
see-through solids multiplies the $T$ of each stretch it spends inside them (their surfaces' reflections aside, the
usual approximation for shadows; true caustics need part 6's methods).

### 10. Ending paths: Russian roulette

After two bounces a path continues with probability $q = \min(\max_c \beta_c, 0.95)$ and, if it survives, its
throughput is divided by $q$:

$$
\boldsymbol{\beta} \leftarrow \boldsymbol{\beta} / q .
$$

On average nothing changes (the expectation stays exact), but dim paths, which add little, stop early and the time
goes to the bright ones.

### 11. Coverage: seeing the page through glass

Each sample also returns a coverage $\alpha$: 1 if the eye's ray hit something, 0 if it hit nothing (the page shows).
A path that only ever went straight through see-through solids and then left the scene doesn't hide the page fully:

the page should show tinted by $\boldsymbol{\beta}$. The canvas composites a premultiplied pixel $(\mathbf{C}, \alpha)$
over the page $\mathbf{B}$ as $\mathbf{C} + (1 - \alpha)\mathbf{B}$, one $\alpha$ for all channels, so an exact
per-channel tint is impossible in general. Over a white page ($\mathbf{B} = 1$) we want $\boldsymbol{\beta}$, which
$$
\alpha = 1 - \min_c \beta_c, \qquad C_c = \beta_c - \min_c \beta_c
$$
gives exactly ($C_c + \min_c\beta_c = \beta_c$), and close on any light page. Clear glass
($\boldsymbol{\beta} \approx 0.92$ after two surfaces) covers about 8 % and the document shows through it; blue glass
shows the page blue. The film keeps light premultiplied by coverage, so averaging samples is plain
addition.

### 12. From light to pixels: tone and sRGB

The film averages the samples: $\bar{L} = \frac{1}{N}\sum L$, $\bar{\alpha} = \frac{1}{N}\sum \alpha$. The colour of
the covered part, $C = \bar{L}/\bar{\alpha}$, is tone mapped with a soft shoulder above a knee $k = 0.8$ (highlights
roll off instead of clipping):

$$
\text{tone}(x) = \begin{cases} x & x \le k \\ k + (1 - k)\,\dfrac{x - k}{(x - k) + (1 - k)} & x > k \end{cases}
$$

then encoded as sRGB, the inverse of how colours were read in:

$$
\text{sRGB}(x) = \begin{cases} 12.92\,x & x \le 0.0031308 \\ 1.055\,x^{1/2.4} - 0.055 & \text{otherwise} \end{cases}
\qquad
\text{linear}(c) = \begin{cases} c / 12.92 & c \le 0.04045 \\ \left(\dfrac{c + 0.055}{1.055}\right)^{2.4} & \text{otherwise} \end{cases}
$$

and premultiplied by $\bar{\alpha}$ again for the canvas.

### 13. Meshing a face for the ray tracer

Faces of the vector mesh can be polygons with holes (a letter's cap). A convex face with one outline becomes a fan
of triangles $(\mathbf{v}_0, \mathbf{v}_k, \mathbf{v}_{k+1})$. Any other face is flattened into its own plane, with
axes $(\mathbf{t}, \mathbf{b})$ around its Newell normal

$$
\mathbf{n} \propto \sum_i \mathbf{v}_i \times \mathbf{v}_{i+1}
$$

(the sum is twice the polygon's area times its normal, robust even for slightly non-planar outlines),

triangulated there by a constrained Delaunay triangulation of its outlines (crossing outlines split where they
cross), and the triangles whose centroid is inside by the even–odd rule are kept. Each triangle is wound so its
geometric normal agrees with the face's, which tells a ray whether it is entering a body or leaving it.

### 14. Shadows on the page: the shadow catcher

With `shadow` on, the ray tracer puts an invisible wall behind the solids, as the vector mode's soft shadow does: the
plane $z = z_{\text{back}} - d$ in the solid's own space ($z_{\text{back}}$ its farthest point, $d$ the
`shadowDistance`), facing the viewer ($\mathbf{n} = (0, 0, 1)$). Where the eye's ray reaches the wall before any solid,
the pixel shows only the shadow there: no colour, coverage

$$
\alpha = k \cdot \frac{\sum_\ell w_\ell \,(1 - T_\ell)}{\sum_\ell w_\ell}, \qquad
w_\ell = Y(E_\ell)\,\langle \boldsymbol{\omega}_\ell, \mathbf{n} \rangle ,
$$

with $k$ the `shadowDarkness`, $Y$ the luminance $0.2126R + 0.7152G + 0.0722B$, $E_\ell$ each light's irradiance and
$T_\ell$ the transmittance of one shadow ray to a point of the light's disc (so the shadow's edge is soft, and glass
casts a lighter shadow). Composited over the page, the page darkens by $\alpha$: the shadow falls on the document
itself.

The render covers the shadow wherever it falls: each corner $\mathbf{q}$ of the scene's bounds, cast along each light
direction $\boldsymbol{\ell}$ (in the solid's space) onto the wall,

$$
\mathbf{q}' = \mathbf{q} - \frac{q_z - z_{\text{wall}}}{\ell_z}\,\boldsymbol{\ell},
$$

is projected to the page, and the render's bounds include them all.

### 15. Textures: map art at a hit

Each map's shapes are painted once into a texture over their UV extent, with texel size
$h = \max\!\big(\tfrac{\text{extent}}{2048},\, 0.2\,\text{pt}\big)$.

**Coverage.** Each texel row is sampled on $S = 4$ sub-scanlines at $y_j = (j + \tfrac12)/S$. On a sub-scanline the
outline's edges crossing it give sorted crossings $x_1 < x_2 < \dots$; the even–odd rule fills $[x_1, x_2]$,
$[x_3, x_4]$, … (holes stay clear). A span adds to texel $i$ the part of it it covers, so edges are anti-aliased in $x$
by the exact fraction and in $y$ by the sub-scanlines:

$$
\text{cover}_i = \frac{1}{S} \sum_{j} \sum_{\text{spans } [a, b]} \max\!\big(0,\; \min(b, i + 1) - \max(a, i)\big).
$$

Edges are listed under the first sub-scanline they cross, so each row only meets the edges crossing it.

**Painting.** Shapes go on in order with premultiplied "over": a shape of colour $\mathbf{c}$ (linear) and opacity
$o$ at coverage $k$ has $s = k\,o$, and

$$
\mathbf{P} \leftarrow s\,\mathbf{c} + (1 - s)\,\mathbf{P}, \qquad A \leftarrow s + (1 - s)\,A .
$$

**Lookup.** At a hit, the UV comes from the triangle's corners, $\mathbf{u} = (1 - u - v)\,\mathbf{u}_0 + u\,\mathbf{u}_1 +
v\,\mathbf{u}_2$, and the texture is read with bilinear filtering of the four nearest texels. Maps on the hit's island
(or on all) go over the solid's colour in order, $\boldsymbol{\rho} \leftarrow \mathbf{P} + (1 - A)\,\boldsymbol{\rho}$,
and the result is the albedo the materials of section 7 use, so the art is lit, shadowed and reflected like the
surface.

### 16. Denoising: the edge-avoiding À-trous filter

With few samples the image is grainy. The film also records, for each pixel, what the eye's ray met first,
averaged over the samples that hit something: the surface colour (albedo) $\mathbf{a}_p$, its normal $\mathbf{n}_p$ and its
distance $z_p$. The denoiser (Dammertz et al. 2010) works on the **lighting** $\mathbf{E}_p = \mathbf{C}_p / \mathbf{a}_p$
(colour divided out, so textures aren't blurred) and multiplies the colour back afterwards.

Five passes $k = 0 \dots 4$ apply the $5 \times 5$ B3-spline kernel $h = \big(\tfrac{1}{16}, \tfrac14, \tfrac38, \tfrac14, \tfrac{1}{16}\big)$
with holes of $2^k$ pixels between taps, so the filter reaches $61$ pixels across at the cost of 25 taps a pass:

$$
\mathbf{E}^{(k+1)}_p = \frac{\sum_{q} h_q\, w(p, q)\, \mathbf{E}^{(k)}_q}{\sum_q h_q\, w(p, q)}, \qquad
w(p, q) = w_n\, w_z\, w_a\, w_l ,
$$

each factor small across an edge:

$$
w_n = \max(0, \langle \mathbf{n}_p, \mathbf{n}_q \rangle)^{32}, \qquad
w_z = e^{-|z_p - z_q| / (4\, h_{\text{px}}\, 2^k)}, \qquad
w_a = e^{-\lVert \mathbf{a}_p - \mathbf{a}_q \rVert^2 / 0.02}, \qquad
w_l = e^{-(Y_p - Y_q)^2 / (\sigma_l^2 (Y_p + 0.05))},
$$

where $h_{\text{px}}$ is a pixel's size and $Y$ the lighting's luminance. The lighting's noise falls as $1/\sqrt{N}$, so
$\sigma_l = 0.8/\sqrt{N}$, halved each pass (coarser passes see smoother data). The result, remultiplied and premultiplied,
is blended with the plain average by

$$
\beta = \frac{1}{1 + N / 64}:
$$

fully denoised at one sample, half at 64, faint by 512, so the converged render keeps its full detail. On a test scene
at 4 samples the denoised image is more than 30 % closer to the 256-sample reference than the raw one.

### 17. Water in glass: nested dielectrics

Water poured into a glass touches it: light crossing the inner wall goes from glass ($\eta = 1.5$) straight into water
($\eta = 1.333$), with no air between. Modelling two surfaces exactly on top of each other is fragile, so the water is
modelled reaching a hair into the wall, and overlaps are settled by priority (Schmidt and Budge 2002): glass 3, jelly 2,
water 1. A path keeps the stack of bodies it is inside; the body filling a point is the one of highest priority there.

At a surface of body $B$ (priority $p_B$), met going in or out:

- if a body of higher priority fills that place (going in: $\max_{\text{stack}} p > p_B$; going out: another body in
  the stack outranks $B$), the surface is not there: the path notes it entered or left $B$ and carries on unchanged;
- otherwise it is a real interface between the body filling this side and the body filling the far side (the stack
  with $B$ added or removed), and Fresnel and Snell's law use their ratio
  $$e = \frac{\eta_{\text{this side}}}{\eta_{\text{far side}}}, \qquad \text{e.g. } e = \tfrac{1.5}{1.333} \text{ at the glass's inner wall.}$$

Absorption along each stretch is the filling body's, $T = e^{-\sigma_{\text{top}} d}$, and shadow rays walk the same
stack. Without this, the thin film of air between glass and water reflects totally at grazing angles and draws bright
silver bands along the walls that real water in a glass doesn't have.

### 18. Speed

- **Compact traversal.** The hierarchy's nodes are 32 bytes, their boxes in single precision rounded outward (a box
  never misses a ray that hits a triangle inside; the triangles are still tested in double precision), with each
  triangle stored as its first corner and two edges. Each child goes on the traversal stack with the distance where
  the ray enters it, so a box farther than the nearest hit found since is skipped without being tested again. Leaves
  hold at most two triangles. On the bunny test scene: 1.73 s → 1.29 s for 32 samples per pixel at 960 × 465.
- **A moving view renders coarse.** On the canvas, a new view (a turn, a new light) starts at the resolution where one
  pass takes about 120 ms, from what a sample of a pixel cost lately:
  $$\ell = \operatorname{clamp}\!\left(\sqrt{\frac{w\,h\,c}{120\ \text{ms}}},\; 1,\; 6\right),$$
  rendering $\lceil w/\ell \rceil \times \lceil h/\ell \rceil$ pixels. Still and at 8 samples, the full resolution takes
  over, the coarse picture shown until the sharp one has 6 samples. A turn of the still life redraws in about 145 ms
  instead of 400.
- **Cheaper denoising.** One exponential per tap ($e^{-(e_z + e_a + e_l)}$ instead of three), taps across a normal
  edge skipped, and the image denoised again at 1, 2, 3, 4, 6, 8, 12, 16 … samples rather than every frame.
- **No fireflies.** Light a path brings after scattering off a matte or glossy surface is limited to $1.5$ (its
  largest channel, linear): a rare bounce that finds a softbox can't paint a lone white pixel. Paths that only went
  through glass and off mirrors keep their full highlights.

### 19. Caustics: a photon map

The bright, focused light glass and water throw onto a table can't be found from the eye: a path would have to bounce
off the table, pass through the glass and hit a light that is only a few degrees across, by chance. So light is traced
from the lights too (Jensen's caustic photon map).

**Emission.** For each light (a distant disc of direction $\boldsymbol{\ell}$ and irradiance $E_\ell$), the glass, water
and metal solids' bounds are projected onto the plane facing it, a rectangle of area $A$ in its frame
$(\mathbf{u}, \mathbf{v})$. Photon $i$ starts at a point of that rectangle beyond the scene and travels along
$-\boldsymbol{\omega}_i$, $\boldsymbol{\omega}_i$ a direction within the light's disc (section 6), carrying

$$
\Phi_i = \frac{E_\ell\, A}{N_\ell}
$$

so the $N_\ell$ photons together carry the light's power through $A$.

**Tracing.** At glass and water the photon reflects or refracts by Fresnel (nested bodies as in section 17), metal
reflects it in its colour, and bodies absorb it ($e^{-\sigma d}$). Landing on a matte surface after at least one of these,
it is stored with its position and the direction it came from, in a hash grid of cells one gather radius $r$ wide.
Photons that reach a matte surface directly aren't stored: the shadow rays give that light already.

**Gathering.** At a matte point $\mathbf{x}$ with normal $\mathbf{n}$ that the eye's path reaches, the photons within $r$
on the same surface (within $r/4$ of its plane, arriving from its side) give the focused irradiance, weighted by a cone
filter that keeps the focus sharp:

$$
E_c(\mathbf{x}) = \frac{3}{\pi r^2} \sum_{\lVert \mathbf{x}_i - \mathbf{x} \rVert < r} \Phi_i \left(1 - \frac{\lVert \mathbf{x}_i - \mathbf{x}\rVert}{r}\right),
\qquad L \mathrel{+}= \boldsymbol{\beta}\, \frac{\boldsymbol{\rho}}{\pi}\, E_c ,
$$

($\int_{\text{disc}} (1 - d/r)\, dA = \pi r^2 / 3$). The radius is what about 40 photons would cover if spread evenly over
the lit area, $r = \sqrt{40 A / (\pi N)}$.

**No light counted twice.** With caustics on, shadow rays treat glass and water as opaque: the light that passes
through them arrives only as photons. Behind a glass the table is dark, and the photons draw the focused band inside
the shadow, as real glass does. 100 000 photons at Draft, 500 000 at Good, 2 000 000 at Best; traced in parallel, each
from its own samples, so the map is the same every time.

**Two robustness fixes found on the way.** A ray along an axis has an infinite reciprocal there; lying exactly on a
box's face it made $0 \cdot \infty = \text{NaN}$ and missed the box, so such directions now get a huge finite reciprocal.
And a solid whose faces point inwards (a profile drawn the other way round) is turned outwards from the sign of its
volume, $V = \frac16 \sum \mathbf{v}_0 \cdot (\mathbf{v}_1 \times \mathbf{v}_2)$, since refraction must know in from out.

### 20. True 3D liquids

A scene's `pour` option fills it with water simulated in 3D (`crates/sim/src/fluid3d.rs`), whose surface the ray
tracer draws as water among the solids, refracting, nested in glass (section 17) and casting caustics (section 19).

**Position-based fluids** (Macklin and Müller 2013). Particles $\mathbf{p}_i$, $s$ apart at rest, carry the water. Each
tick ($\Delta t = 1/240$ s) predicts $\mathbf{v}_i \mathrel{+}= \mathbf{g}\,\Delta t$, $\mathbf{p}^*_i = \mathbf{p}_i + \mathbf{v}_i \Delta t$, then
corrects the predictions so the density round each particle returns to the rest density $\rho_0$:

$$
\rho_i = \sum_j W(\mathbf{p}^*_i - \mathbf{p}^*_j), \qquad C_i = \frac{\rho_i}{\rho_0} - 1, \qquad
\lambda_i = -\frac{C_i}{\sum_k \lVert \nabla_{\mathbf{p}_k} C_i \rVert^2 + \varepsilon},
$$

$$
\Delta \mathbf{p}_i = \frac{1}{\rho_0} \sum_j \left(\lambda_i + \lambda_j + s_{\text{corr}}\right) \nabla W_{\text{spiky}}(\mathbf{p}^*_i - \mathbf{p}^*_j),
\qquad s_{\text{corr}} = -0.01 \left(\frac{W(\mathbf{r})}{W(0.2h)}\right)^4,
$$

with the poly6 kernel $W(\mathbf{r}) = \frac{315}{64\pi h^9}(h^2 - r^2)^3$, the spiky kernel's gradient
$\nabla W_{\text{spiky}} = -\frac{45}{\pi h^6}(h - r)^2 \hat{\mathbf{r}}$, $h = 2s$, and $\rho_0$ the density of a cubic lattice of spacing
$s$. Only crowding is corrected ($C_i > 0$: water doesn't pull itself into blobs), eight passes a tick, each moving a
particle at most $s/20$ (a crowded spot spreads over a few ticks instead of flinging a splash). The velocity is the move,
$\mathbf{v}_i = (\mathbf{p}^*_i - \mathbf{p}_i)/\Delta t$, leaning towards its neighbours' by XSPH viscosity:
$\mathbf{v}_i \mathrel{+}= 0.12 \sum_j (\mathbf{v}_j - \mathbf{v}_i) W_{ij}/\rho_0$.

**Solids.** Every move is swept against the scene's triangles (the ray tracer's hierarchy): a particle that would pass
into a surface stops a tenth of a spacing off it and slides along it; at the end of each tick the whole move, from where
the particle was, is swept once more, so no correction can carry it through a thin glass wall.

**The pour.** A nozzle of radius $a$ at $\mathbf{x}_0$ sends water along $\mathbf{d}$ at speed $u$, so
$\pi a^2 u / s^3$ particles a second, placed on the nozzle's disc by the golden angle. Time runs in fixed ticks and the
state is kept every 0.25 s, so any time gives the same water, and scrubbing back doesn't start over.

**The surface.** Each particle spreads a bump $k(\mathbf{x}) = (1 - \lVert \mathbf{x} - \mathbf{p}_i \rVert^2 / R^2)^3$ out to
$R = 2.5 s$; the water's surface is where $\phi(\mathbf{x}) = \sum_i k_i(\mathbf{x}) = 0.66$, extracted on a grid of cells $0.55 s$
wide by marching tetrahedra (each cube cut into six tetrahedra round its diagonal; in each, the level cuts a triangle
where one or three corners are inside, a quad where two are), each vertex normal $-\nabla\phi / \lVert \nabla\phi \rVert$
with $\nabla k_i = -\frac{6}{R^2}(1 - r^2/R^2)^2 (\mathbf{x} - \mathbf{p}_i)$.

**One water per scene.** A scene's water is a single liquid: every pour (the `pour` option takes one or a list) and
every solid melting into water. A melting solid starts as water standing where it was: its mesh filled with particles
$s$ apart, each grid column along $z$ cut by the faces and the points between each entry and exit kept (a large body is
filled more coarsely, at most 30 000 particles). They fall from rest at time 0 and are simulated with the pours'
water against the other solids, so different waters meet, merge into one body and settle as one pool. Each particle
remembers its source; the water's colour is its sources' colours mixed by how much water each gave,
$\mathbf{c} = \frac{1}{N}\sum_i \mathbf{c}_{\text{source}(i)}$.

**Bumps that follow the water** (Yu and Turk 2013). A falling stream speeds up and thins until it is narrower than the
particles' spacing; with round bumps it then shows as a string of beads, and a resting surface shows every particle's
jitter. So each particle's bump takes the shape of its neighbourhood. Its neighbours $j$ within $h = 5s$, weighted
$w_j = 1 - (r_j/h)^3$, give a mean and a covariance

$$\bar{\mathbf{d}} = \frac{\sum_j w_j \mathbf{d}_j}{\sum_j w_j}, \qquad C = \frac{\sum_j w_j \mathbf{d}_j \mathbf{d}_j^{\mathsf T}}{\sum_j w_j} - \bar{\mathbf{d}}\bar{\mathbf{d}}^{\mathsf T}, \qquad \mathbf{d}_j = \mathbf{p}_j - \mathbf{p}_i .$$

$C = V \operatorname{diag}(\lambda_1, \lambda_2, \lambda_3) V^{\mathsf T}$ (Jacobi rotations) says which way the neighbours spread: along a
stream, $\lambda_1$ is large and the others small; at a flat surface one is small (across it); inside, all are alike.
The bump is the ball of radius $R$ stretched along $V$'s axes by $\ell_k \propto \sqrt{\lambda_k}$, the shortest at
least a third of the longest, and scaled so $\ell_1 \ell_2 \ell_3 = 1$ (the same volume, so the water keeps its size):

$$k_i(\mathbf{x}) = \left(1 - \lVert \mathbf{u} \rVert^2\right)^3, \qquad \mathbf{u} = \operatorname{diag}\!\left(\tfrac{1}{R\ell_1}, \tfrac{1}{R\ell_2}, \tfrac{1}{R\ell_3}\right) V^{\mathsf T} (\mathbf{x} - \bar{\mathbf{p}}_i).$$

A stream's beads become one smooth column (in the test, a stream with particles $3.6s$ apart: radius $0.63$–$3.09$ with
round bumps, $2.82$–$3.01$ stretched). With fewer than three neighbours the bump stays round. Its centre
$\bar{\mathbf{p}}_i$ is moved $90\%$ of the way to its neighbours' mean within $2s$, which takes out the jitter. Each bump
is added to the grid points it reaches (threads taking slabs of the grid), and the normals come from the grid's central
differences: for 22 700 particles, 61 ms instead of 523 ms.

### 21. Rough materials

A material's `roughness` $r \in [0, 1]$ (as a percentage in the document) says how rough its surface is at a scale
too small to see: polished at 0, fully rough at 1. The surface is modelled as tiny mirror facets whose normals
$\mathbf{m}$ spread round the shading normal $\mathbf{n}$ by GGX, with width $\alpha = r^2$ (squared, so equal steps of
$r$ look like equal steps of roughness):

$$D(\mathbf{m}) = \frac{\alpha^2}{\pi \left((\mathbf{m}\cdot\mathbf{n})^2 (\alpha^2 - 1) + 1\right)^2}, \qquad
G_1(\mathbf{v}) = \frac{2\,(\mathbf{v}\cdot\mathbf{n})}{(\mathbf{v}\cdot\mathbf{n}) + \sqrt{\alpha^2 + (1 - \alpha^2)(\mathbf{v}\cdot\mathbf{n})^2}} .$$

$D$ is how many facets face each way; $G_1$ is the share of them a direction sees unshadowed by the others. Plastic
and metal already scatter this way (§7); a set roughness now fixes their $\alpha$, where before it came from the
lighting's highlight size: a gold ball goes from a mirror to satin to a dull, evenly lit sphere.

**Frosted glass and water.** At a rough interface each facet reflects or refracts as a smooth one would (§8), so
light passing through spreads out (Walter et al. 2007). The facet is drawn among those the incoming direction
$\mathbf{o}$ actually sees, in proportion to their visible area (Heitz 2018):

$$p(\mathbf{m}) = \frac{G_1(\mathbf{o})\,\max(0, \mathbf{o}\cdot\mathbf{m})\,D(\mathbf{m})}{\mathbf{o}\cdot\mathbf{n}} .$$

The way on is then the reflection or refraction of $\mathbf{o}$ about $\mathbf{m}$, chosen with probability the
facet's Fresnel reflectance $F(\mathbf{o}\cdot\mathbf{m})$. In the BSDF × cosine ÷ pdf, $D$, $F$ and the Jacobians
cancel, and the path's weight is only

$$w = G_1(\mathbf{i}) \le 1 ,$$

the share of facets the outgoing direction $\mathbf{i}$ leaves unmasked. Low variance, so frosted glass converges
like the rest of the scene. A way out that would point back into the surface (a facet tilted past the critical
angle, its total reflection aimed under the others) is where light really bounces again among the facets before it
leaves; it is drawn again rather than dropped (up to eight times). Leaving rough glass ($\alpha = 0.72$) at normal
incidence then keeps 86 % of the light instead of 59 %, and a strongly frosted ball looks milky, not dark.

Photons for caustics leave rough glass and rough metal the same way, so the focused light under a frosted ball blurs
and fades as the roughness grows. The vector drawing follows too: its highlight widens to Blinn–Phong's exponent
$2/\alpha^2 - 2$ and dims as $\sqrt{(n + 8)/(n_0 + 8)}$, reflections blur towards the surroundings' average, and frosted
glass and water hide more of what is behind them.

### 22. Subsurface scattering

In wax, jade, marble, skin or milk, light doesn't bounce off the surface: it goes in, scatters many times inside
and comes out somewhere else. The body glows softly, its fine detail softens, its shadow side takes a deeper shade of
its colour and thin parts let light through. A material's `subsurface` $w$ (plastic and matte) is the share of the
light that does this, and `scatterDistance` $d$ how far it goes before it scatters away.

**The walk** (Chiang, Kutz and Burley 2016, as Cycles and RenderMan trace it). Where a path meets the body, with
probability $w$ it goes in, through the rough boundary, cosine-distributed about the inward normal. Inside it takes
straight steps of random length; each ends in a scattering (a new direction, uniform over the sphere) unless the
surface comes first, where the walk leaves and the path goes on from there as from a matte white surface (lights,
caustics, bounces), the colour carried by the walk's weight. A plastic's coat still adds its glint where the light
went in.

**From colour to medium.** The artist gives the colour $A$ the body should look and the distance $d$; per channel,
a single-scattering albedo $\alpha$ and an extinction $\sigma_t$ are fitted so a thick slab looks $A$ with light
spreading about $d$:

$$\alpha = 1 - e^{A\,(-5.09406 + A\,(2.61188 - 4.31805\,A))}, \qquad
\sigma_t = \frac{1}{d\,\left(1.9 - A + 3.5\,(A - 0.8)^2\right)} .$$

**Steps for three colours at once.** Channels have their own $\sigma_t$ (light near the colour goes deeper), so a
step's length $t$ is drawn for one channel $c$, chosen with probability $P_c$ in proportion to what the walk still
carries in it, and weighted for all channels by one-sample multiple importance sampling:

$$t = -\frac{\ln(1 - \xi)}{\sigma_{t,c}}, \qquad
w_k \leftarrow w_k\,\frac{\alpha_k \sigma_{t,k} e^{-\sigma_{t,k} t}}{\sum_c P_c\,\sigma_{t,c} e^{-\sigma_{t,c} t}}
\;\;\text{(a scattering)}, \qquad
w_k \leftarrow w_k\,\frac{e^{-\sigma_{t,k} t_s}}{\sum_c P_c\,e^{-\sigma_{t,c} t_s}} \;\;\text{(leaving at } t_s\text{)} .$$

Choosing by $w$ keeps every channel's weight bounded, so a coloured body doesn't speckle. After eight steps Russian
roulette ends dim walks. In the test, a thick body asked to look 0.8 gives back 0.79, 0.5 gives 0.49, a red
(0.8, 0.2, 0.15) gives (0.72, 0.20, 0.15); a slab one scatter distance thick lets 57 % of the light through.

**Independent numbers.** A walk makes hundreds of choices. R2's dimensions are one lattice shifted, so from sample
to sample they move together and a long chain of them would not average out (the noise barely fell from 128 to 512
samples); the walk draws hashed, independent numbers instead, and converges as $1/\sqrt{N}$.

The vector drawing gives a translucent body wrapped light round its terminator and a deeper shade of its colour on the
side turned away.

### 23. Glowing solids

A material's `emission` $g$ makes a solid glow in its own colour $\mathbf{c}$ (linear): its surface gives radiance
$L_e = g\,\mathbf{c}$ the same from both sides ($g = 1$ is about as bright as white paper in full light). A glowing
solid is a light: neon tubes, lamps and screens light the scene round them, cast soft shadows and show in glass and
metal.

**Two ways to find it.** A path can meet a glowing surface by chance after a bounce, or a surface can send a shadow
ray to a point chosen on it. Points are chosen on the glowing triangles in proportion to their area × brightness, so
$p_A = \operatorname{lum}(L_e) / \sum_j A_j \operatorname{lum}(L_{e,j})$ per unit area, and as a density over
directions from the shaded point $\mathbf{x}$, with the chosen point $\mathbf{y}$ at distance $r$ and its normal at
angle $\theta_y$:

$$p_\ell(\omega) = p_A\,\frac{r^2}{\lvert\cos\theta_y\rvert}, \qquad
L_{\text{direct}} = \frac{f(\omega)\,L_e\,V(\mathbf{x}, \mathbf{y})}{p_\ell(\omega)}\;\frac{p_\ell^2}{p_\ell^2 + p_f^2} .$$

$p_f$ is the density the surface's own sampling would have chosen $\omega$ with. A path that meets a glowing surface
after a bounce adds $L_e$ weighted $p_f^2 / (p_\ell^2 + p_f^2)$ (the power heuristic, Veach 1995). Shadow rays find
small, bright lights from matte surfaces; the surface's own sampling finds them in sharp reflections. Each is
weighted where it does well, so neither small lamps on a wall nor their highlights in a mirror are noisy. After a
mirror or glass, or from the eye, the glow counts in full: only that path could have found it.

In the test, a ball of radius 10 glowing with $L_e = 20$ lights a white floor $D$ away at angle $\theta$ as
$L_e (r/D)^2 \cos\theta = 0.640$; the render gives 0.634. In the vector drawing a glowing solid shows its colour,
unshaded, turning towards white as it glows more strongly.

### 24. Dispersion

A glass bends blue light more than red: its index of refraction falls with the wavelength (Cauchy's law). That
splits white light into its colours: rainbow edges in a prism, the coloured flashes of a cut gem ("fire") and
rainbow caustics. A see-through material's `dispersion` $\delta \in [0, 1]$ sets how strongly:

$$n(\lambda) = n + B\left(\frac{1}{\lambda^2} - \frac{1}{\lambda_0^2}\right), \qquad
B = \frac{0.06\,\delta}{1/\lambda_B^2 - 1/\lambda_R^2},$$

at the channels' wavelengths $\lambda_R = 650$, $\lambda_0 = 550$, $\lambda_B = 450$ nm, so blue's index lies
$0.06\,\delta$ above red's (crown glass about $\delta = 0.2$, diamond about 1); green keeps the material's index $n$.

**All three colours.** Where a path refracts through dispersive glass, each colour goes its own way: the path
divides into three, one per channel, each carrying only its own colour ($\mathbf{T}_c = T_c\,\mathbf{e}_c$) and
using that colour's index for every surface after, their light added. Choosing one colour at random per path (and
weighting it three times) would be unbiased too, but a pixel would see red, green and blue grains until very many
samples averaged them out, and drawn from the same low-discrepancy sequence as the path's other choices, the colour
would be tied to where in the pixel the path started and to which way it went at each surface: grains that never
average out. Tracing all three costs three paths only where the colours actually part; the test's pixels through a
dispersive ball at 16 samples stray at most 17 % from grey at the rim (the true fringe) where a random colour left
them 78 % off.

![A prism and a cut gem at 1920 × 1080 and 1024 samples: one random colour per path (left) leaves rainbow confetti on the glass; tracing all three colours (right) leaves clean glass, the gem's fire and its rainbow caustic](images/dispersion-before-after.webp)

**Only where it shows.** Dividing costs three paths, and where light meets glass near head-on its colours part by far less than a pixel can show. So the path splits
only where red's and blue's refracted directions $\mathbf{t}_R, \mathbf{t}_B$ would differ by more than a quarter
of a degree,

$$\arccos(\mathbf{t}_R \cdot \mathbf{t}_B) > 0.0045 ,$$

or where one would be reflected totally and the other not; elsewhere it stays white. Most of a prism's surface is
then grain-free and the colour is spent where dispersion is visible: steep ways out, a gem's fire, the caustic.
Photons always split (they are plentiful), so caustics fan into full rainbows.

**Colour noise.** What grain remains is in the colour, not the brightness, and the denoiser smooths it so
(§16): each pixel's chroma $\mathbf{c} - Y$ is averaged with its neighbours' on the same surface (two passes, 7 pixels
across), weighed down where it differs by more than $2.5\times$ the colour noise round it (the mean chroma difference
between neighbouring pixels over its 5 × 5 neighbourhood, at least the image's median), its luminance $Y$ left exactly
as it was. Edges, highlights and a rainbow's bands stay.

In the test, a glass ball of radius 40 with $\delta = 1$ focuses blue nearer than red: the blue-to-red balance of
the focused light is 0.755 where blue focuses and 0.622 where red does (1.000 at both without dispersion).

### 25. Surface detail

Brushed steel's streaks, a hammered bowl's dents, wood's rings and stone's grain are too fine to model. A
material's `detail` gives its surface such a pattern as a height field $h(\mathbf{p}) \in [0, 1]$, evaluated in 3D
at the surface point itself (solid texturing, Perlin 1985): no unwrapping, no seams, sharp at any zoom.

**Patterns.** *Noise* is fractal gradient noise (Perlin 2002): five octaves, each twice as fine and half as strong.
*Brushed* is the same noise stretched 40 times along one direction, so it varies across the streaks and hardly along
them. *Hammered* is cellular noise (Worley 1996): with $F_1$ the distance to the nearest of points scattered one per
cell (in pattern sizes), each dent is a bowl $1 - \sqrt{1 - (F_1/0.75)^2}$. *Wood* is rings round the vertical axis,
$\operatorname{frac}(r + 0.35\,\text{noise})$ shaped into early and late wood.

**Bump mapping** (Blinn 1978). The shading normal tilts by the height's slope, its part along the surface:

$$\mathbf{n}' = \frac{\mathbf{n} - k\,(\nabla h - (\nabla h\cdot\mathbf{n})\,\mathbf{n})}{\lVert\,\cdot\,\rVert}, \qquad k = 0.35\,b\,s ,$$

with $\nabla h$ by central differences a hundredth of the pattern's size $s$ apart and $b$ the bump strength; a
normal that would turn away from the geometric one is left as it was. Light then catches on dents and grooves as on
real ones: highlights break up, streaks stretch reflections across them.

**Roughness and colour.** The roughness becomes $r + v_r\,(\tfrac12 - h)$ (high parts worn glossier, low parts
duller) and the colour $\mathbf{c}\,(1 - v_c\,(1 - h))$ (dirt and depth in the low parts), with $v_r$ and $v_c$ the
pattern's roughness and colour variation.

### 26. Environment lighting

A scene's `environment` lights it with a whole surrounding (a photo studio, a sunset, a clear day, an overcast
sky, night, or a 360° photo as a Radiance `.hdr` file): matte surfaces gather it from every direction, glass and
metal reflect it, and a sun in it casts sharp shadows. It replaces the scene's lights unless `keepLights`: their settings then change nothing (the 3D panel shows them inactive, with a Keep lights box, and the canvas hides the light's bulb).

**The image.** The light from every direction is a latitude–longitude image in the viewer's frame (it turns with
the camera, as the lights do): a direction at polar angle $\theta$ from straight up and azimuth $\phi$ is the pixel
at $(u, v) = (\phi / 2\pi, \theta / \pi)$. The presets are drawn into such an image: softboxes over grey walls; a
sun disc 6° above an orange horizon; a high sun in a blue sky; the CIE overcast sky
$L(\theta) \propto (1 + 2\cos\theta)/3$; a moon over a city's glow. A `.hdr` file is read as RGBE (a shared exponent
per pixel, $c = m\,2^{e - 136}$), flat or run-length encoded.

**Importance sampling.** Each pixel weighs $w_{ij} = \operatorname{lum}(L_{ij})\,\sin\theta_i$ (its brightness × its
area on the sphere); a row is drawn from the rows' running totals, then a pixel within it, then a point within the
pixel. The density over directions is

$$p(\omega) = \frac{w_{ij}}{\sum w}\;\frac{W H}{2\pi^2 \sin\theta} .$$

A surface sends a shadow ray in a drawn direction, weighted $p^2/(p^2 + p_f^2)$ against its own sampling
$p_f$; a path that leaves the scene after a bounce adds the environment weighted $p_f^2/(p^2 + p_f^2)$ (after a
mirror or glass, all of it). In the test, a white wall under the sunset, sun included, shows
$\frac{1}{\pi}\int L(\omega)\max(0, \omega\cdot\mathbf{n})\,d\omega$ to within 4 %, and $\int p\,d\omega = 1$.

Caustic photons and the shadow catcher still come from the scene's lights.

### 27. Depth of field

A real lens keeps only one depth sharp. With an `aperture`, the camera is a thin lens: each eye ray starts at a
point of a lens disc instead of the eye, aimed through the point its pinhole ray meets on the focal plane (at
`focus`, points from the scene's centre towards the viewer). That plane stays sharp; a point $\Delta$ off it is
spread over a disc $2R\,\Delta / D$ across, for a lens of radius $R$ a distance $D$ from the focal plane.

The aperture is given as the blur itself, not the lens: a point one scene size $S$ off the focal plane spreads over
$a$ points, so

$$R = \frac{a\,D}{2S},$$

whatever the camera's distance (an orthographic camera's lens sits at its front plane, $2S$ in front of the centre).
The lens point is uniform over the disc, $(r, \varphi) = (R\sqrt{u}, 2\pi v)$, drawn from independent hashed numbers
rather than R2 (where it would move together with the ray's place in the pixel). In the test, rays through one
point meet to within $10^{-9}$ on the focal plane and part by about $a$ one scene size off it, for orthographic and
perspective cameras alike.

### 28. Fog and light rays

Air with haze, mist or smoke in it scatters light: light crossing it fades, some of it is turned towards the eye on
the way, so lights glow, distance softens and, where light passes through gaps, beams of it stand in the air with
shadow between them. A scene's `fog` fills its bounds with a uniform medium: an extinction
$\sigma_t = -\ln(1 - d)/S$ (so a share $d$ of the light is lost across the scene's size $S$), an albedo (its tint: the
share of what it stops that it scatters) and a Henyey–Greenstein phase function

$$p(\theta) = \frac{1 - g^2}{4\pi\,(1 + g^2 - 2g\cos\theta)^{3/2}}$$

of asymmetry $g$ (`forward`): with $g > 0$ light keeps going mostly onward, and beams are brightest looking towards
the light.

**Free flight.** Along a segment through the fog a path draws where it would first scatter, $s = -\ln(1-\xi)/\sigma_t$
(density $\sigma_t e^{-\sigma_t s}$). If that lies before the surface (or the end of the fog), the path scatters
there: its weight takes the albedo (the extinction cancels against the density), the lights are gathered through
shadow rays weighted by $p(\theta)$, and it goes on in a direction drawn from $p$ (the cosine of
$\cos\theta = \frac{1}{2g}\left(1 + g^2 - \left(\frac{1 - g^2}{1 - g + 2g\xi}\right)^2\right)$). If not, it reaches
the surface unscattered, which happens with probability $e^{-\sigma_t \ell}$, exactly the light that gets through.
Every shadow ray, from a surface or from the fog, is dimmed by the fog it crosses, $e^{-\sigma_t \ell}$.

**Glowing surfaces in fog: equiangular sampling** (Kulla and Fajardo 2012). A lamp's light scattered in fog peaks
sharply where a ray passes close to it, and free flights rarely land there: the glow comes out grainy. So on every
segment through fog, the light of a point drawn on the glowing surfaces is also gathered at a point drawn by angle
as seen from it: with $\Delta$ the distance along the ray to the point abreast of the light and $D$ the light's
distance from the ray, $t = \Delta + D\tan\theta$ for $\theta$ uniform between the angles the segment's ends
subtend, density

$$p(t) = \frac{D}{(\theta_b - \theta_a)\,(D^2 + (t - \Delta)^2)},$$

densest right where the glow is. Its estimate
$\sigma_s\,e^{-\sigma_t (t - t_0)}\,p(\theta)\,L_e\,\frac{|\cos\theta_y|}{r^2}\,e^{-\sigma_t r} \big/ (p_A\,p(t))$ counts the glowing
surfaces' light in the fog; free flights then gather only the suns and the environment, and a path that meets a
glowing surface just after scattering in fog adds nothing (that light is counted already). In the test, a lamp's glow
seen past it matches the single-scattering integral $\int \sigma_s e^{-\sigma_t s} p(\theta) L_e \pi r_0^2 / r^2\,
e^{-\sigma_t r}\,ds$ to within 6 %.

In the tests the phase function integrates to 1 and its drawn directions have mean cosine $g$; an absorbing slab
dims a lit wall by $e^{-2\sigma_t \ell}$ (the light's way in and out) to within 3 %; scattering fog in front of a
black wall makes the lit air visible.

**Inside.** With `inside: true` the fog (even or smoke) fills the props' own box instead, a little inside its walls: smoke or fog held in a glass case.

**Smoke.** With `smoke` the fog fills a box round the scene's props instead (what stands on the floor or table, not the floor or table itself, with room each side and rising 2.5 times their height, or 3 times their width, above their base; the render covers all of it), so its swirls and plume are the size of the things in it, and its density varies through that box, thinning out towards the box's sides and top: $\sigma(\mathbf{x}) = \sigma_t\,\rho(\mathbf{x})$ with
$\rho \in [0, 1]$ fractal value noise (an integer-hashed lattice, trilinear with a smoothstep fade, `smokeDetail`
octaves at frequencies ×2.03, features `smokeScale` of the box's side) shaped as wisps (a smoothstep of the noise
against `smokeCover`), a plume (a column round the box's vertical axis whose radius grows with height, its edge
torn by the noise and billowing inside, fading in at the floor and out near the top) or low layers (the noise under a height falloff).
It drifts as $\rho(\mathbf{x} + \mathbf{v}\,t)$ with `smokeTime` $t$ (up and a little sideways), so stepping the
time animates it. Transmittance is marched, $e^{-\sum \sigma(\mathbf{x}_i)\,\Delta t}$ with 128 steps across the
box's side (at most 512) and the first sample jittered by a hash of the ray's origin (no banding); a free flight ends
where the marched optical depth reaches $-\ln(1-\xi)$, which samples $t$ in proportion to $\sigma(t)\,T(t)$, so the
path's weight stays the albedo; the equiangular estimate uses $\sigma(\mathbf{x})$ at its point and the marched
transmittance to it. The GPU kernel computes the same noise (the same integer hash) and marches the same way. In the
tests the marched transmittance matches a fine sum of the optical depth, the share of flights that stop is
$1 - T$ and they stop in denser smoke than the average along the ray, a plume is densest in its column, and the GPU's
smoke renders as the CPU's.

### 29. Ray-traced video

`splinx.three.render_video(frame, W, H, seconds, fps)` renders an animation of a ray-traced scene: `frame(t)` draws
it at time $t$ (0 at the start, 1 at the end or, looping, where it starts again). Every frame is traced to the end by
a headless engine of its own (`workers` at once) and the frames are encoded as an H.264 MP4. Run from the app's Script
panel, the finished frames also fill the panel's Timeline as images, so play, pause, loop and scrub show them at full
quality at once, without tracing again. Every frame uses the same samples and the same per-pixel noise pattern, so a
still part of the scene doesn't shimmer from frame to frame.

**Turntables.** `turntable(build, …)` spins the scene once round: `build(angle)` passes the angle on as `spin`, a
turn about the solid's own vertical axis applied before the camera's. The camera's rotation is $R_z R_y R_x$, so a
plain `rotateY` turns about the viewer's vertical axis after the tilt, and half way round the solid shows its
underside; with `spin`, the rotation is $R_z R_y R_x R_{\text{spin}}$, read back as the same three angles
($y = \arcsin(-m_{20})$, $x = \operatorname{atan2}(m_{21}, m_{22})$, $z = \operatorname{atan2}(m_{10}, m_{00})$), and
the tilt stays as it is all the way round. Solids resting on the page turn on it instead (`spinAxis: "page"`, $R_z R_y R_x R_{z,\text{spin}}$): their shadows on the page turn with them; Render 3D Video picks it when the page catches shadows.

**Environment light in caustics and on the page.** With caustics on, shadow rays treat glass as opaque and the light
through it arrives as photons; so an environment sends photons too. The scene's lights and the environment share the
photon budget by their light (the environment's counted as $\frac{1}{\pi}\int L\,d\omega$). An environment photon
leaves in a direction $\omega$ drawn in proportion to its light (as its shadow rays are), from the rectangle facing
$\omega$ that covers the glass and metal, carrying

$$\Phi = \frac{L(\omega)\,A(\omega)}{p(\omega)\,n},$$

for the rectangle's area $A$; a sunset's sun then focuses through glass like a light's. Photons crossing fog are dimmed
by it, $e^{-\sigma_t \ell}$ per stretch. The page's shadow catcher takes the environment too: its unshadowed light on
the page, $E = \int L(\omega)\max(0, \omega\cdot\mathbf{n})\,d\omega$, is summed once over the image, and each sample adds
what the solids keep of a drawn direction's light, $L\,(\omega\cdot\mathbf{n})(1 - T)/p$, so the page shows the soft
shadows of an overcast sky or a studio. In the tests, an environment's small bright disc alone focuses through a glass
ball into a caustic over twice as bright as its direct light, and an even sky alone shades the page beside a ball and
not far from it.

**Caustics on the page.** The page itself catches focused light: a photon that went through glass or off metal and
reaches the shadow catcher's plane before any surface lands there. The catcher then shades as a real glass's shadow
does: with caustics on, glass blocks the light like any solid, and the photons give back what it focuses,
$\text{shade} = \max\!\left(0, \text{missed} - E_{\text{caustic}}\right)/E$, so a glass ball's shadow on the page has its
bright caustic inside. With an environment, the render covers its sun's shadows (the scene's corners cast along its
brightest direction) and half the scene's size round them, where its sky's soft shade fades out.

**From the app.** File › Render 3D Video… (or the 3D panel's Render Video button; `threeD.renderVideo` for scripts and
agents) does the same without Python. Its dialog sets the length, frame rate, motion (turn round, smoke drifts, or
both; drifting by default when a scene has smoke), resolution (720p to 4K across the first artboard), quality (64 or
256 samples, or each scene's own) and whether the GPU renders. The selected 3D objects move (all of the page's when
none is selected): each frame sets their `spin` and their fog's `smokeTime` for its time and renders the whole
artboard as an export does (`RenderOptions::gpu` sends the ray tracing to the GPU, in timed calls, the CPU taking
what it declines), on a thread of its own; the frames go to a temporary folder, the status bar counts them with the
time left (from the frames so far), and Stop Video ends it. Then they become a new document's Timeline (play, scrub,
loop; at most 2560 px wide) and, with ffmpeg installed, an H.264 MP4 at full resolution, white behind where a frame
is see-through.
