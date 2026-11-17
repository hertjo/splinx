//! `splinx-cli`: Splinx from the command line.
//!
//! ```text
//! splinx-cli mcp [--connect 127.0.0.1:7979 | --headless]
//! splinx-cli serve [--stdio | --port N] [--max-connections N]
//! splinx-cli run [--in FILE] [--cmd id [--params '{json}']]... [--export out.svg]... [--scale 2]
//! splinx-cli commands
//! splinx-cli convert IN OUT [--scale 2] [--artboard 0 | --range 1-3,5] [--outline-text]
//! splinx-cli info FILE
//! splinx-cli bench FILE [--size 2880x1800] [--iters 5]
//! splinx-cli perf [--paths 50000]
//! splinx-cli agent-log report|import|path|on|off
//! splinx-cli cache info [--json] | clear tex|chem|compute|python|workspace|agent-log|all [--yes]
//! ```
#![forbid(unsafe_code)]

use std::io::Write;
use std::process::ExitCode;

/// `println!` / `print!` that end the program quietly when stdout is closed
/// (`splinx-cli commands | head`) instead of panicking with "failed printing to stdout:
/// Broken pipe (os error 32)".
macro_rules! outln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        if let Err(e) = writeln!(std::io::stdout(), $($arg)*) {
            $crate::stdout_failed(e);
        }
    }};
}
macro_rules! out {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        if let Err(e) = write!(std::io::stdout(), $($arg)*) {
            $crate::stdout_failed(e);
        }
    }};
}

mod agent_log;
mod perf;
mod raster;
mod serve;
mod sparse;

use serde_json::{Value, json};
use splinx_mcp::{Backend, DEFAULT_ADDR, Headless, Remote, Server};

/// stdout went away. A reader that stopped early (a closed pipe) ends the program quietly, as
/// ripgrep does; any other write error is reported.
fn stdout_failed(e: std::io::Error) -> ! {
    if e.kind() == std::io::ErrorKind::BrokenPipe {
        std::process::exit(0);
    }
    eprintln!("splinx-cli: can't write to stdout: {e}");
    std::process::exit(1);
}

const USAGE: &str = "\
splinx-cli — Splinx automation

