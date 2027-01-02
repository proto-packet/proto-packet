use crate::{
    DependencyFile, LinkedProject, ModName, ModNameRef, ModPath, ModPathRef, QualifiedName,
    QualifiedNameRef, SchemaFile, TreeError, TypeDec, TypeNameRef, TypeTag, WithTypeName,
};
use std::collections::BTreeMap;
use std::convert::Infallible;

/// A project.
///
/// # Contract
/// - No two schema files have the same mod path.
/// - No two dependencies are mounted on the same mod.
/// - No schema file is in the mod a dependency is mounted on.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct Project {
    schema_files: BTreeMap<ModPath, SchemaFile>,
    packages: BTreeMap<String, String>,
    mounts: BTreeMap<ModName, BTreeMap<String, String>>,
    dependency_files: BTreeMap<ModPath, DependencyFile>,
}

impl Project {
    //! Schema Files

    /// Gets the schema files with their mod paths.
    pub fn schema_files(&self) -> impl Iterator<Item = (&ModPath, &SchemaFile)> {
        self.schema_files.iter()
    }

    /// Gets the mutable schema files with their mod paths.
    pub fn schema_files_mut(&mut self) -> impl Iterator<Item = (&ModPath, &mut SchemaFile)> {
        self.schema_files.iter_mut()
    }

    /// Gets the schema file with the `mod_path`.
    #[must_use]
    pub fn schema_file_with_mod_path(&self, mod_path: &str) -> Option<&SchemaFile> {
        self.schema_files.get(mod_path)
    }

    /// Adds the `schema_file` with the `mod_path`.
    pub fn add_schema_file(
        &mut self,
        mod_path: ModPath,
        schema_file: SchemaFile,
    ) -> Result<(), TreeError> {
        if self.schema_files.contains_key(&mod_path) {
            return Err(TreeError::DuplicateModPath { mod_path });
        }
        if let Some(mount) = self.mount_of(mod_path.to_ref()) {
            let mount: ModName = mount.clone();
            return Err(TreeError::MountConflict { mount, mod_path });
        }
        self.schema_files.insert(mod_path, schema_file);
        Ok(())
    }

    /// Gets the mount of the dependency whose schema files the `mod_path` is in.
    fn mount_of(&self, mod_path: ModPathRef<'_>) -> Option<&ModName> {
        let first: ModNameRef<'_> = mod_path.first();
        self.mounts
            .get_key_value(first.value())
            .map(|(mount, _): (&ModName, &BTreeMap<String, String>)| mount)
    }
}

impl Project {
    //! Packages

    /// Gets the package of the generated code in each language that has one.
    #[must_use]
    pub const fn packages(&self) -> &BTreeMap<String, String> {
        &self.packages
    }

    /// Gets the package of the generated code in the `language`.
    ///
    /// # Note
    /// - The `language` is the name of its config mod. (ex: `java`)
    #[must_use]
    pub fn package(&self, language: &str) -> Option<&str> {
        self.packages.get(language).map(String::as_str)
    }

    /// Sets the package of the generated code in each language that has one.
    ///
    /// # Note
    /// - A language has the name of its config mod. (ex: `java`)
    /// - A project that depends on this one has them too. (see [Project::mount_package])
    pub fn set_packages(&mut self, packages: BTreeMap<String, String>) {
        self.packages = packages;
    }
}

impl Project {
    //! Dependencies
    //!
    //! # Note
    //! - A dependency is mounted on a mod. Its schema files live under that mod.
    //! - The dependencies of a dependency are mounted in it. (ex: `cards.core`)
    //! - The project can't name their types, but a type of the dependency can hold them.

    /// Gets the mods the dependencies are mounted on.
    pub fn mounts(&self) -> impl Iterator<Item = &ModName> {
        self.mounts.keys()
    }

    /// Gets the package of the code of the dependency on the `mount` in the `language`.
    ///
    /// # Note
    /// - The `language` is the name of its config mod. (ex: `java`)
    #[must_use]
    pub fn mount_package(&self, mount: ModNameRef<'_>, language: &str) -> Option<&str> {
        self.mounts
            .get(mount.value())?
            .get(language)
            .map(String::as_str)
    }

