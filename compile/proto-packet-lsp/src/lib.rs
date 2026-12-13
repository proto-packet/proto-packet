#![doc = include_str!("../README.md")]

pub use error::*;
#[doc(hidden)]
pub use fuzz::*;
pub use language_server::*;

mod error;
mod fuzz;
mod language_server;

pub(crate) use definition_finder::*;
pub(crate) use doc_finder::*;
pub(crate) use file_uris::*;
pub(crate) use folding_range_finder::*;
pub(crate) use import_organizer::*;
pub(crate) use indexed_file::*;
pub(crate) use keyword_completer::*;
pub(crate) use layout_table::*;
pub(crate) use line_index::*;
pub(crate) use member_renamer::*;
pub(crate) use outline_builder::*;
pub(crate) use project_checker::*;
pub(crate) use project_index::*;
pub(crate) use quick_fixer::*;
pub(crate) use reference_finder::*;
pub(crate) use root_finder::*;
pub(crate) use schema_file_checker::*;
pub(crate) use semantic_tokenizer::*;
pub(crate) use spans::*;
pub(crate) use symbol_finder::*;
pub(crate) use type_completer::*;
pub(crate) use warning_finder::*;

mod definition_finder;
mod doc_finder;
mod file_uris;
mod folding_range_finder;
mod import_organizer;
mod indexed_file;
mod keyword_completer;
mod layout_table;
mod line_index;
mod member_renamer;
mod outline_builder;
mod project_checker;
mod project_index;
mod quick_fixer;
mod reference_finder;
mod root_finder;
mod schema_file_checker;
mod semantic_tokenizer;
mod spans;
mod symbol_finder;
mod type_completer;
mod warning_finder;
