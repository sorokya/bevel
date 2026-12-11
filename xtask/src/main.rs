//! Development tasks for bevel. Run with `cargo xtask <command>`.

use std::{
    env, fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{self, Command},
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const USAGE: &str = "\
usage: cargo xtask <command> [options]

commands:
  web     build an example for the browser (into target/web/<example>/)
  size    build an example natively and for the browser, and report artifact sizes

options:
  --example <name>   example package to build (default: hello)
  --release          web: optimized build (wasm-release profile + wasm-opt)
  --serve            web: serve the build on http://127.0.0.1:<port>/
  --port <port>      web: port for --serve (default: 8080)
  --no-web           size: skip the browser build

environment:
  WASM_OPT           path to wasm-opt (default: wasm-opt on PATH; skipped if missing)
  GITHUB_STEP_SUMMARY  size: the report is also appended to this file";

/// wasm-opt flags for the WebAssembly features rustc enables by default on wasm32.
const WASM_OPT_FEATURES: &[&str] = &[
    "--enable-bulk-memory",
    "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int",
    "--enable-sign-ext",
    "--enable-reference-types",
    "--enable-multivalue",
];

const WASM_TARGET: &str = "wasm32-unknown-unknown";

struct Options {
    example: String,
    release: bool,
    serve: bool,
    port: u16,
    no_web: bool,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let mut options = Options {
            example: "hello".into(),
            release: false,
            serve: false,
            port: 8080,
            no_web: false,
        };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--example" => options.example = args.next().ok_or("--example needs a value")?,
                "--release" => options.release = true,
                "--serve" => options.serve = true,
                "--port" => options.port = args.next().ok_or("--port needs a value")?.parse()?,
                "--no-web" => options.no_web = true,
                other => return Err(format!("unknown option `{other}`\n\n{USAGE}").into()),
            }
        }
        Ok(options)
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        process::exit(1);
    }
}

fn run() -> Result {
    let mut args = env::args().skip(1);
    let command = args.next();
    match command.as_deref() {
        Some("web") => {
            let options = Options::parse(args)?;
            let build = build_web(&options.example, options.release)?;
            println!("built {}", build.dir.display());
            if options.serve {
                serve(&build.dir, options.port)?;
            }
        }
        Some("size") => size(&Options::parse(args)?)?,
        Some("-h" | "--help" | "help") => println!("{USAGE}"),
        _ => {
            eprintln!("{USAGE}");
            process::exit(2);
        }
    }
    Ok(())
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_path_buf()
}

fn target_dir() -> PathBuf {
    env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target"))
}

fn cargo(args: &[&str]) -> Result {
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(&cargo)
        .args(args)
        .current_dir(workspace_root())
        .status()?;
    if !status.success() {
        return Err(format!("`cargo {}` failed with {status}", args.join(" ")).into());
    }
    Ok(())
}

struct WebBuild {
    dir: PathBuf,
    wasm: PathBuf,
    js: PathBuf,
    wasm_opt: bool,
}

/// Builds `example` for wasm32, runs wasm-bindgen (and wasm-opt for release), and writes an
/// `index.html` that mounts the app into `<div id="app">`.
fn build_web(example: &str, release: bool) -> Result<WebBuild> {
    let (profile, profile_dir) = if release {
        ("wasm-release", "wasm-release")
    } else {
        ("dev", "debug")
    };
    cargo(&[
        "build",
        "--package",
        example,
        "--target",
        WASM_TARGET,
        "--profile",
        profile,
    ])?;

    let input = target_dir()
        .join(WASM_TARGET)
        .join(profile_dir)
        .join(format!("{example}.wasm"));
    let dir = target_dir().join("web").join(example);
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;

    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(&input)
        .web(true)?
        .typescript(false)
        .debug(!release)
        .generate(&dir)?;

    let wasm = dir.join(format!("{example}_bg.wasm"));
    let js = dir.join(format!("{example}.js"));
    let wasm_opt = release && run_wasm_opt(&wasm)?;

    fs::write(
        dir.join("index.html"),
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>bevel – {example}</title>
  <style>html, body, #app {{ margin: 0; width: 100%; height: 100%; background: #008080; overflow: hidden; }}</style>
</head>
<body>
  <div id="app"></div>
  <script type="module">
    import init from "./{example}.js";
    init();
  </script>
</body>
</html>
"#
        ),
    )?;

    Ok(WebBuild {
        dir,
        wasm,
        js,
        wasm_opt,
    })
}

