//! Example search for agents: `find_examples` ranks the `splinx` package's example scripts
//! (`clients/python/examples`) for a request, from their docstrings, file names, the pack names
//! they use and a small hand-written tag map, and shows the best few with their opening lines;
//! `get_example` reads one in full. Starting from the closest example beats writing from scratch.

use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::backend::Backend;
use crate::tools::ToolResult;

type Args = Map<String, Value>;

/// Results `find_examples` returns at most, and by default.
const MAX_RESULTS: usize = 5;
const DEFAULT_RESULTS: usize = 3;
/// Lines of each result shown.
const EXCERPT_LINES: usize = 60;
/// The longest example read (bytes).
const MAX_FILE: u64 = 400_000;

/// Words the examples are also found by (beyond their own text), by path. They say what an example is about, so
/// they weigh as much as its file name and more than the words its docstring mentions in passing.
const TAGS: &[(&str, &str)] = &[
    ("chem/sn2.py", "sn2 substitution nucleophilic mechanism reaction curly arrows backside attack walden inversion transition state organic"),
    ("chem/diels_alder.py", "diels alder cycloaddition pericyclic mechanism reaction curly arrows ring organic"),
    ("chem/diels_alder_orbitals.py", "frontier molecular orbitals homo lumo huckel lobes overlap phase symmetry allowed woodward hoffmann"),
    (
        "chem/protein_pocket.py",
        "protein binding pocket ligand drug inhibitor fly into camera active site residue highlight label hiv protease 1hsg indinavir surface chain orbit",
    ),
    (
        "chem/protein_folding.py",
        "protein folding fold folds random coil unfolded native state go model structure based langevin dynamics simulation hydrogen bonds hbonds contacts contact map hydrophobic collapse burial water transition state lock in folding nucleus settled rmsd hairpin protein g b1 1pga ghost",
    ),
    (
        "chem/folding_funnel.py",
        "folding funnel energy surface landscape 3d axes progress coordinates q rmsd path ball rolling down protein g b1 fold",
    ),
    (
        "chem/protein_cartoon.py",
        "protein cartoon ribbon helix helices sheet strand arrows fold ubiquitin pdb structure secondary surface biochemistry",
    ),
    ("chem/acid_base.py", "acid base proton transfer mechanism reaction curly arrows deprotonation"),
    ("chem/caffeine_2d_to_3d.py", "unfold 2d 3d skeletal formula molecule structure rotate"),
    ("chem/caffeine.py", "molecule 3d ball stick rotate orbit highlight atoms"),
    ("chem/helicene.py", "molecule helix aromatic rings 3d skeletal"),
    ("anim/create_uncreate.py", "write text reveal draw outlines appear disappear handwriting"),
    ("anim/easings.py", "easing timing curves motion speed"),
    ("anim/grow.py", "appear grow arrow spin entrance"),
    ("anim/highlights.py", "emphasis highlight indicate flash circumscribe focus attention"),
    ("anim/inset.py", "zoom magnify inset detail"),
    ("anim/layout.py", "arrange next to layout cards labels follow"),
    ("anim/rotate_scale.py", "rotate spin scale pulse wheel"),
    ("anim/swap_type_speed.py", "swap cycle typing caret type speed"),
    ("anim/z_order.py", "z order layering cards dark background"),
    ("anim/slides.py", "slides slide presentation present lecture talk deck click beamer pdf html loop"),
    ("morph_demo.py", "equation morph transform latex algebra derivation formula"),
    ("readme_transitions.py", "transform morph transitions shapes equations"),
    ("fourier_explainer.py", "fourier series epicycles circles drawing curve photo"),
    ("fourier_portrait.py", "fourier series epicycles portrait drawing"),
    ("fourier_lines.py", "line drawing photo contour curve"),
    ("maurer_rose.py", "rose polar curve pattern"),
    ("klein_heat.py", "3d surface heat kernel diffusion topology mesh"),
    ("alexander.py", "3d topology wireframe fractal camera"),
    ("readme_cobordism.py", "3d topology surface heat mesh"),
    ("three/solids.py", "3d sphere torus cylinder cone cube shaded orbit camera"),
    ("geo/booleans.py", "union intersection difference exclusion boolean shapes venn"),
    ("geo/marks.py", "underline strike annotation backdrop complex plane derivation"),
    ("geo/shapes.py", "polygon star pie chart sector angle triangle geometry arrows"),
    ("plot/matrix_table.py", "matrix multiplication linear algebra table cells"),
    ("plot/number_line_polar_implicit.py", "number line polar implicit curve graph plot"),
    ("cs/code_block.py", "code python syntax typing program"),
    ("cs/graph_layouts.py", "graph network nodes edges tree layout"),
    ("physics/phase_flow.py", "vector field stream lines flow oscillator phase portrait differential equation"),
    (
        "math/linear_map.py",
        "linear map transformation matrix plane grid bends basis vectors unit cell determinant area rotation reflection orientation linear algebra",
    ),
    ("math/matrix_plane.py", "matrix entries tick drive plane grid follows live shear stretch rotation column basis vector linear algebra"),
    ("math/eigen_probe.py", "eigenvectors eigenvalues eigenlines eigen probe ring arrows shear rotation linear algebra"),
    ("math/matvec_basis.py", "matrix vector product columns linear combination tip to tail change of basis similar b inverse a b linear algebra"),
    (
        "math/gauss_jordan.py",
        "gauss jordan elimination row operations reduction rref echelon inverse augmented matrix pivots transpose linear algebra",
    ),
    (
        "math/products_determinants.py",
        "matrix multiplication product row column dot product determinant sarrus cofactor expansion minors linear algebra",
    ),
    (
        "math/factorizations.py",
        "eigendecomposition diagonalization svd singular value decomposition rotate stretch ellipse unit circle factorization linear algebra",
    ),
    ("math/space3d.py", "3d linear map space cube parallelepiped volume determinant lattice reflection inside out linear algebra"),
    ("math/fplot_poles.py", "function plot graph poles asymptotes tan reciprocal adaptive sampling calculus discontinuity"),
    ("math/conformal_grid.py", "conformal map grid z squared power right angles preserved critical point 1 over z inversion complex analysis"),
    ("math/domain_coloring.py", "domain coloring phase portrait colour wheel zeros poles modulus lines winding animation raster complex analysis"),
    ("math/domain_vector.py", "domain coloring vector phase sectors phase net isochromatic rays modulus circles still pdf complex analysis"),
    ("math/riemann_sphere.py", "riemann sphere stereographic projection lift plane infinity mobius flow loxodromic complex analysis"),
    ("math/contour_integral.py", "contour integral residue theorem pole winding deform contour partial integral 2 pi i complex analysis"),
    ("math/riemann_z_squared.py", "z squared flagship conformal grid phase colouring riemann sphere residue double pole complex analysis"),
    ("math/secant_tangent.py", "derivative tangent secant limit epsilon delta calculus"),
    ("math/taylor_poles.py", "taylor power series radius of convergence poles calculus"),
    ("math/ftc_darboux.py", "integral riemann darboux ftc fundamental theorem antiderivative calculus"),
    ("math/series_sums.py", "series partial sums geometric calculus"),
    ("math/gradient_langevin.py", "gradient level sets contour gradient descent langevin score surface calculus"),
    ("math/prob/gaussian_ring.py", "gaussian mixture density iso bands particles samples 8 gaussians ring probability"),
    ("math/prob/exact_matching.py", "optimal transport exact matching assignment permutation wasserstein w2 point clouds"),
    ("math/prob/mccann.py", "optimal transport coupling lines mccann displacement interpolation crescent ring"),
    ("math/prob/sinkhorn_anneal.py", "sinkhorn entropic optimal transport epsilon annealing coupling matrix kantorovich potentials duality"),
    ("math/prob/quantiles.py", "one dimensional optimal transport quantile functions sorting w1 wasserstein"),
    ("math/prob/gaussian_brenier.py", "gaussian brenier map optimal transport ellipses w2 geodesic empirical plan"),
    ("math/prob/beckmann_graph.py", "beckmann problem graph flux divergence w1 network flow mass packets"),
    ("math/prob/dirichlet_ternary.py", "dirichlet distribution simplex ternary plot density bands probability vectors"),
    ("math/prob/simplex_3d.py", "tetrahedron simplex slice product of simplices prism 3d probability"),
    ("math/prob/coarse_to_fine.py", "coarse to fine beckmann transport products of simplices duoprism hierarchical code commitment dbtm"),
    ("math/prob/fisher_rao.py", "fisher rao geodesic hellinger simplex information geometry sphere octant"),
    ("math/prob/categorical_diffusion.py", "categorical diffusion wright fisher dirichlet flow matching ctmc absorbing mask"),
    ("math/prob/forward_noising.py", "diffusion forward noising variance preserving exploding schedule two moons"),
    ("math/prob/reverse_generation.py", "diffusion reverse sde probability flow ode score field generation"),
    ("math/prob/reflow.py", "flow matching rectified flow reflow straight paths optimal transport coupling"),
    ("math/prob/schrodinger_bridge.py", "schrodinger bridge entropic optimal transport i2sb brownian bridge"),
    ("math/prob/flagship_mit.py", "diffusion flagship noise and back score sde ode flow matching straighter is cheaper"),
    ("math/prob/flagship_dartmouth.py", "transport on simplices flagship coarse to fine beckmann dirichlet fisher rao duoprism"),
    ("math/prob/flagship_eth.py", "i2sb flagship restoration degraded observation schrodinger bridge optimal transport"),
    ("diagram/penrose_domains.py", "venn diagram sets subset disjoint automatic layout penrose bundled domains graph vectors geometry"),
    ("diagram/penrose_basics.py", "venn diagram constraint layout penrose ensure encourage solver another layout"),
    ("diagram/penrose_trio.py", "penrose domain substance style trio languages"),
    ("diagram/penrose_ddg_domains.py", "simplicial complex triangle mesh wedge 2 vector bundled domains discrete differential geometry"),
    ("diagram/penrose_cotan.py", "cotan formula cotangent weights dual edge circumcentre angles alpha beta laplacian"),
    ("diagram/penrose_star_link.py", "star closure link vertex simplicial complex fan"),
    ("diagram/penrose_tetrahedron.py", "tetrahedron 3 simplex 3d diagram camera orbit depth"),
    ("diagram/penrose_curvature.py", "curvature osculating circle tangent normal turning angle plane curve discrete"),
    ("diagram/penrose_walk_on_spheres.py", "walk on spheres laplace monte carlo signed distance closest point"),
    ("diagram/penrose_stokes.py", "stokes theorem integration region grid clip outward normals boundary"),
    ("diagram/crane/halfedge_mesh.py", "halfedge mesh twin next orbits faces edges vertices polygon mesh"),
    ("diagram/crane/hodge_star.py", "hodge star primal dual cell vertex edge face discrete exterior calculus"),
    ("diagram/crane/circulation_flux.py", "circulation flux primal dual 1 form flow lines hodge"),
    ("diagram/crane/two_vectors.py", "2 vector wedge product parallelogram exterior algebra orientation normal"),
    ("diagram/crane/parallel_transport.py", "parallel transport sphere tangent plane holonomy geodesic triangle connection"),
    ("diagram/crane/exterior_derivative.py", "discrete exterior derivative oriented edges sums faces stokes"),
    ("diagram/crane/dec_diagram.py", "de rham commutative diagram discrete exterior calculus operators laplacian"),
    ("diagram/crane/div_curl.py", "divergence curl vector field glyphs grid arrows"),
    ("diagram/crane/cotan_identity.py", "cotan identity aspect ratio triangle cot alpha beta"),
    ("diagram/crane/dual_mesh.py", "delaunay voronoi circumcentric dual mesh triangulation"),
];