USAGE:
  splinx-cli mcp [--connect ADDR | --headless]
      Run the MCP server on stdio. Default: connect to a running app at 127.0.0.1:7979
      (splinx --control 7979), falling back to a headless in-process session.

  splinx-cli serve [--stdio | --port N] [--max-connections N]
      Serve the control protocol (docs/control-protocol.md) on a headless engine: engine commands,
      inspection, open/save/export, ui.render and batch, without a window or frame waits. --stdio
      (the default) serves one session on stdin/stdout; --port serves 127.0.0.1:N (0 picks a free
      port, printed on stderr) with a separate session per connection, so scripts can draw in
      parallel.

  splinx-cli run [--in FILE] [--cmd ID [--params JSON]]... [--export FILE]... [--scale N]
      Headless batch: open FILE (any readable format) or start a new document, run commands in
      order, export each FILE in the format its extension picks (see Writable formats). Prints one
      JSON result per step.

  splinx-cli commands
      Print the command catalogue as JSON.

  splinx-cli align FILE --text TEXT [--reference REF] [--start S] [--end S]
      Forced alignment: when each word of TEXT is spoken in the sound FILE (WAV or AIFF; other formats
      through ffmpeg). With --reference, REF is the same text read by the neural voice, with its word
      times in REF.words.json: the recording is matched to it by dynamic time warping (far more exact).
      Prints {\"words\": [{\"text\", \"start\", \"end\"}], \"method\": \"reference\"|\"energy\"} (seconds).

  splinx-cli audio loudness FILE [--series]
  splinx-cli audio kweight [--rate R]
  splinx-cli audio clean IN OUT [--denoise] [--strength S] [--no-trim] [--margin S] [--no-highpass] [--plosives] [--declick]
  splinx-cli audio duck VOICE [--depth DB] [--attack S] [--release S] [--lookahead S]
  splinx-cli audio sfx NAME OUT
      The narration's audio tools, as the app runs them. loudness: EBU R128 integrated, true peak, and with
      --series the momentary and short-term loudness every 100 ms and each 400 ms block's power with the two
      gates. kweight: the K-weighting filter's response in dB. clean: a take cleaned up (high-pass, plosives,
      clicks, noise reduction, trim) written as a float WAV, and what was kept. duck: the music's gain every
      10 ms under VOICE. sfx: a built-in sound effect (whoosh, impact, chime, riser, click, tick) as a WAV.
      Each prints JSON.

  splinx-cli voiceover FILE LINE [--set FIELD=JSON]
      The voiceover(…) call on LINE of the Python script FILE as the Narration panel finds it: the call's span and
      each argument's (byte offsets, keyword or positional), and with --set (e.g. --set 'rate=170') the source as the
      panel would write it. Prints JSON.

  splinx-cli convert IN OUT [--scale N] [--artboard I | --range R] [--outline-text]
      Open IN (any readable format) and export OUT in the format its extension picks (see Writable
      formats). --artboard is 0-based, --range 1-based (\"1-3,5\"); a PDF gets every artboard
      unless one of them is given, EPS the bounds of the art, the other formats the first artboard.
      Live effects are kept; --outline-text writes SVG text as paths.

  splinx-cli info FILE
      Print a JSON summary: title, colour mode, units, artboards, object counts by kind, fonts.

  splinx-cli bench FILE [--size WxH] [--iters N]
      Render FILE (any readable format) fitted to WxH (default 2880x1800) and print ms per frame
      (warm), multithreaded and single-threaded.

  splinx-cli perf [--paths N]
      Check the performance budgets (render, pan, hit test, save/load, SVG, Pathfinder) on a
      synthetic N-path document (default 50000). Exits non-zero if a budget is exceeded.

  splinx-cli cache info [--json]
      What Splinx keeps on disk (docs/storage.md): the LaTeX, molecule and computation caches, the
      Python environment, the agent workspace and the agent log, with their folders and sizes.

  splinx-cli cache clear tex|chem|compute|python|workspace|agent-log|all [--yes]
      Empty a cache (\"all\": the LaTeX, molecule and computation caches). The Python environment,
      the agent workspace and the agent log aren't only caches: they go with --yes only.
";

/// `cache info` / `cache clear`: what Splinx keeps on disk (`splinx_engine::storage`).
fn cache(args: &[String]) -> Result<(), String> {
    use splinx_engine::storage;
    let flag = |f: &str| args.iter().any(|a| a == f);
    match args.first().map(String::as_str) {
        Some("info") => {
            let items: Vec<Value> = storage::items()
                .iter()
                .map(|i| {
                    let bytes = storage::folder_size(&i.path);
                    json!({"id": i.id, "label": i.label, "path": i.path.display().to_string(), "bytes": bytes,
                           "size": storage::human_size(bytes), "cap": cap_of(i.id)})
                })
                .collect();
            if flag("--json") {
                outln!("{}", Value::Array(items));
            } else {
                for i in &items {
                    let cap = i["cap"].as_u64().map(|c| format!(" (cap {})", storage::human_size(c))).unwrap_or_default();
                    outln!(
                        "{:<10} {:>9}{cap}  {}",
                        i["id"].as_str().unwrap_or(""),
                        i["size"].as_str().unwrap_or(""),
                        i["path"].as_str().unwrap_or("")
                    );
                }
            }
            Ok(())
        }
        Some("clear") => {
            let what = args.get(1).map(String::as_str).ok_or("cache clear needs tex, chem, compute, python, workspace, agent-log or all")?;
            let ids: Vec<&str> = if what == "all" { vec![storage::TEX, storage::CHEM, storage::COMPUTE] } else { vec![what] };
            let items = storage::items();
            for id in ids {
                let item = items
                    .iter()
                    .find(|i| i.id == id)
                    .ok_or_else(|| format!("unknown item {id:?}: tex, chem, compute, python, workspace, agent-log or all"))?;
                if item.confirm && !flag("--yes") {
                    return Err(format!("{} ({}) isn't only a cache: add --yes to delete it", item.label, item.path.display()));
                }
                let freed = storage::clear(item)?;
                outln!("cleared {id}: {} freed ({})", storage::human_size(freed), item.path.display());
            }
            Ok(())
        }
        _ => Err("usage: splinx-cli cache info [--json] | clear tex|chem|compute|python|workspace|agent-log|all [--yes]".into()),
    }
}

/// A cache's size cap, none for the others.
fn cap_of(id: &str) -> Option<u64> {
    use splinx_engine::storage;
    (id == storage::TEX || id == storage::CHEM || id == storage::COMPUTE).then(|| storage::cap(id))
}

/// `align FILE --text TEXT`: each word's start and end in the sound, as JSON.
fn align(args: &[String]) -> Result<(), String> {
    let mut file = None;
    let mut text = None;
    // a reading of the same text with known word times (FILE.words.json next to it)
    let mut reference: Option<String> = None;
    // only this part of the file (seconds): a take's speech after trimming; times stay the file's
    let (mut from, mut to): (Option<f64>, Option<f64>) = (None, None);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--text" => {
                text = args.get(i + 1).cloned();
                i += 2;
            }
            "--reference" => {
                reference = args.get(i + 1).cloned();
                i += 2;
            }
            "--start" | "--end" => {
                let v = args.get(i + 1).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v >= 0.0);
                if args[i] == "--start" {
                    from = v;
                } else {
                    to = v;
                }
                i += 2;
            }
            f => {
                file = Some(f.to_string());
                i += 1;
            }
        }
    }
    let (file, text) = (file.ok_or("usage: splinx-cli align FILE --text TEXT")?, text.ok_or("usage: splinx-cli align FILE --text TEXT")?);
    let ffmpeg = splinx_engine::search_path::find_tool("ffmpeg").ok();
    let mut audio = splinx_audio::decode::decode_file(std::path::Path::new(&file), ffmpeg.as_deref())?;
    let offset = from.unwrap_or(0.0);
    if from.is_some() || to.is_some() {
        let r = f64::from(audio.rate);
        let a = ((offset * r) as usize).min(audio.frames());
        let b = to.map_or(audio.frames(), |t| ((t * r) as usize).clamp(a, audio.frames()));
        for c in &mut audio.channels {
            *c = c[a..b].to_vec();
        }
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let reference_words = reference.as_ref().and_then(|r| {
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{r}.words.json")).ok()?).ok()?;
        let spans: Vec<splinx_audio::align::Span> = v
            .as_array()?
            .iter()
            .filter_map(|w| Some(splinx_audio::align::Span { start: w.get("start")?.as_f64()?, end: w.get("end")?.as_f64()? }))
            .collect();
        (spans.len() == words.len()).then_some(spans)
    });
    let (spans, method) = match (&reference, reference_words) {
        (Some(r), Some(rw)) => {
            let ra = splinx_audio::decode::decode_file(std::path::Path::new(r), ffmpeg.as_deref())?;
            (splinx_audio::align::align_to_reference(&audio, &ra, &rw), "reference")
        }
        _ => (splinx_audio::align::align(&audio, &words), "energy"),
    };
    let out: Vec<serde_json::Value> = words
        .iter()
        .zip(&spans)
        .map(|(w, s)| serde_json::json!({"text": w, "start": ((s.start + offset) * 1000.0).round() / 1000.0, "end": ((s.end + offset) * 1000.0).round() / 1000.0}))
        .collect();
    out!("{}", serde_json::json!({"words": out, "method": method}));
    Ok(())
}

