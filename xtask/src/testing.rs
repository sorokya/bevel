//! Test commands: the Linux desktop container, browser tests, remote machines, and running
//! commands inside a logged-in desktop session (docs/testing.md).

use std::{
    env, fs,
    io::Write as _,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

use crate::{Result, cargo, target_dir, workspace_root};

fn check(status: ExitStatus, what: &str) -> Result {
    if status.success() {
        return Ok(());
    }
    let platform = if cfg!(windows) {
        Platform::Windows
    } else {
        Platform::Unix
    };
    let hint = status
        .code()
        .map(|code| describe_exit(platform, code))
        .unwrap_or_default();
    Err(format!("{what} failed with {status}{hint}").into())
}

/// The exit codes that mean the launcher, not the test, failed have different meanings on
/// Windows and on Unix (docs/testing.md has the table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Windows,
    Unix,
}

/// A sentence for a process exit code that often means the launcher failed. Empty for 0 and
/// for codes with no useful generic meaning: the log has the rest.
fn describe_exit(platform: Platform, code: i32) -> String {
    let hint = match (platform, code) {
        (_, 0) => return String::new(),
        (_, 1) => "the command reported a failure; see the log",
        (Platform::Windows, 2) => "ERROR_FILE_NOT_FOUND: a path component does not exist",
        (Platform::Windows, 3) => {
            "ERROR_PATH_NOT_FOUND: cmd could not find the program path (a stale build, a \
             missing drive, or a scheduled task that ran somewhere else)"
        }
        (Platform::Windows, 5) => "ERROR_ACCESS_DENIED: the path was not readable",
        (_, 101) => "a Rust panic; see the log",
        (Platform::Unix, 126) => "the command exists but could not be executed",
        (Platform::Unix, 127) => "command not found: the launcher could not start the command",
        (Platform::Windows, 9009) => "cmd could not find the command",
        (Platform::Unix, 129..=192) => {
            return format!(" (probably killed by signal {})", code - 128);
        }
        _ => return String::new(),
    };
    format!(" ({hint})")
}

/// What a scheduled task's `Last Result` means. `schtasks` prints either `0x…` or the
/// decimal form, so accept both.
fn task_hint(result: &str) -> &'static str {
    let value = result.trim();
    let code = match value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => value.parse().ok(),
    };
    match code {
        Some(0x41301) => "the task is still running",
        Some(0x41303) => {
            "the task has never run: the account is not logged on, so an interactive (/it) \
             task cannot start"
        }
        Some(0x41304) => "the task has no future runs scheduled",
        Some(0x41306) => "the task was terminated (time limit or by hand)",
        Some(0x800704dd) => {
            "the account is not logged on and the task needs an interactive session"
        }
        Some(0x80070002) => "file not found: the task's action path is wrong",
        Some(0x8007010b) => "invalid directory: the task's `Start in` is wrong",
        Some(0x80070005) => "access denied: check the account's rights on the path",
        Some(0x80070569) => "the account is not allowed to log on as a batch job",
        Some(0x8004131f) => "an instance is already running and the policy refused a second",
        Some(0x800710e0) => "the request was refused (power or idle conditions)",
        Some(3) => "the command path was not found",
        Some(1) => "the task's command failed; the log has its output",
        _ => "",
    }
}

/// A scheduled task's state for gui-run's failure report. Empty off Windows and when there
/// is no task.
fn task_report(task: Option<&str>) -> String {
    match task {
        Some(task) if cfg!(windows) => query_task(task),
        _ => String::new(),
    }
}

fn query_task(task: &str) -> String {
    let output = Command::new("schtasks")
        .args(["/query", "/tn", task, "/v", "/fo", "LIST"])
        .output();
    let output = match output {
        Ok(output) => output,
        Err(error) => return format!("\ncouldn't query scheduled task `{task}`: {error}"),
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let fields = [
        "Status:",
        "Last Run Time:",
        "Last Result:",
        "Task To Run:",
        "Start In:",
        "Logon Mode:",
        "Run As User:",
    ];
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(field) = fields.iter().find(|field| line.starts_with(**field)) else {
            continue;
        };
        lines.push(format!("  {line}"));
        if *field == "Last Result:" {
            let hint = task_hint(line.trim_start_matches(field));
            if !hint.is_empty() {
                lines.push(format!("    {hint}"));
            }
        }
    }
    if lines.is_empty() {
        // A localized `schtasks` output has different field names: keep it readable.
        lines.push(format!("  {}", text.trim().replace('\n', "\n  ")));
    }
    format!("\nscheduled task `{task}`:\n{}", lines.join("\n"))
}

