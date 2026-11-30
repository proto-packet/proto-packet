#![doc = include_str!("../README.md")]

pub use common::*;
pub use error::*;
pub use naming::*;
pub use packet::*;
pub use schema::*;
pub use var::*;

mod common;
mod error;
mod naming;
mod packet;
mod schema;
mod var;

impl_with_comments!(Enum);
impl_with_comments!(EnumCase);
impl_with_comments!(Message);
impl_with_comments!(MessageField);
impl_with_comments!(Service);
impl_with_comments!(ServiceCall);
impl_with_comments!(Struct);
impl_with_comments!(StructField);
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
impl_with_config!(Variant);
impl_with_config!(VariantCase);

impl_with_reserved!(Enum, cases, case_name);
impl_with_reserved!(Message, fields, field_name);
impl_with_reserved!(Variant, cases, case_name);

impl_with_type_tag!(MessageField);
impl_with_type_tag!(StructField);
impl_with_type_tag!(VariantCase);
