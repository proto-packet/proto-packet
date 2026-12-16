use crate::rust::RustGenerator;
use crate::{GenError, ProjectLayout};
use proto_packet_tree::{
    LinkedProject, ModName, ModNameRef, ModPath, Project, SchemaFile, TypeNameRef, WithTypeName,
};
use std::collections::BTreeMap;

impl RustGenerator {
    //! Constants

    /// The names the first module of a schema file can't have.
    ///
    /// # Note
    /// - The module `lib` would be a second file of the root `lib.rs` module.
    /// - Cargo builds each file in the `bin` folder as a binary.
    const RESERVED_MODS: [&str; 2] = ["bin", "lib"];

    /// The mods a dependency can't be mounted on, since the generated code uses their crates.
    const RESERVED_MOUNTS: [&str; 2] = ["proto_packet", "std"];
}

impl RustGenerator {
    //! Check Names

    /// Checks that the names of the linked `project` don't conflict in the generated code.
    ///
    /// # Note
    /// - A name that only conflicts with a function of a generated type is renamed. (ex: `new_`)
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.check_mounts(project)?;
        let child_mods: BTreeMap<String, BTreeMap<&str, &ModPath>> = self.child_mods(project);
        self.check_sibling_mod_paths(&child_mods)?;
        let project_layout: ProjectLayout = ProjectLayout::new(project);
        for (mod_path, schema_file) in project.schema_files() {
            self.check_mod_path(mod_path)?;
            self.check_type_names(mod_path, schema_file)?;
            if let Some(children) = child_mods.get(mod_path.value()) {
                self.check_mod_names(mod_path, schema_file, children)?;
            }
            for type_dec in schema_file.type_decs() {
                self.check_member_names(&project_layout, mod_path, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that no dependency of the `project` has the name of a crate the generated code uses.
    fn check_mounts(&self, project: &Project) -> Result<(), GenError> {
        match project
            .mounts()
            .find(|mount: &&ModName| Self::RESERVED_MOUNTS.contains(&mount.value()))
        {
            Some(mount) => Err(GenError::ReservedMount {
                language: Self::LANGUAGE,
                mount: ModPath::from(mount.to_ref()),
            }),
            None => Ok(()),
        }
    }

    /// Checks that no two sibling modules differ only by ASCII case on disk.
    fn check_sibling_mod_paths(
        &self,
        child_mods: &BTreeMap<String, BTreeMap<&str, &ModPath>>,
    ) -> Result<(), GenError> {
        for children in child_mods.values() {
            let mut seen: BTreeMap<String, &ModPath> = BTreeMap::default();
            for (name, schema_file) in children {
                let ident: String = self.mod_ident(name);
                let key: String = self.mod_file_name(ident.as_str()).to_ascii_lowercase();
                if let Some(first) = seen.insert(key, *schema_file) {
                    return Err(GenError::ModPathConflict {
                        language: Self::LANGUAGE,
                        mod_path: first.clone(),
                        other: (*schema_file).clone(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Checks that the first module of the `mod_path` isn't reserved.
    fn check_mod_path(&self, mod_path: &ModPath) -> Result<(), GenError> {
        let first: Option<ModNameRef<'_>> = mod_path.mod_names().next();
        if first.is_some_and(|first: ModNameRef<'_>| Self::RESERVED_MODS.contains(&first.value())) {
            Err(GenError::ReservedModName {
                language: Self::LANGUAGE,
                mod_path: mod_path.clone(),
            })
        } else {
            Ok(())
        }
    }

    /// Gets the child modules of each module of the `project`.
    ///
    /// # Note
    /// - The mod path of a module maps to the name of each child module.
    /// - A child module maps to the mod path of the first schema file in it.
    fn child_mods<'a>(
        &self,
        project: &'a Project,
    ) -> BTreeMap<String, BTreeMap<&'a str, &'a ModPath>> {
        let mut child_mods: BTreeMap<String, BTreeMap<&str, &ModPath>> = BTreeMap::default();
        for (mod_path, _) in project.schema_files() {
            let mod_names: Vec<&str> = mod_path
                .mod_names()
                .map(|mod_name: ModNameRef<'_>| mod_name.value())
                .collect();
            for index in 0..mod_names.len() {
                child_mods
                    .entry(mod_names[..index].join("."))
                    .or_default()
                    .entry(mod_names[index])
                    .or_insert(mod_path);
            }
        }
        child_mods
    }

    /// Checks that no type of the `schema_file` makes the module of one of its `children`.
    ///
    /// # Note
    /// - The `children` map each child module to the mod path of the first schema file in it.
    fn check_mod_names(
        &self,
        mod_path: &ModPath,
        schema_file: &SchemaFile,
        children: &BTreeMap<&str, &ModPath>,
    ) -> Result<(), GenError> {
        let child_idents: BTreeMap<String, &ModPath> = children
            .iter()
            .map(|(name, schema_file): (&&str, &&ModPath)| {
                let ident: String = self.mod_ident(name);
                (
                    self.mod_file_name(ident.as_str()).to_ascii_lowercase(),
                    *schema_file,
                )
            })
            .collect();
        for type_dec in schema_file.type_decs() {
            let ident: String = self.type_dec_mod_ident_of(type_dec);
            let key: String = self.mod_file_name(ident.as_str()).to_ascii_lowercase();
            if let Some(child) = child_idents.get(&key) {
                return Err(self.mod_conflict_error(mod_path, type_dec.type_name(), ident, child));
            }
        }
        Ok(())
    }

    /// Creates the error of the type with the `type_name` that makes the module of a `child`.
    ///
    /// # Note
    /// - The `ident` is the module of the type, in the module of the `mod_path`.
    fn mod_conflict_error(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        ident: String,
        child: &ModPath,
    ) -> GenError {
        let mut names: Vec<String> = mod_path
            .mod_names()
            .map(|mod_name: ModNameRef<'_>| self.mod_ident(mod_name.value()))
            .collect();
        names.push(ident);
        GenError::ModNameConflict {
            language: Self::LANGUAGE,
            mod_path: mod_path.clone(),
            type_name: type_name.into_owned(),
            schema_file: child.clone(),
            name: names.join("::"),
        }
    }
}