    /// Gets the schema files of the dependencies with their mod paths.
    pub fn dependency_files(&self) -> impl Iterator<Item = (&ModPath, &DependencyFile)> {
        self.dependency_files.iter()
    }

    /// Gets the schema file of a dependency with the `mod_path`.
    #[must_use]
    pub fn dependency_file_with_mod_path(&self, mod_path: &str) -> Option<&DependencyFile> {
        self.dependency_files.get(mod_path)
    }

    /// Gets the mod path the dependency that declares the type with the `name` is mounted on.
    ///
    /// # Note
    /// - A type the project declares has none.
    #[must_use]
    pub fn type_mount(&self, name: QualifiedNameRef<'_>) -> Option<&ModPath> {
        self.dependency_file_with_mod_path(name.mod_path()?.value())
            .filter(|file: &&DependencyFile| {
                file.schema_file()
                    .type_dec_with_name(name.type_name().value())
                    .is_some()
            })
            .map(DependencyFile::mount)
    }

    /// Adds the `dependency`, mounted on the `mount`.
    pub fn add_dependency(
        &mut self,
        mount: ModName,
        dependency: LinkedProject,
    ) -> Result<(), TreeError> {
        self.can_add_dependency(&mount)?;
        let project: Self = dependency.into_project();
        for (mod_path, schema_file) in project.schema_files {
            let file_mount: ModPath = ModPath::from(mount.to_ref());
            self.add_dependency_file(mount.to_ref(), file_mount, mod_path, schema_file);
        }
        for (mod_path, dependency_file) in project.dependency_files {
            let (nested, schema_file): (ModPath, SchemaFile) = dependency_file.into_parts();
            let file_mount: ModPath = nested.to_mounted(mount.to_ref());
            self.add_dependency_file(mount.to_ref(), file_mount, mod_path, schema_file);
        }
        self.mounts.insert(mount, project.packages);
        Ok(())
    }

    /// Checks if a dependency can be mounted on the `mount`.
    fn can_add_dependency(&self, mount: &ModName) -> Result<(), TreeError> {
        if self.mounts.contains_key(mount) {
            return Err(TreeError::DuplicateMount {
                mount: mount.clone(),
            });
        }
        match self
            .schema_files
            .keys()
            .find(|mod_path: &&ModPath| mod_path.first() == mount.to_ref())
        {
            Some(mod_path) => Err(TreeError::MountConflict {
                mount: mount.clone(),
                mod_path: mod_path.clone(),
            }),
            None => Ok(()),
        }
    }

    /// Adds the `schema_file` of the dependency that is mounted on the `mount`.
    ///
    /// # Note
    /// - The `file_mount` is of the project the schema file is in.
    /// - The `mod_path` is from the root of the dependency.
    fn add_dependency_file(
        &mut self,
        mount: ModNameRef<'_>,
        file_mount: ModPath,
        mod_path: ModPath,
        mut schema_file: SchemaFile,
    ) {
        let to_mounted = |_: TypeNameRef<'_>, _: &str, type_tag: &TypeTag| {
            Ok::<TypeTag, Infallible>(
                type_tag
                    .to_mounted(mount)
                    .expect("a linked dependency has a mod path on every named type"),
            )
        };
        let to_mounted_service = |_: TypeNameRef<'_>, _: &str, service_name: &QualifiedName| {
            Ok::<QualifiedName, Infallible>(
                service_name
                    .to_mounted(mount)
                    .expect("a linked dependency has a mod path on every sub-service"),
            )
        };
        match schema_file
            .try_map_type_tags(to_mounted)
            .and_then(|()| schema_file.try_map_sub_services(to_mounted_service))
        {
            Ok(()) => {}
            Err(never) => match never {},
        }
        self.dependency_files.insert(
            mod_path.to_mounted(mount),
            DependencyFile::new(file_mount, schema_file),
        );
    }
}

