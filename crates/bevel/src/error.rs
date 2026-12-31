use std::fmt;

/// What kind of operation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The platform event loop could not be created or run.
    EventLoop,
    /// A window could not be created.
    Window,
    /// No usable GPU, or a window surface could not be set up.
    Graphics,
    /// The app could not be mounted into the web page.
    Mount,
    /// A font file is invalid or unsupported.
    Font,
    /// A color scheme file is invalid.
    Scheme,
    /// A theme manifest or one of its assets is invalid.
    Theme,
    /// An image file is invalid or unsupported.
    Image,
    /// A color value is invalid.
    Color,
    /// A saved dock, band or palette layout is invalid.
    Layout,
    /// A file could not be read or written.
    Io,
}

/// An error from running a bevel app.
#[derive(Debug)]
#[non_exhaustive]
pub struct Error {
    kind: ErrorKind,
    message: String,
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl Error {
    /// An error of `kind` with a plain, I/O- or parse-level `message`.
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            source: None,
        }
    }

    /// An error of `kind` wrapping a lower-level `source`.
    pub fn with_source(
        kind: ErrorKind,
        message: impl Into<String>,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self {
            kind,
            message: message.into(),
            source: Some(Box::new(source)),
        }
    }

    /// What sort of error this is.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub(crate) fn incompatible_surface() -> Error {
        Error::new(ErrorKind::Graphics, "the GPU can't present to this window")
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.source {
            Some(source) => write!(f, "{}: {source}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn std::error::Error + 'static))
    }
}

impl From<wgpu::CreateSurfaceError> for Error {
    fn from(error: wgpu::CreateSurfaceError) -> Self {
        Error::with_source(
            ErrorKind::Graphics,
            "couldn't create a window surface",
            error,
        )
    }
}

impl From<wgpu::RequestAdapterError> for Error {
    fn from(error: wgpu::RequestAdapterError) -> Self {
        Error::with_source(ErrorKind::Graphics, "no compatible GPU adapter", error)
    }
}

impl From<wgpu::RequestDeviceError> for Error {
    fn from(error: wgpu::RequestDeviceError) -> Self {
        Error::with_source(ErrorKind::Graphics, "couldn't open the GPU device", error)
    }
}

impl From<winit::error::EventLoopError> for Error {
    fn from(error: winit::error::EventLoopError) -> Self {
        Error::with_source(ErrorKind::EventLoop, "event loop error", error)
    }
}

impl From<winit::error::CreateWindowError> for Error {
    fn from(error: winit::error::CreateWindowError) -> Self {
        Error::with_source(ErrorKind::Window, "couldn't create a window", error)
    }
}
