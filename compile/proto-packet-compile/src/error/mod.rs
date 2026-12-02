pub use compile_error::*;

mod compile_error;

pub(crate) use link_span::link_warning_span;

mod gen_span;
mod link_span;
mod struct_span;
