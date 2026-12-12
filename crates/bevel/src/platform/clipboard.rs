//! The clipboard: the system's on desktop (through `arboard`), the browser's async Clipboard
//! API on the web, and an in-memory one for tests.

/// Where copied text goes and pasted text comes from.
pub(crate) enum Clipboard {
    /// The system clipboard, opened on first use and kept open: on X11 the app serves the
    /// selection from it.
    #[cfg(not(target_arch = "wasm32"))]
    System(Option<arboard::Clipboard>),
    /// `navigator.clipboard`.
    #[cfg(target_arch = "wasm32")]
    Web,
    /// Text kept in memory (tests).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Memory(String),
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
            Clipboard::Memory(memory) => *memory = text,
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
            Clipboard::Memory(memory) => Some(memory.clone()),
        }
    }
}
