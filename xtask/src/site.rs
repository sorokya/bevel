//! The bevel website: captures, build, checks, local server and the gh-pages commit.

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use flate2::{Compression, write::GzEncoder};
use wasm_bindgen_cli_support::Bindgen;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const SITE_DIR: &str = "site";
const MEDIA_DIR: &str = "site/media";
const EXAMPLES_PACKAGES: &[&str] = &[
    "hello",
    "gallery",
    "explorer",
    "mapper",
    "appearance",
    "ide",
    "workbench",
    "datadesk",
    "imagedit",
    "helpview",
    "writepad",
    "resedit",
    "spy",
    "notebook",
    "setup",
    "mail",
    "reports",
];

struct Example {
    name: &'static str,
    title: &'static str,
    summary: &'static str,
}

const EXAMPLES: &[Example] = &[
    Example {
        name: "hello",
        title: "Hello",
        summary: "The smallest app: one form, a label, a button and one message. Click Increment and the counter goes up.",
    },
    Example {
        name: "gallery",
        title: "Gallery",
        summary: "Every core widget on one form, with a color-scheme and theme switcher. Classic, XP and Vista, each light and dark.",
    },
    Example {
        name: "explorer",
        title: "Explorer",
        summary: "A file browser with menus, toolbar, tree, report list and status bar. The Logs folder lists 100,000 generated files as virtual rows.",
    },
    Example {
        name: "mapper",
        title: "Mapper",
        summary: "Canvas and Viewport custom rendering: a tile map, palette, overview, zoom and background generation. The water animates only when asked.",
    },
    Example {
        name: "appearance",
        title: "Appearance",
        summary: "The Win32 Display Properties appearance editor on top of bevel's theme data. Pick a theme and element, edit colors and metrics, save the scheme as RON.",
    },
    Example {
        name: "ide",
        title: "Bevel Studio",
        summary: "A 2002-era C++ IDE shell with docking, a component palette, form designer, code editor, Object Inspector and Messages.",
    },
    Example {
        name: "workbench",
        title: "Bevel Workbench",
        summary: "A .NET-2002-style IDE shell: flat command bars, auto-hidden panes, designer, code editor, Solution Explorer and task list.",
    },
    Example {
        name: "datadesk",
        title: "Data Desk",
        summary: "A data-grid table browser with indicator column, navigator, field inspector and SQL filter page.",
    },
    Example {
        name: "imagedit",
        title: "Image Editor",
        summary: "A 2002-era bitmap and icon editor with tools, palette, zoomed canvas, actual-size preview and undo. Opens and saves BMP files.",
    },
    Example {
        name: "helpview",
        title: "Help Viewer",
        summary: "A compiled-help viewer with Contents, Index, Search and Favorites plus a rich topic pane with 37 sample topics.",
    },
    Example {
        name: "writepad",
        title: "Bevel Write",
        summary: "A rich-text word processor with a format bar, ruler, styled page, find, undo and dialog forms.",
    },
    Example {
        name: "resedit",
        title: "Resource Editor",
        summary: "A resource editor: Resource View, dialog designer, property grid, string and accelerator editors and a .rc dump.",
    },
    Example {
        name: "spy",
        title: "Bevel Spy",
        summary: "A window and message inspector with MDI-style trees, a finder with live preview and a timer-driven log over a sample desktop.",
    },
    Example {
        name: "notebook",
        title: "Bevel Notebook",
        summary: "A SysEdit-style MDI text editor with cascaded, tiled and maximized children. Ctrl+F6, Ctrl+F4 and the Window list work as on Windows.",
    },
    Example {
        name: "setup",
        title: "Bevel Setup",
        summary: "A 2002-era installer wizard with Welcome, License, Customer, Setup Type, Custom Setup and Installing pages, feature menus, disk-space checks and progress.",
    },
    Example {
        name: "mail",
        title: "Bevel Mail",
        summary: "A three-pane mail and news client with folder tree, message list, preview, compose window, Send and Receive, Find, Address Book and Options.",
    },
    Example {
        name: "reports",
        title: "Bevel Reports",
        summary: "A banded report designer and print preview with rulers, seven bands, components and an Orders dataset. Components drag, snap, bind and paginate.",
    },
];

const EXTRA_SCENES: &[&str] = &[
    "front/themes/classic",
    "front/themes/classic-dark",
    "front/themes/xp",
    "front/themes/xp-dark",
    "front/themes/vista",
    "front/themes/vista-dark",
    "front/widget-menu",
    "front/widget-tree",
    "front/widget-list",
    "front/widget-dialog",
    "front/widget-grid",
];

pub(crate) fn run(args: &mut impl Iterator<Item = String>) -> Result {
    let action = args.next().unwrap_or_default();
    let rest: Vec<String> = args.collect();
    let root = super::workspace_root();
    match action.as_str() {
        "capture" => capture(&rest, &root),
        "check" => check(&root),
        "build" => build(&root),
        "serve" => serve(&rest, &root),
        "publish" => publish(&root),
        "" => Err("site needs a command: capture, check, build, serve or publish".into()),
        other => Err(format!("unknown site command `{other}`").into()),
    }
}

fn stage_dir() -> PathBuf {
    super::target_dir().join("site")
}

fn expected_scenes() -> Vec<String> {
    let mut scenes: Vec<String> = EXAMPLES
        .iter()
        .map(|example| format!("examples/{}", example.name))
        .collect();
    scenes.extend(EXTRA_SCENES.iter().map(|scene| (*scene).to_owned()));
    scenes
}

/// Every media picture the pages use: each scene, plus the equal top-left index cut-out of
/// every example.
fn expected_media_files() -> Vec<String> {
    let mut files = expected_scenes();
    for example in EXAMPLES {
        files.push(format!("index/{}", example.name));
    }
    files
}

fn clear_media(media: &Path, names: Option<&[String]>) -> Result {
    fs::create_dir_all(media)?;
    match names {
        None => {
            for entry in fs::read_dir(media)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_dir() {
                    fs::remove_dir_all(path)?;
                } else {
                    fs::remove_file(path)?;
                }
            }
        }
        Some(names) => {
            for name in names {
                for suffix in ["", "@2x"] {
                    let _ = fs::remove_file(media.join(format!("{name}{suffix}.png")));
                    if let Some(example) = name.strip_prefix("examples/") {
                        let _ = fs::remove_file(media.join(format!("index/{example}{suffix}.png")));
                    }
                }
            }
        }
    }
    Ok(())
}

fn capture(args: &[String], root: &Path) -> Result {
    let mut names = Vec::new();
    let mut list = false;
    for arg in args {
        match arg.as_str() {
            "--list" => list = true,
            other if other.starts_with('-') => {
                return Err(format!("unknown site capture option `{other}`").into());
            }
            other => names.push(other.to_owned()),
        }
    }
    let all_scenes = expected_scenes();
    if list {
        for name in &all_scenes {
            println!("{name}");
        }
        return Ok(());
    }
    for name in &names {
        if !all_scenes.contains(name) {
            return Err(format!(
                "unknown site capture `{name}`; names: {}",
                all_scenes.join(", ")
            )
            .into());
        }
    }
    let media = root.join(MEDIA_DIR);
    clear_media(&media, if names.is_empty() { None } else { Some(&names) })?;

    let mut packages: Vec<&str> = Vec::new();
    if names.is_empty() {
        packages.extend_from_slice(EXAMPLES_PACKAGES);
    } else {
        for example in EXAMPLES {
            let base = format!("examples/{}", example.name);
            let wanted = names.iter().any(|name| {
                name == &base
                    || (name.starts_with("front/themes/") && example.name == "gallery")
                    || (name.starts_with("front/widget-")
                        && matches!(name.as_str(), "front/widget-grid")
                        && example.name == "datadesk")
                    || (name.starts_with("front/widget-")
                        && !matches!(name.as_str(), "front/widget-grid")
                        && example.name == "explorer")
            });
            if wanted {
                packages.push(example.name);
            }
        }
    }
    let scenes = if names.is_empty() {
        "all".to_owned()
    } else {
        names.join(",")
    };
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(&cargo);
    command.current_dir(root).args(["test", "--release", "-q"]);
    for package in &packages {
        command.arg("-p").arg(package);
    }
    command
        .args([
            "site_capture",
            "--",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("BEVEL_SITE_OUT", &media)
        .env("BEVEL_SITE_SCENES", &scenes)
        .env("CARGO_TERM_COLOR", "never");
    for key in [
        "BEVEL_UPDATE_SNAPSHOTS",
        "BEVEL_GALLERY_THEME",
        "BEVEL_EXPLORER_THEME",
        "BEVEL_APPEARANCE_THEME",
        "BEVEL_IDE_THEME",
        "BEVEL_WORKBENCH_THEME",
        "BEVEL_DATADESK_THEME",
        "BEVEL_IMAGEDIT_THEME",
        "BEVEL_HELPVIEW_THEME",
        "BEVEL_WRITEPAD_THEME",
        "BEVEL_RESEDIT_THEME",
        "BEVEL_SPY_THEME",
        "BEVEL_NOTEBOOK_THEME",
        "BEVEL_SETUP_THEME",
        "BEVEL_MAIL_THEME",
        "BEVEL_REPORTS_THEME",
        "MAPPER_ANIMATE",
    ] {
        command.env_remove(key);
    }
    let status = command.status()?;
    if !status.success() {
        return Err(format!("site capture failed (status {status})").into());
    }
    let check_names = if names.is_empty() {
        expected_media_files()
    } else {
        names
            .iter()
            .flat_map(|name| {
                let mut list = vec![name.clone()];
                if let Some(example) = name.strip_prefix("examples/") {
                    list.push(format!("index/{example}"));
                }
                list
            })
            .collect()
    };
    let mut count = 0usize;
    for name in &check_names {
        for suffix in ["", "@2x"] {
            let path = media.join(format!("{name}{suffix}.png"));
            if !path.is_file() {
                return Err(format!("capture `{name}` did not write {}", path.display()).into());
            }
        }
        count += 1;
    }
    println!("captured {count} scenes into {}", media.display());
    Ok(())
}

// ---------------------------------------------------------------------------
// Build
// ---------------------------------------------------------------------------

fn build(root: &Path) -> Result {
    let mdbook = env::var_os("MDBOOK").unwrap_or_else(|| "mdbook".into());
    let mut mdbook_probe = Command::new(&mdbook);
    mdbook_probe.arg("--version");
    check_tool(&mut mdbook_probe, "mdbook", "MDBOOK")?;
    let wasm_opt = env::var_os("WASM_OPT").unwrap_or_else(|| "wasm-opt".into());
    let mut wasm_opt_probe = Command::new(&wasm_opt);
    wasm_opt_probe.arg("--version");
    check_tool(&mut wasm_opt_probe, "wasm-opt (binaryen)", "WASM_OPT")?;

    let media = root.join(MEDIA_DIR);
    for scene in expected_media_files() {
        for suffix in ["", "@2x"] {
            let path = media.join(format!("{scene}{suffix}.png"));
            if !path.is_file() {
                return Err(format!(
                    "site media is missing {}; run `cargo xtask site capture` first",
                    path.display()
                )
                .into());
            }
        }
    }

    let stage = stage_dir();
    if stage.exists() {
        fs::remove_dir_all(&stage)?;
    }
    fs::create_dir_all(&stage)?;

    let mut sizes: BTreeMap<String, ProgramSizes> = BTreeMap::new();
    build_programs(&stage, &mut sizes)?;
    build_fonts(root, &stage)?;
    copy_static(root, &stage)?;
    build_guide(root, &stage, &mdbook)?;
    render_pages(root, &stage, &sizes)?;
    fs::write(stage.join(".nojekyll"), b"")?;

    let report = inspect_site(&stage)?;
    print_report(&report, Some(&sizes));
    if !report.errors.is_empty() {
        return Err(format!("site check failed:\n{}", report.errors.join("\n")).into());
    }
    Ok(())
}

fn check_tool(command: &mut Command, name: &str, variable: &str) -> Result {
    let program = command.get_program().to_string_lossy().into_owned();
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("`{program} --version` failed with {status}; install {name}").into()),
        Err(error) => Err(format!(
            "cannot run `{program}` (needed for {name}): {error}; install it or set {variable}=/path/to/it"
        )
        .into()),
    }
}

