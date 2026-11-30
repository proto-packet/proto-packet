use crate::{CompileError, Compiler};
use proto_packet_gen::{FieldLayout, ProjectLayout, ProjectLevels, StructLayout};
use proto_packet_tree::{
    LinkedProject, ModPath, Struct, StructField, TypeDec, WithTypeName, WithTypeTag,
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
    /// - A struct is at most `u32::MAX` bytes.
    fn check_struct(
        &self,
        layout: &ProjectLayout,
        levels: &ProjectLevels,
        path: &Path,
        structure: &Struct,
    ) -> Result<(), CompileError> {
        let struct_layout: StructLayout = StructLayout::new(layout, structure);
        if struct_layout.size() > StructLayout::MAX_SIZE {
            Err(CompileError::StructTooLarge {
                path: path.to_path_buf(),
                type_name: structure.type_name().into_owned(),
            })
        } else if self.is_too_deep(levels, structure, &struct_layout) {
            Err(CompileError::StructTooDeep {
                path: path.to_path_buf(),
                type_name: structure.type_name().into_owned(),
            })
        } else {
            Ok(())
        }
    }

    /// Checks if a field in the header of the `structure` can be too deep for any writer.
    ///
    /// # Note
    /// - A mut sets a field in the header in place, without counting its levels.
    /// - So a field in the header & its struct must be within the levels of a writer.
    fn is_too_deep(
        &self,
        levels: &ProjectLevels,
        structure: &Struct,
        layout: &StructLayout,
    ) -> bool {
        structure
            .fields()
            .iter()
            .zip(layout.fields())
            .filter(|(_, field_layout): &(&StructField, &FieldLayout)| {
                !matches!(field_layout, FieldLayout::Tail { .. })
            })
            .filter_map(|(field, _): (&StructField, &FieldLayout)| {
                levels.type_levels(field.type_tag()).most()
            })
            .any(|most: usize| most >= ProjectLevels::MAX_NESTED_LEVELS)
    }
}
