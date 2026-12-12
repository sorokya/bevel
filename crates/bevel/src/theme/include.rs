//! The [`include_theme!`](crate::include_theme) embedding macro.

/// Embeds a theme directory in the binary.
///
/// The path is relative to the file the macro is written in, exactly like
/// [`include_bytes!`]. The macro reads `theme.ron`, `atlas.png` and `atlas.roles.png` from
/// that directory. Pass each scheme file the manifest lists as a further argument, in the
/// same order as the manifest's `schemes` list:
///
/// ```ignore
/// let theme = bevel::include_theme!(
///     "themes/xp",
///     "schemes/blue.ron",
///     "schemes/olive.ron",
///     "schemes/silver.ron",
/// )?;
/// ```
///
/// It expands to a [`Theme::from_static`](crate::Theme::from_static) call, so it is usable in
/// a function returning `Result<_, bevel::Error>`. A declarative macro cannot list a
/// directory at compile time, hence the explicit scheme arguments; a theme with no scheme
/// files takes only the directory.
#[macro_export]
macro_rules! include_theme {
    ($path:literal $(, $scheme:literal)* $(,)?) => {
        $crate::Theme::from_static(
            include_str!(concat!($path, "/theme.ron")),
            include_bytes!(concat!($path, "/atlas.png")),
            include_bytes!(concat!($path, "/atlas.roles.png")),
            &[
                $(
                    (
                        concat!($path, "/", $scheme),
                        include_str!(concat!($path, "/", $scheme)),
                    ),
                )*
            ],
        )
    };
}
