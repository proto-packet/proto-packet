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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        GeneralType, Service, ServiceCall, Struct, StructField, SubService, WithTypeTag, call_name,
        field_name, mod_name, mod_path, qualified_name, type_name,
    };

    fn linked(project: Project) -> LinkedProject {
        unsafe { LinkedProject::new_unchecked(project) }
    }

    #[test]
    fn type_mount_requires_declared_type() {
        let mut dependency: Project = Project::default();
        let mut dep_file: SchemaFile = SchemaFile::default();
        dep_file
            .add_type_dec(TypeDec::from(Struct::new(type_name("Amount"))))
            .expect("the type is new");
        dependency
            .add_schema_file(mod_path("money"), dep_file)
            .expect("the mod path is new");
        let dependency: LinkedProject = linked(dependency);

        let mut project: Project = Project::default();
        let mut own_file: SchemaFile = SchemaFile::default();
        own_file
            .add_type_dec(TypeDec::from(Struct::new(type_name("Order"))))
            .expect("the type is new");
        project
            .add_schema_file(mod_path("shop"), own_file)
            .expect("the mod path is new");
        project
            .add_dependency(mod_name("core"), dependency)
            .expect("the mount is new");

        let declared: QualifiedName = qualified_name("core.money.Amount");
        let missing: QualifiedName = qualified_name("core.money.Missing");
        let own: QualifiedName = qualified_name("shop.Order");
        let unqualified: QualifiedName = qualified_name("Amount");

        assert_eq!(
            project.type_mount(declared.to_ref()),
            Some(&mod_path("core"))
        );
        assert_eq!(project.type_mount(missing.to_ref()), None);
        assert_eq!(project.type_mount(own.to_ref()), None);
        assert_eq!(project.type_mount(unqualified.to_ref()), None);
    }

    #[test]
    fn mounts_the_dependencies_of_a_dependency() {
        let mut base: Project = Project::default();
        let mut ids_file: SchemaFile = SchemaFile::default();
        let mut id_struct: Struct = Struct::new(type_name("Id"));
        id_struct
            .add_field(StructField::new(
                field_name("raw"),
                TypeTag::from(GeneralType::Uuid),
            ))
            .expect("the field is new");
        ids_file
            .add_type_dec(TypeDec::from(id_struct))
            .expect("the type is new");
        let mut id_service: Service = Service::new(type_name("IdService"));
        id_service
            .add_call(ServiceCall::new(
                call_name("next"),
                TypeTag::from(GeneralType::Boolean),
                TypeTag::from(qualified_name("ids.Id")),
            ))
            .expect("the call is new");
        ids_file
            .add_type_dec(TypeDec::from(id_service))
            .expect("the type is new");
        base.add_schema_file(mod_path("ids"), ids_file)
            .expect("the mod path is new");
        let base: LinkedProject = linked(base);

        let mut mid: Project = Project::default();
        mid.set_packages(BTreeMap::from([(
            "java".to_string(),
            "com.example.billing".to_string(),
        )]));
        mid.add_dependency(mod_name("core"), base)
            .expect("the mount is new");
        let mut cards_file: SchemaFile = SchemaFile::default();
        let mut card: Struct = Struct::new(type_name("Card"));
        card.add_field(StructField::new(
            field_name("id"),
            TypeTag::from(qualified_name("core.ids.Id")),
        ))
        .expect("the field is new");
        cards_file
            .add_type_dec(TypeDec::from(card))
            .expect("the type is new");
        let mut card_service: Service = Service::new(type_name("CardService"));
        card_service
            .add_sub_service(SubService::new(
                call_name("ids"),
                qualified_name("core.ids.IdService"),
            ))
            .expect("the sub-service is new");
        cards_file
            .add_type_dec(TypeDec::from(card_service))
            .expect("the type is new");
        mid.add_schema_file(mod_path("cards"), cards_file)
            .expect("the mod path is new");
        let mid: LinkedProject = linked(mid);

        let mut app: Project = Project::default();
        let mut shop_file: SchemaFile = SchemaFile::default();
        let mut order: Struct = Struct::new(type_name("Order"));
        order
            .add_field(StructField::new(
                field_name("card"),
                TypeTag::from(qualified_name("billing.cards.Card")),
            ))
            .expect("the field is new");
        shop_file
            .add_type_dec(TypeDec::from(order))
            .expect("the type is new");
        app.add_schema_file(mod_path("shop"), shop_file)
            .expect("the mod path is new");
        app.add_dependency(mod_name("billing"), mid)
            .expect("the mount is new");

        let mounts: Vec<&str> = app.mounts().map(ModName::value).collect();
        assert_eq!(mounts, vec!["billing"]);
        assert_eq!(
            app.mount_package(mod_name("billing").to_ref(), "java"),
            Some("com.example.billing")
        );
        assert_eq!(app.mount_package(mod_name("billing").to_ref(), "go"), None);

        let direct_file: &DependencyFile = app
            .dependency_file_with_mod_path("billing.cards")
            .expect("the file is mounted");
        assert_eq!(direct_file.mount(), "billing");
        assert!(direct_file.is_direct());

        let transitive_file: &DependencyFile = app
            .dependency_file_with_mod_path("billing.core.ids")
            .expect("the file is mounted");
        assert_eq!(transitive_file.mount(), "billing.core");
        assert!(!transitive_file.is_direct());

        let card_dec: &TypeDec = app
            .type_dec_with_name(qualified_name("billing.cards.Card").to_ref())
            .expect("the type is mounted");
        let TypeDec::Struct(card_struct) = card_dec else {
            panic!("expected Card struct");
        };
        assert_eq!(
            card_struct
                .field_with_name("id")
                .expect("the struct has the field")
                .type_tag(),
            &TypeTag::from(qualified_name("billing.core.ids.Id"))
        );

        let card_service_dec: &TypeDec = app
            .type_dec_with_name(qualified_name("billing.cards.CardService").to_ref())
            .expect("the type is mounted");
        let TypeDec::Service(card_service) = card_service_dec else {
            panic!("expected CardService");
        };
        assert_eq!(
            card_service
                .sub_service_with_name("ids")
                .expect("the service has the sub-service")
                .service_name(),
            "billing.core.ids.IdService"
        );

        assert_eq!(
            app.type_mount(qualified_name("billing.cards.Card").to_ref()),
            Some(&mod_path("billing"))
        );
        assert_eq!(
            app.type_mount(qualified_name("billing.core.ids.Id").to_ref()),
            Some(&mod_path("billing.core"))
        );
        assert_eq!(app.type_mount(qualified_name("shop.Order").to_ref()), None);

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
    fn rejects_taken_mod_paths_and_mounts() {
        let mut schema_first: Project = Project::default();
        schema_first
            .add_schema_file(mod_path("core.money"), SchemaFile::default())
            .expect("the mod path is new");
        assert_eq!(
            schema_first.add_schema_file(mod_path("core.money"), SchemaFile::default()),
            Err(TreeError::DuplicateModPath {
                mod_path: mod_path("core.money"),
            })
        );
        assert_eq!(
            schema_first.add_dependency(mod_name("core"), linked(Project::default())),
            Err(TreeError::MountConflict {
                mount: mod_name("core"),
                mod_path: mod_path("core.money"),
            })
        );

        let mut dep_first: Project = Project::default();
        dep_first
            .add_dependency(mod_name("core"), linked(Project::default()))
            .expect("the mount is new");
        assert_eq!(
            dep_first.add_dependency(mod_name("core"), linked(Project::default())),
            Err(TreeError::DuplicateMount {
                mount: mod_name("core"),
            })
        );
        assert_eq!(
            dep_first.add_schema_file(mod_path("core"), SchemaFile::default()),
            Err(TreeError::MountConflict {
                mount: mod_name("core"),
                mod_path: mod_path("core"),
            })
        );
        assert_eq!(
            dep_first.add_schema_file(mod_path("core.money"), SchemaFile::default()),
            Err(TreeError::MountConflict {
                mount: mod_name("core"),
                mod_path: mod_path("core.money"),
            })
        );
    }
}