impl Project {
    //! Type Declarations

    /// Gets each type declaration of the project with its qualified name.
    ///
    /// # Note
    /// - The types of the dependencies aren't here. (see [Project::all_type_decs])
    pub fn type_decs(&self) -> impl Iterator<Item = (QualifiedName, &TypeDec)> {
        self.schema_files().flat_map(Self::file_type_decs)
    }

    /// Gets each type declaration of the project and its dependencies with its qualified name.
    pub fn all_type_decs(&self) -> impl Iterator<Item = (QualifiedName, &TypeDec)> {
        let dependencies = self
            .dependency_files()
            .map(|(mod_path, file): (&ModPath, &DependencyFile)| (mod_path, file.schema_file()));
        self.schema_files()
            .chain(dependencies)
            .flat_map(Self::file_type_decs)
    }

    /// Gets each type declaration of the schema `file` with its qualified name.
    fn file_type_decs<'a>(
        file: (&'a ModPath, &'a SchemaFile),
    ) -> impl Iterator<Item = (QualifiedName, &'a TypeDec)> {
        let (mod_path, schema_file): (&ModPath, &SchemaFile) = file;
        schema_file.type_decs().iter().map(|type_dec: &TypeDec| {
            let name: QualifiedName =
                QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
            (name, type_dec)
        })
    }

    /// Gets the type declaration of the project or a dependency with the qualified `name`.
    #[must_use]
    pub fn type_dec_with_name(&self, name: QualifiedNameRef<'_>) -> Option<&TypeDec> {
        let mod_path: &str = name.mod_path()?.value();
        self.schema_file_with_mod_path(mod_path)
            .or_else(|| {
                self.dependency_file_with_mod_path(mod_path)
                    .map(DependencyFile::schema_file)
            })?
            .type_dec_with_name(name.type_name().value())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Struct, TypeName};

    #[test]
    fn type_mount_requires_declared_type() {
        let mut dependency: Project = Project::default();
        let mut dep_file: SchemaFile = SchemaFile::default();
        dep_file
            .add_type_dec(TypeDec::from(Struct::new(TypeName::new("Amount").unwrap())))
            .unwrap();
        dependency
            .add_schema_file(ModPath::new("money").unwrap(), dep_file)
            .unwrap();
        let dependency: LinkedProject = unsafe { LinkedProject::new_unchecked(dependency) };

        let mut project: Project = Project::default();
        let mut own_file: SchemaFile = SchemaFile::default();
        own_file
            .add_type_dec(TypeDec::from(Struct::new(TypeName::new("Order").unwrap())))
            .unwrap();
        project
            .add_schema_file(ModPath::new("shop").unwrap(), own_file)
            .unwrap();
        project
            .add_dependency(ModName::new("core").unwrap(), dependency)
            .unwrap();

        let declared: QualifiedName = QualifiedName::new("core.money.Amount").unwrap();
        let missing: QualifiedName = QualifiedName::new("core.money.Missing").unwrap();
        let own: QualifiedName = QualifiedName::new("shop.Order").unwrap();
        let unqualified: QualifiedName = QualifiedName::new("Amount").unwrap();

        assert_eq!(
            project.type_mount(declared.to_ref()),
            Some(&ModPath::new("core").unwrap())
        );
        assert_eq!(project.type_mount(missing.to_ref()), None);
        assert_eq!(project.type_mount(own.to_ref()), None);
        assert_eq!(project.type_mount(unqualified.to_ref()), None);
    }

    #[test]
    fn packages_getters_return_set_packages() {
        let mut project: Project = Project::default();
        assert!(project.packages().is_empty());
        assert_eq!(project.package("java"), None);

        let packages: BTreeMap<String, String> =
            BTreeMap::from([("java".to_string(), "com.example".to_string())]);
        project.set_packages(packages.clone());
        assert_eq!(project.packages(), &packages);
        assert_eq!(project.package("java"), Some("com.example"));
        assert_eq!(project.package("go"), None);
    }

    #[test]
    fn transitive_dependencies_and_lookups() {
        use crate::{
            CallName, FieldName, GeneralType, Service, ServiceCall, StructField, SubService,
            WithTypeTag,
        };

        let mut base: Project = Project::default();
        let mut ids_file: SchemaFile = SchemaFile::default();
        let mut id_struct: Struct = Struct::new(TypeName::new("Id").unwrap());
        id_struct
            .add_field(StructField::new(
                FieldName::new("raw").unwrap(),
                TypeTag::from(GeneralType::Uuid),
            ))
            .unwrap();
        ids_file.add_type_dec(TypeDec::from(id_struct)).unwrap();
        let mut id_service: Service = Service::new(TypeName::new("IdService").unwrap());
        id_service
            .add_call(ServiceCall::new(
                CallName::new("next").unwrap(),
                TypeTag::from(GeneralType::Boolean),
                TypeTag::from(QualifiedName::new("ids.Id").unwrap()),
            ))
            .unwrap();
        ids_file.add_type_dec(TypeDec::from(id_service)).unwrap();
        base.add_schema_file(ModPath::new("ids").unwrap(), ids_file)
            .unwrap();
        // SAFETY: `base` has no imports and all named types have mod paths.
        let base: LinkedProject = unsafe { LinkedProject::new_unchecked(base) };

        let mut mid: Project = Project::default();
        mid.set_packages(BTreeMap::from([(
            "java".to_string(),
            "com.example.billing".to_string(),
        )]));
        mid.add_dependency(ModName::new("core").unwrap(), base)
            .unwrap();
        let mut cards_file: SchemaFile = SchemaFile::default();
        let mut card: Struct = Struct::new(TypeName::new("Card").unwrap());
        card.add_field(StructField::new(
            FieldName::new("id").unwrap(),
            TypeTag::from(QualifiedName::new("core.ids.Id").unwrap()),
        ))
        .unwrap();
        cards_file.add_type_dec(TypeDec::from(card)).unwrap();
        let mut card_service: Service = Service::new(TypeName::new("CardService").unwrap());
        card_service
            .add_sub_service(SubService::new(
                CallName::new("ids").unwrap(),
                QualifiedName::new("core.ids.IdService").unwrap(),
            ))
            .unwrap();
        cards_file
            .add_type_dec(TypeDec::from(card_service))
            .unwrap();
        mid.add_schema_file(ModPath::new("cards").unwrap(), cards_file)
            .unwrap();
        // SAFETY: `mid` has no imports and all named types and sub-services have mod paths.
        let mid: LinkedProject = unsafe { LinkedProject::new_unchecked(mid) };

        let mut app: Project = Project::default();
        let mut shop_file: SchemaFile = SchemaFile::default();
        let mut order: Struct = Struct::new(TypeName::new("Order").unwrap());
        order
            .add_field(StructField::new(
                FieldName::new("card").unwrap(),
                TypeTag::from(QualifiedName::new("billing.cards.Card").unwrap()),
            ))
            .unwrap();
        shop_file.add_type_dec(TypeDec::from(order)).unwrap();
        app.add_schema_file(ModPath::new("shop").unwrap(), shop_file)
            .unwrap();
        app.add_dependency(ModName::new("billing").unwrap(), mid)
            .unwrap();

        let mounts: Vec<&str> = app.mounts().map(ModName::value).collect();
        assert_eq!(mounts, vec!["billing"]);
        assert_eq!(
            app.mount_package(ModNameRef::new("billing").unwrap(), "java"),
            Some("com.example.billing")
        );
        assert_eq!(
            app.mount_package(ModNameRef::new("billing").unwrap(), "go"),
            None
        );

        let direct_file: &DependencyFile =
            app.dependency_file_with_mod_path("billing.cards").unwrap();
        assert_eq!(direct_file.mount(), "billing");
        assert!(direct_file.is_direct());

        let transitive_file: &DependencyFile = app
            .dependency_file_with_mod_path("billing.core.ids")
            .unwrap();
        assert_eq!(transitive_file.mount(), "billing.core");
        assert!(!transitive_file.is_direct());

        let card_dec: &TypeDec = app
            .type_dec_with_name(QualifiedNameRef::new("billing.cards.Card").unwrap())
            .unwrap();
        let TypeDec::Struct(card_struct) = card_dec else {
            panic!("expected Card struct");
        };
        assert_eq!(
            card_struct.field_with_name("id").unwrap().type_tag(),
            &TypeTag::from(QualifiedName::new("billing.core.ids.Id").unwrap())
        );

        let card_service_dec: &TypeDec = app
            .type_dec_with_name(QualifiedNameRef::new("billing.cards.CardService").unwrap())
            .unwrap();
        let TypeDec::Service(card_service) = card_service_dec else {
            panic!("expected CardService");
        };
        assert_eq!(
            card_service
                .sub_service_with_name("ids")
                .unwrap()
                .service_name(),
            "billing.core.ids.IdService"
        );

        assert_eq!(
            app.type_mount(QualifiedNameRef::new("billing.cards.Card").unwrap()),
            Some(&ModPath::new("billing").unwrap())
        );
        assert_eq!(
            app.type_mount(QualifiedNameRef::new("billing.core.ids.Id").unwrap()),
            Some(&ModPath::new("billing.core").unwrap())
        );
        assert_eq!(
            app.type_mount(QualifiedNameRef::new("shop.Order").unwrap()),
            None
        );

        let own_names: Vec<String> = app
            .type_decs()
            .map(|(name, _): (QualifiedName, &TypeDec)| name.to_string())
            .collect();
        assert_eq!(own_names, vec!["shop.Order"]);

        let all_names: Vec<String> = app
            .all_type_decs()
            .map(|(name, _): (QualifiedName, &TypeDec)| name.to_string())
            .collect();
        assert_eq!(
            all_names,
            vec![
                "shop.Order",
                "billing.cards.Card",
                "billing.cards.CardService",
                "billing.core.ids.Id",
                "billing.core.ids.IdService",
            ]
        );
    }

    #[test]
    fn duplicate_mod_path_duplicate_mount_and_mount_conflicts() {
        let empty_dep = || {
            let project: Project = Project::default();
            // SAFETY: An empty project keeps the linked contract.
            unsafe { LinkedProject::new_unchecked(project) }
        };

        let mut schema_first: Project = Project::default();
        schema_first
            .add_schema_file(ModPath::new("core.money").unwrap(), SchemaFile::default())
            .unwrap();
        assert_eq!(
            schema_first
                .add_schema_file(ModPath::new("core.money").unwrap(), SchemaFile::default()),
            Err(TreeError::DuplicateModPath {
                mod_path: ModPath::new("core.money").unwrap(),
            })
        );
        assert_eq!(
            schema_first.add_dependency(ModName::new("core").unwrap(), empty_dep()),
            Err(TreeError::MountConflict {
                mount: ModName::new("core").unwrap(),
                mod_path: ModPath::new("core.money").unwrap(),
            })
        );

        let mut dep_first: Project = Project::default();
        dep_first
            .add_dependency(ModName::new("core").unwrap(), empty_dep())
            .unwrap();
        assert_eq!(
            dep_first.add_dependency(ModName::new("core").unwrap(), empty_dep()),
            Err(TreeError::DuplicateMount {
                mount: ModName::new("core").unwrap(),
            })
        );
        assert_eq!(
            dep_first.add_schema_file(ModPath::new("core").unwrap(), SchemaFile::default()),
            Err(TreeError::MountConflict {
                mount: ModName::new("core").unwrap(),
                mod_path: ModPath::new("core").unwrap(),
            })
        );
        assert_eq!(
            dep_first.add_schema_file(ModPath::new("core.money").unwrap(), SchemaFile::default()),
            Err(TreeError::MountConflict {
                mount: ModName::new("core").unwrap(),
                mod_path: ModPath::new("core.money").unwrap(),
            })
        );
    }
}