/// `audio …`: the narration's audio tools (loudness, K-weighting, clean-up, ducking, effects), printing JSON.
fn audio(args: &[String]) -> Result<(), String> {
    use serde_json::json;
    let flag = |k: &str| args.iter().any(|a| a == k);
    let num = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f64>().ok());
    let ffmpeg = splinx_engine::search_path::find_tool("ffmpeg").ok();
    let load = |f: &str| splinx_audio::decode::decode_file(std::path::Path::new(f), ffmpeg.as_deref());
    let r1 = |v: f64| if v.is_finite() { json!((v * 100.0).round() / 100.0) } else { serde_json::Value::Null };
    match args.first().map(String::as_str) {
        Some("loudness") => {
            let a = load(args.get(1).ok_or("usage: splinx-cli audio loudness FILE [--series]")?)?;
            let l = splinx_audio::loudness::measure(&a);
            let mut out = json!({"integrated": r1(l.integrated), "truePeak": r1(l.true_peak), "momentaryMax": r1(l.momentary_max), "shortTermMax": r1(l.short_term_max), "channels": a.channels.len(), "rate": a.rate});
            if flag("--series") {
                let mut m = splinx_audio::loudness::Meter::new(a.rate, a.channels.len());
                let step = (a.rate / 10).max(1) as usize;
                let (mut mom, mut short) = (Vec::new(), Vec::new());
                let mut frame = vec![0.0f32; a.channels.len()];
                for i in 0..a.frames() {
                    for (c, ch) in a.channels.iter().enumerate() {
                        frame[c] = ch[i];
                    }
                    m.push(&frame);
                    if (i + 1) % step == 0 {
                        mom.push(r1(m.momentary()));
                        short.push(r1(m.short_term()));
                    }
                }
                let blocks: Vec<serde_json::Value> = m.blocks.iter().map(|p| r1(splinx_audio::loudness::lufs(*p))).collect();
                let above: Vec<f64> =
                    m.blocks.iter().copied().filter(|p| splinx_audio::loudness::lufs(*p) > splinx_audio::loudness::ABSOLUTE_GATE).collect();
                let rel = if above.is_empty() {
                    f64::NEG_INFINITY
                } else {
                    splinx_audio::loudness::lufs(above.iter().sum::<f64>() / above.len() as f64) + splinx_audio::loudness::RELATIVE_GATE
                };
                out["series"] = json!({"step": 0.1, "momentary": mom, "shortTerm": short, "blocks": blocks, "absoluteGate": splinx_audio::loudness::ABSOLUTE_GATE, "relativeGate": r1(rel)});
            }
            out!("{out}");
        }
        Some("kweight") => {
            let rate = num("--rate").unwrap_or(48_000.0) as u32;
            let pts: Vec<serde_json::Value> = (0..=200)
                .map(|k| {
                    let f = 10f64 * (2000f64).powf(k as f64 / 200.0);
                    json!([(f * 10.0).round() / 10.0, (splinx_audio::loudness::k_weighting_db(f, rate) * 1000.0).round() / 1000.0])
                })
                .collect();
            out!("{}", json!({"rate": rate, "response": pts}));
        }
        Some("clean") => {
            let (inp, outp) =
                (args.get(1).ok_or("usage: splinx-cli audio clean IN OUT")?, args.get(2).ok_or("usage: splinx-cli audio clean IN OUT")?);
            let a = load(inp)?;
            let mono: Vec<f32> = (0..a.frames())
                .map(|i| {
                    let (l, r) = a.frame(i);
                    if a.channels.len() > 1 { 0.5 * (l + r) } else { l }
                })
                .collect();
            let mut c = splinx_audio::clean::Clean {
                denoise: flag("--denoise"),
                trim: !flag("--no-trim"),
                highpass: !flag("--no-highpass"),
                plosives: flag("--plosives"),
                declick: flag("--declick"),
                ..Default::default()
            };
            if let Some(v) = num("--strength") {
                c.strength = v.clamp(0.0, 1.0);
            }
            if let Some(v) = num("--margin") {
                c.margin = v.clamp(0.0, 1.0);
            }
            let r = splinx_audio::clean::clean(&mono, a.rate, &c);
            let n = r.samples.len();
            std::fs::write(outp, splinx_audio::decode::wav_f32(&splinx_audio::Audio::mono(a.rate, r.samples))).map_err(|e| e.to_string())?;
            out!("{}", json!({"kept": [r1(r.kept.0), r1(r.kept.1)], "seconds": n as f64 / f64::from(a.rate)}));
        }
        Some("duck") => {
            let a = load(args.get(1).ok_or("usage: splinx-cli audio duck VOICE")?)?;
            let mut d = splinx_audio::duck::Duck::default();
            if let Some(v) = num("--depth") {
                d.depth = v as f32;
            }
            if let Some(v) = num("--attack") {
                d.attack = v;
            }
            if let Some(v) = num("--release") {
                d.release = v;
            }
            if let Some(v) = num("--lookahead") {
                d.lookahead = v;
            }
            let act = splinx_audio::duck::activity(&a);
            let spans = vec![(0i64, std::sync::Arc::new(act.clone()), 1.0f32)];
            let on = splinx_audio::duck::speech(&spans, a.rate, act.len(), &d);
            let g = splinx_audio::duck::gain_db(&on, &d);
            out!(
                "{}",
                json!({"step": 0.01, "level": act.iter().map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>(), "speech": on, "gain": g.iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>()})
            );
        }
        Some("sfx") => {
            let (name, outp) =
                (args.get(1).ok_or("usage: splinx-cli audio sfx NAME OUT")?, args.get(2).ok_or("usage: splinx-cli audio sfx NAME OUT")?);
            let a = splinx_audio::sfx::make(name, 48_000).ok_or_else(|| format!("no effect {name:?}"))?;
            std::fs::write(outp, splinx_audio::decode::wav16(&a)).map_err(|e| e.to_string())?;
            out!("{}", json!({"seconds": a.seconds()}));
        }
        _ => return Err("usage: splinx-cli audio loudness|kweight|clean|duck|sfx …".into()),
    }
    Ok(())
}