fn build_programs(stage: &Path, sizes: &mut BTreeMap<String, ProgramSizes>) -> Result {
    // Build each feature set separately: one `cargo build -p a -p b` unifies the features
    // requested on their shared dependencies, which made every program carry `gallery`'s
    // accessibility and theme data and roughly doubled the wasm size.
    let groups: &[&[&str]] = &[
        &["hello"],
        &[
            "explorer",
            "mapper",
            "appearance",
            "ide",
            "workbench",
            "datadesk",
            "imagedit",
            "helpview",
            "writepad",
            "resedit",
            "spy",
            "notebook",
            "setup",
            "mail",
            "reports",
        ],
        &["gallery"],
    ];
    for group in groups {
        let mut args: Vec<String> = vec![
            "build".into(),
            "--target".into(),
            "wasm32-unknown-unknown".into(),
            "--profile".into(),
            "wasm-release".into(),
        ];
        for name in *group {
            args.push("-p".into());
            args.push((*name).into());
        }
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        super::cargo(&arg_refs)?;
    }

    let target = super::target_dir();
    let input_dir = target.join("wasm32-unknown-unknown").join("wasm-release");
    for example in EXAMPLES {
        let name = example.name;
        let input = input_dir.join(format!("{name}.wasm"));
        let dir = stage.join("program").join(name);
        fs::create_dir_all(&dir)?;
        Bindgen::new()
            .input_path(&input)
            .web(true)?
            .typescript(false)
            .omit_default_module_path(false)
            .debug(false)
            .generate(&dir)?;
        let wasm = dir.join(format!("{name}_bg.wasm"));
        let js = dir.join(format!("{name}.js"));
        let optimized = super::run_wasm_opt(&wasm)?;
        if !optimized {
            return Err("wasm-opt was not run; install binaryen or set WASM_OPT".into());
        }
        let (wasm_raw, wasm_gz) = artifact_size(&wasm)?;
        let (js_raw, js_gz) = artifact_size(&js)?;
        sizes.insert(
            name.to_owned(),
            ProgramSizes {
                wasm: wasm_raw,
                wasm_gz,
                js: js_raw,
                js_gz,
            },
        );
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct ProgramSizes {
    wasm: u64,
    wasm_gz: u64,
    js: u64,
    js_gz: u64,
}

impl ProgramSizes {
    /// The compressed transfer size shown on the page: wasm and JS glue gzipped.
    fn transfer(&self) -> u64 {
        self.wasm_gz + self.js_gz
    }
}

fn artifact_size(path: &Path) -> Result<(u64, u64)> {
    let bytes = fs::read(path)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&bytes)?;
    let gz = encoder.finish()?;
    Ok((bytes.len() as u64, gz.len() as u64))
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
}

fn kib(bytes: u64) -> String {
    format!("{:.1} KiB", bytes as f64 / 1024.0)
}

fn build_fonts(root: &Path, stage: &Path) -> Result {
    let source = root.join("crates/bevel-fonts/fonts/bevel-classic-sans.bvf");
    let data = fs::read(&source)?;
    let strikes = parse_bvf(&data)?;
    let out = stage.join("fonts");
    fs::create_dir_all(&out)?;
    let mut written = 0;
    for weight in [400u16, 700u16] {
        let strike = strikes
            .iter()
            .find(|strike| {
                strike.scale == 1
                    && (if weight >= 600 {
                        strike.weight >= 600
                    } else {
                        strike.weight < 600
                    })
            })
            .ok_or_else(|| {
                format!(
                    "{} has no 1x {} strike",
                    source.display(),
                    if weight >= 600 { "bold" } else { "regular" }
                )
            })?;
        let file = if weight >= 600 {
            "pixel-11-bold.ttf"
        } else {
            "pixel-11.ttf"
        };
        let bytes = webfont(strike, 11, weight >= 600);
        fs::write(out.join(file), bytes)?;
        written += 1;
    }
    let license = root.join("crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Liberation.txt");
    fs::copy(&license, out.join("LICENSE-OFL-1.1-Liberation.txt"))?;
    println!(
        "generated {written} pixel web fonts from {}",
        source.display()
    );
    Ok(())
}

fn copy_file(from: &Path, to: &Path) -> Result {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(from, to)?;
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            fs::create_dir_all(&dest)?;
            copy_tree(&path, &dest)?;
        } else {
            copy_file(&path, &dest)?;
        }
    }
    Ok(())
}

fn copy_static(root: &Path, stage: &Path) -> Result {
    let site = root.join(SITE_DIR);
    for name in ["style.css", "site.js"] {
        copy_file(&site.join(name), &stage.join(name))?;
    }
    copy_tree(&site.join("media"), &stage.join("media"))?;
    copy_tree(&site.join("img"), &stage.join("img"))?;
    Ok(())
}

fn build_guide(root: &Path, stage: &Path, mdbook: &std::ffi::OsStr) -> Result {
    let dest = stage.join("guide");
    let status = Command::new(mdbook)
        .current_dir(root)
        .args(["build", "docs/book", "--dest-dir"])
        .arg(&dest)
        .status()?;
    if !status.success() {
        return Err(format!("mdbook build failed with {status}").into());
    }
    copy_file(
        &root.join("site/guide.css"),
        &dest.join("css/site-guide.css"),
    )?;
    copy_file(&root.join("site/guide.js"), &dest.join("site-guide.js"))?;
    let mut pages = Vec::new();
    collect_files(&dest, &mut pages)?;
    // mdBook 0.5's book.js sets `window.onunload`, which Chromium reports as a Permissions
    // Policy violation (and logs as a console error). It does nothing, so drop it.
    for path in &pages {
        if path.extension().and_then(|e| e.to_str()) == Some("js") {
            let text = fs::read_to_string(path)?;
            if text.contains("window.onunload = function() { };") {
                let patched = text.replace(
                    "window.onunload = function() { };",
                    "/* window.onunload removed: blocked by permissions policy */",
                );
                fs::write(path, patched)?;
            }
        }
    }
    let mut transformed = 0;
    for path in pages {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            continue;
        }
        let html = fs::read_to_string(&path)?;
        let html = transform_guide_html(&html, root, stage)?;
        let sidebar_frame = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == "toc.html");
        if !html.contains("site-guide.css") || (!sidebar_frame && !html.contains("site-guide-back"))
        {
            return Err(format!("could not theme {}", path.display()).into());
        }
        fs::write(&path, html)?;
        transformed += 1;
    }
    println!("built guide: {transformed} pages into {}", dest.display());
    Ok(())
}

