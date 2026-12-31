//! Checks relative links between the repository's Markdown files.

use std::{
    fs,
    path::{Path, PathBuf},
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Walks every Markdown file under `root` and reports relative links whose target does not
/// exist. External URLs, anchors and targets in code blocks or inline code are ignored.
pub fn check(root: &Path) -> Result {
    let mut files = Vec::new();
    collect_markdown(root, &mut files)?;
    files.sort();

    let mut links = 0usize;
    let mut broken = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file)?;
        let relative = file.strip_prefix(root).unwrap_or(file);
        let base = file.parent().unwrap_or(root);
        let mut fenced = false;
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
                continue;
            }
            if fenced {
                continue;
            }
            let line = strip_inline_code(line);
            for target in link_targets(&line) {
                if target.is_empty() || is_external(&target) {
                    continue;
                }
                let Some(path) = target.split('#').next() else {
                    continue;
                };
                let path = path.split('?').next().unwrap_or(path);
                if path.is_empty() {
                    continue;
                }
                links += 1;
                let decoded = percent_decode(path);
                let resolved = if decoded.starts_with('/') {
                    root.join(decoded.trim_start_matches('/'))
                } else {
                    base.join(&decoded)
                };
                if !resolved.exists() {
                    broken.push(format!(
                        "{}:{}: `{}` does not exist",
                        relative.display(),
                        index + 1,
                        target
                    ));
                }
            }
        }
    }

    if broken.is_empty() {
        println!(
            "checked {links} relative links in {} Markdown files",
            files.len()
        );
        Ok(())
    } else {
        for line in &broken {
            eprintln!("error: {line}");
        }
        Err(format!("{} broken relative link(s)", broken.len()).into())
    }
}

fn collect_markdown(dir: &Path, out: &mut Vec<PathBuf>) -> Result {
    let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if matches!(
                name.as_ref(),
                ".git" | "target" | "node_modules" | ".venv" | ".claude"
            ) {
                continue;
            }
            collect_markdown(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
    Ok(())
}

/// Removes inline code spans (between matching single backticks) so link-like text inside code
/// is not treated as a link.
fn strip_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for ch in line.chars() {
        if ch == '`' {
            in_code = !in_code;
        } else if !in_code {
            out.push(ch);
        }
    }
    out
}

fn is_external(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with("tel:")
        || lower.starts_with('#')
        || lower.starts_with("//")
}

/// Collects relative link targets from `[text](target)` links and `[id]: target` definitions.
fn link_targets(line: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b']' && bytes[i + 1] == b'(' {
            let start = i + 2;
            let mut depth = 1usize;
            let mut end = start;
            while end < bytes.len() {
                match bytes[end] {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                end += 1;
            }
            if depth == 0 {
                let inner = line[start..end].trim();
                let target = inner
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches(|c| c == '<' || c == '>');
                targets.push(target.to_owned());
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix('[')
        && let Some((_, target)) = rest.split_once("]:")
    {
        let target = target.split_whitespace().next().unwrap_or("");
        let target = target.trim_matches(|c| c == '<' || c == '>');
        if !target.is_empty() {
            targets.push(target.to_owned());
        }
    }
    targets
}

fn percent_decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