/// Packs an example can belong to.
const PACKS: &[&str] = &["anim", "plot", "geo", "three", "cs", "physics", "chem", "math", "diagram"];

fn tool(name: &str, title: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": {"type": "object", "properties": props, "required": required, "additionalProperties": false},
        "annotations": {"title": title, "readOnlyHint": true, "openWorldHint": false},
    })
}

/// The tools' definitions, in `tools/list` order.
pub fn definitions() -> Vec<Value> {
    vec![
        tool(
            "find_examples",
            "Find examples",
            "Search the `splinx` package's example scripts for the closest ones to a request (\"animate an SN2 mechanism\", \"equation morph\", \"3D surface orbit\"): the best matches with their path, a one-line description, the packs they use and their first lines. Start from the closest example when one fits and adapt it, instead of writing a script from scratch; get_example reads one in full.",
            json!({
                "query": {"type": "string", "description": "What the figure or animation should show, in words"},
                "pack": {"type": "string", "enum": PACKS, "description": "Only examples using this pack"},
                "limit": {"type": "integer", "minimum": 1, "maximum": MAX_RESULTS, "description": "How many results (default 3)"},
            }),
            &["query"],
        ),
        tool(
            "get_example",
            "Get example",
            "The full text of one of the `splinx` package's example scripts, by the path find_examples gave (e.g. \"chem/sn2.py\") or its file name (\"sn2.py\").",
            json!({"path": {"type": "string", "description": "The example's path relative to the examples folder"}}),
            &["path"],
        ),
    ]
}

