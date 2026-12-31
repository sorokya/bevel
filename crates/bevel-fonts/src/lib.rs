//! Freely licensed pre-drawn `.bvf` font strikes for bevel apps.
//!
//! Each face is a separate Cargo feature so an app embeds only the bytes it draws with.
//! No face here is the LGPL Wine bitmap face: Classic and XP's "MS Sans Serif" dialogs use
//! the free `CLASSIC_SANS` replacement derived from Liberation Sans. The provenance,
//! source hashes and rebuild commands are in the repository's
//! [font documentation](https://github.com/sorokya/bevel/blob/master/assets/fonts/README.md).
//!
//! This crate has no dependency on `bevel`; the constants are plain `&'static [u8]` ready
//! for `bevel::Font::from_bytes` or any other `.bvf` reader.
//!
//! ```no_run
//! for face in bevel_fonts::compiled_faces() {
//!     if let Some(bytes) = face.bytes() {
//!         println!("{}: {} bytes", face.family(), bytes.len());
//!     }
//! }
//! ```
//!
//! # Licenses
//!
//! The faces are Apache-2.0 (Droid Sans) and SIL OFL-1.1 (Liberation Sans, Selawik,
//! Fira Sans, Cousine). An app that embeds a face must ship its license text and keep its
//! copyright notice. The texts are available as the `LICENSE_*` constants and through
//! [`license_texts`] (for a chosen list of faces) or [`embedded_license_texts`] (for every
//! face this crate was compiled with), so an About box or a license file can show them:
//!
//! ```no_run
//! for (name, text) in bevel_fonts::embedded_license_notices() {
//!     println!("{name}\n{text}");
//! }
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]

#[cfg(feature = "classic-sans")]
#[cfg_attr(docsrs, doc(cfg(feature = "classic-sans")))]
/// The Classic UI face: "bevel Classic Sans", 8 pt at 96 DPI, regular and bold, 1×/2×,
/// 1-bit. A free stand-in for MS Sans Serif in Classic dialogs and XP's `MS Shell Dlg`
/// controls (97,262 bytes, 4 strikes, all 650 WGL4 glyphs). The 1× regular strike is
/// hand-tuned through `fonts/bevel-classic-sans.patch` to the Wine MS Sans Serif advances,
/// and the 1× bold strike is derived from it. Derived from Liberation Sans 2.1.5 under
/// OFL-1.1; the family was renamed from the Reserved Font Name "Liberation".
/// License: [`LICENSE_OFL_1_1_LIBERATION`].
pub const CLASSIC_SANS: &[u8] = include_bytes!("../fonts/bevel-classic-sans.bvf");

#[cfg(feature = "xp-sans")]
#[cfg_attr(docsrs, doc(cfg(feature = "xp-sans")))]
/// The XP UI face: "bevel XP Sans", 8 pt at 96 DPI, regular and bold, 1×/2×, 1-bit
/// (84,441 bytes, 4 strikes, 560 WGL4 glyphs). Used for XP menus and inherited UI text.
/// Derived from Droid Sans (`android-4.4_r1`) under Apache-2.0.
/// License: [`LICENSE_APACHE_2_0_DROID_SANS`].
pub const XP_SANS: &[u8] = include_bytes!("../fonts/bevel-xp-sans.bvf");

#[cfg(feature = "caption-sans")]
#[cfg_attr(docsrs, doc(cfg(feature = "caption-sans")))]
/// The XP caption face: "bevel Caption Sans", 10 pt at 96 DPI, bold only, 1×/2×, 8-bit
/// coverage (217,574 bytes, 2 strikes, 556 WGL4 glyphs). XP window captions, a stand-in for
/// Trebuchet MS Bold. Derived from Fira Sans Bold v4.203 under OFL-1.1.
/// License: [`LICENSE_OFL_1_1_FIRA_SANS`].
pub const CAPTION_SANS: &[u8] = include_bytes!("../fonts/bevel-caption-sans.bvf");

#[cfg(feature = "vista-sans")]
#[cfg_attr(docsrs, doc(cfg(feature = "vista-sans")))]
/// The Vista dialog and control face: "bevel Vista UI Sans", 8 pt at 96 DPI, regular and
/// bold, 1×/2×, 8-bit grayscale coverage (319,022 bytes, 4 strikes, 560 WGL4 glyphs).
/// Derived from Droid Sans (`android-4.4_r1`) under Apache-2.0.
/// License: [`LICENSE_APACHE_2_0_DROID_SANS`].
pub const VISTA_SANS: &[u8] = include_bytes!("../fonts/bevel-vista-sans.bvf");

