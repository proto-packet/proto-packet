pub use go_generator::*;

mod go_generator;

pub(crate) use context::*;
pub(crate) use naming::*;
pub(crate) use var::*;

mod check;
mod context;
mod naming;
mod packet;
mod var;
