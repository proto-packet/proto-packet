use crate::{LinkWarning, ProjectLinker};
use proto_packet_tree::{
    MessageField, ModPath, Project, QualifiedName, ServiceCall, StructField, TypeDec, TypeTag,
    VariantCase, WithCallName, WithCaseName, WithDeprecated, WithFieldName, WithTypeName,
    WithTypeTag,
};
use std::collections::BTreeSet;

impl ProjectLinker {
    //! Deprecated Uses
    //!
    //! # Note
    //! - A deprecated type or member can name a deprecated type, since it goes with it.

    /// Gets the warning of each member of the linked `project` that names a deprecated type.
    pub(crate) fn deprecated_uses(&self, project: &Project) -> Vec<LinkWarning> {
        let deprecated: BTreeSet<QualifiedName> = project
            .all_type_decs()
            .filter(|(_, type_dec): &(QualifiedName, &TypeDec)| type_dec.is_deprecated())
            .map(|(name, _): (QualifiedName, &TypeDec)| name)
            .collect();
        let mut warnings: Vec<LinkWarning> = Vec::default();
        if deprecated.is_empty() {
            return warnings;
        }
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                self.add_deprecated_uses(&deprecated, mod_path, type_dec, &mut warnings);
            }
        }
        warnings
    }

    /// Adds the warning of each member of the `type_dec` that names a `deprecated` type.
    fn add_deprecated_uses(
        &self,
        deprecated: &BTreeSet<QualifiedName>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        warnings: &mut Vec<LinkWarning>,
    ) {
        if type_dec.is_deprecated() {
            return;
        }
        for (member_name, type_tags) in self.used_type_tags(type_dec) {
            let mut names: BTreeSet<&QualifiedName> = BTreeSet::default();
            for type_tag in type_tags {
                self.add_named_types(type_tag, &mut names);
            }
            let used: Vec<&QualifiedName> = names
                .into_iter()
                .filter(|name: &&QualifiedName| deprecated.contains(*name))
                .collect();
            for name in used {
                warnings.push(LinkWarning::DeprecatedType {
                    mod_path: mod_path.clone(),
                    type_name: type_dec.type_name().into_owned(),
                    member_name: member_name.clone(),
                    qualified_name: name.clone(),
                });
            }
        }
    }

    /// Gets the name and the type tags of each member of the `type_dec` that isn't deprecated.
    fn used_type_tags<'a>(&self, type_dec: &'a TypeDec) -> Vec<(String, Vec<&'a TypeTag>)> {
        match type_dec {
            TypeDec::Struct(structure) => self
                .typed_members(structure.fields(), |field: &StructField| {
                    (field.field_name().to_string(), vec![field.type_tag()])
                }),
            TypeDec::Message(message) => self
                .typed_members(message.fields(), |field: &MessageField| {
                    (field.field_name().to_string(), vec![field.type_tag()])
                }),
            TypeDec::Enum(_) => Vec::default(),
            TypeDec::Variant(variant) => {
                self.typed_members(variant.cases(), |case: &VariantCase| {
                    (
                        case.case_name().to_string(),
                        case.type_tag().into_iter().collect(),
                    )
                })
            }
            TypeDec::Service(service) => {
                self.typed_members(service.calls(), |call: &ServiceCall| {
                    (
                        call.call_name().to_string(),
                        vec![call.request(), call.response()],
                    )
                })
            }
        }
    }

    /// Gets the name and the type tags of each of the `members` that isn't deprecated.
    ///
    /// # Note
    /// - The `typed` fn gets the name and the type tags of a member.
    fn typed_members<'a, M, T>(&self, members: &'a [M], typed: T) -> Vec<(String, Vec<&'a TypeTag>)>
    where
        M: WithDeprecated,
        T: Fn(&'a M) -> (String, Vec<&'a TypeTag>),
    {
        members
            .iter()
            .filter(|member: &&M| !member.is_deprecated())
            .map(typed)
            .collect()
    }

    /// Adds the name of each named type in the `type_tag` to the `names`.
    fn add_named_types<'a>(&self, type_tag: &'a TypeTag, names: &mut BTreeSet<&'a QualifiedName>) {
        match type_tag {
            TypeTag::Named(name) => {
                names.insert(name);
            }
            TypeTag::List { base }
            | TypeTag::Array { base, .. }
            | TypeTag::Set { base }
            | TypeTag::Option { base } => {
                self.add_named_types(base, names);
            }
            TypeTag::Map { key, value } => {
                self.add_named_types(key, names);
                self.add_named_types(value, names);
            }
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => {}
        }
    }
}