#[cfg(feature = "ui-sans")]
#[cfg_attr(docsrs, doc(cfg(feature = "ui-sans")))]
/// The Vista UI, caption and menu face: "bevel UI Sans", 9 pt at 96 DPI, regular and bold,
/// 1×/2×, 8-bit grayscale coverage (207,450 bytes, 4 strikes, 324 WGL4 glyphs). Derived
/// from Selawik 1.01 under OFL-1.1; renamed from the Reserved Font Name "Selawik".
/// License: [`LICENSE_OFL_1_1_SELAWIK`].
pub const UI_SANS: &[u8] = include_bytes!("../fonts/bevel-ui-sans.bvf");

#[cfg(feature = "arial-metric")]
#[cfg_attr(docsrs, doc(cfg(feature = "arial-metric")))]
/// The Arial-metric client face: "bevel Metric Sans", 6, 7, 8, 9, 10, 16 and 20 pt at
/// 96 DPI, regular and bold, 1×, 1-bit (316,507 bytes, 14 strikes, all 650 WGL4 glyphs).
/// Derived from Liberation Sans 2.1.5 under OFL-1.1; renamed from the Reserved Font Name
/// "Liberation". License: [`LICENSE_OFL_1_1_LIBERATION`].
pub const ARIAL_METRIC: &[u8] = include_bytes!("../fonts/bevel-arial-metric.bvf");

#[cfg(feature = "mono")]
#[cfg_attr(docsrs, doc(cfg(feature = "mono")))]
/// The fixed-width document and editor face: "bevel Mono", 8 and 10 pt at 96 DPI, regular
/// and bold, 1×/2×, 1-bit (199,359 bytes, 8 strikes, all 650 WGL4 glyphs). Courier New
/// metrics from Cousine under OFL-1.1; renamed from the trademark "Cousine".
/// License: [`LICENSE_OFL_1_1_COUSINE`].
pub const MONO: &[u8] = include_bytes!("../fonts/bevel-mono.bvf");

#[cfg(feature = "mono-smooth")]
#[cfg_attr(docsrs, doc(cfg(feature = "mono-smooth")))]
/// The Vista fixed-width face: "bevel Mono Smooth", the same Cousine strikes with unhinted
/// 8-bit grayscale coverage and the Vista curve (804,140 bytes, 8 strikes, all 650 WGL4
/// glyphs). License: [`LICENSE_OFL_1_1_COUSINE`].
pub const MONO_SMOOTH: &[u8] = include_bytes!("../fonts/bevel-mono-smooth.bvf");

/// The Apache License 2.0 text and copyright notice for Droid Sans, covering
/// `XP_SANS` and `VISTA_SANS`.
pub const LICENSE_APACHE_2_0_DROID_SANS: &str =
    include_str!("../licenses/LICENSE-Apache-2.0-DroidSans.txt");

/// The SIL Open Font License 1.1 text and copyright notice for Selawik, covering
/// `UI_SANS`.
pub const LICENSE_OFL_1_1_SELAWIK: &str = include_str!("../licenses/LICENSE-OFL-1.1-Selawik.txt");

/// The SIL Open Font License 1.1 text and copyright notice for Fira Sans, covering
/// `CAPTION_SANS`.
pub const LICENSE_OFL_1_1_FIRA_SANS: &str =
    include_str!("../licenses/LICENSE-OFL-1.1-FiraSans.txt");

/// The SIL Open Font License 1.1 text and copyright notice for Liberation Sans, covering
/// `CLASSIC_SANS` and `ARIAL_METRIC`.
pub const LICENSE_OFL_1_1_LIBERATION: &str =
    include_str!("../licenses/LICENSE-OFL-1.1-Liberation.txt");

/// The SIL Open Font License 1.1 text and copyright notice for Cousine, covering `MONO`
/// and `MONO_SMOOTH`.
pub const LICENSE_OFL_1_1_COUSINE: &str = include_str!("../licenses/LICENSE-OFL-1.1-Cousine.txt");

/// One of the faces in this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// "bevel Classic Sans" (feature `classic-sans`).
    ClassicSans,
    /// "bevel XP Sans" (feature `xp-sans`).
    XpSans,
    /// "bevel Vista UI Sans" (feature `vista-sans`).
    VistaSans,
    /// "bevel UI Sans" (feature `ui-sans`).
    UiSans,
    /// "bevel Caption Sans" (feature `caption-sans`).
    CaptionSans,
    /// "bevel Metric Sans" (feature `arial-metric`).
    ArialMetric,
    /// "bevel Mono" (feature `mono`).
    Mono,
    /// "bevel Mono Smooth" (feature `mono-smooth`).
    MonoSmooth,
}

