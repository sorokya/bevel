//! The clipboard: the system's on desktop (through `arboard`), the browser's async Clipboard
//! API on the web, and an in-memory one for tests.

#[cfg(not(target_arch = "wasm32"))]
use std::borrow::Cow;

use crate::image::Image;

/// The text and picture kept by the in-memory clipboard used in tests.
#[derive(Debug, Default)]
pub(crate) struct MemoryClipboard {
    pub(crate) text: String,
    pub(crate) image: Option<Image>,
}

/// Where copied text and pictures go and where pasted ones come from.
pub(crate) enum Clipboard {
    /// The system clipboard, opened on first use and kept open: on X11 the app serves the
    /// selection from it.
    #[cfg(not(target_arch = "wasm32"))]
    System(Option<arboard::Clipboard>),
    /// `navigator.clipboard`.
    #[cfg(target_arch = "wasm32")]
    Web,
    /// Text and pictures kept in memory (tests).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Memory(MemoryClipboard),
}

impl Clipboard {
    pub fn system() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Clipboard::System(None)
        }
        #[cfg(target_arch = "wasm32")]
        {
            Clipboard::Web
        }
    }

    /// An empty in-memory clipboard (headless tests and the fake clipboard).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn memory() -> Self {
        Clipboard::Memory(MemoryClipboard::default())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open(slot: &mut Option<arboard::Clipboard>) -> Option<&mut arboard::Clipboard> {
        if slot.is_none() {
            match arboard::Clipboard::new() {
                Ok(clipboard) => *slot = Some(clipboard),
                Err(error) => log::warn!("no clipboard: {error}"),
            }
        }
        slot.as_mut()
    }

    pub fn set(&mut self, text: String) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Clipboard::System(slot) => {
                if let Some(clipboard) = Self::open(slot)
                    && let Err(error) = clipboard.set_text(text)
                {
                    log::warn!("couldn't copy: {error}");
                }
            }
            #[cfg(target_arch = "wasm32")]
            Clipboard::Web => super::web::clipboard_write(&text),
            Clipboard::Memory(memory) => {
                memory.text = text;
                memory.image = None;
            }
        }
    }

    /// The clipboard's text, if it can be read right away. On the web it can't: the text
    /// arrives later through `super::web::clipboard_read`.
    pub fn get(&mut self) -> Option<String> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Clipboard::System(slot) => match Self::open(slot)?.get_text() {
                Ok(text) => Some(text),
                Err(error) => {
                    log::debug!("nothing to paste: {error}");
                    None
                }
            },
            #[cfg(target_arch = "wasm32")]
            Clipboard::Web => None,
            Clipboard::Memory(memory) => Some(memory.text.clone()),
        }
    }

    /// Puts an RGBA picture on the clipboard (PNG on Linux, `NSImage` on macOS, DIB on
    /// Windows through `arboard`).
    pub fn set_image(&mut self, image: &Image) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Clipboard::System(slot) => {
                let data = arboard::ImageData {
                    width: image.width() as usize,
                    height: image.height() as usize,
                    bytes: Cow::Owned(image.rgba().to_vec()),
                };
                if let Some(clipboard) = Self::open(slot)
                    && let Err(error) = clipboard.set_image(data)
                {
                    log::warn!("couldn't copy picture: {error}");
                }
            }
            #[cfg(target_arch = "wasm32")]
            Clipboard::Web => {}
            Clipboard::Memory(memory) => {
                memory.text.clear();
                memory.image = Some(image.clone());
            }
        }
    }

    /// The clipboard's picture, if it has one that can be read right away.
    pub fn get_image(&mut self) -> Option<Image> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Clipboard::System(slot) => match Self::open(slot)?.get_image() {
                Ok(data) => {
                    let width = u32::try_from(data.width).ok()?;
                    let height = u32::try_from(data.height).ok()?;
                    match Image::from_rgba(width, height, data.bytes.into_owned()) {
                        Ok(image) => Some(image),
                        Err(error) => {
                            log::debug!("clipboard picture is invalid: {error}");
                            None
                        }
                    }
                }
                Err(error) => {
                    log::debug!("no picture on the clipboard: {error}");
                    None
                }
            },
            #[cfg(target_arch = "wasm32")]
            Clipboard::Web => None,
            Clipboard::Memory(memory) => memory.image.clone(),
        }
    }
}