/// `voiceover FILE LINE [--set FIELD=JSON]`: the call the Narration panel edits, its spans, and an edit's result.
fn voiceover(args: &[String]) -> Result<(), String> {
    use splinx_doc::pysource;
    let usage = "usage: splinx-cli voiceover FILE LINE [--set FIELD=JSON]";
    let file = args.first().ok_or(usage)?;
    let line: usize = args.get(1).and_then(|l| l.parse().ok()).ok_or(usage)?;
    let src = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let call = pysource::find_call(&src, line, "voiceover").ok_or_else(|| format!("no voiceover call on line {line}"))?;
    let args_json: Vec<serde_json::Value> =
        call.args.iter().map(|(k, (a, b))| serde_json::json!({"keyword": k, "start": a, "end": b, "text": &src[*a..*b]})).collect();
    let mut out = serde_json::json!({"line": line, "lineStart": pysource::line_start(&src, line), "span": [call.span.0, call.span.1], "call": &src[call.span.0..call.span.1], "args": args_json, "close": call.close});
    if let Some(i) = args.iter().position(|a| a == "--set") {
        let kv = args.get(i + 1).ok_or(usage)?;
        let (field, value) = kv.split_once('=').ok_or(usage)?;
        let v: serde_json::Value = serde_json::from_str(value).unwrap_or_else(|_| serde_json::Value::String(value.to_string()));
        let edited = pysource::write_back(&src, &src, line, field, &v)?;
        out["edited"] = serde_json::Value::String(pysource::call_text(&edited, line).unwrap_or_default());
    }
    out!("{out}");
    Ok(())
}

