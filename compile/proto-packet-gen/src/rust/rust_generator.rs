use crate::rust::ProjectContext;
use crate::{
    ConfigChecker, FieldLayout, GenError, GeneratedFileQueue, Generator, Language, ProjectLayout,
    ProjectLevels, StructLayout,
};
use proto_packet_tree::{
    LinkedProject, ModPathRef, SchemaFile, Struct, StructField, TypeDec, WithFieldName,
    WithTypeName, WithTypeTag,
};
use std::path::PathBuf;
use std::thread::Scope;

/// A generator of Rust code.
#[must_use]
#[derive(Clone, Debug)]
pub struct RustGenerator {
    serde: bool,
    serde_feature: Option<String>,
    writers: bool,
}

impl RustGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Rust;
}

impl Default for RustGenerator {
    fn default() -> Self {
        Self {
            serde: false,
            serde_feature: None,
            writers: true,
        }
    }
}

impl RustGenerator {
    //! Serde

    /// Checks if the `feature` is a valid Cargo feature name.
    #[must_use]
    pub fn is_feature(feature: &str) -> bool {
        let mut chars = feature.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first.is_ascii_alphanumeric() || first == '_')
            && chars.all(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '.'))
    }

    /// Checks if the generated types implement serde.
    ///
    /// # Note
    /// - The generated code then needs the `serde` feature of the runtime.
    #[must_use]
    pub const fn is_serde(&self) -> bool {
        self.serde || self.serde_feature.is_some()
    }

    /// Sets if the generated types implement serde.
    pub const fn set_serde(&mut self, serde: bool) {
        self.serde = serde;
    }

    /// Sets if the generated types implement serde. Returns the generator itself.
    pub const fn with_serde(mut self, serde: bool) -> Self {
        self.serde = serde;
        self
    }

    /// Gets the Cargo feature that gates the generated serde impls, if any.
    #[must_use]
    pub fn serde_feature(&self) -> Option<&str> {
        self.serde_feature.as_deref()
    }

    /// Sets the Cargo feature that gates the generated serde impls.
    pub fn set_serde_feature(&mut self, feature: Option<String>) {
        self.serde_feature = feature;
    }

    /// Sets the Cargo feature that gates the generated serde impls. Returns the generator itself.
    pub fn with_serde_feature(mut self, feature: Option<String>) -> Self {
        self.serde_feature = feature;
        self
    }
}

impl RustGenerator {
    //! Writers

    /// Checks if the types that write encoded data without the native type are generated.
    ///
    /// # Note
    /// - They are the `Buf`, `Mut`, `ViewMut` and `Builder` of a type.
    #[must_use]
    pub const fn has_writers(&self) -> bool {
        self.writers
    }

    /// Sets if the writers are generated. Returns the generator itself.
    ///
    /// # Note
    /// - The code of a project with writers needs the writers of its dependencies.
    pub const fn with_writers(mut self, writers: bool) -> Self {
        self.writers = writers;
        self
    }
}

impl Generator for RustGenerator {
    fn language(&self) -> Language {
        Self::LANGUAGE
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        ConfigChecker::new(Self::LANGUAGE).check(project)?;
        self.check_structs(project)?;
        self.check_names(project)
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.check(project)?;
        let project_context: ProjectContext = self.project_context(project);
        std::thread::scope(|scope: &Scope<'_, '_>| {
            scope.spawn(|| self.gen_mod_files(&project_context, project, queue));
            scope.spawn(|| self.gen_type_dec_files(&project_context, project, queue));
        });
        Ok(())
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        let mod_folder: PathBuf = self.mod_folder(mod_path);
        schema_file
            .type_decs()
            .iter()
            .map(|type_dec: &TypeDec| self.type_dec_path(mod_folder.as_path(), type_dec))
            .collect()
    }
}

impl RustGenerator {
    //! Struct Checks

    /// Checks the header size and fixed-size header depth of each struct in the `project`.
    ///
    /// # Note
    /// - Generated `Buf` and `Mut` writers rely on every struct fitting within `u32::MAX` bytes.
    /// - Header setters write fields in place without counting nesting levels.
    fn check_structs(&self, project: &LinkedProject) -> Result<(), GenError> {
        let layout: ProjectLayout = ProjectLayout::new(project);
        let levels: ProjectLevels = ProjectLevels::new(project);
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                if let TypeDec::Struct(structure) = type_dec {
                    self.check_struct(&layout, &levels, mod_path.to_ref(), structure)?;
                }
            }
        }
        Ok(())
    }

    /// Checks the size and header depth of the `structure`.
    fn check_struct(
        &self,
        layout: &ProjectLayout,
        levels: &ProjectLevels,
        mod_path: ModPathRef<'_>,
        structure: &Struct,
    ) -> Result<(), GenError> {
        let struct_layout: StructLayout = StructLayout::new(layout, structure);
        if struct_layout.is_too_large() {
            return Err(GenError::StructTooLarge {
                language: Self::LANGUAGE,
                mod_path: mod_path.into_owned(),
                type_name: structure.type_name().into_owned(),
            });
        }
        let too_deep: Option<&StructField> = structure
            .fields()
            .iter()
            .zip(struct_layout.fields())
            .filter(|(_, field_layout): &(&StructField, &FieldLayout)| {
                !matches!(field_layout, FieldLayout::Tail { .. })
            })
            .map(|(field, _): (&StructField, &FieldLayout)| field)
            .find(|field: &&StructField| {
                levels
                    .type_levels(field.type_tag())
                    .most()
                    .is_none_or(|most: usize| most >= ProjectLevels::MAX_NESTED_LEVELS)
            });
        match too_deep {
            Some(field) => Err(GenError::StructTooDeep {
                language: Self::LANGUAGE,
                mod_path: mod_path.into_owned(),
                type_name: structure.type_name().into_owned(),
                field_name: field.field_name().into_owned(),
            }),
            None => Ok(()),
        }
    }
}