fn transform_guide_html(html: &str, root: &Path, stage: &Path) -> Result<String> {
    let mut out = String::new();
    for line in html.split_inclusive('\n') {
        if line.contains("<link rel=\"icon\"")
            || line.contains("<link rel=\"shortcut icon\"")
            || line.contains("<base href=\"/\">")
        {
            continue;
        }
        out.push_str(line);
    }
    if let Some(pos) = out.find("</head>") {
        let inject = concat!(
            "        <link rel=\"icon\" type=\"image/svg+xml\" href=\"../img/favicon.svg\">\n",
            "        <link rel=\"stylesheet\" href=\"css/site-guide.css\">\n",
            "        <script src=\"site-guide.js\"></script>\n"
        );
        out.insert_str(pos, inject);
    }
    if let Some(pos) = out.find("<div class=\"left-buttons\">") {
        let after = pos + "<div class=\"left-buttons\">".len();
        out.insert_str(
            after,
            "<a class=\"site-guide-back\" href=\"../\" title=\"bevel home\">bevel</a>",
        );
    }
    if let Some(pos) = out.find("<div class=\"right-buttons\">") {
        let after = pos + "<div class=\"right-buttons\">".len();
        out.insert_str(
            after,
            "<button id=\"site-guide-theme\" class=\"site-guide-theme\" type=\"button\" aria-label=\"Switch between light and dark\">Dark</button>",
        );
    }
    let out = rewrite_guide_links(&out, root, stage)?;
    Ok(fill_guide_image_heights(&out, &stage.join("guide")))
}

/// Guide pictures are stored at 2× for sharp screens but their Markdown sets only the logical
/// width. Add the matching height attribute so the page reserves the right box before the
/// image loads and the site checker can see both dimensions.
fn fill_guide_image_heights(html: &str, guide_dir: &Path) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<img") {
        out.push_str(&rest[..start]);
        let end = rest[start..]
            .find('>')
            .map_or(rest.len(), |i| start + i + 1);
        let tag = &rest[start..end];
        if tag.contains("height=") {
            out.push_str(tag);
        } else {
            let attr = |name: &str| {
                parse_tags(tag)
                    .first()
                    .and_then(|t| t.attr(name).map(str::to_owned))
            };
            if let (Some(width), Some(src)) = (attr("width"), attr("src"))
                && let Ok(width) = width.parse::<u32>()
                && let Ok((png_width, png_height)) = png_size(&guide_dir.join(src))
                && width > 0
                && png_width > 0
            {
                let height = ((u64::from(png_height) * u64::from(width) + u64::from(png_width) / 2)
                    / u64::from(png_width)) as u32;
                let close = tag.len().saturating_sub(1);
                out.push_str(&tag[..close]);
                out.push_str(&format!(" height=\"{height}\""));
            }
            out.push_str(&tag[tag.len().saturating_sub(1)..]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// mdBook leaves links to files outside the book relative to the Markdown source
/// (`docs/book/src`), which would point outside the published site. Turn those into GitHub
/// links to the repository file; internal guide links stay as they are.
fn rewrite_guide_links(html: &str, root: &Path, stage: &Path) -> Result<String> {
    let bytes = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut last = 0;
    let mut i = 0;
    while i + 6 <= bytes.len() {
        let prefix_len = if bytes[i..].starts_with(b"href=\"") {
            6
        } else if bytes[i..].starts_with(b"src=\"") {
            5
        } else {
            i += 1;
            continue;
        };
        let start = i + prefix_len;
        let Some(end_rel) = html[start..].find('"') else {
            break;
        };
        let end = start + end_rel;
        let value = &html[start..end];
        if let Some(replacement) = rewrite_guide_ref(value, root, stage) {
            out.push_str(&html[last..start]);
            out.push_str(&replacement);
            last = end;
        }
        i = end;
    }
    out.push_str(&html[last..]);
    Ok(out)
}

fn rewrite_guide_ref(value: &str, root: &Path, stage: &Path) -> Option<String> {
    if value.is_empty() || value.starts_with('#') || is_external(value) {
        return None;
    }
    if value.starts_with('/') {
        return (value == "/").then(|| "../".to_owned());
    }
    if !value.starts_with("../") {
        return None;
    }
    let (path, suffix) = match value.find(['#', '?']) {
        Some(index) => (&value[..index], &value[index..]),
        None => (value, ""),
    };
    if let Some(resolved) = resolve_ref("guide", path)
        && (stage.join(&resolved).is_file() || stage.join(&resolved).is_dir())
    {
        return None;
    }
    let source_path = resolve_ref("docs/book/src", path)?;
    let mut repo_path = source_path.clone();
    if !root.join(&repo_path).is_file()
        && let Some(stem) = repo_path.strip_suffix(".html")
        && root.join(format!("{stem}.md")).is_file()
    {
        repo_path = format!("{stem}.md");
    }
    if !root.join(&repo_path).is_file() && !root.join(&repo_path).is_dir() {
        return None;
    }
    Some(format!(
        "https://github.com/sorokya/bevel/blob/master/{repo_path}{suffix}"
    ))
}

fn workspace_version(root: &Path) -> Result<String> {
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line == "[workspace.package]" {
            in_package = true;
            continue;
        }
        if in_package && line.starts_with('[') {
            break;
        }
        if in_package
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "version"
        {
            return Ok(value.trim().trim_matches('"').to_owned());
        }
    }
    Err("no version in [workspace.package] of Cargo.toml".into())
}

fn render_pages(root: &Path, stage: &Path, sizes: &BTreeMap<String, ProgramSizes>) -> Result {
    let site = root.join(SITE_DIR);
    let version = workspace_version(root)?;

    // Front page.
    let template = fs::read_to_string(site.join("index.html"))?;
    let hello_source = fs::read_to_string(root.join("examples/hello/src/main.rs"))?;
    let hello = sizes.get("hello").copied().ok_or("no hello wasm build")?;
    let ide = sizes.get("ide").copied().ok_or("no ide wasm build")?;
    let (hello_width, hello_height) = png_size(&stage.join("media/examples/hello.png"))?;
    let (ide_width, ide_height) = png_size(&stage.join("media/examples/ide.png"))?;
    let mut html = template
        .replace("{{version}}", &html_escape(&version))
        .replace("{{hello_highlighted}}", &highlight_rust(&hello_source))
        .replace("{{hello_width}}", &hello_width.to_string())
        .replace("{{hello_height}}", &hello_height.to_string())
        .replace(
            "{{hello_canvas_width}}",
            &(hello_width + LIVE_DESKTOP_MARGIN).to_string(),
        )
        .replace(
            "{{hello_canvas_height}}",
            &(hello_height + LIVE_DESKTOP_MARGIN).to_string(),
        )
        .replace("{{hello_wasm_bytes}}", &hello.wasm.to_string())
        .replace("{{hello_js_bytes}}", &hello.js.to_string())
        .replace("{{hello_wasm_gz}}", &hello.wasm_gz.to_string())
        .replace("{{hello_js_gz}}", &hello.js_gz.to_string())
        .replace("{{hello_size}}", &format_size(hello.transfer()))
        .replace("{{ide_width}}", &ide_width.to_string())
        .replace("{{ide_height}}", &ide_height.to_string())
        .replace(
            "{{ide_canvas_width}}",
            &(ide_width + LIVE_DESKTOP_MARGIN).to_string(),
        )
        .replace(
            "{{ide_canvas_height}}",
            &(ide_height + LIVE_DESKTOP_MARGIN).to_string(),
        )
        .replace("{{ide_wasm_bytes}}", &ide.wasm.to_string())
        .replace("{{ide_js_bytes}}", &ide.js.to_string())
        .replace("{{ide_wasm_gz}}", &ide.wasm_gz.to_string())
        .replace("{{ide_js_gz}}", &ide.js_gz.to_string())
        .replace("{{ide_size}}", &format_size(ide.transfer()));
    html = expand_images(&html, &site, stage, "")?;
    finish_template(&html, root, &site.join("index.html"))?;
    fs::write(stage.join("index.html"), html)?;

    // Examples index.
    let template = fs::read_to_string(site.join("examples.html"))?;
    let cards = examples_cards(stage, sizes)?;
    let mut html = template
        .replace("{{version}}", &html_escape(&version))
        .replace("{{example_cards}}", &cards);
    html = expand_images(&html, &site, stage, "../")?;
    finish_template(&html, root, &site.join("examples.html"))?;
    let examples_dir = stage.join("examples");
    fs::create_dir_all(&examples_dir)?;
    fs::write(examples_dir.join("index.html"), html)?;

    // One page per example.
    let template = fs::read_to_string(site.join("example.html"))?;
    let source_url_base = "https://github.com/sorokya/bevel/blob/master/examples";
    for item in EXAMPLES {
        let sizes = sizes
            .get(item.name)
            .copied()
            .ok_or_else(|| format!("no wasm build for {}", item.name))?;
        let media_rel = format!("examples/{}", item.name);
        let (width, height) = png_size(&stage.join(format!("media/{media_rel}.png")))?;
        let mut html = template
            .replace("{{version}}", &html_escape(&version))
            .replace("{{name}}", &html_escape(item.name))
            .replace("{{title}}", &html_escape(item.title))
            .replace("{{summary}}", &html_escape(item.summary))
            .replace("{{width}}", &width.to_string())
            .replace("{{height}}", &height.to_string())
            .replace(
                "{{canvas_width}}",
                &(width + LIVE_DESKTOP_MARGIN).to_string(),
            )
            .replace(
                "{{canvas_height}}",
                &(height + LIVE_DESKTOP_MARGIN).to_string(),
            )
            .replace("{{size}}", &format_size(sizes.transfer()))
            .replace("{{wasm_bytes}}", &sizes.wasm.to_string())
            .replace("{{js_bytes}}", &sizes.js.to_string())
            .replace("{{wasm_gz}}", &sizes.wasm_gz.to_string())
            .replace("{{js_gz}}", &sizes.js_gz.to_string())
            .replace(
                "{{source_url}}",
                &format!("{source_url_base}/{}/src/main.rs", item.name),
            );
        html = expand_images(&html, &site, stage, "../../")?;
        finish_template(&html, root, &site.join("example.html"))?;
        let dir = examples_dir.join(item.name);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("index.html"), html)?;
    }
    Ok(())
}

