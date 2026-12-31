//! The free faces embedded when the `bundled-fonts` feature is on (the default).
//!
//! Only the faces of compiled-in themes are linked: Classic (and XP's MS Sans Serif dialogs)
//! gets the Classic face, XP adds its menu and caption faces, and Vista adds its UI and menu
//! faces plus the smooth mono face. With `default-features = false` this module does not
//! exist and no font data is embedded.

use std::sync::OnceLock;

use crate::{Font, TextRole, Theme};

fn load(lock: &'static OnceLock<Font>, bytes: &'static [u8]) -> &'static Font {
    lock.get_or_init(|| Font::from_bytes(bytes).expect("the embedded .bvf face is valid"))
}

pub(crate) fn classic_sans() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    load(&FONT, bevel_fonts::CLASSIC_SANS)
}

fn mono_1bit() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    load(&FONT, bevel_fonts::MONO)
}

#[cfg(feature = "theme-xp")]
fn xp_sans() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    load(&FONT, bevel_fonts::XP_SANS)
}

#[cfg(feature = "theme-xp")]
fn caption_sans() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    load(&FONT, bevel_fonts::CAPTION_SANS)
}

#[cfg(feature = "theme-vista")]
fn vista_sans() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    load(&FONT, bevel_fonts::VISTA_SANS)
}

#[cfg(feature = "theme-vista")]
fn ui_sans() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    load(&FONT, bevel_fonts::UI_SANS)
}

#[cfg(feature = "theme-vista")]
fn mono_smooth() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    load(&FONT, bevel_fonts::MONO_SMOOTH)
}

/// Whether `theme` is Classic (or absent, which means Classic drawing).
pub(crate) fn is_classic(theme: Option<&Theme>) -> bool {
    theme.is_none_or(|theme| theme.atlas().is_none())
}

/// The bundled face for `role` under the active theme. Unknown families fall back to the
/// Classic face, the free stand-in for the app's default face.
pub(crate) fn font_for(theme: Option<&Theme>, role: TextRole) -> &'static Font {
    if is_classic(theme) {
        return classic_sans();
    }
    let Some(theme) = theme else {
        return classic_sans();
    };
    match theme.fonts().get(role).family.as_str() {
        "MS Sans Serif" => classic_sans(),
        #[cfg(feature = "theme-xp")]
        "bevel XP Sans" => xp_sans(),
        #[cfg(feature = "theme-xp")]
        "bevel Caption Sans" => caption_sans(),
        #[cfg(feature = "theme-vista")]
        "bevel Vista UI Sans" => vista_sans(),
        #[cfg(feature = "theme-vista")]
        "bevel UI Sans" => ui_sans(),
        _ => classic_sans(),
    }
}

/// Whether the bundled faces supply `family` for `theme` without falling back to Classic.
pub(crate) fn provides(theme: Option<&Theme>, family: &str) -> bool {
    if is_classic(theme) {
        return matches!(family, "MS Sans Serif" | "bevel Classic Sans");
    }
    match family {
        "MS Sans Serif" | "bevel Classic Sans" => true,
        #[cfg(feature = "theme-xp")]
        "bevel XP Sans" | "bevel Caption Sans" => true,
        #[cfg(feature = "theme-vista")]
        "bevel Vista UI Sans" | "bevel UI Sans" => true,
        _ => false,
    }
}

/// Every bundled face linked into this build, for the font chooser. The order puts the
/// Classic UI face first so a dialog whose initial family is not listed selects it.
pub(crate) fn families() -> Vec<(&'static str, &'static Font)> {
    let faces = vec![
        ("bevel Classic Sans", classic_sans()),
        ("bevel Mono", mono_1bit()),
    ];
    #[cfg(feature = "theme-xp")]
    let faces = {
        let mut faces = faces;
        faces.push(("bevel XP Sans", xp_sans()));
        faces.push(("bevel Caption Sans", caption_sans()));
        faces
    };
    #[cfg(feature = "theme-vista")]
    let faces = {
        let mut faces = faces;
        faces.push(("bevel Vista UI Sans", vista_sans()));
        faces.push(("bevel UI Sans", ui_sans()));
        faces.push(("bevel Mono Smooth", mono_smooth()));
        faces
    };
    faces
}

/// The bundled fixed-width face for the active theme: the smooth Vista strike for Vista,
/// the 1-bit strike for Classic and XP.
pub(crate) fn mono(theme: Option<&Theme>) -> &'static Font {
    if theme.is_some_and(|theme| theme.name().contains("Vista")) {
        #[cfg(feature = "theme-vista")]
        {
            return mono_smooth();
        }
        #[cfg(not(feature = "theme-vista"))]
        {
            return mono_1bit();
        }
    }
    mono_1bit()
}
