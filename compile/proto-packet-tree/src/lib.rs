#![doc = include_str!("../README.md")]

pub use common::*;
pub use error::*;
pub use naming::*;
pub use packet::*;
pub use schema::*;
pub use service::*;
pub use var::*;

mod common;
mod error;
mod naming;
mod packet;
mod schema;
mod service;
mod var;

#[cfg(test)]
use test_values::*;

#[cfg(test)]
mod test_values;

impl_with_comments!(Enum);
impl_with_comments!(EnumCase);
impl_with_comments!(Message);
impl_with_comments!(MessageField);
impl_with_comments!(Service);
impl_with_comments!(ServiceCall);
impl_with_comments!(Struct);
impl_with_comments!(StructField);
impl_with_comments!(SubService);
impl_with_comments!(Variant);
impl_with_comments!(VariantCase);

impl_with_config!(Enum);
impl_with_config!(EnumCase);
impl_with_config!(Message);
impl_with_config!(MessageField);
impl_with_config!(Service);
impl_with_config!(ServiceCall);
impl_with_config!(Struct);
impl_with_config!(StructField);
impl_with_config!(SubService);
impl_with_config!(Variant);
impl_with_config!(VariantCase);

impl_with_deprecated!(Enum);
impl_with_deprecated!(EnumCase);
impl_with_deprecated!(Message);
impl_with_deprecated!(MessageField);
impl_with_deprecated!(Service);
impl_with_deprecated!(ServiceCall);
impl_with_deprecated!(Struct);
impl_with_deprecated!(StructField);
impl_with_deprecated!(SubService);
impl_with_deprecated!(Variant);
impl_with_deprecated!(VariantCase);

impl_with_reserved!(Enum, cases);
impl_with_reserved!(Message, fields);
impl_with_reserved!(Variant, cases);

impl_with_type_tag!(MessageField);
impl_with_type_tag!(StructField);