/// Run one of these tools; `None` for other tools.
pub fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Option<Result<ToolResult, String>> {
    Some(match name {
        "find_examples" => find(b, a).map(ToolResult::text),
        "get_example" => get(b, a).map(ToolResult::text),
        _ => return None,
    })
}

/// One example script, read for searching.
#[derive(Debug)]
pub struct Example {
    /// Relative to the examples folder, with `/`.
    pub path: String,
    pub description: String,
    /// The docstring, the file name, the tags and the API names it uses, lowercase.
    words: Vec<(String, u32)>,
    /// The file name's words (stop words left out): what the example is about.
    name: Vec<String>,
    pub packs: Vec<String>,
    pub text: String,
}

/// The examples folder: `$SPLINX_EXAMPLES`, else next to the `splinx` package the app's Python
/// scripts run with, else this repository's (beside the binary in `target/`, or where it was built).
pub fn examples_dir(b: &mut dyn Backend) -> Option<PathBuf> {
    let ok = |p: &Path| p.join("chem").is_dir() || p.join("README.md").is_file();
    if let Some(d) = std::env::var_os("SPLINX_EXAMPLES").map(PathBuf::from).filter(|p| p.is_dir()) {
        return Some(d);
    }
    if b.has_ui()
        && let Ok(cmd) = b.call("engine.execute", json!({"command": "script.python", "params": {}}))
        && let Some(pp) = cmd.pointer("/env").and_then(Value::as_object).and_then(|e| e.get("PYTHONPATH")).and_then(Value::as_str)
    {
        for entry in std::env::split_paths(pp) {
            let d = entry.join("examples");
            if entry.join("splinx").is_dir() && ok(&d) {
                return Some(d);
            }
        }
    }
    // beside the binary: a repository build, then the package the installers bundle (as the app finds it)
    let beside = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
        .map(|d| ["../../clients/python", "../Resources/python", "../share/splinx/python", "python"].map(|p| d.join(p).join("examples")));
    let built = Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python/examples")));
    beside.into_iter().flatten().chain(built).find(|p| ok(p))
}

