//! Saved files from earlier versions must keep loading unchanged.
//!
//! Each literal is a file written by the old public API; the Rust fields may be renamed,
//! but the written names and shape stay the same (for example `ToolBandEntry`'s written key
//! is still `title`).

use bevel::{DockLayout, PaletteLayout, Scheme, Theme, ToolBandLayout};

#[test]
fn old_dock_layout_loads() {
    let old = r#"(
        panels: [
            (id: "inspector", side: Left, document: false, closed: false, active: true, order: 0),
            (id: "cpp", side: Centre, document: true, closed: false, active: true, order: 0),
        ],
        sizes: (left: 210, right: 220, top: 160, bottom: 150),
    )"#;
    let layout = DockLayout::load(old).expect("an old dock layout loads");
    assert_eq!(layout.panels.len(), 2);
    assert_eq!(layout.panels[0].id, "inspector");
    assert_eq!(layout.panels[1].side, bevel::DockSide::Center);
    let saved = layout.save();
    assert!(
        saved.contains("side: Centre"),
        "the saved name stays Centre"
    );
    assert!(DockLayout::load(&saved).is_ok());
}

#[test]
fn old_dock_side_centre_name_round_trips() {
    let old = r#"(
        panels: [
            (id: "cpp", side: Centre, document: true, closed: false, active: true, order: 0),
        ],
        sizes: (left: 210, right: 220, top: 160, bottom: 150),
    )"#;
    let layout = DockLayout::load(old).expect("an old Centre side loads");
    assert_eq!(layout.panels[0].side, bevel::DockSide::Center);
    let saved = layout.save();
    assert!(saved.contains("side: Centre"));
    assert_eq!(
        DockLayout::load(&saved).expect("saved Centre loads").panels[0].side,
        bevel::DockSide::Center
    );
}

#[test]
fn old_tool_band_layout_loads() {
    let old = r#"(
        bands: [
            (id: "standard", title: "Standard", row: 0, offset: 0, visible: true),
        ],
    )"#;
    let layout = ToolBandLayout::load(old).expect("an old band layout loads");
    assert_eq!(layout.bands[0].caption, "Standard");
    assert!(layout.save().contains("title: \"Standard\""));
    assert!(ToolBandLayout::load(&layout.save()).is_ok());
}

#[test]
fn old_palette_layout_loads() {
    let old = r#"(
        pages: [
            (
                caption: "Standard",
                components: [
                    (name: "Button", image: Some(0), hint: "Button", visible: true),
                    (name: "Edit", image: None, hint: "Edit", visible: false),
                ],
                visible: true,
            ),
        ],
        rows: 2,
        visible: true,
        show_hints: false,
    )"#;
    let layout = PaletteLayout::load(old).expect("an old palette layout loads");
    assert_eq!(layout.pages[0].caption, "Standard");
    assert_eq!(layout.pages[0].components.len(), 2);
    assert_eq!(layout.rows, 2);
    assert!(!layout.show_hints);
    assert!(PaletteLayout::load(&layout.save()).is_ok());
}

#[test]
fn old_scheme_file_loads() {
    // The shipped Classic scheme files are the old on-disk RON format.
    let old = include_str!("../../../assets/schemes/windows-standard.ron");
    let scheme = Scheme::from_ron(old).expect("an old scheme file loads");
    assert_eq!(scheme.name, "Windows Standard");
    assert_eq!(scheme.button_face, bevel::Color::rgb(0xd4d0c8));
    assert!(Scheme::from_ron(&scheme.to_ron()).is_ok());
}

#[test]
fn old_theme_files_load() {
    let xp_schemes = [
        (
            "schemes/blue.ron",
            include_str!("../themes/xp/schemes/blue.ron"),
        ),
        (
            "schemes/olive.ron",
            include_str!("../themes/xp/schemes/olive.ron"),
        ),
        (
            "schemes/silver.ron",
            include_str!("../themes/xp/schemes/silver.ron"),
        ),
        (
            "schemes/luna-dark.ron",
            include_str!("../themes/xp/schemes/luna-dark.ron"),
        ),
    ];
    let xp = Theme::from_bytes(
        include_str!("../themes/xp/theme.ron"),
        include_bytes!("../themes/xp/atlas.png"),
        include_bytes!("../themes/xp/atlas.roles.png"),
        &xp_schemes,
    )
    .expect("the shipped XP theme loads");
    assert_eq!(xp.name(), "XP Luna");

    let vista_schemes = [
        (
            "schemes/aero-basic.ron",
            include_str!("../themes/vista/schemes/aero-basic.ron"),
        ),
        (
            "schemes/aero-dark.ron",
            include_str!("../themes/vista/schemes/aero-dark.ron"),
        ),
    ];
    let vista = Theme::from_bytes(
        include_str!("../themes/vista/theme.ron"),
        include_bytes!("../themes/vista/atlas.png"),
        include_bytes!("../themes/vista/atlas.roles.png"),
        &vista_schemes,
    )
    .expect("the shipped Vista theme loads");
    assert_eq!(vista.name(), "Vista Aero Basic");
}
