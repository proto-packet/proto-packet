#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[cfg(feature = "axum")]
pub use axum;
#[cfg(feature = "reqwest")]
pub use reqwest;
#[cfg(feature = "serde")]
pub use serde;

pub use error::*;

mod error;

mod include_schema;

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