fn docstring(text: &str) -> String {
    let t = text.trim_start();
    for q in ["\"\"\"", "'''"] {
        if let Some(rest) = t.strip_prefix(q)
            && let Some(end) = rest.find(q)
        {
            return rest[..end].trim().to_string();
        }
    }
    String::new()
}

/// Lowercase words of `s` (letters and digits), each cut to a stem.
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| stem(&w.to_lowercase())).collect()
}

fn stem(w: &str) -> String {
    for suffix in ["ations", "ation", "ings", "ing", "ies", "es", "ed", "s"] {
        if let Some(base) = w.strip_suffix(suffix)
            && base.chars().count() >= 3
        {
            return base.to_string();
        }
    }
    w.to_string()
}

/// Words that say nothing about which example fits.
const STOP: &[&str] = &[
    "a",
    "an",
    "the",
    "of",
    "and",
    "or",
    "to",
    "in",
    "on",
    "with",
    "for",
    "from",
    "into",
    "it",
    "its",
    "make",
    "show",
    "draw",
    "animate",
    "anim",
    "animation",
    "figure",
    "me",
    "i",
    "want",
    "please",
    "some",
    "that",
    "this",
    "is",
    "as",
    "by",
    "then",
    "one",
    "how",
];

impl Example {
    pub fn read(root: &Path, path: &Path) -> Option<Example> {
        if std::fs::metadata(path).ok()?.len() > MAX_FILE {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        let rel = path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
        let doc = docstring(&text);
        let description = doc.split("\n\n").next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
        let description = match description.find(". ") {
            Some(i) if i > 30 => description[..=i].to_string(),
            _ => description,
        };
        let folder = rel.split_once('/').map(|(f, _)| f.to_string());
        let mut packs: Vec<String> = PACKS
            .iter()
            .filter(|p| folder.as_deref() == Some(**p) || text.contains(&format!("from splinx import {p}")) || text.contains(&format!("splinx.{p}")))
            .map(|p| p.to_string())
            .collect();
        // Plays and Anims are the anim pack's, imported through `sx`.
        if !packs.iter().any(|p| p == "anim") && (text.contains("sx.play(") || text.contains("sx.Anim(")) {
            packs.push("anim".into());
        }
        let tags = TAGS.iter().find(|(p, _)| *p == rel).map_or("", |(_, t)| *t);
        let mut ws: Vec<(String, u32)> = vec![];
        let mut add = |text: &str, weight: u32| ws.extend(words(text).into_iter().map(|w| (w, weight)));
        add(&rel.replace(['_', '/', '.'], " "), 4);
        add(&doc, 3);
        add(tags, 4);
        add(&packs.join(" "), 2);
        // The API names it calls: sx.Transform, chem.reaction, P.streamlines …
        let mut api = String::new();
        for (i, _) in text.match_indices('.') {
            let name: String = text[i + 1..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if name.len() > 2 && text[i + 1 + name.len()..].starts_with('(') {
                api.push_str(&name.replace('_', " "));
                api.push(' ');
            }
        }
        add(&api, 1);
        let stem_name = rel.rsplit('/').next().unwrap_or(&rel).trim_end_matches(".py").replace('_', " ");
        let name = words(&stem_name).into_iter().filter(|w| !STOP.contains(&w.as_str())).collect();
        Some(Example { path: rel, description, words: ws, name, packs, text })
    }

    /// How well the example fits the query's words.
    pub fn score(&self, query: &[String]) -> u32 {
        query
            .iter()
            .map(|q| self.words.iter().filter(|(w, _)| w == q || (q.len() >= 4 && w.starts_with(q.as_str()))).map(|(_, k)| *k).max().unwrap_or(0))
            .sum()
    }

    /// The file name's words the query doesn't ask for: an example named for more than the request (a world of
    /// Diels–Alder reactions for "Diels–Alder with curly arrows") ranks below the one named for just that.
    pub fn unasked(&self, query: &[String]) -> u32 {
        self.name.iter().filter(|w| !query.iter().any(|q| q == *w || (q.len() >= 4 && w.starts_with(q.as_str())))).count() as u32
    }

    /// The opening of the example: its first lines.
    pub fn excerpt(&self) -> String {
        let lines: Vec<&str> = self.text.lines().collect();
        let mut out = lines.iter().take(EXCERPT_LINES).copied().collect::<Vec<_>>().join("\n");
        if lines.len() > EXCERPT_LINES {
            out.push_str(&format!("\n# … {} more lines (get_example)", lines.len() - EXCERPT_LINES));
        }
        out
    }
}

/// Every example under `root`, by path.
pub fn index(root: &Path) -> Vec<Example> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !name.starts_with(['.', '_']) && name != "figs" {
                    stack.push(p);
                }
            } else if name.ends_with(".py")
                && let Some(x) = Example::read(root, &p)
            {
                out.push(x);
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// The best `limit` examples for `query` (none score: none).
pub fn search<'a>(all: &'a [Example], query: &str, pack: Option<&str>, limit: usize) -> Vec<&'a Example> {
    let q: Vec<String> = words(query).into_iter().filter(|w| !STOP.contains(&w.as_str())).collect();
    // Ranked by the words matched less one per name word not asked for; on a tie the better match (name and tag
    // words over docstring mentions) first, then the shorter (more basic) name.
    let mut scored: Vec<(i64, u32, &Example)> = all
        .iter()
        .filter(|e| pack.is_none_or(|p| e.packs.iter().any(|x| x == p)))
        .map(|e| (e.score(&q), e))
        .filter(|(s, _)| *s > 0)
        .map(|(s, e)| (i64::from(s) - i64::from(e.unasked(&q)), s, e))
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.name.len().cmp(&b.2.name.len())).then_with(|| a.2.path.cmp(&b.2.path))
    });
    scored.into_iter().take(limit).map(|(_, _, e)| e).collect()
}

