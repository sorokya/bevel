//! Enables unit tests that need the repository's test fixtures, fonts and schemes.
//!
//! Those files are deliberately not part of the published package (they include the Wine
//! test face and snapshot images). When the crate is unpacked from crates.io the fixtures
//! are absent, so the tests that embed them are not compiled instead of failing to build.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(bevel_repo_tests)");
    println!("cargo::rerun-if-changed=build.rs");
    let manifest = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by Cargo"),
    );
    let fixtures = manifest.join("tests/fixtures/tiny/atlas.png").is_file();
    let fonts = manifest
        .join("../bevel-fonts/fonts/bevel-xp-sans.bvf")
        .is_file();
    let schemes = manifest
        .join("../../assets/schemes/windows-standard.ron")
        .is_file();
    let font_assets = manifest
        .join("../../assets/fonts/wine-ms-sans-serif.bvf")
        .is_file();
    if fixtures && fonts && schemes && font_assets {
        println!("cargo::rustc-cfg=bevel_repo_tests");
    }
}
