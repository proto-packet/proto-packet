use clerr::{Code, Properties, Report};
use std::error::Error;
use std::fmt::{Display, Formatter};

/// An error serving the client of the language server.
#[must_use]
#[derive(Debug)]
pub enum LspError {
    /// A message could not be read or written.
    Connection {
        /// The cause.
        error: Box<dyn Error + Send + Sync>,
    },

    /// The client broke the protocol.
    Protocol {
        /// The cause.
        error: Box<dyn Error + Send + Sync>,
    },
}

impl LspError {
    //! Construction

    /// Creates the error of a message that could not be read or written, for the `error`.
    pub fn connection<E>(error: E) -> Self
    where
        E: Into<Box<dyn Error + Send + Sync>>,
    {
        Self::Connection {
            error: error.into(),
        }
    }

    /// Creates the error of a client that broke the protocol, for the `error`.
    pub fn protocol<E>(error: E) -> Self
    where
        E: Into<Box<dyn Error + Send + Sync>>,
    {
        Self::Protocol {
            error: error.into(),
        }
    }
}

impl LspError {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Connection { .. } => "LSP_CONNECTION",
            Self::Protocol { .. } => "LSP_PROTOCOL",
        }
    }
}

impl LspError {
    //! Report

    /// Creates the report of the error.
    pub fn report(&self) -> Report {
        let (Self::Connection { error } | Self::Protocol { error }) = self;
        let properties: Properties =
            Properties::default().with_property("error", error.to_string());
        Report::from(Code::error(self.code(), self.to_string())).with_entry(properties)
    }
}

impl Error for LspError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let (Self::Connection { error } | Self::Protocol { error }) = self;
        Some(error.as_ref())
    }
}

impl Display for LspError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Connection { .. } => f.write_str("could not read or write a message"),
            Self::Protocol { .. } => f.write_str("the client broke the protocol"),
        }
    }
}
