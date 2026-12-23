use crate::csharp::CSharpGenerator;
use crate::{GenError, escape, pascal_case};
use proto_packet_tree::{
    DependencyFile, ModNameRef, ModPath, ModPathRef, Project, SchemaFile, TypeDec, WithTypeName,
};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// The C# namespaces of the schema files of a project and its direct dependencies.
///
/// # Note
/// - The package is the root namespace, and each mod name adds a segment in pascal case.
/// - A segment named like a type in its namespace or in the one around it gets a trailing `_`.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct Namespaces {
    namespaces: BTreeMap<ModPath, String>,
}

impl Namespaces {
    //! Properties

    /// Gets the namespace of the schema file with the `mod_path`.
    pub(crate) fn namespace(&self, mod_path: ModPathRef<'_>) -> String {
        self.namespaces
            .get(mod_path.value())
            .cloned()
            .unwrap_or_default()
    }
}

impl CSharpGenerator {
    //! Namespaces

    /// Gets the namespaces of the schema files of the `project` and its direct dependencies.
    ///
    /// # Errors
    /// - A dependency has no C# package in its own config file.
    /// - A segment with a trailing `_` is still named like a type.
    /// - Two modules in a module make the same segment or folder.
    pub(crate) fn namespaces(&self, project: &Project) -> Result<Namespaces, GenError> {
        let mut namespaces: BTreeMap<ModPath, String> = BTreeMap::default();
        self.add_project_namespaces(project, &mut namespaces)?;
        self.add_dependency_namespaces(project, &mut namespaces)?;
        Ok(Namespaces { namespaces })
    }

    /// Adds the namespaces of the schema files of the `project` itself to `namespaces`.
    fn add_project_namespaces(
        &self,
        project: &Project,
        namespaces: &mut BTreeMap<ModPath, String>,
    ) -> Result<(), GenError> {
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
            namespaces.insert(
                mod_path.clone(),
                Self::join_namespace(self.package(), &segments, mod_names.as_slice()),
            );
        }
        Ok(())
    }

    /// Adds the namespaces of the schema files of each direct dependency to `namespaces`.
    ///
    /// # Note
    /// - Each dependency's segments are computed from its own files without its mount mod, so they
    ///   match the namespaces it generates when compiled on its own.
    fn add_dependency_namespaces(
        &self,
        project: &Project,
        namespaces: &mut BTreeMap<ModPath, String>,
    ) -> Result<(), GenError> {
        type MountedFiles<'a> = Vec<(&'a ModPath, Vec<&'a str>, &'a SchemaFile)>;
        let mut by_mount: BTreeMap<&str, MountedFiles<'_>> = BTreeMap::default();
        for mount in project.mounts() {
            let _package: &str = self.dependency_package(project, mount.to_ref())?;
            by_mount.entry(mount.value()).or_default();
        }
        for (mod_path, file) in project.dependency_files() {
            let file: &DependencyFile = file;
            if !file.is_direct() {
                continue;
            }
            let mut mod_names = mod_path.mod_names();
            let mount: ModNameRef<'_> = mod_names
                .next()
                .expect("the schema file of a dependency is in the mod it is mounted on");
            let stripped: Vec<&str> = mod_names
                .map(|mod_name: ModNameRef<'_>| mod_name.value())
                .collect();
            by_mount.entry(mount.value()).or_default().push((
                mod_path,
                stripped,
                file.schema_file(),
            ));
        }
        for (mount, dep_files) in by_mount {
            let mount_ref: ModNameRef<'_> = project
                .mounts()
                .find(|candidate| candidate.value() == mount)
                .expect("mount must be present")
                .to_ref();
            let package: &str = self.dependency_package(project, mount_ref)?;
            let files: BTreeMap<String, (&ModPath, &SchemaFile)> = dep_files
                .iter()
                .map(|(mod_path, stripped, schema_file)| {
                    (stripped.join("."), (*mod_path, *schema_file))
                })
                .collect();
            let files_ref: BTreeMap<&str, (&ModPath, &SchemaFile)> = files
                .iter()
                .map(|(key, value)| (key.as_str(), *value))
                .collect();
            let mut segments: BTreeMap<String, String> = BTreeMap::default();
            for (mod_path, stripped, _) in &dep_files {
                for index in 1..=stripped.len() {
                    let prefix: String = stripped[..index].join(".");
                    if let Entry::Vacant(entry) = segments.entry(prefix) {
                        let segment: String =
                            self.dependency_segment(&files_ref, &stripped[..index]);
                        entry.insert(segment);
                    }
                }
                namespaces.insert(
                    (*mod_path).clone(),
                    Self::join_namespace(Some(package), &segments, stripped.as_slice()),
                );
            }
        }
        Ok(())
    }

    /// Gets the C# root namespace of the dependency mounted on `mount`.
    pub(crate) fn dependency_package<'a>(
        &self,
        project: &'a Project,
        mount: ModNameRef<'_>,
    ) -> Result<&'a str, GenError> {
        project
            .mount_package(mount, Self::LANGUAGE.config_mod())
            .ok_or_else(|| GenError::MissingPackage {
                language: Self::LANGUAGE,
                mount: ModPath::from(mount),
            })
    }

    /// Joins the optional `package` and the resolved `segments` for `mod_names`.
    fn join_namespace(
        package: Option<&str>,
        segments: &BTreeMap<String, String>,
        mod_names: &[&str],
    ) -> String {
        let mut names: Vec<&str> = package.into_iter().collect();
        let mut prefix: String = String::default();
        for mod_name in mod_names {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(mod_name);
            names.push(segments.get(&prefix).map_or("", String::as_str));
        }
        names.join(".")
    }

    /// Adds the folder and the segment of the module with the `mod_names` to the `children`.
    ///
    /// # Note
    /// - The `children` are the modules by their parent and by each of their folder and segment.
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

    /// Gets the namespace segment of a dependency's module with the `mod_names`.
    fn dependency_segment(
        &self,
        files: &BTreeMap<&str, (&ModPath, &SchemaFile)>,
        mod_names: &[&str],
    ) -> String {
        let (last, parent): (&&str, &[&str]) = mod_names.split_last().unwrap_or((&"", &[]));
        let keys: [String; 2] = [parent.join("."), mod_names.join(".")];
        let holders: Vec<(&ModPath, &SchemaFile)> = keys
            .iter()
            .filter_map(|key: &String| files.get(key.as_str()).copied())
            .collect();
        let segment: String = pascal_case(last);
        if self.type_with_ident(&holders, segment.as_str()).is_none() {
            segment
        } else {
            escape(segment.as_str(), true)
        }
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

    /// Finds the type declaration of the schema `files` with a C# type that has the `ident`.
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

    /// Checks if a C# type of the `type_dec` has the `ident`. (see [Self::type_dec_idents])
    fn is_type_ident(&self, type_dec: &TypeDec, ident: &str) -> bool {
        self.type_dec_idents(type_dec)
            .iter()
            .any(|type_ident: &String| type_ident == ident)
    }
}