impl Face {
    /// Every face, in catalog order.
    pub const ALL: [Face; 8] = [
        Face::ClassicSans,
        Face::XpSans,
        Face::VistaSans,
        Face::UiSans,
        Face::CaptionSans,
        Face::ArialMetric,
        Face::Mono,
        Face::MonoSmooth,
    ];

    /// The family name stored in the strike file.
    pub fn family(self) -> &'static str {
        match self {
            Face::ClassicSans => "bevel Classic Sans",
            Face::XpSans => "bevel XP Sans",
            Face::VistaSans => "bevel Vista UI Sans",
            Face::UiSans => "bevel UI Sans",
            Face::CaptionSans => "bevel Caption Sans",
            Face::ArialMetric => "bevel Metric Sans",
            Face::Mono => "bevel Mono",
            Face::MonoSmooth => "bevel Mono Smooth",
        }
    }

    /// The `.bvf` file name in the package's `fonts/` directory.
    pub fn file(self) -> &'static str {
        match self {
            Face::ClassicSans => "bevel-classic-sans.bvf",
            Face::XpSans => "bevel-xp-sans.bvf",
            Face::VistaSans => "bevel-vista-sans.bvf",
            Face::UiSans => "bevel-ui-sans.bvf",
            Face::CaptionSans => "bevel-caption-sans.bvf",
            Face::ArialMetric => "bevel-arial-metric.bvf",
            Face::Mono => "bevel-mono.bvf",
            Face::MonoSmooth => "bevel-mono-smooth.bvf",
        }
    }

    /// The Cargo feature that compiles this face's bytes in.
    pub fn feature(self) -> &'static str {
        match self {
            Face::ClassicSans => "classic-sans",
            Face::XpSans => "xp-sans",
            Face::VistaSans => "vista-sans",
            Face::UiSans => "ui-sans",
            Face::CaptionSans => "caption-sans",
            Face::ArialMetric => "arial-metric",
            Face::Mono => "mono",
            Face::MonoSmooth => "mono-smooth",
        }
    }

    /// The license covering this face.
    pub fn license(self) -> License {
        match self {
            Face::ClassicSans | Face::ArialMetric => License::OflLiberation,
            Face::XpSans | Face::VistaSans => License::ApacheDroidSans,
            Face::UiSans => License::OflSelawik,
            Face::CaptionSans => License::OflFiraSans,
            Face::Mono | Face::MonoSmooth => License::OflCousine,
        }
    }

    /// This face's strike bytes, or `None` when its Cargo feature is not enabled.
    pub fn bytes(self) -> Option<&'static [u8]> {
        match self {
            Face::ClassicSans => {
                #[cfg(feature = "classic-sans")]
                {
                    Some(CLASSIC_SANS)
                }
                #[cfg(not(feature = "classic-sans"))]
                {
                    None
                }
            }
            Face::XpSans => {
                #[cfg(feature = "xp-sans")]
                {
                    Some(XP_SANS)
                }
                #[cfg(not(feature = "xp-sans"))]
                {
                    None
                }
            }
            Face::VistaSans => {
                #[cfg(feature = "vista-sans")]
                {
                    Some(VISTA_SANS)
                }
                #[cfg(not(feature = "vista-sans"))]
                {
                    None
                }
            }
            Face::UiSans => {
                #[cfg(feature = "ui-sans")]
                {
                    Some(UI_SANS)
                }
                #[cfg(not(feature = "ui-sans"))]
                {
                    None
                }
            }
            Face::CaptionSans => {
                #[cfg(feature = "caption-sans")]
                {
                    Some(CAPTION_SANS)
                }
                #[cfg(not(feature = "caption-sans"))]
                {
                    None
                }
            }
            Face::ArialMetric => {
                #[cfg(feature = "arial-metric")]
                {
                    Some(ARIAL_METRIC)
                }
                #[cfg(not(feature = "arial-metric"))]
                {
                    None
                }
            }
            Face::Mono => {
                #[cfg(feature = "mono")]
                {
                    Some(MONO)
                }
                #[cfg(not(feature = "mono"))]
                {
                    None
                }
            }
            Face::MonoSmooth => {
                #[cfg(feature = "mono-smooth")]
                {
                    Some(MONO_SMOOTH)
                }
                #[cfg(not(feature = "mono-smooth"))]
                {
                    None
                }
            }
        }
    }

    /// Whether this face's Cargo feature is enabled.
    pub fn is_compiled(self) -> bool {
        self.bytes().is_some()
    }
}

