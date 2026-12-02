//! The functions & the types that generated code uses.
//!
//! # Note
//! - They aren't part of the API, & they can change in any version.
//! - The traits & the refs of the values are here too, so generated code needs one import.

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