/// The usage text plus the formats `document.open` reads and `document.export` writes.
fn usage() -> String {
    use splinx_engine::cmd::fileio::{OPEN_EXTS, export_extensions};
    format!("{USAGE}\n{}\nReadable formats: .{}\nWritable formats: .{}\n", agent_log::USAGE, OPEN_EXTS.join(", ."), export_extensions().join(", ."))
}

fn main() -> ExitCode {
    // ray-traced exports and video frames on the GPU, when asked (`SPLINX_GPU_EXPORT=1`); else the CPU's pixels
    if std::env::var("SPLINX_GPU_EXPORT").is_ok_and(|v| v == "1") {
        splinx_gpu::register();
        splinx_three::trace::set_gpu_exports(true);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("mcp") => mcp(&args[1..]),
        Some("run") => run(&args[1..]),
        Some("serve") => serve::run(&args[1..]),
        Some("commands") => commands(),
        Some("convert") => convert(&args[1..]),
        Some("info") => info(&args[1..]),
        Some("bench") => bench(&args[1..]),
        Some("perf") => perf::run(&args[1..]),
        Some("raster-serve") => raster::run(&args[1..]),
        Some("agent-log") => agent_log::run(&args[1..]),
        Some("cache") => cache(&args[1..]),
        Some("align") => align(&args[1..]),
        Some("audio") => audio(&args[1..]),
        Some("voiceover") => voiceover(&args[1..]),
        Some("-h" | "--help" | "help") | None => {
            out!("{}", usage());
            Ok(())
        }
        Some("-V" | "--version") => {
            outln!("splinx-cli {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(other) => Err(format!("unknown subcommand `{other}`\n\n{}", usage())),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("splinx-cli: {e}");
            ExitCode::FAILURE
        }
    }
}

fn mcp(args: &[String]) -> Result<(), String> {
    let mut connect: Option<String> = None;
    let mut headless = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--connect" => connect = Some(it.next().cloned().ok_or("--connect needs an address")?),
            "--headless" => headless = true,
            other => return Err(format!("unknown mcp option `{other}`")),
        }
    }
    if headless && connect.is_some() {
        return Err("use either --connect or --headless".into());
    }
    let backend: Box<dyn Backend> = if headless {
        Box::new(Headless::with_document())
    } else if let Some(addr) = connect {
        // Explicit address: fail loudly if the app isn't there.
        Box::new(Remote::connect(&addr).map_err(|e| format!("cannot connect to {addr}: {e}"))?)
    } else {
        match Remote::connect(DEFAULT_ADDR) {
            Ok(r) => Box::new(r),
            Err(_) => Box::new(Headless::with_document()),
        }
    };
    eprintln!("splinx-cli: MCP server on stdio ({})", backend.describe());
    // The binary owns the logger, not the library: installing one here keeps an embedder that
    // uses `splinx_mcp` free to bring its own. Silent until a client sends logging/setLevel.
    splinx_mcp::logging::install();
    // The agent log (tool calls and their failures, on this machine only); off with SPLINX_AGENT_LOG=0.
    splinx_mcp::agent_log::install();
    // Not the locks: the server reads requests on one thread and writes replies from others.
    let stdin = std::io::BufReader::new(std::io::stdin());
    Server::new(backend).serve(stdin, std::io::stdout()).map_err(|e| e.to_string())
}

