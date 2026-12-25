#![doc = include_str!("../README.md")]

pub use codec::*;
pub use error::*;

mod codec;
mod error;

use bytes::*;
use scalar::*;

mod bytes;
mod scalar;

mod json;
