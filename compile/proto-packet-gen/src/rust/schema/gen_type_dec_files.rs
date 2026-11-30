use crate::rust::{Form, PlainStruct, ProjectContext, RustGenerator};
use crate::{GeneratedFileQueue, ProjectLayout, ProjectLevels, StructLayout, StructOrder};
use code_gen::{Block, Statement};
use proto_packet_tree::{
    LinkedProject, MessageField, Project, QualifiedName, QualifiedNameRef, StructField, TypeDec,
    TypeTag, VariantCase, WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

impl RustGenerator {
    //! Type Dec Files

    /// Generates the type declaration files of the `project`.
    ///
    /// # Note
    /// - Every type declaration is a folder in the folder of its schema file's module.
    /// - The folder of a type declaration has a file for each of its forms.
    /// - An enum & a service are one file, in the folder of its schema file's module.
    pub(crate) fn gen_type_dec_files(&self, project: &LinkedProject, queue: &GeneratedFileQueue) {
        let project_context: ProjectContext = self.project_context(project);
        for (mod_path, schema_file) in project.schema_files() {
            let mod_folder: PathBuf = self.mod_folder(mod_path.to_ref());
            for type_dec in schema_file.type_decs() {
                let folder: PathBuf = self
                    .type_dec_folder(mod_folder.as_path(), type_dec)
                    .unwrap_or_else(|| mod_folder.clone());
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for (ident, block) in self.gen_type_dec(&project_context, name.to_ref(), type_dec) {
                    let file_name: String = format!("{}.rs", self.mod_file_name(ident.as_str()));
                    queue.push(self.generated_file(folder.join(file_name), block.to_code()));
                }
            }
        }
    }

    /// Generates the code & the module identifier of each file of the `type_dec` with the `name`.
    fn gen_type_dec(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
    ) -> Vec<(String, Block)> {
        let type_name: &str = self.type_dec_rust_name(type_dec);
        let forms: Vec<(Form, Block)> = match type_dec {
            TypeDec::Struct(structure) => self.gen_struct(project_context, name, structure),
            TypeDec::Message(message) => self.gen_message(project_context, name, message),
            TypeDec::Enum(enumeration) => self.gen_enum(enumeration),
            TypeDec::Variant(variant) => self.gen_variant(project_context, name, variant),
            TypeDec::Service(service) => self.gen_service(name, service),
        };
        forms
            .into_iter()
            .map(|(form, block): (Form, Block)| (self.form_mod_ident(type_name, form), block))
            .collect()
    }
}

impl RustGenerator {
    //! Project Context

    /// Creates the context of the linked `project`.
    fn project_context(&self, project: &LinkedProject) -> ProjectContext {
        let layout: ProjectLayout = ProjectLayout::new(project);
        let copy_types: BTreeSet<QualifiedName> = self.copy_types(project, &layout);
        let plain_structs: BTreeMap<QualifiedName, PlainStruct> =
            self.plain_structs(project, &layout);
        let borrowed_builders: BTreeSet<QualifiedName> =
            self.borrowed_builders(project, &copy_types);
        ProjectContext::new(
            layout,
            ProjectLevels::new(project),
            copy_types,
            self.types_with_from_field(project),
            plain_structs,
            borrowed_builders,
        )
    }

    /// Gets the name of each type of the `project` whose native type is `Copy`.
    ///
    /// # Note
    /// - A struct is `Copy` only if every field is, & a boxed field isn't.
    /// - Each struct is checked once, after the structs it holds.
    /// - A message isn't `Copy`, since it keeps the fields it doesn't know.
    /// - An enum is `Copy`.
    fn copy_types(&self, project: &Project, layout: &ProjectLayout) -> BTreeSet<QualifiedName> {
        let mut copy_types: BTreeSet<QualifiedName> = layout.enums().clone();
        for (name, structure) in StructOrder::new(project).structs() {
            let is_copy: bool = structure.fields().iter().all(|field: &StructField| {
                let is_boxed: bool = field.is_boxed()
                    && !layout.is_enum(StructLayout::field_type(field.type_tag()).0);
                !is_boxed && self.is_type_copy(&copy_types, field.type_tag())
            });
            if is_copy {
                copy_types.insert(name.clone());
            }
        }
        copy_types
    }

    /// Gets the name of each type of the `project` whose builder borrows data.
    ///
    /// # Note
    /// - A builder borrows when a field or a case of its type borrows.
    /// - Text, a list, an array, a map, an optional value & a boxed builder borrow.
    /// - A field or a case of a type whose own builder borrows also borrows.
    /// - An optional field of a struct is the builder type of its base type, in an `Option`.
    /// - A type can hold a type that is declared after it.
    /// - The types are gone through until none is added.
    fn borrowed_builders(
        &self,
        project: &Project,
        copy_types: &BTreeSet<QualifiedName>,
    ) -> BTreeSet<QualifiedName> {
        let mut borrowed: BTreeSet<QualifiedName> = BTreeSet::default();
        loop {
            let mut is_added: bool = false;
            for (mod_path, schema_file) in project.schema_files() {
                for type_dec in schema_file.type_decs() {
                    let name: QualifiedName =
                        QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                    let members: Vec<(&TypeTag, bool)> = match type_dec {
                        TypeDec::Struct(structure) => structure
                            .fields()
                            .iter()
                            .map(|field: &StructField| {
                                (
                                    StructLayout::field_type(field.type_tag()).0,
                                    field.is_boxed(),
                                )
                            })
                            .collect(),
                        TypeDec::Message(message) => message
                            .fields()
                            .iter()
                            .map(|field: &MessageField| (field.type_tag(), field.is_boxed()))
                            .collect(),
                        TypeDec::Variant(variant) => variant
                            .cases()
                            .iter()
                            .map(|case: &VariantCase| (case.type_tag(), case.is_boxed()))
                            .collect(),
                        TypeDec::Enum(_) | TypeDec::Service(_) => Vec::default(),
                    };
                    let is_borrowed: bool =
                        members
                            .into_iter()
                            .any(|(type_tag, is_boxed): (&TypeTag, bool)| {
                                self.is_builder_member_borrowed(
                                    copy_types, &borrowed, type_tag, is_boxed,
                                )
                            });
                    if is_borrowed && borrowed.insert(name) {
                        is_added = true;
                    }
                }
            }
            if !is_added {
                return borrowed;
            }
        }
    }

    /// Gets the name of each struct & each message of the `project` with a field named `from`.
    ///
    /// # Note
    /// - A case of a variant has an uppercase name, so it is never named `from`.
    fn types_with_from_field(&self, project: &Project) -> BTreeSet<QualifiedName> {
        let mut from_types: BTreeSet<QualifiedName> = BTreeSet::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                let has_from: bool = match type_dec {
                    TypeDec::Struct(structure) => {
                        structure.fields().iter().any(|field: &StructField| {
                            self.rust_name(field, field.field_name().value()) == Self::FROM
                        })
                    }
                    TypeDec::Message(message) => {
                        message.fields().iter().any(|field: &MessageField| {
                            self.rust_name(field, field.field_name().value()) == Self::FROM
                        })
                    }
                    TypeDec::Enum(_) | TypeDec::Variant(_) | TypeDec::Service(_) => false,
                };
                if has_from {
                    from_types.insert(QualifiedName::from_parts(
                        mod_path.to_ref(),
                        type_dec.type_name(),
                    ));
                }
            }
        }
        from_types
    }
}
