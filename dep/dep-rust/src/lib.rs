#![doc = include_str!("../README.md")]

#[cfg(feature = "serde")]
pub use serde;

pub use error::*;

mod error;

pub mod build;
pub mod io;
pub mod message;
#[cfg(feature = "serde")]
pub mod serial;
pub mod service;
#[doc(hidden)]
pub mod support;
pub mod types;
pub mod variant;