/// Every live capture is rendered on a desktop 16 logical pixels wider and taller than the
/// window, so the form sits at (8, 8); the page shifts it by -8 and clips to the window.
const LIVE_DESKTOP_MARGIN: u32 = 16;

fn examples_cards(stage: &Path, sizes: &BTreeMap<String, ProgramSizes>) -> Result<String> {
    let mut out = String::new();
    for item in EXAMPLES {
        let sizes = sizes
            .get(item.name)
            .copied()
            .ok_or_else(|| format!("no wasm build for {}", item.name))?;
        let media_rel = format!("index/{}", item.name);
        let img = image_tag(
            stage,
            "../",
            &media_rel,
            &format!("{} screenshot", item.title),
            false,
        )?;
        let source_url = format!(
            "https://github.com/sorokya/bevel/blob/master/examples/{}/src/main.rs",
            item.name
        );
        out.push_str(&format!(
            "      <article class=\"example\">\n\
             \x20       <a class=\"example-picture\" href=\"{name}/\" aria-label=\"{title}: open the example\">{img}</a>\n\
             \x20       <div class=\"example-text\">\n\
             \x20         <h2><a href=\"{name}/\">{title}</a></h2>\n\
             \x20         <p>{summary}</p>\n\
             \x20         <p class=\"links\"><a href=\"{name}/\">Open</a> <span class=\"size\">({size})</span> <span class=\"dot\">&middot;</span> <a href=\"{source}\">Source</a></p>\n\
             \x20       </div>\n\
             \x20     </article>\n",
            name = html_escape(item.name),
            title = html_escape(item.title),
            img = img,
            summary = html_escape(item.summary),
            size = format_size(sizes.transfer()),
            source = html_escape(&source_url),
        ));
    }
    Ok(out)
}

fn expand_images(template: &str, _site: &Path, stage: &Path, prefix: &str) -> Result<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{image:") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "{{image:".len()..];
        let Some(end) = after.find("}}") else {
            return Err("unterminated {{image:...}} token in site template".into());
        };
        let parts: Vec<&str> = after[..end].split('|').collect();
        if parts.len() < 2 {
            return Err("an {{image:path|alt}} token needs a path and alt text".into());
        }
        let media_rel = parts[0].trim();
        let alt = parts[1].trim();
        let eager = parts.get(2).is_some_and(|flag| flag.trim() == "eager");
        out.push_str(&image_tag(stage, prefix, media_rel, alt, eager)?);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn image_tag(
    stage: &Path,
    prefix: &str,
    media_rel: &str,
    alt: &str,
    eager: bool,
) -> Result<String> {
    let png = stage.join(format!("media/{media_rel}.png"));
    let png2 = stage.join(format!("media/{media_rel}@2x.png"));
    let (width, height) = png_size(&png)?;
    let (width2, height2) = png_size(&png2).map_err(|error| {
        format!(
            "{}: {error} (run `cargo xtask site capture`)",
            png2.display()
        )
    })?;
    if width2 != width * 2 || height2 != height * 2 {
        return Err(format!(
            "{} is {width2}x{height2}, expected {}x{} for the 2x srcset",
            png2.display(),
            width * 2,
            height * 2
        )
        .into());
    }
    let src = format!("{prefix}media/{media_rel}");
    let loading = if eager {
        ""
    } else {
        " loading=\"lazy\" decoding=\"async\""
    };
    Ok(format!(
        "<img src=\"{src}.png\" srcset=\"{src}.png 1x, {src}@2x.png 2x\" width=\"{width}\" height=\"{height}\" alt=\"{}\"{loading}>",
        html_escape(alt)
    ))
}

fn finish_template(html: &str, root: &Path, source: &Path) -> Result {
    if let Some(start) = html.find("{{") {
        let end = html[start..]
            .find("}}")
            .map(|i| start + i + 2)
            .unwrap_or(html.len());
        return Err(format!(
            "unresolved template token `{}` in {}",
            &html[start..end],
            source.strip_prefix(root).unwrap_or(source).display()
        )
        .into());
    }
    Ok(())
}

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

fn highlight_rust(source: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
        "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
        "use", "where", "while",
    ];
    let mut out = String::new();
    for line in source.split_inclusive('\n') {
        let bytes = line.as_bytes();
        let mut i = 0;
        let mut code = String::new();
        while i < bytes.len() {
            let rest = &line[i..];
            if rest.starts_with("//") {
                out.push_str(&code);
                code.clear();
                out.push_str("<span class=\"cmt\">");
                out.push_str(&html_escape(rest));
                out.push_str("</span>");
                break;
            }
            if rest.starts_with("#[") {
                out.push_str(&code);
                code.clear();
                if let Some(end) = rest.find(']') {
                    out.push_str("<span class=\"attr\">");
                    out.push_str(&html_escape(&rest[..=end]));
                    out.push_str("</span>");
                    i += end + 1;
                    continue;
                }
            }
            let ch = line[i..].chars().next().unwrap();
            if ch == '"' {
                out.push_str(&code);
                code.clear();
                let mut j = i + 1;
                let mut escaped = false;
                while j < bytes.len() {
                    let c = line[j..].chars().next().unwrap();
                    j += c.len_utf8();
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        break;
                    }
                }
                out.push_str("<span class=\"str\">");
                out.push_str(&html_escape(&line[i..j]));
                out.push_str("</span>");
                i = j;
                continue;
            }
            if ch == '\'' && i + 2 < bytes.len() {
                let mut j = i + 1;
                let mut escaped = false;
                while j < bytes.len() {
                    let c = line[j..].chars().next().unwrap();
                    j += c.len_utf8();
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '\'' {
                        break;
                    }
                }
                if line[i..j].ends_with('\'') {
                    out.push_str(&code);
                    code.clear();
                    out.push_str("<span class=\"str\">");
                    out.push_str(&html_escape(&line[i..j]));
                    out.push_str("</span>");
                    i = j;
                    continue;
                }
            }
            if ch.is_ascii_alphabetic() || ch == '_' {
                let mut j = i + ch.len_utf8();
                while j < bytes.len() {
                    let c = line[j..].chars().next().unwrap();
                    if c.is_ascii_alphanumeric() || c == '_' {
                        j += c.len_utf8();
                    } else {
                        break;
                    }
                }
                let word = &line[i..j];
                out.push_str(&code);
                code.clear();
                if KEYWORDS.contains(&word) {
                    out.push_str("<span class=\"kw\">");
                    out.push_str(word);
                    out.push_str("</span>");
                } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    out.push_str("<span class=\"typ\">");
                    out.push_str(word);
                    out.push_str("</span>");
                } else {
                    out.push_str(word);
                }
                i = j;
                continue;
            }
            if ch.is_ascii_digit() {
                let mut j = i + 1;
                while j < bytes.len() {
                    let c = line[j..].chars().next().unwrap();
                    if c.is_ascii_alphanumeric() || c == '_' {
                        j += c.len_utf8();
                    } else {
                        break;
                    }
                }
                out.push_str(&code);
                code.clear();
                out.push_str("<span class=\"num\">");
                out.push_str(&line[i..j]);
                out.push_str("</span>");
                i = j;
                continue;
            }
            code.push(ch);
            i += ch.len_utf8();
        }
        out.push_str(&code);
    }
    out
}