fn find(b: &mut dyn Backend, a: &Args) -> Result<String, String> {
    let query = a.get("query").and_then(Value::as_str).map(str::trim).filter(|q| !q.is_empty()).ok_or("missing string argument `query`")?;
    let pack = a.get("pack").and_then(Value::as_str).filter(|p| !p.is_empty());
    if let Some(p) = pack
        && !PACKS.contains(&p)
    {
        return Err(format!("pack must be one of {}", PACKS.join(", ")));
    }
    let limit = a.get("limit").and_then(Value::as_u64).map_or(DEFAULT_RESULTS, |l| (l as usize).clamp(1, MAX_RESULTS));
    let root = examples_dir(b).ok_or("the `splinx` package's examples folder wasn't found (set $SPLINX_EXAMPLES)")?;
    let all = index(&root);
    let hits = search(&all, query, pack, limit);
    if crate::agent_log::enabled() {
        note_search(query, pack, &hits);
    }
    if hits.is_empty() {
        let list: Vec<&str> = all.iter().map(|e| e.path.as_str()).collect();
        return Ok(format!("No example matches \"{query}\". The examples: {}. Write the script from python_help.", list.join(", ")));
    }
    let mut out = format!(
        "{} example(s) for \"{query}\" (adapt the closest one; get_example reads one in full). In the Script panel end the script with `.preview()` on its sx.Anim instead of an example's .mp4() / .gif(), which also write files:\n",
        hits.len()
    );
    for e in hits {
        out.push_str(&format!("\n## {}\n{}\npacks: {}\n```python\n{}\n```\n", e.path, e.description, e.packs.join(", "), e.excerpt()));
    }
    Ok(out)
}

