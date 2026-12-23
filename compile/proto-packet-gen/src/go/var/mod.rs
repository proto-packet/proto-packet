pub(crate) use build::Form;
pub(crate) use decode::Dec;
pub(crate) use place::*;
pub(crate) use slot::*;

mod build;
mod decode;
mod place;
mod slot;

mod compare;
mod encode;
mod json_read;
mod json_write;
mod member;
mod validate;
mod view;
