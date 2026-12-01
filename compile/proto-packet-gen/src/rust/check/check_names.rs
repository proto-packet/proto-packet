use crate::GenError;
use crate::rust::RustGenerator;
use proto_packet_tree::{ModNameRef, ModPath, Project, SchemaFile, TypeNameRef, WithTypeName};
use std::collections::BTreeMap;

impl RustGenerator {
    //! Constants

    /// The names a schema file at the root can't have.
    ///
    /// # Note
    /// - The module `lib` would be a second file of the root `lib.rs` module.
    /// - Cargo builds each file in the `bin` folder as a binary.
    const RESERVED_ROOT_MODS: [&str; 2] = ["bin", "lib"];
}

impl RustGenerator {
    //! Check Names

    /// Checks that the names of the linked `project` don't conflict in the generated code.
    ///
    /// # Note
    /// - A name that only conflicts with a function of a generated type is renamed. (ex: `new_`)
    pub(crate) fn check_names(&self, project: &Project) -> Result<(), GenError> {
        let child_mods: BTreeMap<String, BTreeMap<&str, &ModPath>> = self.child_mods(project);
        for (mod_path, schema_file) in project.schema_files() {
            if Self::RESERVED_ROOT_MODS.contains(&mod_path.value()) {
                return Err(GenError::ReservedModName {
                    language: Self::LANGUAGE,
                    mod_path: mod_path.clone(),
                });
            }
            self.check_type_names(mod_path, schema_file)?;
            if let Some(children) = child_mods.get(mod_path.value()) {
                self.check_mod_names(mod_path, schema_file, children)?;
            }
            for type_dec in schema_file.type_decs() {
                self.check_member_names(mod_path, type_dec)?;
            }
        }
        Ok(())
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
            for index in 1..mod_names.len() {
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
            .map(|(name, schema_file): (&&str, &&ModPath)| (self.mod_ident(name), *schema_file))
            .collect();
        for type_dec in schema_file.type_decs() {
            let type_name: TypeNameRef<'_> = type_dec.type_name();
            let ident: String = self.type_dec_mod_ident(self.type_dec_rust_name(type_dec));
            if let Some(child) = child_idents.get(&ident) {
                let mut names: Vec<String> = mod_path
                    .mod_names()
                    .map(|mod_name: ModNameRef<'_>| self.mod_ident(mod_name.value()))
                    .collect();
                names.push(ident);
                return Err(GenError::ModNameConflict {
                    language: Self::LANGUAGE,
                    mod_path: mod_path.clone(),
                    type_name: type_name.into_owned(),
                    schema_file: (*child).clone(),
                    name: names.join("::"),
                });
            }
        }
        Ok(())
    }
}
