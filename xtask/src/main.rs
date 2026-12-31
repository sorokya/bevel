//! Development tasks for bevel. Run with `cargo xtask <command>`.

mod links;
mod site;
mod testing;
mod vm;

use std::{
    env, fs,
    io::{BufRead as _, BufReader, Write as _},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const USAGE: &str = "\
usage: cargo xtask <command> [options]

commands:
  web     build an example for the browser (into target/web/<example>/)
  size    build an example natively and for the browser, and report artifact sizes
  check-links
          check relative links between the repository's Markdown files
  site capture [--list] [scene...]
          render every website picture from the examples into site/media (1x and 2x)
  site check
          check the built site in target/site: links, guide, sizes, unused files, wasm
  site build
          build the website into target/site (wasm, guide, pages, captures, fonts)
  site serve [--port <port>]
          serve target/site on http://127.0.0.1:<port>/ (builds it first if needed)
  site publish
          build, then write target/site as one commit on the local gh-pages branch
  guide-pictures [--check]
          render the README and guide pictures from the book samples into
          docs/book/src/images/ (--check reports out-of-date pictures)
  measure run smoke-app, explorer, mapper and the baselines (release builds) and report startup,
          idle memory and idle CPU, and the CPU and frame rate of the mapper's animation
          (docs/performance.md); --example <names> measures those examples instead, and
          --web measures the browser build (hello by default) in Chromium

testing (docs/testing.md):
  linux-ui [x11|wayland|all]
          real windows with OS-level input on headless Linux desktops, in Docker
  web-test [--update] [playwright options]
          Playwright tests of the browser build in Chromium (WebGL2 and WebGPU)
  remote <host> [--fetch <path>]... -- <command...>
          copy the working tree to ~/bevel on an SSH host and run a command there
  desktop-test [window|popup|keys|themes|explorer|mapper|dock|all]
          real windows with OS-level input on Windows and macOS (tools/desktop-drive); run it
          on the machine, e.g. `cargo xtask remote mac -- cargo xtask desktop-test`
  gui-run [--timeout <seconds>] [--env NAME=VALUE]... -- <command...>
          run a command inside the logged-in desktop session (macOS, Windows), for windows
          opened over SSH

reference VMs (docs/testing.md; Linux only):
  vm create <xp|vista> --iso <path>
          create target/vm/<guest>/disk.qcow2 and record the installer ISO
  vm start <xp|vista> [--install] [--headless] [--cdrom <iso>] [--share <dir>] [--net]
          [--vga <qxl|cirrus|std|vmware>] [--fresh]
          boot with KVM and a QMP socket; the owner installs the guest OS; resumes a
          suspended guest unless --fresh
  vm shot <xp|vista> <out.png>
          lossless screenshot of the guest framebuffer
  vm input <xp|vista> (move <x> <y> | click [left|right|middle] | key <names...> |
          type <text>)...
          script absolute pointer and keyboard input
  vm stop <xp|vista> [--timeout <seconds>]
          ACPI power button, then quit after the timeout; discards a saved state
  vm suspend <xp|vista>
          save the running guest's state into disk.qcow2 and quit QEMU, so it uses no
          CPU or RAM and resumes with its desktop intact
  vm driver <xp|vista> [--out <dir>] [--force]
          download and verify the pinned QXL XPDM driver for the guest
  vm lock <owner> [--wait <seconds>] [--force]
          take the exclusive session lock for both guests; waits for the holder if already
          taken, reports a lock older than 2 hours as stale, and --force breaks a stale lock
  vm unlock <owner> [--force]
          release the lock if <owner> holds it; --force releases any holder with a warning
  vm lock-status
          print the session-lock holder (with its age and staleness) or `free`
  vm session <owner> [--wait <seconds>] -- <command...>
          take the lock, run the command with BEVEL_VM_OWNER set, and release it on exit
  vm status [xp|vista]
          read-only: running, suspended or stopped, plus the session-lock holder
  vm list
          read-only: list the created guests and their state

  create, start, shot, input, stop, suspend and driver need the session lock and refuse
  unless BEVEL_VM_OWNER matches the holder (docs/testing.md §5).

options:
  --example <names>  example packages to build, comma-separated (default: hello); web
                     --serve serves the first at / and the others at /<name>/
  --release          web: optimized build (wasm-release profile + wasm-opt)
  --serve            web: serve the build on http://127.0.0.1:<port>/
  --port <port>      web: port for --serve (default: 8080)
  --no-web           size: skip the browser build
  --runs <n>         measure: runs per app (default: 5)
  --web              measure: hello in Chromium (WebGL2 and WebGPU) instead of natively

environment:
  WASM_OPT           path to wasm-opt (default: wasm-opt on PATH; skipped if missing)
  GITHUB_STEP_SUMMARY  size: the report is also appended to this file
  BEVEL_VM_DIR       VM directory (default: target/vm); set it when the VMs live elsewhere,
                     e.g. BEVEL_VM_DIR=~/VMs/bevel
  BEVEL_VM_DISPLAY   display backend for `vm start` (default: gtk; sdl or none also work)
  BEVEL_VM_OWNER     session-lock owner required by the commands that change a guest";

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
    /// Whether `--example` was given, so `measure` can tell its default app list from an
    /// explicit choice (both default to `hello` for `web` and `size`).
    example_given: bool,
    release: bool,
    serve: bool,
    port: u16,
    no_web: bool,
    web: bool,
    runs: usize,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let mut options = Options {
            example: "hello".into(),
            example_given: false,
            release: false,
            serve: false,
            port: 8080,
            no_web: false,
            web: false,
            runs: 5,
        };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--example" => {
                    options.example = args.next().ok_or("--example needs a value")?;
                    options.example_given = true;
                }
                "--release" => options.release = true,
                "--serve" => options.serve = true,
                "--port" => options.port = args.next().ok_or("--port needs a value")?.parse()?,
                "--no-web" => options.no_web = true,
                "--web" => options.web = true,
                "--runs" => options.runs = args.next().ok_or("--runs needs a value")?.parse()?,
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
            // `--example a,b`: the first is served at `/`, the others at `/b/`.
            let mut dirs = Vec::new();
            for example in options.example.split(',') {
                let build = build_web(example, options.release)?;
                println!("built {}", build.dir.display());
                dirs.push(build.dir);
            }
            if options.serve {
                serve(&dirs, options.port)?;
            }
        }
        Some("size") => size(&Options::parse(args)?)?,
        Some("check-links") => links::check(&workspace_root())?,
        Some("guide-pictures") => {
            let extra: Vec<String> = args.collect();
            let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let mut command = Command::new(cargo);
            command
                .args([
                    "run",
                    "-q",
                    "-p",
                    "book-samples",
                    "--bin",
                    "guide-pictures",
                    "--",
                ])
                .args(&extra)
                .current_dir(workspace_root());
            let status = command.status()?;
            if !status.success() {
                return Err(format!("`guide-pictures` failed with {status}").into());
            }
        }
        Some("measure") => measure(&Options::parse(args)?)?,
        Some("site") => site::run(&mut args)?,
        Some("linux-ui") => testing::linux_ui(&args.collect::<Vec<_>>())?,
        Some("web-test") => testing::web_test(&args.collect::<Vec<_>>())?,
        Some("remote") => testing::remote(&args.collect::<Vec<_>>())?,
        Some("gui-run") => testing::gui_run(&args.collect::<Vec<_>>())?,
        Some("desktop-test") => testing::desktop_test(&args.collect::<Vec<_>>())?,
        Some("vm") => vm::run(&args.collect::<Vec<_>>())?,
        Some("-h" | "--help" | "help") => println!("{USAGE}"),
        _ => {
            eprintln!("{USAGE}");
            process::exit(2);
        }
    }
    Ok(())
}