fn commands() -> Result<(), String> {
    let mut h = Headless::new();
    let v = h.call("engine.commands", json!({}))?;
    outln!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    Ok(())
}

fn convert(args: &[String]) -> Result<(), String> {
    let mut files = vec![];
    let (mut scale, mut artboard, mut range, mut outline_text) = (1.0f64, None::<u64>, None::<String>, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--scale" | "-s" => scale = it.next().and_then(|v| v.parse().ok()).ok_or("--scale needs a number")?,
            "--artboard" | "-a" => artboard = Some(it.next().and_then(|v| v.parse().ok()).ok_or("--artboard needs an index")?),
            "--range" | "-r" => range = Some(it.next().cloned().ok_or("--range needs artboards such as 1-3,5")?),
            "--outline-text" => outline_text = true,
            f => files.push(f.to_string()),
        }
    }
    let [input, output] = <[String; 2]>::try_from(files).map_err(|_| "convert needs IN and OUT")?;
    let mut h = Headless::new();
    h.call("app.open", json!({"path": input})).map_err(|e| format!("open {input}: {e}"))?;
    let r = h
        .call(
            "engine.execute",
            json!({"command": "document.export", "params": {"path": output, "scale": scale, "artboard": artboard, "range": range, "outlineText": outline_text}}),
        )
        .map_err(|e| format!("export {output}: {e}"))?;
    outln!("{r}");
    Ok(())
}

fn info(args: &[String]) -> Result<(), String> {
    let file = args.first().ok_or("info needs a FILE")?;
    let mut h = Headless::new();
    h.call("app.open", json!({"path": file})).map_err(|e| format!("open {file}: {e}"))?;
    let base = h.call("engine.execute", json!({"command": "file.info", "params": {}}))?;
    let doc = h.session.doc().map_err(|e| e.to_string())?.doc.clone();
    let mut kinds: std::collections::BTreeMap<&'static str, usize> = Default::default();
    doc.walk(|n| *kinds.entry(n.kind_label()).or_default() += 1);
    let fonts = h.call("engine.execute", json!({"command": "text.fonts", "params": {}})).unwrap_or(Value::Null);
    let artboards: Vec<Value> =
        doc.artboards.iter().map(|a| json!({"name": a.name, "rect": [a.rect.x0, a.rect.y0, a.rect.width(), a.rect.height()]})).collect();
    let v = json!({"file": file, "info": base, "artboards": artboards, "kinds": kinds, "fonts": fonts});
    outln!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    Ok(())
}

enum Step {
    Cmd(String, Value),
    Export(String),
}