/// A named interactive task cannot start without a logged-on session. `query user` is the
/// same thing the reviewer checks; if it says nobody is logged on, say so before the task
/// fails opaquely.
fn check_windows_session() -> Result {
    let output = match Command::new("query").arg("user").output() {
        Ok(output) => output,
        Err(_) => return Ok(()),
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if text.to_lowercase().contains("no user") {
        return Err(
            "no one is logged on at the Windows desktop, so an interactive scheduled task \
             cannot open windows. Log on at the console, or reconnect and unlock the RDP \
             session, then run the test again"
                .into(),
        );
    }
    if !text.lines().any(|line| line.contains("Active"))
        && text.lines().any(|line| line.contains("Disc"))
    {
        println!(
            "gui-run: warning: the only desktop session is disconnected; the test can create \
             windows but nobody can watch or unlock them. Reconnect RDP (or run `tscon <id> \
             /dest:console`) if it fails"
        );
    }
    Ok(())
}

/// Deletes the scheduled task, which also stops it if it is still running (a timeout).
fn stop_task(task: &str) {
    if !cfg!(windows) {
        return;
    }
    let _ = Command::new("schtasks")
        .args(["/delete", "/tn", task, "/f"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// The final status a launcher wrote to `exit-code`. `running` and a partially written
/// number are not final, so the caller keeps waiting.
fn finished_code(exit: &Path) -> Option<i32> {
    fs::read_to_string(exit).ok()?.trim().parse().ok()
}

/// Whether a launcher has written anything to `exit-code` yet (`running` counts).
fn launcher_started(exit: &Path) -> bool {
    fs::read_to_string(exit).is_ok_and(|text| !text.trim().is_empty())
}

/// A port that was free a moment ago. The Playwright config's server binds it instead of the
/// fixed default, so two checkouts (or two worktrees) can run the browser tests at once and
/// never reuse each other's server. A small race remains between dropping the listener and
/// Playwright binding it; the default ports are worse for every parallel run.
fn free_port() -> Result<u16> {
    Ok(TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

/// `cargo xtask linux-ui [x11|wayland|all]`: real windows and OS-level input on headless X11
/// and Wayland desktops, in a container (tools/linux-ui).
pub fn linux_ui(args: &[String]) -> Result {
    let which = args.first().map_or("all", String::as_str);
    let root = workspace_root();
    let docker = env::var("DOCKER").unwrap_or_else(|_| "docker".into());
    println!("building the bevel-linux-ui image");
    let status = Command::new(&docker)
        .args(["build", "--quiet", "--tag", "bevel-linux-ui"])
        .arg(root.join("tools/linux-ui"))
        .stdout(Stdio::null())
        .status()?;
    check(status, "docker build")?;

    let mut command = Command::new(&docker);
    command.args(["run", "--rm", "--env", "HOME=/tmp"]);
    // RUST_LOG replaces the script's default log filter (for debugging a failure).
    if let Ok(filter) = env::var("RUST_LOG") {
        command.args(["--env", &format!("RUST_LOG={filter}")]);
    }
    #[cfg(unix)]
    {
        // Run as the calling user so files written into the repository stay theirs.
        let id = |flag| {
            Command::new("id")
                .arg(flag)
                .output()
                .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        };
        command.args(["--user", &format!("{}:{}", id("-u")?, id("-g")?)]);
    }
    let status = command
        .arg("--volume")
        .arg(format!("{}:/src", root.display()))
        .args([
            "--volume",
            "bevel-cargo:/cache/cargo",
            "--volume",
            "bevel-target:/cache/target",
            "bevel-linux-ui",
            "tools/linux-ui/smoke.sh",
            which,
        ])
        .status()?;
    check(status, "the Linux desktop tests")
}

const NPX: &str = if cfg!(windows) { "npx.cmd" } else { "npx" };

/// Installs Playwright and its browser on first use.
fn playwright_dir() -> Result<PathBuf> {
    let dir = workspace_root().join("tests/web");
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    if !dir.join("node_modules").exists() {
        let status = Command::new(npm).arg("ci").current_dir(&dir).status()?;
        check(status, "npm ci")?;
        let status = Command::new(NPX)
            .args(["playwright", "install", "chromium"])
            .current_dir(&dir)
            .status()?;
        check(status, "playwright install")?;
    }
    Ok(dir)
}

/// `cargo xtask measure --web`: startup, memory and idle cost of the browser build in
/// Chromium (tests/web/measure.spec.ts), for docs/performance.md. `examples` are served at
/// `/` (hello) and `/<name>/` (the others) by the Playwright config's web server.
pub fn web_measure(runs: usize, examples: &[&str]) -> Result {
    let dir = playwright_dir()?;
    let out = target_dir().join("web-measure");
    let _ = fs::remove_dir_all(&out);
    let status = Command::new(NPX)
        .args(["playwright", "test", "--reporter", "line"])
        .env("BEVEL_MEASURE", "1")
        .env("BEVEL_WEB_PORT", free_port()?.to_string())
        .env("BEVEL_MEASURE_RUNS", runs.to_string())
        .env("BEVEL_MEASURE_EXAMPLES", examples.join(","))
        .env("BEVEL_MEASURE_OUT", &out)
        .current_dir(&dir)
        .status()?;
    check(status, "the browser measurements")?;
    let mut report = String::from(
        "| App | Backend | GPU (as the browser reports it) | Startup (median) | WASM memory | JS heap | Idle frames (max) | Idle CPU (max) |\n\
         | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |\n",
    );
    let mut theme_report = String::from(
        "| App | Backend | First theme switch (Classic → XP) | Scheme switch (Luna Blue → Olive Green) |\n\
         | --- | --- | ---: | ---: |\n",
    );
    let mut have_theme_rows = false;
    for project in ["webgl2", "webgpu"] {
        report.push_str(&fs::read_to_string(out.join(format!("{project}.md")))?);
        if let Ok(rows) = fs::read_to_string(out.join(format!("theme-{project}.md")))
            && !rows.trim().is_empty()
        {
            theme_report.push_str(&rows);
            have_theme_rows = true;
        }
    }
    println!("\n{report}");
    if have_theme_rows {
        println!("\n{theme_report}");
    }
    println!(
        "{runs} runs each, release build, headless Chromium on {} {}. Startup is from \
         navigation start to the first presented frame; idle CPU is all Chromium processes, \
         which Chromium reports in 10 ms steps (so 0.00 % means under 0.2 %). A theme switch \
         is from the key press that applies it to the next presented frame.",
        env::consts::OS,
        env::consts::ARCH
    );
    Ok(())
}

/// `cargo xtask web-test [--update] [playwright args...]`: Playwright tests of the WASM build
/// (tests/web).
pub fn web_test(args: &[String]) -> Result {
    let dir = playwright_dir()?;
    let mut command = Command::new(NPX);
    command
        .args(["playwright", "test"])
        .env("BEVEL_WEB_PORT", free_port()?.to_string())
        .current_dir(&dir);
    for arg in args {
        command.arg(if arg == "--update" {
            "--update-snapshots"
        } else {
            arg
        });
    }
    check(command.status()?, "the browser tests")
}

/// `cargo xtask remote <host> [--fetch <path>]... -- <command...>`: copies the working tree
/// (tracked and new files, not ignored ones) to `~/bevel` on an SSH host, runs the command
/// there, then copies the `--fetch` paths back into `target/remote/<host>/`.
///
/// The host is anything `ssh` accepts; aliases from `~/.ssh/config` work. Windows hosts run
/// OpenSSH Server with its default `cmd.exe` shell.
pub fn remote(args: &[String]) -> Result {
    let usage = "usage: cargo xtask remote <host> [--fetch <path>]... -- <command...>";
    let (host, rest) = args.split_first().ok_or(usage)?;
    let mut fetch = Vec::new();
    let mut rest = rest.iter();
    let mut command = Vec::new();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--fetch" => fetch.push(rest.next().ok_or("--fetch needs a path")?.clone()),
            "--" => {
                command.extend(rest.by_ref().cloned());
            }
            other => return Err(format!("unexpected `{other}`\n{usage}").into()),
        }
    }
    if command.is_empty() {
        return Err(usage.into());
    }

    let windows = is_windows(host)?;
    sync(host, windows)?;
    let line = shell_line(&command, windows);
    let remote_line = if windows {
        format!("cd /d %USERPROFILE%\\bevel && {line}")
    } else {
        // Non-interactive SSH shells often lack the user's PATH additions.
        format!("cd ~/bevel && . ~/.cargo/env 2>/dev/null; {line}")
    };
    println!("{host}$ {line}");
    let status = ssh().arg(host).arg(remote_line).status()?;

    for path in &fetch {
        let into = target_dir().join("remote").join(host);
        fs::create_dir_all(&into)?;
        let pack = if windows {
            format!("cd /d %USERPROFILE%\\bevel && tar -cf - {path}")
        } else {
            // COPYFILE_DISABLE and --no-xattrs keep macOS metadata (._ files) out.
            format!("cd ~/bevel && COPYFILE_DISABLE=1 tar --no-xattrs -cf - {path}")
        };
        let mut ssh = ssh().arg(host).arg(pack).stdout(Stdio::piped()).spawn()?;
        let unpack = Command::new("tar")
            .arg("-xf")
            .arg("-")
            .arg("-C")
            .arg(&into)
            .stdin(ssh.stdout.take().expect("piped"))
            .status()?;
        check(ssh.wait()?, "fetching from the host")?;
        check(unpack, "unpacking fetched files")?;
        println!("fetched {path} into {}", into.display());
    }
    check(status, &format!("`{line}` on {host}"))
}

/// The ssh command: `BEVEL_SSH` (split on whitespace, e.g. `ssh -F ./ssh_config`) or `ssh`.
fn ssh() -> Command {
    let line = env::var("BEVEL_SSH").unwrap_or_else(|_| "ssh".into());
    let mut words = line.split_whitespace();
    let mut command = Command::new(words.next().unwrap_or("ssh"));
    command.args(words);
    command
}

/// Windows hosts don't have `uname`.
fn is_windows(host: &str) -> Result<bool> {
    let output = ssh()
        .args([host, "uname -s"])
        .stderr(Stdio::null())
        .output()?;
    if output.status.code() == Some(255) {
        return Err(format!("can't connect to {host} with ssh").into());
    }
    Ok(!output.status.success())
}

/// Copies the working tree to `~/bevel` on the host.
fn sync(host: &str, windows: bool) -> Result {
    let root = workspace_root();
    let files = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(&root)
        .output()?;
    check(files.status, "git ls-files")?;
    // Skip files deleted from the working tree but still in the index.
    let list: Vec<u8> = files
        .stdout
        .split(|b| *b == 0)
        .filter(|name| !name.is_empty())
        .filter(|name| root.join(String::from_utf8_lossy(name).as_ref()).exists())
        .flat_map(|name| name.iter().copied().chain([0]))
        .collect();
    let count = list.iter().filter(|b| **b == 0).count();

    let mut tar = Command::new("tar")
        .args(["-cf", "-", "--null", "-T", "-"])
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = tar.stdin.take().expect("piped");
    let writer = std::thread::spawn(move || stdin.write_all(&list));
    let unpack = if windows {
        // The parentheses matter: in cmd, `if ... a && b` makes both conditional.
        "(if not exist bevel mkdir bevel) && tar -xmf - -C bevel"
    } else {
        "mkdir -p ~/bevel && tar -xmf - -C ~/bevel"
    };
    let status = ssh()
        .args([host, unpack])
        .stdin(tar.stdout.take().expect("piped"))
        .status()?;
    writer.join().expect("writer thread")?;
    check(tar.wait()?, "tar")?;
    check(status, &format!("copying the tree to {host}"))?;
    println!("synced {count} files to {host}:~/bevel");
    Ok(())
}

/// Joins arguments into one command line for the remote shell.
fn shell_line(args: &[String], windows: bool) -> String {
    args.iter()
        .map(|arg| {
            let plain = !arg.is_empty()
                && arg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_./=:,+@%\\".contains(c));
            if plain {
                arg.clone()
            } else if windows {
                format!("\"{}\"", arg.replace('"', "\\\""))
            } else {
                format!("'{}'", arg.replace('\'', r"'\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `cargo xtask desktop-test [window|popup|keys|themes|explorer|mapper|all]`: drives the
/// examples with OS-level input on Windows and macOS (tools/desktop-drive), inside the
/// desktop session.
pub fn desktop_test(args: &[String]) -> Result {
    let which = args.first().map_or("all", String::as_str);
    let modes: &[(&str, &str)] = match which {
        "window" => &[("window", "smoke-app")],
        "popup" => &[("popup", "spike-popup")],
        "keys" => &[("keys", "gallery")],
        "themes" => &[("themes", "gallery")],
        "explorer" => &[("explorer", "explorer")],
        "mapper" => &[("mapper", "mapper")],
        "dock" => &[("dock", "ide")],
        "all" => &[
            ("window", "smoke-app"),
            ("popup", "spike-popup"),
            ("keys", "gallery"),
            ("themes", "gallery"),
            ("explorer", "explorer"),
            ("mapper", "mapper"),
            ("dock", "ide"),
        ],
        other => return Err(format!("unknown desktop test `{other}`").into()),
    };
    cargo(&[
        "build",
        "-p",
        "smoke-app",
        "-p",
        "spike-popup",
        "-p",
        "gallery",
        "-p",
        "explorer",
        "-p",
        "mapper",
        "-p",
        "ide",
        "-p",
        "desktop-drive",
    ])?;
    let bin = |name: &str| {
        target_dir()
            .join("debug")
            .join(format!("{name}{}", env::consts::EXE_SUFFIX))
            .to_string_lossy()
            .into_owned()
    };
    let driver = bin("desktop-drive");
    if cfg!(target_os = "macos") {
        // macOS keeps the Accessibility and Screen Recording permissions only for a stable
        // signature.
        let script = workspace_root().join("tools/desktop-drive/macos-sign.sh");
        let status = Command::new("sh").arg(script).arg(&driver).status()?;
        check(status, "signing desktop-drive")?;
    }
    for (mode, example) in modes {
        println!("== desktop-drive {mode}");
        gui_run(&[driver.clone(), (*mode).into(), bin(example)])?;
    }
    Ok(())
}

/// `cargo xtask gui-run [--timeout <seconds>] [--env NAME=VALUE]... -- <command...>`: runs a
/// command inside the logged-in desktop session, waits for it, and prints its output.
///
/// Programs started over SSH can't open windows on macOS or Windows. This starts the command
/// through LaunchServices (as a temporary app bundle) on macOS and as an interactive scheduled
/// task on Windows. On Linux it runs the command directly.
pub fn gui_run(args: &[String]) -> Result {
    let mut timeout = Duration::from_secs(30 * 60);
    let mut extra_env = Vec::new();
    let mut rest = args.iter();
    let mut command = Vec::new();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--env" => {
                let pair = rest.next().ok_or("--env needs NAME=VALUE")?;
                let (name, value) = pair.split_once('=').ok_or("--env needs NAME=VALUE")?;
                extra_env.push((name.to_owned(), value.to_owned()));
            }
            "--timeout" => {
                timeout =
                    Duration::from_secs(rest.next().ok_or("--timeout needs seconds")?.parse()?);
            }
            "--" => command.extend(rest.by_ref().cloned()),
            _ => {
                command.push(arg.clone());
                command.extend(rest.by_ref().cloned());
            }
        }
    }
    if command.is_empty() {
        return Err(
            "usage: cargo xtask gui-run [--timeout <seconds>] [--env NAME=VALUE]... -- <command...>"
                .into(),
        );
    }
    // A fresh directory per invocation: the launcher script, log and exit-code no longer
    // collide with a previous (or nested) gui-run. Nested runs used to rewrite each other's
    // script while the shell was still reading it, which surfaced as an unexplained 127 on
    // macOS and as cmd's 3 (ERROR_PATH_NOT_FOUND) on Windows.
    let dir = target_dir()
        .join("gui-run")
        .join(format!("run-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    let log = dir.join("output.log");
    let exit = dir.join("exit-code");
    println!(
        "gui-run: running {} (log {}, exit code {})",
        command.join(" "),
        log.display(),
        exit.display()
    );
    if env::var_os("BEVEL_GUI_RUN").is_some() {
        println!(
            "gui-run: note: already inside a desktop-session run; nesting works, but \
             `desktop-test` and `measure` already run themselves in the session"
        );
    }
    // A path that doesn't exist would come back from a scheduled task as cmd's 3 with no
    // hint. Fail here instead.
    let looks_like_path = command[0].contains('/') || command[0].contains('\\');
    if looks_like_path && !Path::new(&command[0]).exists() {
        return Err(format!(
            "{} does not exist; build it before running it in the desktop session",
            command[0]
        )
        .into());
    }

    let mut environment = passed_env();
    environment.push(("BEVEL_GUI_RUN".into(), "1".into()));
    environment.extend(extra_env.iter().cloned());
    let mut task: Option<String> = None;
    if cfg!(target_os = "macos") {
        start_macos(&dir, &command, &environment, &log, &exit)?;
    } else if cfg!(windows) {
        check_windows_session()?;
        task = Some(start_windows(&dir, &command, &environment, &log, &exit)?);
    } else {
        let status = Command::new(&command[0])
            .args(&command[1..])
            .envs(extra_env)
            .status()?;
        return check(status, "the command");
    }

    let started = Instant::now();
    let mut printed = 0;
    let mut warned = false;
    let stream = |log: &Path, printed: &mut usize| -> Result {
        if let Ok(text) = fs::read(log)
            && text.len() > *printed
        {
            std::io::stdout().write_all(&text[*printed..])?;
            *printed = text.len();
        }
        Ok(())
    };
    loop {
        // Stream the log as it grows.
        stream(&log, &mut printed)?;
        if let Some(code) = finished_code(&exit) {
            stream(&log, &mut printed)?;
            if code == 0 {
                if let Some(task) = &task {
                    stop_task(task);
                }
                return Ok(());
            }
            let state = task_report(task.as_deref());
            if let Some(task) = &task {
                stop_task(task);
            }
            let platform = if cfg!(windows) {
                Platform::Windows
            } else {
                Platform::Unix
            };
            let hint = describe_exit(platform, code);
            let log_empty = fs::read(&log).map(|bytes| bytes.is_empty()).unwrap_or(true);
            let empty = if log_empty {
                "\nthe log is empty, so nothing ran: the launcher stopped before the \
                 command wrote anything"
            } else {
                ""
            };
            return Err(format!("the command exited with {code}{hint}{empty}{state}").into());
        }
        if !warned && started.elapsed() > Duration::from_secs(15) {
            warned = true;
            let log_empty = fs::read(&log).map(|bytes| bytes.is_empty()).unwrap_or(true);
            if log_empty && !launcher_started(&exit) {
                println!(
                    "gui-run: no output after 15 s; is a user logged on and the screen \
                     unlocked? Waiting for the desktop session..."
                );
            }
        }
        // If the launcher never even wrote `running`, no scheduled task or LaunchServices
        // launch is going to finish: report why instead of waiting out the whole timeout.
        let start_failure = if cfg!(windows) {
            Duration::from_secs(15)
        } else {
            Duration::from_secs(30)
        };
        if started.elapsed() > start_failure {
            let log_empty = fs::read(&log).map(|bytes| bytes.is_empty()).unwrap_or(true);
            if log_empty && !launcher_started(&exit) {
                let state = task_report(task.as_deref());
                if let Some(task) = &task {
                    stop_task(task);
                }
                return Err(format!(
                    "the desktop session did not start the command within {:?}: nothing was \
                     written to {}{state}\n\
                     On Windows an /it scheduled task cannot run when nobody is logged on: \
                     reconnect and unlock the RDP session, or run `tscon <id> /dest:console`. \
                     On macOS LaunchServices must be able to open the app: log in and unlock \
                     the screen.",
                    start_failure,
                    log.display(),
                )
                .into());
            }
        }
        if started.elapsed() > timeout {
            let state = task_report(task.as_deref());
            if let Some(task) = &task {
                stop_task(task);
            }
            let status = fs::read_to_string(&exit)
                .ok()
                .map(|text| text.trim().to_owned())
                .unwrap_or_default();
            return Err(format!(
                "timed out after {timeout:?}; the launcher last wrote {status:?} to {} and \
                 {} bytes to {}{state}",
                exit.display(),
                fs::metadata(&log).map(|meta| meta.len()).unwrap_or(0),
                log.display(),
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Environment variables passed through to the desktop session.
fn passed_env() -> Vec<(String, String)> {
    env::vars()
        .filter(|(name, _)| {
            ["PATH", "HOME", "CARGO_HOME", "RUSTUP_HOME"].contains(&name.as_str())
                || name.starts_with("BEVEL_")
                || name.starts_with("RUST_")
                || name.starts_with("WGPU_")
        })
        .collect()
}

fn start_macos(
    dir: &Path,
    command: &[String],
    environment: &[(String, String)],
    log: &Path,
    exit: &Path,
) -> Result {
    let bundle = dir.join("BevelGuiRun.app");
    let contents = bundle.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::write(
        contents.join("Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>dev.bevel.gui-run</string>
  <key>CFBundleName</key><string>BevelGuiRun</string>
  <key>CFBundleExecutable</key><string>run</string>
  <key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
"#,
    )?;
    let cwd = env::current_dir()?;
    let executable = contents.join("MacOS/run");
    fs::write(
        &executable,
        macos_script(command, environment, &cwd, log, exit),
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755))?;
    }
    let status = Command::new("open").arg("-n").arg(&bundle).status()?;
    check(status, "open")
}

/// The temporary app bundle's executable: a shell script whose every line goes to the log,
/// including its own errors. Writing `running` first lets gui-run tell a launcher that never
/// started from one that is still working.
fn macos_script(
    command: &[String],
    environment: &[(String, String)],
    cwd: &Path,
    log: &Path,
    exit: &Path,
) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    let mut script = String::from("#!/bin/sh\n");
    script.push_str(&format!("exec > {} 2>&1\n", quote(&log.to_string_lossy())));
    script.push_str(&format!(
        "echo running > {}\n",
        quote(&exit.to_string_lossy())
    ));
    script.push_str("echo gui-run: launcher started\n");
    for (name, value) in environment {
        script.push_str(&format!("export {name}={}\n", quote(value)));
    }
    script.push_str(&format!(
        "if ! cd {}; then\n  echo \"gui-run: can't change to {}\"\n  echo 127 > {}\n  exit 127\nfi\n",
        quote(&cwd.to_string_lossy()),
        cwd.display(),
        quote(&exit.to_string_lossy()),
    ));
    script.push_str(&format!(
        "echo gui-run: running {}\n",
        shell_line(command, false)
    ));
    script.push_str(&format!("{}\nstatus=$?\n", shell_line(command, false)));
    script.push_str("echo \"gui-run: command exited with $status\"\n");
    script.push_str(&format!(
        "echo $status > {}\n",
        quote(&exit.to_string_lossy())
    ));
    script
}

fn start_windows(
    dir: &Path,
    command: &[String],
    environment: &[(String, String)],
    log: &Path,
    exit: &Path,
) -> Result<String> {
    // A name per run: two gui-runs (for example a nested one) no longer fight over the same
    // task, and the task is deleted when the run ends.
    let task = format!("bevel-gui-run-{}", std::process::id());
    let script: PathBuf = dir.join("run.cmd");
    let cwd = env::current_dir()?;
    fs::write(
        &script,
        windows_script(command, environment, &cwd, log, exit),
    )?;
    let status = Command::new("schtasks")
        .args([
            "/create", "/f", "/it", "/sc", "once", "/st", "00:00", "/tn", &task, "/tr",
        ])
        .arg(format!("\"{}\"", script.display()))
        .status()?;
    check(
        status,
        "schtasks /create (is someone logged in at the desktop?)",
    )?;
    let status = Command::new("schtasks")
        .args(["/run", "/tn", &task])
        .status()?;
    if !status.success() {
        // Don't leave a task behind when it could not even be started.
        stop_task(&task);
    }
    check(status, "schtasks /run")?;
    Ok(task)
}

/// The task's runner: everything it does goes to the log, and it writes `running` to the
/// exit file before it starts the command, so a task that never ran is distinguishable from
/// one that is still working and a bad path is no longer a silent `3`.
fn windows_script(
    command: &[String],
    environment: &[(String, String)],
    cwd: &Path,
    log: &Path,
    exit: &Path,
) -> String {
    let mut text = String::from("@echo off\r\nsetlocal\r\n");
    // Everything the runner does goes to the log, including cmd's own "path not found".
    text.push_str(&format!("call :run > \"{}\" 2>&1\r\n", log.display()));
    text.push_str("set \"CODE=%ERRORLEVEL%\"\r\n");
    // A failed redirection leaves ERRORLEVEL untouched; the missing log is the tell.
    text.push_str(&format!(
        "if not exist \"{}\" set \"CODE=3\"\r\n",
        log.display()
    ));
    text.push_str(&format!("> \"{}\" echo %CODE%\r\n", exit.display()));
    text.push_str("exit /b %CODE%\r\n\r\n");
    text.push_str(":run\r\n");
    text.push_str(&format!("> \"{}\" echo running\r\n", exit.display()));
    text.push_str("echo gui-run: launcher started\r\n");
    for (name, value) in environment {
        if name != "PATH" && name != "HOME" {
            text.push_str(&format!("set \"{name}={value}\"\r\n"));
        }
    }
    text.push_str(&format!(
        "echo gui-run: changing to \"{}\"\r\ncd /d \"{}\"\r\n",
        cwd.display(),
        cwd.display()
    ));
    text.push_str(&format!(
        "echo gui-run: running {}\r\n{}\r\n",
        shell_line(command, true),
        shell_line(command, true)
    ));
    text.push_str("set \"CODE=%ERRORLEVEL%\"\r\n");
    text.push_str("echo gui-run: command exited with %CODE%\r\n");
    text.push_str("exit /b %CODE%\r\n");
    text
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Platform, describe_exit, macos_script, task_hint, windows_script};

    #[test]
    fn exit_codes_that_mean_the_launcher_failed_say_why() {
        assert_eq!(describe_exit(Platform::Unix, 0), "");
        assert!(describe_exit(Platform::Unix, 127).contains("command not found"));
        assert!(describe_exit(Platform::Unix, 126).contains("could not be executed"));
        assert!(describe_exit(Platform::Unix, 139).contains("signal 11"));
        assert!(describe_exit(Platform::Windows, 3).contains("ERROR_PATH_NOT_FOUND"));
        assert!(describe_exit(Platform::Windows, 9009).contains("cmd could not find"));
        assert!(describe_exit(Platform::Unix, 101).contains("panic"));
        assert_eq!(describe_exit(Platform::Windows, 42), "");
    }

    #[test]
    fn scheduled_task_results_say_why_the_task_did_not_run() {
        assert!(task_hint("0x41303").contains("never run"));
        assert!(task_hint("267011").contains("never run"));
        assert!(task_hint("0x800704DD").contains("interactive"));
        assert!(task_hint("0x80070002").contains("file not found"));
        assert_eq!(task_hint("0x0"), "");
        assert_eq!(task_hint("nonsense"), "");
    }

    #[test]
    fn launchers_capture_their_own_failures_and_announce_that_they_started() {
        let command = ["/bin/echo".to_owned(), "hello there".to_owned()];
        let (log, exit, cwd) = (
            Path::new("/tmp/out.log"),
            Path::new("/tmp/exit"),
            Path::new("/tmp"),
        );
        let script = macos_script(&command, &[], cwd, log, exit);
        assert!(script.starts_with("#!/bin/sh\n"));
        assert!(
            script.contains("exec > '/tmp/out.log' 2>&1\n"),
            "the launcher's own diagnostics go to the log: {script}"
        );
        assert!(script.contains("echo running > '/tmp/exit'\n"));
        assert!(script.contains("status=$?\n"));
        assert!(script.contains("echo $status > '/tmp/exit'"));
        assert!(script.contains("'hello there'"), "arguments stay quoted");

        let script = windows_script(&command, &[], cwd, log, exit);
        assert!(script.contains("call :run > \"/tmp/out.log\" 2>&1\r\n"));
        assert!(script.contains("echo running\r\n"));
        assert!(script.contains("set \"CODE=%ERRORLEVEL%\""));
        assert!(
            script.contains("if not exist \"/tmp/out.log\" set \"CODE=3\""),
            "a failed redirection must not look like success: {script}"
        );
        assert!(script.contains("> \"/tmp/exit\" echo %CODE%"));
        assert!(script.starts_with("@echo off\r\n"));
    }
}