/// For the agent log: a query that matched nothing, or whose best example matched fewer than half
/// of its words (a candidate for a new example or new tags).
fn note_search(query: &str, pack: Option<&str>, hits: &[&Example]) {
    let q: Vec<String> = words(query).into_iter().filter(|w| !STOP.contains(&w.as_str())).collect();
    let matched = hits.first().map_or(0, |e| q.iter().filter(|w| e.score(std::slice::from_ref(*w)) > 0).count());
    if !hits.is_empty() && matched * 2 >= q.len() {
        return;
    }
    let mut v = json!({"query": crate::agent_log::pyerr::cap(query, 120), "hits": hits.len(), "matched": matched, "words": q.len()});
    if let Some(p) = pack {
        v["pack"] = json!(p);
    }
    if let Some(top) = hits.first() {
        v["top"] = json!(top.path);
    }
    crate::agent_log::note("weak_search", v);
}

/// `path` relative and inside the folder: no `..`, no root, a `.py` file.
fn safe(path: &str) -> Option<PathBuf> {
    let p = Path::new(path.trim());
    let ok = p.extension().is_some_and(|e| e == "py") && p.components().all(|c| matches!(c, Component::Normal(_)));
    ok.then(|| p.to_path_buf())
}

fn get(b: &mut dyn Backend, a: &Args) -> Result<String, String> {
    // agents often call it by the example's file name; a bare name is looked up under the examples folder
    let path = ["path", "name", "example"]
        .iter()
        .find_map(|k| a.get(*k).and_then(Value::as_str))
        .ok_or("missing string argument `path` (an example's path as find_examples gives it)")?;
    let root = examples_dir(b).ok_or("the `splinx` package's examples folder wasn't found (set $SPLINX_EXAMPLES)")?;
    let path = if path.contains('/') { path.to_string() } else { find_by_name(&root, path).unwrap_or_else(|| path.to_string()) };
    let path = path.as_str();
    let rel = safe(path.trim_start_matches("examples/"))
        .ok_or("path: an example's .py path relative to the examples folder (as find_examples gives it)")?;
    let file = root.join(&rel);
    if std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0) > MAX_FILE {
        return Err(format!("{path} is too long to read here"));
    }
    std::fs::read_to_string(&file)
        .map(|t| format!("# examples/{}\n{t}", rel.to_string_lossy()))
        .map_err(|_| format!("no example {path} (find_examples lists them)"))
}