fn png_size(path: &Path) -> Result<(u32, u32)> {
    let mut file = fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut header = [0u8; 24];
    file.read_exact(&mut header)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if &header[..8] != b"\x89PNG\r\n\x1a\n" || &header[12..16] != b"IHDR" {
        return Err(format!("{} is not a PNG", path.display()).into());
    }
    let width = u32::from_be_bytes(header[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(header[20..24].try_into().unwrap());
    Ok((width, height))
}

// ---------------------------------------------------------------------------
// Check
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Report {
    errors: Vec<String>,
    html_files: usize,
    images: usize,
    links: usize,
    programs: usize,
}

fn check(_root: &Path) -> Result {
    let stage = stage_dir();
    if !stage.join("index.html").is_file() {
        return Err("target/site is missing; run `cargo xtask site build` first".into());
    }
    let report = inspect_site(&stage)?;
    print_report(&report, None);
    if report.errors.is_empty() {
        Ok(())
    } else {
        Err(format!("site check failed:\n{}", report.errors.join("\n")).into())
    }
}

fn print_report(report: &Report, sizes: Option<&BTreeMap<String, ProgramSizes>>) {
    println!(
        "site check: {} HTML pages, {} images, {} local links, {} programs, {} errors",
        report.html_files,
        report.images,
        report.links,
        report.programs,
        report.errors.len()
    );
    if let Some(sizes) = sizes {
        println!("\nBrowser builds (wasm-release, wasm-opt -Oz):");
        println!("| Program | wasm | wasm gzip | JS glue | transfer (gzip) |");
        println!("| --- | ---: | ---: | ---: | ---: |");
        for (name, size) in sizes {
            println!(
                "| {name} | {} | {} | {} | {} |",
                kib(size.wasm),
                kib(size.wasm_gz),
                kib(size.js),
                format_size(size.transfer())
            );
        }
    }
    for error in &report.errors {
        eprintln!("  error: {error}");
    }
}

struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
}

impl Tag {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn parse_tags(html: &str) -> Vec<Tag> {
    let mut tags = Vec::new();
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if html[i..].starts_with("<!--") {
            if let Some(end) = html[i + 4..].find("-->") {
                i += 4 + end + 3;
            } else {
                break;
            }
            continue;
        }
        if html[i..].starts_with("<![CDATA[") {
            if let Some(end) = html[i + 9..].find("]]>") {
                i += 9 + end + 3;
            } else {
                break;
            }
            continue;
        }
        if html[i..].starts_with("</") || html[i..].starts_with("<!") {
            if let Some(end) = html[i..].find('>') {
                i += end + 1;
            } else {
                break;
            }
            continue;
        }
        let name_start = i + 1;
        let mut j = name_start;
        while j < bytes.len()
            && (bytes[j].is_ascii_alphanumeric()
                || bytes[j] == b'-'
                || bytes[j] == b':'
                || bytes[j] == b'_')
        {
            j += 1;
        }
        if j == name_start {
            i += 1;
            continue;
        }
        let name = html[name_start..j].to_ascii_lowercase();
        let mut k = j;
        let mut quote = 0u8;
        while k < bytes.len() {
            let b = bytes[k];
            if quote != 0 {
                if b == quote {
                    quote = 0;
                }
            } else if b == b'"' || b == b'\'' {
                quote = b;
            } else if b == b'>' {
                break;
            }
            k += 1;
        }
        if k >= bytes.len() {
            break;
        }
        let attr_src = &html[j..k];
        let attrs = parse_attrs(attr_src);
        tags.push(Tag {
            name: name.clone(),
            attrs,
        });
        i = k + 1;
        if name == "script" || name == "style" {
            let closing = format!("</{name}");
            if let Some(end) = lower[i..].find(&closing) {
                i += end;
                if let Some(gt) = html[i..].find('>') {
                    i += gt + 1;
                }
            } else {
                break;
            }
        }
    }
    tags
}

fn parse_attrs(src: &str) -> Vec<(String, String)> {
    let bytes = src.as_bytes();
    let mut attrs = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let key = src[start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let vstart = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                value = src[vstart..i].to_owned();
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                let vstart = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                value = src[vstart..i].to_owned();
            }
        }
        attrs.push((key, value));
    }
    attrs
}

fn is_external(reference: &str) -> bool {
    let lower = reference.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("//")
        || lower.starts_with("mailto:")
        || lower.starts_with("data:")
        || lower.starts_with("javascript:")
}

