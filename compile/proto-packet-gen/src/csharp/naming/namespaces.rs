use crate::csharp::CSharpGenerator;
use crate::{GenError, escape, pascal_case};
use proto_packet_tree::{
    ModNameRef, ModPath, ModPathRef, Project, SchemaFile, TypeDec, WithTypeName,
};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// The C# namespaces of the schema files of a project.
///
/// # Note
/// - The package is the root namespace, & each mod name adds a segment in pascal case.
/// - A segment named like a type in its namespace or in the one around it gets a trailing `_`.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct Namespaces {
    package: Option<String>,
    segments: BTreeMap<String, String>,
}

impl Namespaces {
    //! Properties

    /// Gets the namespace of the schema file with the `mod_path`.
    pub(crate) fn namespace(&self, mod_path: ModPathRef<'_>) -> String {
        let mut names: Vec<&str> = self.package.iter().map(String::as_str).collect();
        let mut prefix: String = String::default();
        for mod_name in mod_path.mod_names() {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(mod_name.value());
            names.push(self.segments.get(&prefix).map_or("", String::as_str));
        }
        names.join(".")
    }
}

impl CSharpGenerator {
    //! Namespaces

    /// Gets the namespaces of the schema files of the `project`.
    ///
    /// # Errors
    /// - A segment with a trailing `_` is still named like a type.
    /// - Two modules in a module make the same segment or folder.
    pub(crate) fn namespaces(&self, project: &Project) -> Result<Namespaces, GenError> {
        let files: BTreeMap<&str, (&ModPath, &SchemaFile)> = project
            .schema_files()
            .map(|file: (&ModPath, &SchemaFile)| (file.0.value(), file))
            .collect();
        let mut segments: BTreeMap<String, String> = BTreeMap::default();
        let mut children: BTreeMap<(String, String), String> = BTreeMap::default();
        for (mod_path, _) in project.schema_files() {
            let mod_names: Vec<&str> = mod_path
                .mod_names()
                .map(|mod_name: ModNameRef<'_>| mod_name.value())
                .collect();
            for index in 1..=mod_names.len() {
                let prefix: String = mod_names[..index].join(".");
                if let Entry::Vacant(entry) = segments.entry(prefix) {
                    let segment: String = self.segment(&files, &mod_names[..index], mod_path)?;
                    self.add_child(&mut children, &mod_names[..index], &segment, mod_path)?;
                    entry.insert(segment);
                }
            }
        }
        Ok(Namespaces {
            package: self.package().map(str::to_string),
            segments,
        })
    }

    /// Adds the folder & the segment of the module with the `mod_names` to the `children`.
    ///
    /// # Note
    /// - The `children` are the modules by their parent & by each of their folder & segment.
    /// - The schema file with the `mod_path` is in the module.
    ///
    /// # Errors
    /// - Another module in the parent has the same folder or segment.
    fn add_child(
        &self,
        children: &mut BTreeMap<(String, String), String>,
        mod_names: &[&str],
        segment: &str,
        mod_path: &ModPath,
    ) -> Result<(), GenError> {
        let (last, parent): (&&str, &[&str]) = mod_names.split_last().unwrap_or((&"", &[]));
        let module: String = mod_names.join(".");
        for name in [pascal_case(last), segment.to_string()] {
            let key: (String, String) = (parent.join("."), name);
            let other: Option<String> = children.insert(key, module.clone());
            if other.is_some_and(|other: String| other != module) {
                return Err(GenError::ReservedModName {
                    language: Self::LANGUAGE,
                    mod_path: mod_path.clone(),
                });
            }
        }
        Ok(())
    }

    /// Gets the namespace segment of the module with the `mod_names`.
    ///
    /// # Note
    /// - The `files` are the schema files of the project by mod path.
    /// - The schema file with the `mod_path` is in the module.
    fn segment(
        &self,
        files: &BTreeMap<&str, (&ModPath, &SchemaFile)>,
        mod_names: &[&str],
        mod_path: &ModPath,
    ) -> Result<String, GenError> {
        let (last, parent): (&&str, &[&str]) = mod_names.split_last().unwrap_or((&"", &[]));
        let keys: [String; 2] = [parent.join("."), mod_names.join(".")];
        let holders: Vec<(&ModPath, &SchemaFile)> = keys
            .iter()
            .filter_map(|key: &String| files.get(key.as_str()).copied())
            .collect();
        let segment: String = pascal_case(last);
        if self.type_with_ident(&holders, segment.as_str()).is_none() {
            return Ok(segment);
        }
        let escaped: String = escape(segment.as_str(), true);
        match self.type_with_ident(&holders, escaped.as_str()) {
            None => Ok(escaped),
            Some((holder, type_dec)) => Err(GenError::ModNameConflict {
                language: Self::LANGUAGE,
                mod_path: holder.clone(),
                type_name: type_dec.type_name().into_owned(),
                schema_file: mod_path.clone(),
                name: escaped,
            }),
        }
    }

    /// Finds the type of the schema `files` that has the C# `ident`, or whose codec has it.
    fn type_with_ident<'a>(
        &self,
        files: &[(&'a ModPath, &'a SchemaFile)],
        ident: &str,
    ) -> Option<(&'a ModPath, &'a TypeDec)> {
        files.iter().find_map(|(mod_path, schema_file)| {
            schema_file
                .type_decs()
                .iter()
                .find(|type_dec: &&TypeDec| self.is_type_ident(type_dec, ident))
                .map(|type_dec: &TypeDec| (*mod_path, type_dec))
        })
    }

    /// Checks if the `type_dec` or its codec has the C# `ident`.
    ///
    /// # Note
    /// - A service has no C# types.
    fn is_type_ident(&self, type_dec: &TypeDec, ident: &str) -> bool {
        let type_ident: &str = self.type_ident(type_dec);
        !matches!(type_dec, TypeDec::Service(_))
            && (type_ident == ident || self.codec_ident(type_ident) == ident)
    }
}
