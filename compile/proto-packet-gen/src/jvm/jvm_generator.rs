use crate::jvm::Form;
use crate::{GenError, Generator};
use proto_packet_tree::{
    DependencyFile, LinkedProject, ModNameRef, ModPath, ModPathRef, QualifiedName, SchemaFile,
    Service, TypeDec, WithTypeName,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A generator of a JVM language, which names packages and types the same way as the others.
pub(crate) trait JvmGenerator: Generator + Sized {
    /// The first names of the packages the generated code names in full. (ex: `java`)
    const PACKAGE_ROOTS: &'static [&'static str];

    /// The packages whose types the generated code names without an import. (ex: `java.lang`)
    const DEFAULT_PACKAGES: &'static [&'static str];

    /// The types of the default packages the generated code names in every file, one on each line.
    ///
    /// # Note
    /// - A type of another package with one of these names is named by its full name.
    const DEFAULT_TYPES: &'static str;

    /// The starts of a reference in a doc comment, which can use an import. (ex: `{@link `)
    const DOC_REFERENCES: &'static [&'static str];

    /// The characters a string literal has a `\` before.
    const ESCAPED_CHARS: &'static [char];

    /// The extension of the generated files. (ex: `java`)
    const EXTENSION: &'static str;

    /// The names of the functions of every JVM object, which the function of a call can't have.
    ///
    /// # Note
    /// - Some are final, so a function with the same parameters can't have another result.
    /// - A function of a call with one of these names gets a trailing `_`.
    const OBJECT_FUNCTION_NAMES: &'static [&'static str] = &[
        "clone",
        "equals",
        "finalize",
        "getClass",
        "hashCode",
        "notify",
        "notifyAll",
        "toString",
        "wait",
    ];

    /// The type parameter of the context of a service. (ex: `Greeter<C>`)
    ///
    /// # Note
    /// - It hides the types of its name, so the files of a service name them by their full names.
    const CONTEXT: &'static str = "C";

    /// Gets the root package of the generated code. (ex: `com.example.model`)
    fn root_package(&self) -> Option<&str>;

    /// Gets the `name` with a trailing `_` if it is a keyword.
    fn escape_keyword(&self, name: &str) -> String;

    /// Gets the name of the `type_dec` in the language.
    fn type_dec_name(&self, type_dec: &TypeDec) -> String;

    /// Gets the name of the class of the `service` that is a runtime service. (ex: `GreeterService`)
    fn service_class_name(&self, service: &Service) -> String;

    /// Gets the name of the client of the `service`. (ex: `GreeterClient`)
    fn service_client_name(&self, service: &Service) -> String;

    /// Gets the name of the function of a client that makes a call without blocking, from the
    /// `name` of the call in camel case. (ex: `greetAsync`)
    ///
    /// # Note
    /// - A language whose clients have no such function has none.
    fn async_call_name(&self, _name: &str) -> Option<String> {
        None
    }

    /// Gets the names of the types the `type_dec` makes in its package.
    ///
    /// # Note
    /// - A service makes its interface, its class that is a runtime service and its client.
    /// - The name of the client is taken even when a service without calls has no client.
    /// - A struct, a message or a variant makes its forms. (ex: `PointRef`)
    fn type_dec_names(&self, type_dec: &TypeDec) -> Vec<String> {
        let name: String = self.type_dec_name(type_dec);
        let mut names: Vec<String> = vec![name.clone()];
        if let TypeDec::Service(service) = type_dec {
            names.push(self.service_class_name(service));
            names.push(self.service_client_name(service));
        }
        for form in Form::of(type_dec) {
            names.push(form.name(name.as_str()));
        }
        names
    }

    /// Gets the name of the file of the type with the `type_name`. (ex: `Point.java`)
    fn type_file_name(&self, type_name: &str) -> String {
        format!("{type_name}.{}", Self::EXTENSION)
    }

    /// Gets the paths of the files of the `type_dec` of the schema file with the `mod_path`.
    fn type_dec_paths(&self, mod_path: ModPathRef<'_>, type_dec: &TypeDec) -> Vec<PathBuf> {
        let folder: PathBuf = self.package_folder(mod_path);
        self.type_dec_names(type_dec)
            .iter()
            .map(|name: &String| folder.join(self.type_file_name(name)))
            .collect()
    }

    /// Gets the package of the schema file with the `mod_path`.
    ///
    /// # Note
    /// - The package is the mod path, under the root package if there is one.
    /// - A mod name that is a keyword gets a trailing `_`.
    fn package_name(&self, mod_path: ModPathRef<'_>) -> String {
        self.package_of_mods(self.root_package(), mod_path.mod_names())
    }

    /// Gets the package of the `mod_names`, under the `root` package if there is one.
    fn package_of_mods<'a, I>(&self, root: Option<&str>, mod_names: I) -> String
    where
        I: Iterator<Item = ModNameRef<'a>>,
    {
        let mod_names = mod_names.map(|name: ModNameRef<'_>| self.escape_keyword(name.value()));
        let names: Vec<String> = root
            .map(str::to_string)
            .into_iter()
            .chain(mod_names)
            .collect();
        names.join(".")
    }

    /// Gets the folder of the package of the schema file with the `mod_path`.
    fn package_folder(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        self.package_name(mod_path).split('.').collect()
    }

    /// Gets the package of the schema file of a dependency with the `mod_path` in the `project`.
    ///
    /// # Note
    /// - The first mod is the one the dependency is mounted on, which isn't in its own code.
    ///
    /// # Errors
    /// Returns an error if the config file of the dependency has no package in the language.
    fn dependency_package(
        &self,
        project: &LinkedProject,
        mod_path: &ModPath,
    ) -> Result<String, GenError> {
        let mut mod_names = mod_path.mod_names();
        let mount: ModNameRef<'_> = mod_names
            .next()
            .expect("the schema file of a dependency is in the mod it is mounted on");
        let root: &str = project
            .mount_package(mount, self.language().config_mod())
            .ok_or_else(|| GenError::MissingPackage {
                language: self.language(),
                mount: ModPath::from(mount),
            })?;
        Ok(self.package_of_mods(Some(root), mod_names))
    }

    /// Checks that no type of the `project` makes the full name of a type of a dependency.
    ///
    /// # Note
    /// - The code of the project would use its own type for the one of the dependency.
    fn check_dependency_types(&self, project: &LinkedProject) -> Result<(), GenError> {
        let mut dependency_types: BTreeMap<String, QualifiedName> = BTreeMap::default();
        for (mod_path, file) in self.direct_dependency_files(project) {
            let package: String = self.dependency_package(project, mod_path)?;
            for (name, type_dec) in self.full_names(package.as_str(), file) {
                let type_name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                dependency_types.insert(name, type_name);
            }
        }
        for (mod_path, file) in project.schema_files() {
            let package: String = self.package_name(mod_path.to_ref());
            for (name, type_dec) in self.full_names(package.as_str(), file) {
                if let Some(dependency_type) = dependency_types.remove(name.as_str()) {
                    return Err(GenError::DependencyTypeConflict {
                        language: self.language(),
                        mod_path: mod_path.clone(),
                        type_name: type_dec.type_name().into(),
                        dependency_type,
                        name,
                    });
                }
            }
        }
        Ok(())
    }

    /// Gets the schema files of the dependencies whose types the `project` can name.
    fn direct_dependency_files<'a>(
        &self,
        project: &'a LinkedProject,
    ) -> impl Iterator<Item = (&'a ModPath, &'a SchemaFile)> {
        project
            .dependency_files()
            .filter(|(_, file): &(&ModPath, &DependencyFile)| file.is_direct())
            .map(|(mod_path, file): (&ModPath, &DependencyFile)| (mod_path, file.schema_file()))
    }

    /// Gets the full name of each type the types of the `schema_file` make in the `package`.
    fn full_names<'a>(
        &self,
        package: &str,
        schema_file: &'a SchemaFile,
    ) -> Vec<(String, &'a TypeDec)> {
        schema_file
            .type_decs()
            .iter()
            .flat_map(|type_dec: &TypeDec| {
                self.type_dec_names(type_dec)
                    .into_iter()
                    .map(move |name: String| (format!("{package}.{name}"), type_dec))
            })
            .collect()
    }

    /// Gets the string literal of the `text`.
    fn string_literal(&self, text: &str) -> String {
        let mut literal: String = String::with_capacity(text.len() + 2);
        literal.push('"');
        for c in text.chars() {
            match c {
                c if Self::ESCAPED_CHARS.contains(&c) => literal.extend(['\\', c]),
                c if c.is_ascii_graphic() || c == ' ' => literal.push(c),
                c => {
                    let mut units: [u16; 2] = [0; 2];
                    for unit in c.encode_utf16(&mut units) {
                        literal.push_str(format!("\\u{unit:04x}").as_str());
                    }
                }
            }
        }
        literal.push('"');
        literal
    }
}