fn resolve_ref(base_dir: &str, reference: &str) -> Option<String> {
    if reference.starts_with('/') || reference.contains('\\') {
        return None;
    }
    let mut parts: Vec<&str> = base_dir
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    for part in reference.split('/') {
        match part {
            "" | "." => continue,
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    let mut path = parts.join("/");
    if reference.ends_with('/') || path.is_empty() {
        if path.is_empty() {
            path.push_str("index.html");
        } else {
            path.push_str("/index.html");
        }
    }
    Some(path)
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn inspect_site(stage: &Path) -> Result<Report> {
    let mut report = Report::default();
    let mut files = Vec::new();
    collect_files(stage, &mut files)?;
    files.sort();

    let mut referenced: BTreeSet<String> = BTreeSet::new();
    let mut program_refs: BTreeSet<String> = BTreeSet::new();
    let mut images: BTreeMap<String, (u32, u32)> = BTreeMap::new();

    for path in &files {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let rel = path
            .strip_prefix(stage)
            .unwrap()
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if ext == "css" {
            inspect_css(stage, &rel, &mut referenced, &mut report)?;
        }
    }

    for path in &files {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            continue;
        }
        report.html_files += 1;
        let rel = path
            .strip_prefix(stage)
            .unwrap()
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let html = fs::read_to_string(path)?;
        let base_dir = Path::new(&rel)
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let tags = parse_tags(&html);

        let ids: BTreeSet<String> = tags
            .iter()
            .filter_map(|tag| tag.attr("id").map(str::to_owned))
            .collect();

        for tag in &tags {
            if tag.name == "img" {
                report.images += 1;
                if tag.attr("alt").is_none() {
                    report.errors.push(format!("{rel}: <img> has no alt text"));
                }
                if let (Some(w), Some(h)) = (tag.attr("width"), tag.attr("height")) {
                    if w.parse::<u32>().is_err() || h.parse::<u32>().is_err() {
                        report
                            .errors
                            .push(format!("{rel}: <img> width/height is not a number"));
                    }
                } else {
                    report
                        .errors
                        .push(format!("{rel}: <img> needs width and height"));
                }
            }
            for (key, value) in &tag.attrs {
                match key.as_str() {
                    "href" => {
                        if let Some(id) = value.strip_prefix('#') {
                            if !id.is_empty() && !ids.contains(id) {
                                report
                                    .errors
                                    .push(format!("{rel}: link to missing #{}", id));
                            }
                            continue;
                        }
                        if is_external(value) {
                            if tag.name == "link" && value.to_ascii_lowercase().starts_with("http")
                            {
                                report
                                    .errors
                                    .push(format!("{rel}: external stylesheet/icon {value}"));
                            }
                            continue;
                        }
                        if !check_local(stage, &base_dir, value, &mut referenced, &mut report) {
                            report.errors.push(format!("{rel}: missing link {value}"));
                        }
                        report.links += 1;
                    }
                    "src" => {
                        if is_external(value) {
                            report
                                .errors
                                .push(format!("{rel}: external resource {value}"));
                            continue;
                        }
                        if !check_local(stage, &base_dir, value, &mut referenced, &mut report) {
                            report.errors.push(format!("{rel}: missing source {value}"));
                        }
                        report.links += 1;
                    }
                    "srcset" => {
                        let entries = parse_srcset(value);
                        if entries.is_empty() {
                            report.errors.push(format!("{rel}: empty srcset"));
                        }
                        let mut by_scale: BTreeMap<String, String> = BTreeMap::new();
                        for (src, scale) in entries {
                            if is_external(&src) {
                                report.errors.push(format!("{rel}: external srcset {src}"));
                                continue;
                            }
                            let resolved = resolve_ref(&base_dir, &src);
                            if let Some(resolved) = resolved {
                                referenced.insert(resolved.clone());
                                if !stage.join(&resolved).is_file() {
                                    report
                                        .errors
                                        .push(format!("{rel}: missing srcset file {src}"));
                                }
                            } else {
                                report.errors.push(format!("{rel}: bad srcset path {src}"));
                            }
                            by_scale.insert(scale, src);
                        }
                        if tag.name == "img"
                            && let Some(src) = tag.attr("src")
                        {
                            if !tag.attr("srcset").is_some_and(|s| s.contains("2x")) {
                                report.errors.push(format!("{rel}: {src} has no 2x srcset"));
                            }
                            if let Some(src2) = by_scale.get("2x") {
                                let p1 = resolve_ref(&base_dir, src);
                                let p2 = resolve_ref(&base_dir, src2);
                                if let (Some(p1), Some(p2)) = (p1, p2)
                                    && let (Ok((w1, h1)), Ok((w2, h2))) =
                                        (png_size(&stage.join(p1)), png_size(&stage.join(p2)))
                                    && (w2 != w1 * 2 || h2 != h1 * 2)
                                {
                                    report.errors.push(format!(
                                        "{rel}: {src2} is {w2}x{h2}, expected {}x{} for 2x",
                                        w1 * 2,
                                        h1 * 2
                                    ));
                                }
                            }
                        }
                    }
                    "data-image" => {}
                    _ if key.starts_with("data-") && key.ends_with("-url") => {
                        if is_external(value) {
                            report.errors.push(format!("{rel}: external {key} {value}"));
                            continue;
                        }
                        let Some(resolved) = resolve_ref(&base_dir, value) else {
                            report.errors.push(format!("{rel}: bad {key} {value}"));
                            continue;
                        };
                        if resolved.starts_with("program/")
                            || resolved.ends_with(".wasm")
                            || resolved.ends_with(".js")
                        {
                            program_refs.insert(resolved.clone());
                        }
                        if !stage.join(&resolved).is_file() {
                            report
                                .errors
                                .push(format!("{rel}: missing {key} file {value}"));
                        }
                        referenced.insert(resolved);
                    }
                    _ => {}
                }
            }
            if tag.name == "img"
                && let Some(src) = tag.attr("src")
                && !is_external(src)
                && let Some(resolved) = resolve_ref(&base_dir, src)
            {
                if let Ok(dims) = png_size(&stage.join(&resolved)) {
                    images.insert(resolved.clone(), dims);
                    if let (Some(w), Some(h)) = (tag.attr("width"), tag.attr("height"))
                        && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
                        && (u64::from(w) * u64::from(dims.1) != u64::from(h) * u64::from(dims.0))
                    {
                        report.errors.push(format!(
                            "{rel}: {src} is declared {w}x{h}, PNG is {}x{}",
                            dims.0, dims.1
                        ));
                    }
                    if resolved.contains("media/") && tag.attr("srcset").is_none() {
                        report.errors.push(format!("{rel}: {src} has no srcset"));
                    }
                } else {
                    report.errors.push(format!("{rel}: {src} is not a PNG"));
                }
            }
            if let Some(base) = tag.attr("data-theme-base") {
                for state in [
                    "classic",
                    "classic-dark",
                    "xp",
                    "xp-dark",
                    "vista",
                    "vista-dark",
                ] {
                    for suffix in ["", "@2x"] {
                        let name = format!("{base}{state}{suffix}.png");
                        if let Some(resolved) = resolve_ref(&base_dir, &name) {
                            if stage.join(&resolved).is_file() {
                                referenced.insert(resolved);
                            } else {
                                report
                                    .errors
                                    .push(format!("{rel}: missing theme picture {name}"));
                            }
                        }
                    }
                }
            }
            if tag.attr("data-live").is_some() {
                report.programs += 1;
                let js = tag.attr("data-js-url");
                let wasm = tag.attr("data-wasm-url");
                let mut total = 0u64;
                for (label, url, attr, expected) in [
                    ("JS glue", js, "data-js-bytes", 0),
                    ("wasm", wasm, "data-wasm-bytes", 1),
                ] {
                    let Some(url) = url else {
                        report
                            .errors
                            .push(format!("{rel}: live program has no {label} URL"));
                        continue;
                    };
                    let Some(resolved) = resolve_ref(&base_dir, url) else {
                        report
                            .errors
                            .push(format!("{rel}: bad live program URL {url}"));
                        continue;
                    };
                    let bytes = fs::metadata(stage.join(&resolved))
                        .map(|m| m.len())
                        .unwrap_or(0);
                    let Some(shown) = tag.attr(attr).and_then(|v| v.parse::<u64>().ok()) else {
                        report
                            .errors
                            .push(format!("{rel}: live program has no {attr}"));
                        continue;
                    };
                    if bytes != shown {
                        report.errors.push(format!(
                            "{rel}: live program {label} is {bytes} bytes, page says {shown}"
                        ));
                    }
                    if expected == 0 || expected == 1 {
                        total += bytes;
                    }
                    referenced.insert(resolved);
                }
                if let Some(width) = tag.attr("data-width")
                    && let Some(height) = tag.attr("data-height")
                {
                    let gz = tag
                        .attr("data-wasm-gz")
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(0)
                        + tag
                            .attr("data-js-gz")
                            .and_then(|v| v.parse::<u64>().ok())
                            .unwrap_or(0);
                    let total = if gz > 0 { gz } else { total };
                    let label = format_size(total);
                    if !html.contains(&label) {
                        report.errors.push(format!(
                            "{rel}: live program ({width}x{height}) size `{label}` is not shown on the page"
                        ));
                    }
                } else {
                    report
                        .errors
                        .push(format!("{rel}: live program has no data-width/height"));
                }
            }
        }
    }

    // Every example has its own page, an equal 280x180 index cut-out, and its program is
    // loaded by a page.
    for example in EXAMPLES {
        let page = stage.join("examples").join(example.name).join("index.html");
        if !page.is_file() {
            report
                .errors
                .push(format!("missing example page examples/{}/", example.name));
        }
        let index = stage.join(format!("media/index/{}.png", example.name));
        match png_size(&index) {
            Ok((280, 180)) => {}
            Ok((w, h)) => report.errors.push(format!(
                "{} is {w}x{h}, expected the 280x180 index cut-out",
                index.display()
            )),
            Err(error) => report.errors.push(format!(
                "missing index cut-out {}: {error}",
                index.display()
            )),
        }
        for file in [
            format!("program/{}/{}_bg.wasm", example.name, example.name),
            format!("program/{}/{}.js", example.name, example.name),
        ] {
            if !stage.join(&file).is_file() {
                report.errors.push(format!("missing browser build {file}"));
            }
            if !program_refs.contains(&file) {
                report
                    .errors
                    .push(format!("{file} is not loaded by any page"));
            }
        }
    }
    for file in &files {
        let rel = file
            .strip_prefix(stage)
            .unwrap()
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if rel.starts_with("program/") && !program_refs.contains(&rel) {
            // The wasm and JS glue are referenced; ignore nothing else unless a stale file.
            report.errors.push(format!("unused program file {rel}"));
        }
        if (rel.starts_with("media/") || rel.starts_with("img/")) && !referenced.contains(&rel) {
            report.errors.push(format!("unused file {rel}"));
        }
    }

    // Guide theme and back link on every generated page.
    let guide = stage.join("guide");
    for path in &files {
        let rel = path
            .strip_prefix(stage)
            .unwrap()
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if rel.starts_with("guide/") && rel.ends_with(".html") {
            let html = fs::read_to_string(path)?;
            let sidebar_frame = rel == "guide/toc.html";
            for needle in ["site-guide.css", "site-guide.js"] {
                if !html.contains(needle) {
                    report
                        .errors
                        .push(format!("{rel}: guide page is missing {needle}"));
                }
            }
            if !sidebar_frame {
                for needle in ["site-guide-back", "href=\"../\""] {
                    if !html.contains(needle) {
                        report
                            .errors
                            .push(format!("{rel}: guide page is missing {needle}"));
                    }
                }
            }
        }
    }
    if !guide.join("index.html").is_file() {
        report.errors.push("missing guide/index.html".into());
    }

    Ok(report)
}

fn check_local(
    stage: &Path,
    base_dir: &str,
    raw: &str,
    referenced: &mut BTreeSet<String>,
    report: &mut Report,
) -> bool {
    let reference = raw.split('#').next().unwrap_or("");
    let reference = reference.split('?').next().unwrap_or("");
    if reference.is_empty() {
        return true;
    }
    if reference.starts_with('/') {
        report
            .errors
            .push(format!("root-absolute link `{raw}` breaks under /bevel/"));
        return false;
    }
    let Some(resolved) = resolve_ref(base_dir, reference) else {
        report.errors.push(format!("bad relative path `{raw}`"));
        return false;
    };
    let candidate = stage.join(&resolved);
    let exists = if candidate.is_file() {
        true
    } else if candidate.is_dir() && candidate.join("index.html").is_file() {
        referenced.insert(format!("{}/index.html", resolved.trim_end_matches('/')));
        true
    } else {
        false
    };
    referenced.insert(resolved);
    exists
}

fn inspect_css(
    stage: &Path,
    rel: &str,
    referenced: &mut BTreeSet<String>,
    report: &mut Report,
) -> Result {
    let css = fs::read_to_string(stage.join(rel))?;
    let base_dir = Path::new(rel)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let mut rest = css.as_str();
    while let Some(start) = rest.find("url(") {
        rest = &rest[start + 4..];
        let Some(end) = rest.find(')') else {
            break;
        };
        let inside = rest[..end]
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim();
        rest = &rest[end + 1..];
        if inside.is_empty() || inside.starts_with("data:") {
            continue;
        }
        if is_external(inside) {
            report
                .errors
                .push(format!("{rel}: external resource {inside}"));
            continue;
        }
        if let Some(resolved) = resolve_ref(&base_dir, inside) {
            referenced.insert(resolved.clone());
            if !stage.join(&resolved).is_file() {
                report.errors.push(format!("{rel}: missing url({inside})"));
            }
        } else {
            report.errors.push(format!("{rel}: bad url({inside})"));
        }
    }
    Ok(())
}

fn parse_srcset(srcset: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in srcset.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let mut parts = entry.split_whitespace();
        let Some(src) = parts.next() else {
            continue;
        };
        let scale = parts.next().unwrap_or("1x").to_owned();
        out.push((src.to_owned(), scale));
    }
    out
}

// ---------------------------------------------------------------------------
// Serve and publish
// ---------------------------------------------------------------------------

fn serve(args: &[String], root: &Path) -> Result {
    let mut port: u16 = 8080;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--port" => {
                port = iter
                    .next()
                    .ok_or("--port needs a value")?
                    .parse()
                    .map_err(|_| "--port needs a number")?;
            }
            other => return Err(format!("unknown site serve option `{other}`").into()),
        }
    }
    let stage = stage_dir();
    if !stage.join("index.html").is_file() {
        build(root)?;
    }
    let server = tiny_http::Server::http(("127.0.0.1", port))?;
    println!(
        "serving {} on http://127.0.0.1:{port}/ (Ctrl+C to stop)",
        stage.display()
    );
    for request in server.incoming_requests() {
        let path = request.url().split(['?', '#']).next().unwrap_or("/");
        let relative = path.trim_start_matches('/');
        let relative = if relative.is_empty() {
            "index.html".to_owned()
        } else if relative.ends_with('/') {
            format!("{relative}index.html")
        } else {
            let candidate = stage.join(relative);
            if candidate.is_dir() {
                format!("{relative}/index.html")
            } else {
                relative.to_owned()
            }
        };
        let safe = !relative
            .split('/')
            .any(|part| part == ".." || part.contains('\\'));
        let file = safe
            .then(|| stage.join(&relative))
            .and_then(|path| fs::read(path).ok());
        let response = match file {
            Some(bytes) => {
                let content_type = match Path::new(&relative).extension().and_then(|e| e.to_str()) {
                    Some("html") => "text/html; charset=utf-8",
                    Some("css") => "text/css; charset=utf-8",
                    Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
                    Some("wasm") => "application/wasm",
                    Some("png") => "image/png",
                    Some("svg") => "image/svg+xml",
                    Some("ico") => "image/x-icon",
                    Some("json") => "application/json",
                    Some("txt") => "text/plain; charset=utf-8",
                    Some("woff2") => "font/woff2",
                    Some("ttf") => "font/ttf",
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

fn publish(root: &Path) -> Result {
    build(root)?;
    let stage = stage_dir();
    let git_dir = git_output(root, &["rev-parse", "--absolute-git-dir"])?;
    let index = super::target_dir().join(format!(".site-publish-index-{}", std::process::id()));
    let _ = fs::remove_file(&index);
    let add = git_command(root, &git_dir, &stage, &index)
        .args(["add", "-f", "-A", "."])
        .status()?;
    if !add.success() {
        let _ = fs::remove_file(&index);
        return Err(format!("git add for the website failed with {add}").into());
    }
    let tree =
        git_output_env(root, &git_dir, &stage, &index, &["write-tree"]).inspect_err(|_| {
            let _ = fs::remove_file(&index);
        })?;
    let author_name = git_config(root, "user.name").unwrap_or_else(|| "bevel website".to_owned());
    let author_email =
        git_config(root, "user.email").unwrap_or_else(|| "bevel@localhost".to_owned());
    let output = git_command(root, &git_dir, &stage, &index)
        .args(["commit-tree", &tree, "-m", "Website"])
        .env("GIT_AUTHOR_NAME", &author_name)
        .env("GIT_AUTHOR_EMAIL", &author_email)
        .env("GIT_COMMITTER_NAME", &author_name)
        .env("GIT_COMMITTER_EMAIL", &author_email)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;
    let _ = fs::remove_file(&index);
    if !output.status.success() {
        return Err(format!(
            "git commit-tree failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let commit_id = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if commit_id.is_empty() {
        return Err("git commit-tree returned no commit id".into());
    }
    let update = Command::new("git")
        .current_dir(root)
        .args(["update-ref", "refs/heads/gh-pages", &commit_id])
        .status()?;
    if !update.success() {
        return Err(format!("git update-ref refs/heads/gh-pages failed with {update}").into());
    }
    println!(
        "wrote branch gh-pages at {}",
        &commit_id[..commit_id.len().min(12)]
    );
    println!("push it with: git push origin gh-pages");
    Ok(())
}

fn git_command(root: &Path, git_dir: &str, work_tree: &Path, index: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .arg("--git-dir")
        .arg(git_dir)
        .arg("--work-tree")
        .arg(work_tree)
        .env("GIT_INDEX_FILE", index);
    command
}

fn git_output(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn git_output_env(
    root: &Path,
    git_dir: &str,
    work_tree: &Path,
    index: &Path,
    args: &[&str],
) -> Result<String> {
    let output = git_command(root, git_dir, work_tree, index)
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn git_config(root: &Path, key: &str) -> Option<String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["config", "--get", key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!value.is_empty()).then_some(value)
}

// ---------------------------------------------------------------------------
// Web font: bevel's 1-bit strike as square outlines (after site/tools/webfont)
// ---------------------------------------------------------------------------

struct BvfGlyph {
    code: u32,
    advance: u16,
    left: i16,
    top: i16,
    width: u16,
    height: u16,
    offset: u32,
}

struct BvfStrike {
    height: u16,
    ascent: u16,
    weight: u16,
    scale: u8,
    glyphs: Vec<BvfGlyph>,
    bitmap: Vec<u8>,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.at + n > self.bytes.len() {
            return Err("truncated .bvf font".into());
        }
        let slice = &self.bytes[self.at..self.at + n];
        self.at += n;
        Ok(slice)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

fn parse_bvf(data: &[u8]) -> Result<Vec<BvfStrike>> {
    let mut cursor = Cursor { bytes: data, at: 0 };
    if cursor.take(4)? != b"BVLF" {
        return Err("expected a bevel .bvf font".into());
    }
    let version = cursor.u8()?;
    if version != 2 {
        return Err(format!("expected a version 2 .bvf font, got {version}").into());
    }
    let count = cursor.u8()?;
    let mut strikes = Vec::new();
    for _ in 0..count {
        let name_len = cursor.u16()? as usize;
        cursor.take(name_len)?;
        let _point_size = cursor.u16()?;
        let height = cursor.u16()?;
        let ascent = cursor.u16()?;
        let bits = cursor.u8()?;
        let scale = cursor.u8()?;
        let weight = cursor.u16()?;
        let glyph_count = cursor.u32()?;
        if bits != 1 {
            return Err("the website pixel font needs a 1-bit .bvf strike".into());
        }
        let mut glyphs = Vec::with_capacity(glyph_count as usize);
        for _ in 0..glyph_count {
            glyphs.push(BvfGlyph {
                code: cursor.u32()?,
                advance: cursor.u16()?,
                left: cursor.i16()?,
                top: cursor.i16()?,
                width: cursor.u16()?,
                height: cursor.u16()?,
                offset: cursor.u32()?,
            });
        }
        let data_len = cursor.u32()? as usize;
        let bitmap = cursor.take(data_len)?.to_vec();
        let kern_count = cursor.u32()? as usize;
        cursor.take(kern_count * 10)?;
        strikes.push(BvfStrike {
            height,
            ascent,
            weight,
            scale,
            glyphs,
            bitmap,
        });
    }
    Ok(strikes)
}

const PIXEL_UNIT: i64 = 64;

fn keep_pixel_code(code: u32) -> bool {
    matches!(
        code,
        0x20..=0x7E
            | 0xA0..=0xFF
            | 0x2013
            | 0x2014
            | 0x2018
            | 0x2019
            | 0x201C
            | 0x201D
            | 0x2022
            | 0x2026
    )
}

fn webfont(strike: &BvfStrike, em: u16, bold: bool) -> Vec<u8> {
    let unit = PIXEL_UNIT;
    let up = i64::from(strike.ascent) * unit;
    let down = i64::from(strike.height - strike.ascent) * unit;
    let mut codes: Vec<u32> = strike
        .glyphs
        .iter()
        .filter(|glyph| keep_pixel_code(glyph.code))
        .map(|glyph| glyph.code)
        .collect();
    codes.sort_unstable();
    codes.dedup();
    let mut glyphs: Vec<(u16, Vec<[i64; 4]>)> = Vec::new();
    // .notdef: 0.5 em advance and a box from the baseline to half the ascent.
    glyphs.push((
        em * 32,
        vec![[
            unit,
            0,
            i64::from(em / 2 - 1) * unit,
            i64::from(strike.ascent) * unit / 2,
        ]],
    ));
    for code in &codes {
        let glyph = strike.glyphs.iter().find(|g| g.code == *code).unwrap();
        glyphs.push((
            (i64::from(glyph.advance) * unit) as u16,
            outline(glyph, strike),
        ));
    }
    let mut glyf_data: Vec<u8> = Vec::new();
    let mut loca: Vec<u32> = vec![0];
    let mut hmtx: Vec<u8> = Vec::new();
    let mut all_rects: Vec<[i64; 4]> = Vec::new();
    let mut max_points = 0usize;
    let mut max_contours = 0usize;
    for (advance, rects) in &glyphs {
        let lsb = rects.iter().map(|r| r[0]).min().unwrap_or(0);
        hmtx.extend_from_slice(&advance.to_be_bytes());
        hmtx.extend_from_slice(&(lsb as i16).to_be_bytes());
        glyf_data.extend_from_slice(&glyf(rects));
        loca.push(glyf_data.len() as u32);
        max_points = max_points.max(rects.len() * 4);
        max_contours = max_contours.max(rects.len());
        all_rects.extend_from_slice(rects);
    }
    let count = glyphs.len() as u16;
    let xmin = all_rects.iter().map(|r| r[0]).min().unwrap_or(0);
    let ymin = all_rects.iter().map(|r| r[1]).min().unwrap_or(0);
    let xmax = all_rects.iter().map(|r| r[2]).max().unwrap_or(0);
    let ymax = all_rects.iter().map(|r| r[3]).max().unwrap_or(0);
    let max_advance = glyphs
        .iter()
        .map(|(advance, _)| *advance)
        .max()
        .unwrap_or(0);

    // cmap format 12.
    let mut cmap = Vec::new();
    cmap.extend_from_slice(&0u16.to_be_bytes());
    cmap.extend_from_slice(&1u16.to_be_bytes());
    cmap.extend_from_slice(&3u16.to_be_bytes());
    cmap.extend_from_slice(&10u16.to_be_bytes());
    cmap.extend_from_slice(&12u32.to_be_bytes());
    cmap.extend_from_slice(&12u16.to_be_bytes());
    cmap.extend_from_slice(&0u16.to_be_bytes());
    cmap.extend_from_slice(&((16 + codes.len() * 12) as u32).to_be_bytes());
    cmap.extend_from_slice(&0u32.to_be_bytes());
    cmap.extend_from_slice(&(codes.len() as u32).to_be_bytes());
    for (index, code) in codes.iter().enumerate() {
        cmap.extend_from_slice(&code.to_be_bytes());
        cmap.extend_from_slice(&code.to_be_bytes());
        cmap.extend_from_slice(&((index + 1) as u32).to_be_bytes());
    }

    let mut os2 = Vec::new();
    os2.extend_from_slice(&3u16.to_be_bytes());
    os2.extend_from_slice(&((em * 32) as i16).to_be_bytes());
    os2.extend_from_slice(&strike.weight.to_be_bytes());
    os2.extend_from_slice(&5u16.to_be_bytes());
    os2.extend_from_slice(&0u16.to_be_bytes());
    for _ in 0..11 {
        os2.extend_from_slice(&0i16.to_be_bytes());
    }
    os2.extend_from_slice(&[0u8; 10]);
    for value in [1u32, 0, 0, 0] {
        os2.extend_from_slice(&value.to_be_bytes());
    }
    os2.extend_from_slice(b"NONE");
    os2.extend_from_slice(&(if bold { 0x20u16 } else { 0x40u16 }).to_be_bytes());
    os2.extend_from_slice(&(codes[0] as u16).to_be_bytes());
    os2.extend_from_slice(&(codes[codes.len() - 1] as u16).to_be_bytes());
    os2.extend_from_slice(&(up as i16).to_be_bytes());
    os2.extend_from_slice(&(-down as i16).to_be_bytes());
    os2.extend_from_slice(&0i16.to_be_bytes());
    os2.extend_from_slice(&(up as u16).to_be_bytes());
    os2.extend_from_slice(&(down as u16).to_be_bytes());
    os2.extend_from_slice(&1u32.to_be_bytes());
    os2.extend_from_slice(&0u32.to_be_bytes());
    os2.extend_from_slice(&((6 * unit) as i16).to_be_bytes());
    os2.extend_from_slice(&((8 * unit) as i16).to_be_bytes());
    os2.extend_from_slice(&0u16.to_be_bytes());
    os2.extend_from_slice(&32u16.to_be_bytes());
    os2.extend_from_slice(&0u16.to_be_bytes());

    let mut head = Vec::new();
    head.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    head.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    head.extend_from_slice(&0u32.to_be_bytes());
    head.extend_from_slice(&0x5F0F3CF5u32.to_be_bytes());
    head.extend_from_slice(&3u16.to_be_bytes());
    head.extend_from_slice(&(em * PIXEL_UNIT as u16).to_be_bytes());
    head.extend_from_slice(&0i64.to_be_bytes());
    head.extend_from_slice(&0i64.to_be_bytes());
    for value in [xmin, ymin, xmax, ymax] {
        head.extend_from_slice(&(value as i16).to_be_bytes());
    }
    head.extend_from_slice(&(if bold { 1u16 } else { 0u16 }).to_be_bytes());
    head.extend_from_slice(&em.to_be_bytes());
    head.extend_from_slice(&2i16.to_be_bytes());
    head.extend_from_slice(&1i16.to_be_bytes());
    head.extend_from_slice(&0i16.to_be_bytes());

    let mut hhea = Vec::new();
    hhea.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    hhea.extend_from_slice(&(up as i16).to_be_bytes());
    hhea.extend_from_slice(&(-down as i16).to_be_bytes());
    hhea.extend_from_slice(&0i16.to_be_bytes());
    hhea.extend_from_slice(&max_advance.to_be_bytes());
    for value in [0i16, 0, xmax as i16, 1, 0, 0, 0, 0, 0, 0, 0] {
        hhea.extend_from_slice(&value.to_be_bytes());
    }
    hhea.extend_from_slice(&count.to_be_bytes());

    let mut maxp = Vec::new();
    maxp.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    maxp.extend_from_slice(&count.to_be_bytes());
    maxp.extend_from_slice(&(max_points as u16).to_be_bytes());
    maxp.extend_from_slice(&(max_contours as u16).to_be_bytes());
    for value in [0u16, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0] {
        maxp.extend_from_slice(&value.to_be_bytes());
    }

    let style = if bold { "Bold" } else { "Regular" };
    let family = "Bevel Site Sans";
    let names: Vec<(u16, String)> = vec![
        (
            0,
            "Copyright (c) 2026 the bevel authors. Derived from Liberation Sans 2.1.5 under the SIL Open Font License 1.1.".into(),
        ),
        (1, family.into()),
        (2, style.into()),
        (3, format!("{family} {style}")),
        (4, format!("{family} {style}")),
        (5, "Version 1.0".into()),
        (6, format!("{}-{style}", family.replace(' ', ""))),
        (13, "SIL Open Font License 1.1".into()),
        (14, "https://openfontlicense.org".into()),
    ];
    let mut name_records = Vec::new();
    let mut name_text = Vec::new();
    for (id, value) in &names {
        let utf16: Vec<u16> = value.encode_utf16().collect();
        let raw: Vec<u8> = utf16.iter().flat_map(|code| code.to_be_bytes()).collect();
        name_records.extend_from_slice(&3u16.to_be_bytes());
        name_records.extend_from_slice(&1u16.to_be_bytes());
        name_records.extend_from_slice(&0x0409u16.to_be_bytes());
        name_records.extend_from_slice(&id.to_be_bytes());
        name_records.extend_from_slice(&(raw.len() as u16).to_be_bytes());
        name_records.extend_from_slice(&(name_text.len() as u16).to_be_bytes());
        name_text.extend_from_slice(&raw);
    }
    let mut name = Vec::new();
    name.extend_from_slice(&0u16.to_be_bytes());
    name.extend_from_slice(&(names.len() as u16).to_be_bytes());
    name.extend_from_slice(&((6 + name_records.len()) as u16).to_be_bytes());
    name.extend_from_slice(&name_records);
    name.extend_from_slice(&name_text);

    let mut post = Vec::new();
    for value in [0x0003_0000u32, 0] {
        post.extend_from_slice(&value.to_be_bytes());
    }
    post.extend_from_slice(&(-PIXEL_UNIT as i16).to_be_bytes());
    post.extend_from_slice(&(PIXEL_UNIT as i16).to_be_bytes());
    for _ in 0..5 {
        post.extend_from_slice(&0u32.to_be_bytes());
    }

    let mut loca_table = Vec::new();
    for offset in &loca {
        loca_table.extend_from_slice(&offset.to_be_bytes());
    }
    let mut tables: BTreeMap<&[u8], Vec<u8>> = BTreeMap::new();
    tables.insert(b"OS/2", os2);
    tables.insert(b"cmap", cmap);
    tables.insert(b"glyf", glyf_data);
    tables.insert(b"head", head);
    tables.insert(b"hhea", hhea);
    tables.insert(b"hmtx", hmtx);
    tables.insert(b"loca", loca_table);
    tables.insert(b"maxp", maxp);
    tables.insert(b"name", name);
    tables.insert(b"post", post);

    let log = (tables.len() as u32).ilog2();
    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&(tables.len() as u16).to_be_bytes());
    out.extend_from_slice(&(16u16 << log).to_be_bytes());
    out.extend_from_slice(&(log as u16).to_be_bytes());
    out.extend_from_slice(&((16 * tables.len() as u16) - (16u16 << log)).to_be_bytes());
    let mut offset = 12 + 16 * tables.len() as u32;
    let mut body = Vec::new();
    for (tag, table) in &tables {
        let mut padded = table.clone();
        while padded.len() % 4 != 0 {
            padded.push(0);
        }
        let checksum = padded
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| u32::from_be_bytes(*chunk))
            .fold(0u32, u32::wrapping_add);
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum.to_be_bytes());
        out.extend_from_slice(&offset.to_be_bytes());
        out.extend_from_slice(&(table.len() as u32).to_be_bytes());
        body.extend_from_slice(&padded);
        offset += padded.len() as u32;
    }
    out.extend_from_slice(&body);
    out
}

fn outline(glyph: &BvfGlyph, strike: &BvfStrike) -> Vec<[i64; 4]> {
    let width = i32::from(glyph.width);
    let height = i32::from(glyph.height);
    let stride = (width + 7) / 8;
    let ink = |x: i32, y: i32| -> bool {
        if x >= width || y >= height || x < 0 || y < 0 {
            return false;
        }
        let at = glyph.offset as usize + (y * stride + x / 8) as usize;
        at < strike.bitmap.len() && strike.bitmap[at] & (0x80u8 >> (x % 8)) != 0
    };
    let mut open: BTreeMap<(i32, i32), i32> = BTreeMap::new();
    let mut done: Vec<(i32, i32, i32, i32)> = Vec::new();
    for y in 0..=height {
        let mut runs: BTreeSet<(i32, i32)> = BTreeSet::new();
        let mut x = 0;
        while y < height && x < width {
            if ink(x, y) {
                let start = x;
                while x < width && ink(x, y) {
                    x += 1;
                }
                runs.insert((start, x));
            } else {
                x += 1;
            }
        }
        let closing: Vec<(i32, i32)> = open
            .keys()
            .copied()
            .filter(|run| !runs.contains(run))
            .collect();
        for run in closing {
            let y0 = open.remove(&run).unwrap();
            done.push((run.0, y0, run.1, y));
        }
        for run in runs {
            open.entry(run).or_insert(y);
        }
    }
    done.sort();
    let ascent = i64::from(strike.ascent);
    let left = i64::from(glyph.left);
    let top = i64::from(glyph.top);
    done.into_iter()
        .map(|(x0, y0, x1, y1)| {
            [
                (left + i64::from(x0)) * PIXEL_UNIT,
                (ascent - top - i64::from(y1)) * PIXEL_UNIT,
                (left + i64::from(x1)) * PIXEL_UNIT,
                (ascent - top - i64::from(y0)) * PIXEL_UNIT,
            ]
        })
        .collect()
}

fn glyf(rects: &[[i64; 4]]) -> Vec<u8> {
    if rects.is_empty() {
        return Vec::new();
    }
    let xmin = rects.iter().map(|r| r[0]).min().unwrap();
    let ymin = rects.iter().map(|r| r[1]).min().unwrap();
    let xmax = rects.iter().map(|r| r[2]).max().unwrap();
    let ymax = rects.iter().map(|r| r[3]).max().unwrap();
    let mut out = Vec::new();
    out.extend_from_slice(&(rects.len() as i16).to_be_bytes());
    for value in [xmin, ymin, xmax, ymax] {
        out.extend_from_slice(&(value as i16).to_be_bytes());
    }
    for i in 0..rects.len() {
        out.extend_from_slice(&((4 * i + 3) as u16).to_be_bytes());
    }
    out.extend_from_slice(&0u16.to_be_bytes());
    let points: Vec<(i64, i64)> = rects
        .iter()
        .flat_map(|[x0, y0, x1, y1]| [(*x0, *y0), (*x0, *y1), (*x1, *y1), (*x1, *y0)])
        .collect();
    out.resize(out.len() + points.len(), 0x01);
    for axis in 0..2 {
        let mut last = 0i64;
        for point in &points {
            let value = if axis == 0 { point.0 } else { point.1 };
            out.extend_from_slice(&((value - last) as i16).to_be_bytes());
            last = value;
        }
    }
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}
