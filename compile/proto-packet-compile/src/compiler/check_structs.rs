use crate::{CompileError, Compiler};
use proto_packet_gen::{FieldLayout, ProjectLayout, ProjectLevels, StructLayout, TypeLayout};
use proto_packet_tree::{
    LinkedProject, ModPath, Struct, StructField, TypeDec, TypeTag, WithCallName, WithCaseName,
    WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The maximum total element count of nested zero-sized arrays.
const MAX_EMPTY_ARRAY_LEN: u64 = 65_536;

impl Compiler {
    //! Check Structs

    /// Checks the sizes, depths, and array bounds of the types of the linked `project`.
    ///
    /// # Note
    /// - The schema files are at the `file_paths`.
    pub(crate) fn check_structs(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        sources: &BTreeMap<PathBuf, String>,
        project: &LinkedProject,
    ) -> Result<(), CompileError> {
        let layout: ProjectLayout = ProjectLayout::new(project);
        let levels: ProjectLevels = ProjectLevels::new(project);
        for (mod_path, schema_file) in project.schema_files() {
            let path: PathBuf = self.file_path(file_paths, mod_path);
            for type_dec in schema_file.type_decs() {
                if let TypeDec::Struct(structure) = type_dec {
                    self.check_struct(&layout, &levels, sources, path.as_path(), structure)?;
                }
                self.check_type_arrays(&layout, sources, path.as_path(), type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks the size and the depth of the `structure` in the schema file at the `path`.
    ///
    /// # Note
    /// - A struct is at most [StructLayout::MAX_SIZE] bytes.
    fn check_struct(
        &self,
        layout: &ProjectLayout,
        levels: &ProjectLevels,
        sources: &BTreeMap<PathBuf, String>,
        path: &Path,
        structure: &Struct,
    ) -> Result<(), CompileError> {
        let struct_layout: StructLayout = StructLayout::new(layout, structure);
        if struct_layout.is_too_large() {
            return Err(CompileError::StructTooLarge {
                path: path.to_path_buf(),
                source: self.source_text(sources, path),
                type_name: structure.type_name().into_owned(),
            });
        }
        match self.too_deep_field(levels, structure, &struct_layout) {
            Some(field) => Err(CompileError::StructTooDeep {
                path: path.to_path_buf(),
                source: self.source_text(sources, path),
                type_name: structure.type_name().into_owned(),
                field_name: field.field_name().into_owned(),
            }),
            None => Ok(()),
        }
    }

    /// Checks that every array in the members of the `type_dec` fits within encoding limits.
    fn check_type_arrays(
        &self,
        layout: &ProjectLayout,
        sources: &BTreeMap<PathBuf, String>,
        path: &Path,
        type_dec: &TypeDec,
    ) -> Result<(), CompileError> {
        let check = |member_name: &str, type_tag: &TypeTag| -> Result<(), CompileError> {
            if is_array_too_large(layout, type_tag) {
                Err(CompileError::ArrayTooLarge {
                    path: path.to_path_buf(),
                    source: self.source_text(sources, path),
                    type_name: type_dec.type_name().into_owned(),
                    member_name: member_name.to_string(),
                })
            } else {
                Ok(())
            }
        };
        match type_dec {
            TypeDec::Struct(structure) => {
                for field in structure.fields() {
                    check(field.field_name().value(), field.type_tag())?;
                }
            }
            TypeDec::Message(message) => {
                for field in message.fields() {
                    check(field.field_name().value(), field.type_tag())?;
                }
            }
            TypeDec::Variant(variant) => {
                for case in variant.cases() {
                    if let Some(type_tag) = case.type_tag() {
                        check(case.case_name().value(), type_tag)?;
                    }
                }
            }
            TypeDec::Service(service) => {
                for call in service.calls() {
                    check(call.call_name().value(), call.request())?;
                    check(call.call_name().value(), call.response())?;
                }
            }
            TypeDec::Enum(_) => {}
        }
        Ok(())
    }

    /// Gets the first field in the header of the `structure` that can be too deep for a writer.
    ///
    /// # Note
    /// - A mut sets a field in the header in place, without counting its levels.
    /// - So a field in the header and its struct must be within the levels of a writer.
    /// - A field without most levels is too deep.
    fn too_deep_field<'a>(
        &self,
        levels: &ProjectLevels,
        structure: &'a Struct,
        layout: &StructLayout,
    ) -> Option<&'a StructField> {
        structure
            .fields()
            .iter()
            .zip(layout.fields())
            .filter(|(_, field_layout): &(&StructField, &FieldLayout)| {
                !matches!(field_layout, FieldLayout::Tail { .. })
            })
            .map(|(field, _): (&StructField, &FieldLayout)| field)
            .find(|field: &&StructField| {
                levels
                    .type_levels(field.type_tag())
                    .most()
                    .is_none_or(|most: usize| most >= ProjectLevels::MAX_NESTED_LEVELS)
            })
    }
}

/// Checks if the `type_tag` contains any array exceeding wire size or zero-sized element limits.
fn is_array_too_large(layout: &ProjectLayout, type_tag: &TypeTag) -> bool {
    match type_tag {
        TypeTag::Array { len, base } => {
            let too_large: bool = match TypeLayout::value_size_u64(layout, type_tag) {
                Some(0) => empty_array_elements(type_tag) > MAX_EMPTY_ARRAY_LEN,
                Some(size) => size > u64::from(u32::MAX),
                None => u64::from(len.get() - 1).saturating_mul(4) > u64::from(u32::MAX),
            };
            too_large || is_array_too_large(layout, base)
        }
        TypeTag::List { base } | TypeTag::Set { base } | TypeTag::Option { base } => {
            is_array_too_large(layout, base)
        }
        TypeTag::Map { key, value } => {
            is_array_too_large(layout, key) || is_array_too_large(layout, value)
        }
        _ => false,
    }
}

/// Counts the total elements of nested zero-sized arrays, saturating on overflow.
fn empty_array_elements(type_tag: &TypeTag) -> u64 {
    match type_tag {
        TypeTag::Array { len, base } => {
            u64::from(len.get()).saturating_mul(empty_array_elements(base))
        }
        _ => 1,
    }
}