fn run(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut steps: Vec<Step> = vec![];
    let mut scale = 1.0;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = |what: &str| it.next().cloned().ok_or_else(|| format!("{a} needs {what}"));
        match a.as_str() {
            "--in" | "-i" => input = Some(val("a file")?),
            "--cmd" | "-c" => steps.push(Step::Cmd(val("a command id")?, json!({}))),
            "--params" | "-p" => {
                let raw = val("JSON")?;
                let p: Value = serde_json::from_str(&raw).map_err(|e| format!("--params {raw}: {e}"))?;
                if !p.is_object() {
                    return Err(format!("--params must be a JSON object, got {raw}"));
                }
                match steps.last_mut() {
                    Some(Step::Cmd(_, params)) => *params = p,
                    _ => return Err("--params must follow a --cmd".into()),
                }
            }
            "--export" | "-o" => steps.push(Step::Export(val("a file")?)),
            "--scale" | "-s" => {
                let raw = val("a number")?;
                scale = raw.parse::<f64>().map_err(|_| format!("--scale {raw}: not a number"))?;
            }
            other => return Err(format!("unknown run option `{other}`")),
        }
    }

    let mut h = Headless::new();
    let mut out = std::io::stdout().lock();
    let mut emit = |v: Value| writeln!(out, "{v}").map_err(|e| e.to_string());
    if let Some(path) = &input {
        let r = h.call("app.open", json!({"path": path})).map_err(|e| format!("open {path}: {e}"))?;
        emit(json!({"step": "open", "path": path, "result": r}))?;
    } else if !matches!(steps.first(), Some(Step::Cmd(id, _)) if id == "file.new") {
        h.ensure_document();
    }
    for step in steps {
        match step {
            Step::Cmd(id, params) => {
                let r = h.call("engine.execute", json!({"command": id, "params": params})).map_err(|e| format!("{id}: {e}"))?;
                emit(json!({"step": "cmd", "command": id, "result": r}))?;
            }
            Step::Export(path) => {
                let r = h.call("app.export", json!({"path": path, "scale": scale})).map_err(|e| format!("export {path}: {e}"))?;
                emit(json!({"step": "export", "result": r}))?;
            }
        }
    }
    Ok(())
}

fn bench(args: &[String]) -> Result<(), String> {
    let mut file = None;
    let (mut w, mut h, mut iters) = (2880u32, 1800u32, 5u32);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--size" => {
                let v = it.next().ok_or("--size needs WxH")?;
                let (a, b) = v.split_once('x').ok_or("--size needs WxH")?;
                w = a.parse().map_err(|_| "bad width")?;
                h = b.parse().map_err(|_| "bad height")?;
            }
            "--iters" => iters = it.next().and_then(|v| v.parse().ok()).ok_or("--iters needs a number")?,
            f if file.is_none() => file = Some(f.to_string()),
            other => return Err(format!("unknown bench option `{other}`")),
        }
    }
    let file = file.ok_or("bench needs a FILE")?;
    let mut hl = Headless::new();
    hl.call("app.open", json!({ "path": file })).map_err(|e| format!("open {file}: {e}"))?;
    let doc = hl.session.doc().map_err(|e| e.to_string())?.doc.clone();
    let b = doc.artboards.first().map(|a| a.rect).ok_or("document has no artboard")?;
    let z = (w as f64 / b.width()).min(h as f64 / b.height()) * 0.95;
    let view = splinx_geom::Affine::translate((w as f64 / 2.0, h as f64 / 2.0))
        * splinx_geom::Affine::scale(z)
        * splinx_geom::Affine::translate(-b.center().to_vec2());
    let opts = splinx_render::RenderOptions::default();
    outln!("{file}: {} nodes, {w}x{h}", doc.layers.iter().map(|l| l.count()).sum::<usize>());
    for threads in [splinx_render::default_threads(), 0] {
        let mut r = splinx_render::Renderer::new();
        r.threads = threads;
        r.render(&doc, w, h, view, &opts);
        let t = std::time::Instant::now();
        for _ in 0..iters {
            r.render(&doc, w, h, view, &opts);
        }
        outln!(
            "  threads {threads}: {:.1} ms/frame (drawn {}, culled {})",
            t.elapsed().as_secs_f64() * 1000.0 / iters as f64,
            r.stats.drawn,
            r.stats.culled
        );
    }
    Ok(())
}
