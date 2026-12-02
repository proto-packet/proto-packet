pub(crate) use empty_case_context::*;
pub(crate) use variant_case_context::*;
pub(crate) use variant_context::*;

mod empty_case_context;
mod variant_case_context;
mod variant_context;

mod gen_variant;
mod gen_variant_buf;
mod gen_variant_builder;
mod gen_variant_cases;
mod gen_variant_native;
mod gen_variant_ref;
mod gen_variant_serde;
