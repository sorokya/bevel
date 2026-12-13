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
        Ok(())
    } else {
        Err(format!("{what} failed with {status}").into())
    }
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
/// Chromium (tests/web/measure.spec.ts), for docs/measurements.md. `examples` are served at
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
        "window" => &[("window", "hello")],
        "popup" => &[("popup", "spike-popup")],
        "keys" => &[("keys", "gallery")],
        "themes" => &[("themes", "gallery")],
        "explorer" => &[("explorer", "explorer")],
        "mapper" => &[("mapper", "mapper")],
        "dock" => &[("dock", "ide")],
        "all" => &[
            ("window", "hello"),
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
        "hello",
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
    let dir = target_dir().join("gui-run");
    fs::create_dir_all(&dir)?;
    let log = dir.join("output.log");
    let exit = dir.join("exit-code");
    let _ = fs::remove_file(&log);
    let _ = fs::remove_file(&exit);

    let mut environment = passed_env();
    environment.extend(extra_env.iter().cloned());
    if cfg!(target_os = "macos") {
        start_macos(&dir, &command, &environment, &log, &exit)?;
    } else if cfg!(windows) {
        start_windows(&dir, &command, &environment, &log, &exit)?;
    } else {
        let status = Command::new(&command[0])
            .args(&command[1..])
            .envs(extra_env)
            .status()?;
        return check(status, "the command");
    }

    let started = Instant::now();
    let mut printed = 0;
    loop {
        // Stream the log as it grows.
        if let Ok(text) = fs::read(&log)
            && text.len() > printed
        {
            std::io::stdout().write_all(&text[printed..])?;
            printed = text.len();
        }
        if let Ok(code) = fs::read_to_string(&exit) {
            if let Ok(text) = fs::read(&log)
                && text.len() > printed
            {
                std::io::stdout().write_all(&text[printed..])?;
            }
            let code = code.trim();
            if code == "0" {
                return Ok(());
            }
            return Err(format!("the command exited with {code}").into());
        }
        if started.elapsed() > timeout {
            return Err(format!("timed out after {timeout:?}").into());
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
    let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    let mut script = String::from("#!/bin/sh\n");
    for (name, value) in environment {
        script.push_str(&format!("export {name}={}\n", quote(value)));
    }
    let cwd = env::current_dir()?;
    script.push_str(&format!(
        "cd {}\n{} >{} 2>&1\necho $? >{}\n",
        quote(&cwd.to_string_lossy()),
        shell_line(command, false),
        quote(&log.to_string_lossy()),
        quote(&exit.to_string_lossy()),
    ));
    let executable = contents.join("MacOS/run");
    fs::write(&executable, script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755))?;
    }
    let status = Command::new("open").arg("-n").arg(&bundle).status()?;
    check(status, "open")
}

fn start_windows(
    dir: &Path,
    command: &[String],
    environment: &[(String, String)],
    log: &Path,
    exit: &Path,
) -> Result {
    let script: PathBuf = dir.join("run.cmd");
    let mut text = String::from("@echo off\r\n");
    for (name, value) in environment {
        if name != "PATH" && name != "HOME" {
            text.push_str(&format!("set \"{name}={value}\"\r\n"));
        }
    }
    text.push_str(&format!(
        "cd /d \"{}\"\r\n{} > \"{}\" 2>&1\r\necho %ERRORLEVEL% > \"{}\"\r\n",
        env::current_dir()?.display(),
        shell_line(command, true),
        log.display(),
        exit.display(),
    ));
    fs::write(&script, text)?;
    let task = "bevel-gui-run";
    let status = Command::new("schtasks")
        .args([
            "/create", "/f", "/it", "/sc", "once", "/st", "00:00", "/tn", task, "/tr",
        ])
        .arg(format!("\"{}\"", script.display()))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    check(
        status,
        "schtasks /create (is someone logged in at the desktop?)",
    )?;
    let status = Command::new("schtasks")
        .args(["/run", "/tn", task])
        .stdout(Stdio::null())
        .status()?;
    check(status, "schtasks /run")
}
