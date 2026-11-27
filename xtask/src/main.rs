//! Workspace tooling: `cargo xtask <command>`.
//!
//! Pure Rust (std + serde_json). External tools (`cargo`, `curl`, `tar`) are
//! invoked through `std::process::Command`.

mod assets;
mod brands;
mod bundle;
mod ico;
mod layers;
mod stats;
mod version;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  assets          check that every icon/image/font/asset is attributed in ASSETS.md
  brands          check that user-visible text (labels, params docs, MCP, docs, packaging) names no other vendor's products
  layers          enforce the crate dependency layering (plan/architecture.md §3)
  wasm [crate…]   cargo check --target wasm32-unknown-unknown for the wasm-safe crates (or only the
                  named ones, e.g. `cargo xtask wasm splinx-engine` before a commit that touches it)
  ci              fmt --check, clippy -D warnings, test, assets, brands, layers, wasm (stops at first failure)
  corpus [--download]
                  show where test corpora live; --download fetches PngSuite into corpus/pngsuite
  bundle          build dist/Splinx.app (macOS) with assets/app-icon/splinx.icns
  ico <out.ico> <png>...
                  pack PNGs into a Windows .ico (used by packaging/icons.sh)
  stats [--exact] count tests and lines per crate (--exact: ask the test harness via `-- --list`)
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let result = match args.first().map(String::as_str) {
        Some("assets") => assets::run(&root()),
        Some("brands") => brands::run(&root()),
        Some("layers") => cmd_layers(),
        Some("wasm") => cmd_wasm_of(&rest),
        Some("ci") => cmd_ci(),
        Some("corpus") => cmd_corpus(rest.contains(&"--download")),
        Some("bundle") => bundle::run(&root()),
        Some("ico") => ico::run(&rest),
        Some("version") => version::run(&root(), &rest),
        Some("stats") => stats::run(&root(), rest.contains(&"--exact")),
        Some("-h" | "--help" | "help") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Workspace root (parent of the xtask crate).
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask has a parent dir").to_path_buf()
}

/// Tracked and untracked (not ignored) files that exist, relative to `root`.
pub fn repo_files(root: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!("git ls-files failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).lines().filter(|l| root.join(l).exists()).map(str::to_owned).collect())
}

pub fn cargo() -> Command {
    let mut c = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    c.current_dir(root());
    c
}

fn run(mut cmd: Command, what: &str) -> Result<(), String> {
    eprintln!("$ {what}");
    let status = cmd.status().map_err(|e| format!("{what}: failed to spawn: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{what}: exited with {status}")) }
}

pub fn metadata() -> Result<serde_json::Value, String> {
    let out = cargo().args(["metadata", "--format-version", "1", "--no-deps"]).output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&out.stderr)));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: bad JSON: {e}"))
}

fn cmd_layers() -> Result<(), String> {
    let crates = layers::from_metadata(&metadata()?)?;
    println!("Dependency layering (plan/architecture.md §3)\n");
    println!("{:<28} {:<14} workspace deps", "crate", "layer");
    for c in &crates {
        let ws: Vec<String> = c
            .deps
            .iter()
            .filter(|d| d.workspace)
            .map(|d| {
                let k = match d.kind {
                    layers::DepKind::Normal => "",
                    layers::DepKind::Dev => " (dev)",
                    layers::DepKind::Build => " (build)",
                };
                format!("{}{k}", layers::short_name(&d.name))
            })
            .collect();
        println!("{:<28} {:<14} {}", c.name, layers::describe(layers::classify(&c.name)), ws.join(", "));
    }
    let violations = layers::check(&crates);
    println!();
    if violations.is_empty() {
        println!("OK: {} crates, no layering violations.", crates.len());
        Ok(())
    } else {
        println!("{} violation(s):", violations.len());
        for v in &violations {
            println!("  - {v}");
        }
        Err(format!("{} layering violation(s)", violations.len()))
    }
}

/// Workspace packages that must build for wasm32: all L0–L5 crates plus
/// the egui shell.
fn wasm_set() -> Result<Vec<String>, String> {
    let crates = layers::from_metadata(&metadata()?)?;
    Ok(crates
        .into_iter()
        .filter(|c| match layers::classify(&c.name) {
            Some(layers::Class::Layer(l)) => l <= 5 || layers::short_name(&c.name) == "ui-egui",
            Some(layers::Class::Standalone) => true,
            _ => false,
        })
        .map(|c| c.name)
        .collect())
}