/// Optimizes `wasm` in place for size. Returns `false` if wasm-opt isn't available.
fn run_wasm_opt(wasm: &Path) -> Result<bool> {
    let program = env::var("WASM_OPT").unwrap_or_else(|_| "wasm-opt".into());
    let mut command = Command::new(&program);
    command
        .arg("-Oz")
        .args(WASM_OPT_FEATURES)
        .arg(wasm)
        .arg("-o")
        .arg(wasm);
    match command.status() {
        Ok(status) if status.success() => Ok(true),
        Ok(status) => Err(format!("wasm-opt failed with {status}").into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("warning: `{program}` not found; skipping wasm-opt (install binaryen)");
            Ok(false)
        }
        Err(error) => Err(error.into()),
    }
}

/// A minimal static file server for local testing. Never expose it beyond localhost.
fn serve(dir: &Path, port: u16) -> Result {
    let server = tiny_http::Server::http(("127.0.0.1", port))?;
    println!(
        "serving {} on http://127.0.0.1:{port}/ (Ctrl+C to stop)",
        dir.display()
    );
    for request in server.incoming_requests() {
        let path = request.url().split(['?', '#']).next().unwrap_or("/");
        let relative = path.trim_start_matches('/');
        let relative = if relative.is_empty() {
            "index.html"
        } else {
            relative
        };
        let file = (!relative
            .split('/')
            .any(|part| part == ".." || part.contains('\\')))
        .then(|| dir.join(relative))
        .and_then(|path| fs::read(path).ok());
        let response = match file {
            Some(bytes) => {
                let content_type = match Path::new(relative).extension().and_then(|e| e.to_str()) {
                    Some("html") => "text/html; charset=utf-8",
                    Some("js") => "text/javascript",
                    Some("wasm") => "application/wasm",
                    Some("png") => "image/png",
                    Some("bmp") => "image/bmp",
                    _ => "application/octet-stream",
                };
                let header = tiny_http::Header::from_bytes("Content-Type", content_type)
                    .expect("static header is valid");
                tiny_http::Response::from_data(bytes).with_header(header)
            }
            None => tiny_http::Response::from_data(b"not found".to_vec()).with_status_code(404),
        };
        if let Err(error) = request.respond(response) {
            eprintln!("warning: failed to respond: {error}");
        }
    }
    Ok(())
}

fn size(options: &Options) -> Result {
    let example = options.example.as_str();
    cargo(&["build", "--package", example, "--release"])?;
    let native = target_dir()
        .join("release")
        .join(format!("{example}{}", env::consts::EXE_SUFFIX));

    let mut rows = vec![(
        format!("native binary ({}-{})", env::consts::OS, env::consts::ARCH),
        artifact_size(&native)?,
    )];
    let mut notes = Vec::new();
    if !options.no_web {
        let web = build_web(example, true)?;
        rows.push(("wasm".into(), artifact_size(&web.wasm)?));
        rows.push(("wasm-bindgen JS glue".into(), artifact_size(&web.js)?));
        if !web.wasm_opt {
            notes.push("wasm-opt was not available, so the wasm is not size-optimized.");
        }
    }

    let mut report = format!(
        "### Size: `{example}` on {}\n\n| Artifact | Size | Gzipped |\n|---|---:|---:|\n",
        env::consts::OS
    );
    for (name, (raw, gzipped)) in &rows {
        report += &format!("| {name} | {} | {} |\n", kib(*raw), kib(*gzipped));
    }
    for note in notes {
        report += &format!("\n{note}\n");
    }
    print!("{report}");

    if let Some(summary) = env::var_os("GITHUB_STEP_SUMMARY") {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(summary)?;
        writeln!(file, "{report}")?;
    }
    Ok(())
}

/// Returns the raw and gzipped (best compression) size of a file, in bytes.
fn artifact_size(path: &Path) -> Result<(u64, u64)> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(&bytes)?;
    let gzipped = encoder.finish()?;
    Ok((bytes.len() as u64, gzipped.len() as u64))
}

fn kib(bytes: u64) -> String {
    format!("{:.1} KiB", bytes as f64 / 1024.0)
}
