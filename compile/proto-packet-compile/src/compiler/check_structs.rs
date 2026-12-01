use crate::{CompileError, Compiler};
use proto_packet_gen::{FieldLayout, ProjectLayout, ProjectLevels, StructLayout};
use proto_packet_tree::{
    LinkedProject, ModPath, Struct, StructField, TypeDec, WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl Compiler {
    //! Check Structs

    /// Checks the size & the depth of each struct of the linked `project`.
    ///
    /// # Note
    /// - The schema files are at the `file_paths`.
    pub(crate) fn check_structs(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        project: &LinkedProject,
    ) -> Result<(), CompileError> {
        let layout: ProjectLayout = ProjectLayout::new(project);
        let levels: ProjectLevels = ProjectLevels::new(project);
        for (mod_path, schema_file) in project.schema_files() {
            let path: PathBuf = self.file_path(file_paths, mod_path);
            for type_dec in schema_file.type_decs() {
                if let TypeDec::Struct(structure) = type_dec {
                    self.check_struct(&layout, &levels, path.as_path(), structure)?;
                }
            }
        }
        Ok(())
    }

    /// Checks the size & the depth of the `structure` in the schema file at the `path`.
    ///
    /// # Note
    /// - A struct is at most [StructLayout::MAX_SIZE] bytes.
    fn check_struct(
        &self,
        layout: &ProjectLayout,
        levels: &ProjectLevels,
        path: &Path,
        structure: &Struct,
    ) -> Result<(), CompileError> {
        let struct_layout: StructLayout = StructLayout::new(layout, structure);
        if struct_layout.size() > StructLayout::MAX_SIZE {
            return Err(CompileError::StructTooLarge {
                path: path.to_path_buf(),
                source: self.read_source(path),
                type_name: structure.type_name().into_owned(),
            });
        }
        match self.too_deep_field(levels, structure, &struct_layout) {
            Some(field) => Err(CompileError::StructTooDeep {
                path: path.to_path_buf(),
                source: self.read_source(path),
                type_name: structure.type_name().into_owned(),
                field_name: field.field_name().into_owned(),
            }),
            None => Ok(()),
        }
    }

    /// Gets the first field in the header of the `structure` that can be too deep for a writer.
    ///
    /// # Note
    /// - A mut sets a field in the header in place, without counting its levels.
    /// - So a field in the header & its struct must be within the levels of a writer.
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