fn cmd_wasm() -> Result<(), String> {
    cmd_wasm_of(&[])
}

/// The wasm check of the crates named in `only` (each must be one that builds for the web), or of all of them.
fn cmd_wasm_of(only: &[&str]) -> Result<(), String> {
    let mut set = wasm_set()?;
    if !only.is_empty() {
        if let Some(bad) = only.iter().find(|n| !set.iter().any(|c| c == *n)) {
            return Err(format!("{bad} is not one of the crates that build for wasm: {}", set.join(", ")));
        }
        set.retain(|c| only.contains(&c.as_str()));
    }
    let mut results = Vec::new();
    for pkg in &set {
        let mut c = cargo();
        c.args(["check", "--target", "wasm32-unknown-unknown", "-p", pkg]);
        let ok = run(c, &format!("cargo check --target wasm32-unknown-unknown -p {pkg}")).is_ok();
        results.push((pkg.clone(), ok));
    }
    println!("\nwasm32-unknown-unknown check:");
    for (p, ok) in &results {
        println!("  {:<6} {p}", if *ok { "ok" } else { "FAIL" });
    }
    let failed = results.iter().filter(|r| !r.1).count();
    if failed == 0 { Ok(()) } else { Err(format!("{failed} crate(s) failed the wasm check")) }
}

fn cmd_ci() -> Result<(), String> {
    type Step = (&'static str, Box<dyn Fn() -> Result<(), String>>);
    let steps: Vec<Step> = vec![
        (
            "fmt",
            Box::new(|| {
                let mut c = cargo();
                c.args(["fmt", "--all", "--", "--check"]);
                run(c, "cargo fmt --all -- --check")
            }),
        ),
        (
            "clippy",
            Box::new(|| {
                let mut c = cargo();
                c.args(["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]);
                run(c, "cargo clippy --workspace --all-targets -- -D warnings")
            }),
        ),
        (
            "test",
            Box::new(|| {
                let mut c = cargo();
                c.args(["test", "--workspace"]);
                run(c, "cargo test --workspace")
            }),
        ),
        ("assets", Box::new(|| assets::run(&root()))),
        ("brands", Box::new(|| brands::run(&root()))),
        ("layers", Box::new(cmd_layers)),
        ("wasm", Box::new(cmd_wasm)),
    ];
    let mut done = Vec::new();
    for (name, f) in &steps {
        eprintln!("\n=== ci: {name} ===");
        if let Err(e) = f() {
            println!("\nCI summary:");
            for d in &done {
                println!("  ok    {d}");
            }
            println!("  FAIL  {name}: {e}");
            for (n, _) in steps.iter().skip(done.len() + 1) {
                println!("  skip  {n}");
            }
            return Err(format!("ci failed at `{name}`"));
        }
        done.push(*name);
    }
    println!("\nCI summary: all {} steps passed ({})", done.len(), done.join(", "));
    Ok(())
}

const PNGSUITE_URL: &str = "http://www.schaik.com/pngsuite/PngSuite-2017jul19.tgz";

fn cmd_corpus(download: bool) -> Result<(), String> {
    let corpus = root().join("corpus");
    println!(
        "Test corpora live under {} (git-ignored, never committed).
Tests that use a corpus skip cleanly when it is absent.

  corpus/pngsuite/   PngSuite (public domain) — splinx-codecs compares every file
                     against the `image` crate. Fetch: cargo xtask corpus --download
  corpus/psd/        PSD samples from MIT/BSD projects (ag-psd, psd-tools test data).
                     Copy files in manually; licences must be MIT/BSD/CC0.
  corpus/tiff/       libtiff pics (optional)
  corpus/exr/        OpenEXR sample images (optional)
  corpus/raw/        raw.pixls.us samples, CC0 (optional)
  corpus/gltf/       Khronos glTF sample assets (CC0 / CC-BY 4.0), pinned to one commit and
                     checked by SHA-256 — splinx-three and the glTF import read them.
                     Fetch: cargo xtask corpus --download
",
        corpus.display()
    );
    if !download {
        return Ok(());
    }
    let dest = corpus.join("pngsuite");
    std::fs::create_dir_all(&dest).map_err(|e| format!("create {}: {e}", dest.display()))?;
    let tgz = corpus.join("PngSuite-2017jul19.tgz");
    let mut curl = Command::new("curl");
    curl.args(["-fsSL", "-o"]).arg(&tgz).arg(PNGSUITE_URL);
    run(curl, &format!("curl {PNGSUITE_URL}"))?;
    let mut tar = Command::new("tar");
    tar.arg("-xzf").arg(&tgz).arg("-C").arg(&dest);
    run(tar, "tar -xzf PngSuite-2017jul19.tgz")?;
    let _ = std::fs::remove_file(&tgz);
    let n = std::fs::read_dir(&dest).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "png")).count()).unwrap_or(0);
    println!("PngSuite: {n} PNG files in {}", dest.display());
    if n == 0 {
        return Err("no PNG files extracted".into());
    }
    gltf_samples(&corpus.join("gltf"))
}

