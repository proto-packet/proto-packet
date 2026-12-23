//! The functions and the types that generated code uses.
//!
//! # Note
//! - They aren't part of the API, and they can change in any version.
//! - The traits and the refs of the values are here too, so generated code needs one import.

/// The `core` crate, which the macros name from here.
///
/// # Note
/// - The crate that uses a macro can have another crate with the name `core`.
pub use ::core;

pub use crate::io::{ArrayRef, BitsetRef, Element, ListRef, MapRef, SetRef, Source};

pub use io::*;
pub use message::*;
#[cfg(feature = "serde")]
pub use serial::*;
pub use service::*;
pub use variant::*;

mod io;
mod message;
#[cfg(feature = "serde")]
mod serial;
mod service;
mod variant;