/// Finds the workspace at run time: the nearest directory, from the current one upwards, that
/// holds both `Cargo.toml` and `xtask/`. A path baked in at compile time (`CARGO_MANIFEST_DIR`)
/// goes stale when several checkouts or worktrees share one target directory, because cargo
/// may reuse an xtask binary built in another (possibly deleted) checkout.
fn workspace_root() -> PathBuf {
    let cwd = env::current_dir().expect("a current directory");
    cwd.ancestors()
        .find(|dir| dir.join("Cargo.toml").is_file() && dir.join("xtask").is_dir())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| {
            eprintln!(
                "error: run xtask inside the bevel workspace (no Cargo.toml with xtask/ above {})",
                cwd.display()
            );
            process::exit(1);
        })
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
        // The library defaults to omitting it (the CLI doesn't): without it, `init()` with no
        // argument has no Wasm URL to fetch.
        .omit_default_module_path(false)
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
    // Kept for tests and measurements (tests/web), which read the WASM memory size.
    window.bevelWasm = await init({{ module_or_path: new URL("./{example}_bg.wasm", import.meta.url) }});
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
/// Serves the first directory at `/` and the others at `/<directory name>/`.
fn serve(dirs: &[PathBuf], port: u16) -> Result {
    let server = tiny_http::Server::http(("127.0.0.1", port))?;
    println!(
        "serving {} on http://127.0.0.1:{port}/ (Ctrl+C to stop)",
        dirs[0].display()
    );
    for dir in &dirs[1..] {
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        println!(
            "serving {} on http://127.0.0.1:{port}/{name}/",
            dir.display()
        );
    }
    for request in server.incoming_requests() {
        let path = request.url().split(['?', '#']).next().unwrap_or("/");
        let relative = path.trim_start_matches('/');
        let (dir, relative) = dirs[1..]
            .iter()
            .find_map(|dir| {
                let name = dir.file_name()?.to_str()?;
                let rest = relative.strip_prefix(name)?;
                (rest.is_empty() || rest.starts_with('/'))
                    .then(|| (dir, rest.trim_start_matches('/')))
            })
            .unwrap_or((&dirs[0], relative));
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

/// The apps `measure` runs: the counter test app (hello has no logger to report its first
/// frame), explorer, mapper and the two baselines.
const MEASURED: &[&str] = &[
    "smoke-app",
    "explorer",
    "mapper",
    "baseline-wgpu",
    "baseline-softbuffer",
];
/// How long an app sits idle after its first frame before memory and CPU are sampled.
const SETTLE: Duration = Duration::from_secs(2);
/// How long idle CPU use is measured over.
const IDLE_WINDOW: Duration = Duration::from_secs(5);

struct Sample {
    startup: Duration,
    rss: u64,
    idle_cpu: f64,
    /// The frame rates the app logged while it was sampled (the mapper's animation).
    fps: Vec<f64>,
}

fn measure(options: &Options) -> Result {
    // `--example gallery,appearance` measures the all-theme examples instead of the default
    // list; `cargo xtask measure` keeps its default roster.
    let apps: Vec<&str> = if options.example_given {
        options.example.split(',').collect()
    } else if options.web {
        // The browser build is measured for hello by default, not the native roster.
        vec!["hello"]
    } else {
        MEASURED.to_vec()
    };
    if options.web {
        return testing::web_measure(options.runs.max(1), &apps);
    }
    let mut args = vec!["build", "--release"];
    for app in &apps {
        args.extend(["--package", app]);
    }
    cargo(&args)?;

    let mut report = String::from(
        "| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |\n\
         | --- | ---: | ---: | ---: |\n",
    );
    for app in &apps {
        let exe = target_dir()
            .join("release")
            .join(format!("{app}{}", env::consts::EXE_SUFFIX));
        let mut samples = Vec::new();
        for run in 1..=options.runs.max(1) {
            eprint!("\r{app}: run {run}/{}", options.runs.max(1));
            samples.push(measure_once(&exe, &[])?);
        }
        eprintln!();
        let median = |mut values: Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        };
        let startup = median(
            samples
                .iter()
                .map(|s| s.startup.as_secs_f64() * 1000.0)
                .collect(),
        );
        let rss = median(
            samples
                .iter()
                .map(|s| s.rss as f64 / 1024.0 / 1024.0)
                .collect(),
        );
        let cpu = samples.iter().map(|s| s.idle_cpu).fold(0.0, f64::max);
        report.push_str(&format!(
            "| {app} | {startup:.0} ms | {rss:.1} MiB | {cpu:.2} % |\n"
        ));
    }
    println!("\n{report}");
    println!(
        "{} runs each on {} {}. Startup is from spawning the process to its first presented frame.",
        options.runs.max(1),
        env::consts::OS,
        env::consts::ARCH
    );

    // The mapper with its water animating: a frame for every display refresh.
    if !apps.contains(&"mapper") {
        return Ok(());
    }
    let exe = target_dir()
        .join("release")
        .join(format!("mapper{}", env::consts::EXE_SUFFIX));
    let mut samples = Vec::new();
    for run in 1..=options.runs.max(1) {
        eprint!("\rmapper, animating: run {run}/{}", options.runs.max(1));
        samples.push(measure_once(&exe, &[("MAPPER_ANIMATE", "1")])?);
    }
    eprintln!();
    let cpu = samples.iter().map(|s| s.idle_cpu).fold(0.0, f64::max);
    let mut fps: Vec<f64> = samples.iter().flat_map(|s| s.fps.iter().copied()).collect();
    fps.sort_by(f64::total_cmp);
    let fps = fps.get(fps.len() / 2).copied().unwrap_or(0.0);
    println!(
        "\n| Mapper, animating | CPU (max) | Frames a second (median) |\n| --- | ---: | ---: |\n| mapper | {cpu:.2} % | {fps:.1} |"
    );
    Ok(())
}

/// Starts `exe` with `envs`, waits for its first frame, lets it settle, then samples memory
/// and CPU.
fn measure_once(exe: &Path, envs: &[(&str, &str)]) -> Result<Sample> {
    let started = Instant::now();
    let mut child = Command::new(exe)
        .env("RUST_LOG", "info,wgpu=warn")
        .envs(envs.iter().copied())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    let stderr = child.stderr.take().expect("stderr is piped");
    let (sender, receiver) = mpsc::channel();
    let (fps_sender, fps_receiver) = mpsc::channel();
    // Keeps draining stderr until the process exits, so it never blocks on a full pipe.
    thread::spawn(move || {
        for line in BufReader::new(stderr)
            .lines()
            .map_while(std::result::Result::ok)
        {
            if line.contains("first frame presented") {
                let _ = sender.send(started.elapsed());
            }
            // The mapper's "Animating at 60.0 frames a second".
            if let Some(fps) = line
                .split_once("Animating at ")
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .and_then(|fps| fps.parse::<f64>().ok())
            {
                let _ = fps_sender.send((Instant::now(), fps));
            }
        }
    });
    let result = sample(&mut child, &receiver);
    let _ = child.kill();
    let _ = child.wait();
    let mut sample = result?;
    // Only the rates logged during the sampling window, after the app settled.
    let window_start = started + sample.startup + SETTLE;
    sample.fps = fps_receiver
        .try_iter()
        .filter(|(at, _)| *at > window_start)
        .map(|(_, fps)| fps)
        .collect();
    Ok(sample)
}

fn sample(child: &mut process::Child, first_frame: &mpsc::Receiver<Duration>) -> Result<Sample> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    let startup = first_frame
        .recv_timeout(Duration::from_secs(30))
        .map_err(|_| "no frame was presented within 30 s")?;
    thread::sleep(SETTLE);
    let pid = Pid::from_u32(child.id());
    let mut system = System::new().map_err(|e| format!("sysinfo: {e}"))?;
    let mut refresh = || {
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_memory().with_cpu(),
        );
        system
            .process(pid)
            .map(|process| (process.accumulated_cpu_time(), process.memory()))
            .ok_or("the app exited early")
    };
    let (cpu_before, _) = refresh()?;
    let window_started = Instant::now();
    thread::sleep(IDLE_WINDOW);
    let (cpu_after, rss) = refresh()?;
    let elapsed_ms = window_started.elapsed().as_secs_f64() * 1000.0;
    Ok(Sample {
        startup,
        rss,
        idle_cpu: cpu_after.saturating_sub(cpu_before) as f64 / elapsed_ms * 100.0,
        fps: Vec::new(),
    })
}