/// The path, relative to `root`, of the one example named `name` (with or without `.py`) in any folder.
fn find_by_name(root: &Path, name: &str) -> Option<String> {
    let want = if name.ends_with(".py") { name.to_string() } else { format!("{name}.py") };
    let mut found = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.file_name().is_some_and(|f| f == want.as_str()) {
                found.push(p.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_examples() -> Vec<Example> {
        index(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python/examples")))
    }

    fn top(all: &[Example], q: &str, pack: Option<&str>) -> Vec<String> {
        search(all, q, pack, 3).iter().map(|e| e.path.clone()).collect()
    }

    #[test]
    fn requests_find_their_examples() {
        let all = repo_examples();
        assert!(all.len() >= 30, "{}", all.len());
        assert_eq!(top(&all, "animate an SN2 mechanism", None)[0], "chem/sn2.py");
        assert_eq!(top(&all, "show caffeine unfolding from 2D into 3D", None)[0], "chem/caffeine_2d_to_3d.py");
        assert_eq!(top(&all, "Diels-Alder reaction with curly arrows", None)[0], "chem/diels_alder.py");
        assert_eq!(top(&all, "HOMO and LUMO orbital lobes overlapping", None)[0], "chem/diels_alder_orbitals.py");
        assert_eq!(top(&all, "a protein cartoon with helices and sheets", None)[0], "chem/protein_cartoon.py");
        assert_eq!(top(&all, "fly into the binding pocket of a protein with its drug", None)[0], "chem/protein_pocket.py");
        assert_eq!(top(&all, "HIV protease with its inhibitor bound", Some("chem"))[0], "chem/protein_pocket.py");
        assert_eq!(top(&all, "a protein folding from a random coil", None)[0], "chem/protein_folding.py");
        assert_eq!(top(&all, "folding with hydrogen bonds snapping in and the folding nucleus", None)[0], "chem/protein_folding.py");
        assert_eq!(top(&all, "a folding funnel: the energy surface in 3D with a ball rolling down", None)[0], "chem/folding_funnel.py");
        assert_eq!(top(&all, "protein folding energy landscape", Some("chem"))[0], "chem/folding_funnel.py");
        assert_eq!(top(&all, "protein G folds into its native structure", Some("chem"))[0], "chem/protein_folding.py");
        assert_eq!(top(&all, "morph one equation into another", None)[0], "morph_demo.py");
        assert_eq!(top(&all, "a vector field with stream lines", None)[0], "physics/phase_flow.py");
        assert_eq!(top(&all, "graph network layouts", Some("cs"))[0], "cs/graph_layouts.py");
        assert!(top(&all, "rotating molecule", Some("geo")).iter().all(|p| p.starts_with("geo/") || !p.starts_with("chem/")));
        assert!(search(&all, "zzqx", None, 3).is_empty());
    }

    #[test]
    fn diagram_requests_find_the_diagram_examples() {
        let all = repo_examples();
        assert!(top(&all, "Venn diagram sets subset disjoint automatic layout", None)[0].starts_with("diagram/penrose_"));
        assert_eq!(top(&all, "halfedge mesh with twin and next", None)[0], "diagram/crane/halfedge_mesh.py");
        assert_eq!(top(&all, "parallel transport on a sphere and holonomy", None)[0], "diagram/crane/parallel_transport.py");
        assert_eq!(top(&all, "the cotan formula with the dual edge", None)[0], "diagram/penrose_cotan.py");
        assert_eq!(top(&all, "star closure link of a vertex", Some("diagram"))[0], "diagram/penrose_star_link.py");
        assert_eq!(top(&all, "divergence and curl vector fields", None)[0], "diagram/crane/div_curl.py");
    }

    #[test]
    fn math_requests_find_the_math_pack() {
        let all = repo_examples();
        assert_eq!(top(&all, "a linear transformation bending the grid with basis vectors", None)[0], "math/linear_map.py");
        assert_eq!(top(&all, "eigenvectors of a shear", None)[0], "math/eigen_probe.py");
        assert_eq!(top(&all, "Gauss-Jordan elimination with row operations", None)[0], "math/gauss_jordan.py");
        assert_eq!(top(&all, "compute a matrix inverse by row reduction", None)[0], "math/gauss_jordan.py");
        assert_eq!(top(&all, "determinant by cofactor expansion", None)[0], "math/products_determinants.py");
        assert_eq!(top(&all, "singular value decomposition: rotate, stretch, rotate", None)[0], "math/factorizations.py");
        assert_eq!(top(&all, "change of basis", None)[0], "math/matvec_basis.py");
        assert_eq!(top(&all, "a 3D linear map turning a cube into a parallelepiped", None)[0], "math/space3d.py");
        assert_eq!(top(&all, "plot tan x with its poles", None)[0], "math/fplot_poles.py");
        assert_eq!(top(&all, "matrix entries driving the plane", Some("math"))[0], "math/matrix_plane.py");
        assert_eq!(top(&all, "conformal map of z squared", None)[0], "math/conformal_grid.py");
        assert_eq!(top(&all, "domain coloring", None)[0], "math/domain_coloring.py");
        assert_eq!(top(&all, "phase portrait as crisp vector sectors for a PDF", None)[0], "math/domain_vector.py");
        assert_eq!(top(&all, "riemann sphere stereographic", None)[0], "math/riemann_sphere.py");
        assert_eq!(top(&all, "contour integral residue", None)[0], "math/contour_integral.py");
        assert_eq!(top(&all, "z squared on the riemann sphere", Some("math"))[0], "math/riemann_z_squared.py");
        let lm = all.iter().find(|e| e.path == "math/linear_map.py").unwrap();
        assert!(lm.packs.iter().any(|p| p == "math"), "{:?}", lm.packs);
        assert!(top(&all, "matrix", Some("math")).iter().all(|p| p.starts_with("math/")));
    }

    #[test]
    fn calculus_and_probability_requests_find_their_examples() {
        let all = repo_examples();
        assert_eq!(top(&all, "schrodinger bridge", None)[0], "math/prob/schrodinger_bridge.py");
        assert_eq!(top(&all, "coarse to fine beckmann", None)[0], "math/prob/coarse_to_fine.py");
        assert_eq!(top(&all, "taylor series radius of convergence", None)[0], "math/taylor_poles.py");
        assert_eq!(top(&all, "epsilon delta limit", None)[0], "math/secant_tangent.py");
        assert_eq!(top(&all, "langevin score field", None)[0], "math/gradient_langevin.py");
        assert_eq!(top(&all, "sinkhorn annealing", None)[0], "math/prob/sinkhorn_anneal.py");
        assert_eq!(top(&all, "fisher rao geodesic", None)[0], "math/prob/fisher_rao.py");
        let ot = top(&all, "optimal transport", Some("math"));
        assert!(!ot.is_empty() && ot.iter().all(|p| p.starts_with("math/prob/")), "{ot:?}");
        // An example that only mentions a topic in passing (the slides lecture's tour) ranks below the ones about it.
        let ot = top(&all, "optimal transport", None);
        assert!(ot.iter().all(|p| p.starts_with("math/prob/")), "{ot:?}");
        assert_eq!(top(&all, "a slide presentation for a lecture", None)[0], "anim/slides.py");
    }

    #[test]
    fn examples_have_descriptions_and_every_tag_names_a_file() {
        let all = repo_examples();
        for e in &all {
            assert!(!e.description.is_empty(), "{} has no docstring", e.path);
        }
        for (path, _) in TAGS {
            assert!(all.iter().any(|e| e.path == *path), "tag map names a missing example: {path}");
        }
        let sn2 = all.iter().find(|e| e.path == "chem/sn2.py").unwrap();
        assert_eq!(sn2.packs, ["chem", "anim"], "its folder's pack, and anim for its timeline");
        assert!(sn2.description.starts_with("SN2: hydroxide attacks bromomethane"), "{}", sn2.description);
    }

    #[test]
    fn the_tools_search_and_read_through_a_backend() {
        let mut h = crate::Headless::with_document();
        let args = |v: Value| v.as_object().cloned().unwrap();
        let r = dispatch(&mut h, "find_examples", &args(json!({"query": "SN2 mechanism", "limit": 2}))).unwrap().unwrap();
        let text = r.content[0]["text"].as_str().unwrap();
        assert!(text.contains("## chem/sn2.py") && text.contains("chem.textbook(\"sn2\")"), "{text}");
        let r = dispatch(&mut h, "get_example", &args(json!({"path": "chem/sn2.py"}))).unwrap().unwrap();
        assert!(r.content[0]["text"].as_str().unwrap().starts_with("# examples/chem/sn2.py\n\"\"\"SN2"));
        // by its file name too, as agents often ask (the key `name` or `path`, with or without `.py`)
        for a in [json!({"name": "sn2.py"}), json!({"path": "sn2"})] {
            let r = dispatch(&mut h, "get_example", &args(a)).unwrap().unwrap();
            assert!(r.content[0]["text"].as_str().unwrap().starts_with("# examples/chem/sn2.py\n"));
        }
        assert!(dispatch(&mut h, "get_example", &args(json!({"name": "no_such_example"}))).unwrap().is_err());
        for bad in ["../README.md", "/etc/passwd", "chem/../../x.py", "chem/sn2.txt"] {
            assert!(dispatch(&mut h, "get_example", &args(json!({"path": bad}))).unwrap().is_err(), "{bad}");
        }
        assert!(dispatch(&mut h, "find_examples", &args(json!({"query": "x", "pack": "nope"}))).unwrap().is_err());
        assert!(dispatch(&mut h, "draw_shape", &Args::new()).is_none());
    }
}
