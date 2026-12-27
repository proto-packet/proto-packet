#![doc = include_str!("../README.md")]
// A build of only some languages doesn't use every helper.
#![cfg_attr(
    not(feature = "default"),
    allow(dead_code, unreachable_patterns, unused_imports)
)]

pub use error::*;
pub use generator::*;
pub use language::*;
pub use util::*;

mod error;
mod generator;
#[cfg(any(feature = "java", feature = "kotlin"))]
mod jvm;
mod language;
mod util;

#[cfg(feature = "c")]
pub mod c;
#[cfg(feature = "cpp")]
pub mod cpp;
#[cfg(feature = "csharp")]
pub mod csharp;
#[cfg(feature = "go")]
pub mod go;
#[cfg(feature = "java")]
pub mod java;
#[cfg(feature = "javascript")]
pub mod javascript;
#[cfg(feature = "kotlin")]
pub mod kotlin;
#[cfg(feature = "python")]
pub mod python;
#[cfg(feature = "rust")]
pub mod rust;
#[cfg(feature = "typescript")]
pub mod typescript;
