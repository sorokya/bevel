//! The README's hello program is the example itself, and the crates.io copy links absolutely.

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Reads a file with `\n` line ends: Git on Windows may check text files out with `\r\n`.
fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .replace("\r\n", "\n")
}

fn first_rust_block(markdown: &str) -> &str {
    let start = markdown.find("```rust\n").expect("a rust code block") + "```rust\n".len();
    let rest = &markdown[start..];
    let end = rest.find("```").expect("the closing fence");
    &rest[..end]
}

#[test]
fn readme_hello_is_the_hello_example() {
    let expected = read("examples/hello/src/main.rs");
    assert_eq!(first_rust_block(&read("README.md")), expected);
    assert_eq!(first_rust_block(&read("crates/bevel/README.md")), expected);
}

#[test]
fn crate_readme_uses_absolute_links_and_pictures() {
    let readme = read("crates/bevel/README.md");
    let mut targets = Vec::new();
    let mut rest = readme.as_str();
    while let Some(start) = rest.find("](") {
        rest = &rest[start + 2..];
        let end = rest.find(')').expect("a closed link");
        targets.push(&rest[..end]);
        rest = &rest[end + 1..];
    }
    assert!(!targets.is_empty());
    for target in targets {
        assert!(
            target.starts_with("https://"),
            "relative link in crates/bevel/README.md: {target}"
        );
    }
    let mut pictures = Vec::new();
    let mut rest = readme.as_str();
    while let Some(start) = rest.find("<img src=\"") {
        rest = &rest[start + "<img src=\"".len()..];
        let end = rest.find('"').expect("a closed image source");
        pictures.push(&rest[..end]);
        rest = &rest[end + 1..];
    }
    assert!(!pictures.is_empty());
    for picture in pictures {
        assert!(
            picture.starts_with("https://"),
            "relative picture in crates/bevel/README.md: {picture}"
        );
    }
    assert!(readme.contains(
        "<img src=\"https://raw.githubusercontent.com/sorokya/bevel/master/docs/book/src/images/hello.png\""
    ));
    assert!(readme.contains(
        "<img src=\"https://raw.githubusercontent.com/sorokya/bevel/master/site/media/examples/ide.png\""
    ));
}