/// The Khronos glTF-Sample-Assets commit the glTF corpus is pinned to.
const GLTF_SAMPLES_COMMIT: &str = "e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea";

/// The glTF sample files read by the tests (path under Models/, SHA-256). Licences (each model's metadata.json):
/// CC0 1.0 or CC-BY 4.0; credited in ASSETS.md where a figure in the docs shows one.
const GLTF_SAMPLES: &[(&str, &str)] = &[
    ("AnimatedCube/glTF/AnimatedCube_BaseColor.png", "0750d5a03c1bebc640571e309f66c6e88efbff2ef4c120619466a7014551bb9a"),
    ("AnimatedCube/glTF/AnimatedCube.bin", "82de770fc82b48a77a33bb26abd4d7e75620491b36ddf98e8dca69fa73dd798c"),
    ("AnimatedCube/glTF/AnimatedCube.gltf", "59a3c451a5167b8ac4b59d61d4b94b2b7a215ee827efaed75629677a1217b552"),
    ("AnimatedTriangle/glTF/AnimatedTriangle_animation.bin", "ec3bdaac71a222034affffef8a9ec531563bc02a3720e513cd8bf852e270f99b"),
    ("AnimatedTriangle/glTF/AnimatedTriangle_geometry.bin", "898ed7f560dca9907a80c98be57fbbc0f3a092d2e3683b964ffcfa75c549ac62"),
    ("AnimatedTriangle/glTF/AnimatedTriangle.gltf", "d326af21f8d2ae6b3853f1f3e4e0d673053b1c5938659dfefe5d28c7a9f42f76"),
    ("Avocado/glTF-Binary/Avocado.glb", "ccc9c3ce56423720b09399c2351537207cd5a65f859f9e6e2f30922762f3abd4"),
    ("BoomBox/glTF-Binary/BoomBox.glb", "f8b918445ebdd006768232205a62f5182d2208ca57f84c6ccc084943c0bc8f15"),
    ("Box/glTF-Binary/Box.glb", "ed52f7192b8311d700ac0ce80644e3852cd01537e4d62241b9acba023da3d54e"),
    ("Box/glTF-Embedded/Box.gltf", "f98a369e29ffc754cc897f78d695754ac6812ba7ddcd23705dd8d4e258f5f13b"),
    ("Box/glTF/Box.gltf", "4a0d69eecfce0672a50b71dc218cbacec6c53fe2445040c235c6314b1b2c41b9"),
    ("Box/glTF/Box0.bin", "3266a8e39b9f425b3341cbe5eec7849f44310256bfa651e6b8b40c85ce0ccafb"),
    ("BoxAnimated/glTF-Binary/BoxAnimated.glb", "ad0d18d9a21df0d7c2bd3890e60ce69d60d39a55d9b82bacea7e77ac9e583839"),
    ("BoxTextured/glTF-Binary/BoxTextured.glb", "b510eca2e2ef33f62f9ed57d6e7ce2d10ebb2bdebc4a8e59d347719ba81abdf4"),
    ("Cameras/glTF/Cameras.bin", "2d73fc484aab11784e8773862e69b28cb7e0d7d1aadac6032ceea7c490cfd15e"),
    ("Cameras/glTF/Cameras.gltf", "5ca6b0ebf70411edd8a11427adeff23b1a2211ea7145f0964a95ac6573df9abc"),
    ("InterpolationTest/glTF-Binary/InterpolationTest.glb", "a86eb331b4a083715e75fe19a1f747eac5692d5b9ff120f1eaa457c23ba72bca"),
    ("Lantern/glTF-Binary/Lantern.glb", "a79458c4b02d695187a952f23a63b8bf278e7bc3d316a3c2a314f2d6974181f1"),
    ("MetalRoughSpheres/glTF-Binary/MetalRoughSpheres.glb", "450c05557b0823a10835e32c05caf77a7b175eba94516555c1c9bb084f563f01"),
    ("OrientationTest/glTF-Binary/OrientationTest.glb", "a91cf448f37de06ab61bc615e123692dd29ac185e6c69e1fdbf1cf53e41045b2"),
    ("SimpleSkin/glTF/SimpleSkin_animation.bin", "ff21b1bc3d0abbe53f7665060ec6c22d873b6e85a7669171a2b6b8ae01c39347"),
    ("SimpleSkin/glTF/SimpleSkin_geometry.bin", "35f0ca6bc07976c0aadc163d4737758989cfcc9870a99800004c4478fe698b63"),
    ("SimpleSkin/glTF/SimpleSkin_inverseBindMatrices.bin", "5844ab221cd2ad367420a248f6387b46e5f8498604427730a37ee96b4d4ec599"),
    ("SimpleSkin/glTF/SimpleSkin_skinningData.bin", "413bc8a8c0da673df767874e6f05f0b00c9261756a08586b9d555bd5535414b5"),
    ("SimpleSkin/glTF/SimpleSkin.gltf", "8d92e9888340eb98e82a65a1f8b037d9a1d9f09e5fd0b6ba6d40fd93700b3239"),
    ("SimpleSparseAccessor/glTF/SimpleSparseAccessor.bin", "8b01fde2d485b480626115ff804f972edb4ef87f23d2600054bcc859cee38f92"),
    ("SimpleSparseAccessor/glTF/SimpleSparseAccessor.gltf", "852cea1ab8665caca6bee912422ed246feb42819c9905ba17a542937e058825a"),
    ("TextureCoordinateTest/glTF-Binary/TextureCoordinateTest.glb", "fe75a63a0423c9a682bf46c3045b6328ae9c55abefc9a50adf3ec1d6dc6ea3b9"),
    ("TransmissionTest/glTF-Binary/TransmissionTest.glb", "dd9732dae5517f8605ad4324d78b077b969c3e8357c056280d0a4e4b67797d15"),
    ("Triangle/glTF/Triangle.bin", "898ed7f560dca9907a80c98be57fbbc0f3a092d2e3683b964ffcfa75c549ac62"),
    ("Triangle/glTF/Triangle.gltf", "6f4a8a1fbefbac2d0adde0800864279fd98c3f119077380e6840810ed62b6cfc"),
    ("TriangleWithoutIndices/glTF/TriangleWithoutIndices.bin", "d8b87038ed2ace74ed183166f6b0a541eab77f7184d50e65edc4bca5ccb5445a"),
    ("TriangleWithoutIndices/glTF/TriangleWithoutIndices.gltf", "b273d61fdbde2b2cd3aeadaae524776a9703c8354d5dfb5fd0da636724c4a62c"),
    ("WaterBottle/glTF-Binary/WaterBottle.glb", "b337e526fd6a162013c2984aeec163f5fbb4f717252724dfc3f3458bd51df94b"),
];

/// Download the glTF samples (pinned commit) into `dest`, each checked against its SHA-256.
fn gltf_samples(dest: &Path) -> Result<(), String> {
    for (rel, sha) in GLTF_SAMPLES {
        let path = dest.join(rel);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        }
        let url = format!("https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/{GLTF_SAMPLES_COMMIT}/Models/{rel}");
        let mut curl = Command::new("curl");
        curl.args(["-fsSL", "-o"]).arg(&path).arg(&url);
        run(curl, &format!("curl {url}"))?;
        let mut sum = Command::new("shasum");
        sum.args(["-a", "256"]).arg(&path);
        let out = sum.output().map_err(|e| format!("shasum: {e}"))?;
        let got = String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or_default().to_string();
        if got != *sha {
            let _ = std::fs::remove_file(&path);
            return Err(format!("{rel}: SHA-256 {got}, expected {sha}"));
        }
    }
    println!("glTF samples: {} files in {}", GLTF_SAMPLES.len(), dest.display());
    Ok(())
}
