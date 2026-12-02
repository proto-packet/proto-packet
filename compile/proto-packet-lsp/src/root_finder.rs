use proto_packet_compile::ProjectReader;
use proto_packet_tree::{
    ModPathRef, SchemaFile, TypeDec, TypeTag, VariantCase, WithQualifiedName, WithTypeTag,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A finder of the root folder of the project of a schema file.
///
/// # Note
/// - The root is the folder above the schema file where the most of the files it names are.
/// - The nearest of them is the root on a tie.
/// - A file is named by its path from the root. (ex: `a/b.pps` for `import a.b.Node;`)
/// - A schema file that names no other schema file has no root.
/// - Neither does one whose names are found in no folder.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct RootFinder;

impl RootFinder {
    //! Find

    /// Finds the root folder of the validated `schema_file` at the `path`.
    pub(crate) fn root(&self, path: &Path, schema_file: &SchemaFile) -> Option<PathBuf> {
        self.root_of_files(path, &self.named_files(schema_file))
    }

    /// Finds the root folder of the schema file at the `path`.
    ///
    /// The file names the schema files at the `files` paths from the root.
    pub(crate) fn root_of_files(&self, path: &Path, files: &BTreeSet<PathBuf>) -> Option<PathBuf> {
        if files.is_empty() {
            return None;
        }
        let mut root: Option<(usize, &Path)> = None;
        for folder in path.parent()?.ancestors() {
            let found: usize = files
                .iter()
                .filter(|file: &&PathBuf| folder.join(file).is_file())
                .count();
            if found > root.map_or(0, |(most, _): (usize, &Path)| most) {
                root = Some((found, folder));
            }
        }
        root.map(|(_, folder): (usize, &Path)| folder.to_path_buf())
    }

    /// Gets the path from the root of the schema file with the `mod_path`. (ex: `a/b.pps`)
    pub(crate) fn mod_file_path(&self, mod_path: &str) -> PathBuf {
        let mut path: PathBuf = mod_path.split('.').collect();
        path.set_extension(ProjectReader::SCHEMA_EXTENSION);
        path
    }

    /// Gets the path from the root of each schema file the `schema_file` names.
    ///
    /// A file is named by an import, or by a type with a mod path.
    fn named_files(&self, schema_file: &SchemaFile) -> BTreeSet<PathBuf> {
        let mut files: BTreeSet<PathBuf> = BTreeSet::default();
        for import in schema_file.imports() {
            if let Some(mod_path) = import.qualified_name().mod_path() {
                files.insert(self.file_path(mod_path));
            }
        }
        for type_dec in schema_file.type_decs() {
            match type_dec {
                TypeDec::Struct(structure) => {
                    for field in structure.fields() {
                        self.add_named_files(field.type_tag(), &mut files);
                    }
                }
                TypeDec::Message(message) => {
                    for field in message.fields() {
                        self.add_named_files(field.type_tag(), &mut files);
                    }
                }
                TypeDec::Enum(_) => {}
                TypeDec::Variant(variant) => {
                    for type_tag in variant.cases().iter().filter_map(VariantCase::type_tag) {
                        self.add_named_files(type_tag, &mut files);
                    }
                }
                TypeDec::Service(service) => {
                    for call in service.calls() {
                        self.add_named_files(call.request(), &mut files);
                        self.add_named_files(call.response(), &mut files);
                    }
                }
            }
        }
        files
    }

    /// Adds the path of the file of each type with a mod path in the `type_tag` to the `files`.
    fn add_named_files(&self, type_tag: &TypeTag, files: &mut BTreeSet<PathBuf>) {
        match type_tag {
            TypeTag::Named(name) => {
                if let Some(mod_path) = name.mod_path() {
                    files.insert(self.file_path(mod_path));
                }
            }
            TypeTag::List { base }
            | TypeTag::Array { base, .. }
            | TypeTag::Set { base }
            | TypeTag::Option { base } => {
                self.add_named_files(base, files);
            }
            TypeTag::Map { key, value } => {
                self.add_named_files(key, files);
                self.add_named_files(value, files);
            }
            TypeTag::General(_) | TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => {}
        }
    }

    /// Gets the path from the root of the schema file with the `mod_path`. (ex: `a/b.pps`)
    fn file_path(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        self.mod_file_path(mod_path.value())
    }
}