/// One of the license texts that cover a face in this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum License {
    /// Apache License 2.0, with the Droid Sans copyright notice.
    ApacheDroidSans,
    /// SIL Open Font License 1.1, with the Selawik copyright and Reserved Font Name notice.
    OflSelawik,
    /// SIL Open Font License 1.1, with the Fira Sans copyright notice.
    OflFiraSans,
    /// SIL Open Font License 1.1, with the Liberation copyright and Reserved Font Name
    /// notice.
    OflLiberation,
    /// SIL Open Font License 1.1, with the Cousine copyright notice.
    OflCousine,
}

impl License {
    /// The license's short name for an About or license list.
    pub fn name(self) -> &'static str {
        match self {
            License::ApacheDroidSans => "Apache License 2.0 (Droid Sans)",
            License::OflSelawik => "SIL Open Font License 1.1 (Selawik)",
            License::OflFiraSans => "SIL Open Font License 1.1 (Fira Sans)",
            License::OflLiberation => "SIL Open Font License 1.1 (Liberation Sans)",
            License::OflCousine => "SIL Open Font License 1.1 (Cousine)",
        }
    }

    /// The full license text, including the copyright and attribution notices.
    pub fn text(self) -> &'static str {
        match self {
            License::ApacheDroidSans => LICENSE_APACHE_2_0_DROID_SANS,
            License::OflSelawik => LICENSE_OFL_1_1_SELAWIK,
            License::OflFiraSans => LICENSE_OFL_1_1_FIRA_SANS,
            License::OflLiberation => LICENSE_OFL_1_1_LIBERATION,
            License::OflCousine => LICENSE_OFL_1_1_COUSINE,
        }
    }
}

/// The faces this crate was compiled with (the enabled Cargo features).
pub fn compiled_faces() -> Vec<Face> {
    Face::ALL
        .into_iter()
        .filter(|face| face.is_compiled())
        .collect()
}

/// The full license text for `face`.
pub fn license_text(face: Face) -> &'static str {
    face.license().text()
}

/// The distinct license texts for `faces`, in the order first needed by the list.
///
/// Use this in an About box or a license screen when the app embedded a chosen set of
/// faces. A face whose feature is not enabled still names its license; check
/// [`Face::bytes`] to see whether its font is compiled in.
pub fn license_texts(faces: &[Face]) -> Vec<&'static str> {
    let mut licenses: Vec<License> = Vec::new();
    for face in faces {
        let license = face.license();
        if !licenses.contains(&license) {
            licenses.push(license);
        }
    }
    licenses.into_iter().map(License::text).collect()
}

/// `(name, text)` notice pairs for every face compiled into this crate, deduplicated by
/// license text.
pub fn embedded_license_notices() -> Vec<(&'static str, &'static str)> {
    let mut notices: Vec<(&'static str, &'static str)> = Vec::new();
    for face in compiled_faces() {
        let license = face.license();
        if !notices.iter().any(|(_, text)| *text == license.text()) {
            notices.push((license.name(), license.text()));
        }
    }
    notices
}

/// The distinct license texts for every face compiled into this crate.
pub fn embedded_license_texts() -> Vec<&'static str> {
    embedded_license_notices()
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_compiled_face_has_a_license_text() {
        for face in compiled_faces() {
            assert!(face.bytes().is_some_and(|bytes| bytes.starts_with(b"BVLF")));
            assert!(face.license().text().len() > 1000);
            assert!(license_texts(&[face]).contains(&license_text(face)));
        }
    }

    #[test]
    fn license_texts_are_deduplicated() {
        let texts = license_texts(&[
            Face::ClassicSans,
            Face::XpSans,
            Face::ArialMetric,
            Face::VistaSans,
        ]);
        assert_eq!(texts.len(), 2);
        assert_eq!(texts[0], LICENSE_OFL_1_1_LIBERATION);
        assert_eq!(texts[1], LICENSE_APACHE_2_0_DROID_SANS);
    }

    #[test]
    fn disabled_faces_have_no_bytes() {
        for face in Face::ALL {
            if !compiled_faces().contains(&face) {
                assert!(face.bytes().is_none());
            }
        }
    }
}
