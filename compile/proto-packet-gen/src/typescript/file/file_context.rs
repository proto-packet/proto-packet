use crate::typescript::ScriptGenerator;
use crate::{ProjectLayout, ServiceClients, StructDependencies, pascal_case, value_type_decs};
use proto_packet_tree::{
    LinkedProject, ModPathRef, QualifiedName, QualifiedNameRef, SchemaFile, TypeDec, TypeTag,
    WithTypeName,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The context of the code of a schema file, while it is generated.
///
/// # Note
/// - It holds the names of the module, with those of its imports and its codecs.
/// - The names of its types include the interface, the class and the client of each service, and
///   the forms.
/// - An imported type has its own name, or its mod path and its name when that is taken.
#[must_use]
#[derive(Debug)]
pub(crate) struct FileContext<'a> {
    pub(super) generator: &'a ScriptGenerator,
    pub(super) project: &'a LinkedProject,
    pub(super) layout: &'a ProjectLayout,
    pub(super) dependencies: &'a StructDependencies,
    pub(super) clients: &'a ServiceClients,
    pub(super) mod_path: ModPathRef<'a>,
    pub(super) schema_file: &'a SchemaFile,
    pub(super) local_names: BTreeMap<&'a str, String>,
    pub(super) names: BTreeSet<String>,
    pub(super) imports: BTreeMap<String, BTreeMap<String, Import>>,
    pub(super) import_names: BTreeMap<String, String>,
    pub(super) dependency_checks: BTreeSet<QualifiedName>,
    pub(super) codecs: Vec<(String, &'static str, Vec<String>)>,
    pub(super) codec_names: HashMap<TypeTag, String>,
}

/// A name imported from another module.
#[derive(Clone, Debug)]
pub(crate) struct Import {
    /// The name in this module.
    pub(super) alias: String,

    /// Whether its value is used in the code file.
    pub(super) is_value: bool,

    /// Whether its type is used in a typed code or declaration file.
    pub(super) is_type: bool,
}

impl<'a> FileContext<'a> {
    //! Construction

    /// Creates a new context of the `schema_file` with the `mod_path` in the `project`.
    pub(crate) fn new(
        generator: &'a ScriptGenerator,
        project: &'a LinkedProject,
        layout: &'a ProjectLayout,
        dependencies: &'a StructDependencies,
        clients: &'a ServiceClients,
        mod_path: ModPathRef<'a>,
        schema_file: &'a SchemaFile,
    ) -> Self {
        let local_names: BTreeMap<&'a str, String> = value_type_decs(schema_file)
            .map(|type_dec: &TypeDec| (type_dec.type_name().value(), generator.type_name(type_dec)))
            .collect();
        let names: BTreeSet<String> = schema_file
            .type_decs()
            .iter()
            .flat_map(|type_dec: &TypeDec| generator.type_dec_names(type_dec))
            .collect();
        Self {
            generator,
            project,
            layout,
            dependencies,
            clients,
            mod_path,
            schema_file,
            local_names,
            names,
            imports: BTreeMap::default(),
            import_names: BTreeMap::default(),
            dependency_checks: BTreeSet::default(),
            codecs: Vec::default(),
            codec_names: HashMap::default(),
        }
    }
}

impl<'a> FileContext<'a> {
    //! Properties

    /// Gets the generator.
    pub(crate) const fn generator(&self) -> &'a ScriptGenerator {
        self.generator
    }

    /// Gets the layout of the project.
    pub(crate) const fn layout(&self) -> &'a ProjectLayout {
        self.layout
    }

    /// Gets the services with a client.
    pub(crate) const fn clients(&self) -> &'a ServiceClients {
        self.clients
    }

    /// Gets the mod path of the schema file.
    pub(crate) const fn mod_path(&self) -> ModPathRef<'a> {
        self.mod_path
    }
}

impl FileContext<'_> {
    //! Names

    /// Gets the name in this module of the type with the `name`, and imports it from another.
    ///
    /// # Note
    /// - A linked name has a mod path and a type, so a name without either is taken as it is.
    pub(crate) fn named(&mut self, name: QualifiedNameRef<'_>) -> String {
        self.named_with_usage(name, true, true)
    }

    /// Gets the name in this module of the type with the `name`, and imports only its type.
    ///
    /// # Note
    /// - Used for the JSON types, which have no values.
    pub(crate) fn named_type(&mut self, name: QualifiedNameRef<'_>) -> String {
        self.named_with_usage(name, false, true)
    }

    /// Gets the name in this module of the type with the `name` for a value-only check.
    ///
    /// # Note
    /// - Used for dependency layout checks, which don't appear in declaration files.
    pub(crate) fn named_value(&mut self, name: QualifiedNameRef<'_>) -> String {
        self.named_with_usage(name, true, false)
    }

    /// Gets the name in this module of the type with the `name`, marking value and type usage.
    fn named_with_usage(
        &mut self,
        name: QualifiedNameRef<'_>,
        is_value: bool,
        is_type: bool,
    ) -> String {
        let type_name: &str = name.type_name().value();
        let Some(mod_path) = name.mod_path() else {
            return type_name.to_string();
        };
        if mod_path.value() == self.mod_path.value() {
            return self
                .local_names
                .get(type_name)
                .cloned()
                .unwrap_or_else(|| type_name.to_string());
        }
        if self.project.type_mount(name).is_some() {
            self.dependency_checks.insert(name.into());
        }
        let type_name: String = match self.project.type_dec_with_name(name) {
            Some(type_dec) => self.generator.type_name(type_dec),
            None => type_name.to_string(),
        };
        let path: String = self
            .generator
            .module_import_path(self.project, self.mod_path, mod_path);
        self.import_symbol(name.value(), path, mod_path, type_name, is_value, is_type)
    }

    /// Gets the name in this module of the form with the `suffix` of the type with the `name`.
    ///
    /// # Note
    /// - The form of a type of another module is imported for its type only. (ex: `PointRef`)
    pub(crate) fn named_form(&mut self, name: QualifiedNameRef<'_>, suffix: &str) -> String {
        let form_name: String = match self.project.type_dec_with_name(name) {
            Some(type_dec) => self.generator.form_name(type_dec, suffix),
            None => format!("{}{suffix}", name.type_name().value()),
        };
        let Some(mod_path) = name.mod_path() else {
            return form_name;
        };
        if mod_path.value() == self.mod_path.value() {
            return form_name;
        }
        let key: String = format!("{}#{suffix}", name.value());
        let path: String = self
            .generator
            .module_import_path(self.project, self.mod_path, mod_path);
        self.import_symbol(key.as_str(), path, mod_path, form_name, false, true)
    }

    /// Gets the name in this module of the client of the service with the `name`.
    ///
    /// # Note
    /// - The client of a service of another module is imported.
    pub(crate) fn named_client(&mut self, name: QualifiedNameRef<'_>) -> String {
        let client_name: String = match self.project.type_dec_with_name(name) {
            Some(type_dec) => self.generator.service_client_name(type_dec),
            None => format!("{}Client", name.type_name().value()),
        };
        let Some(mod_path) = name.mod_path() else {
            return client_name;
        };
        if mod_path.value() == self.mod_path.value() {
            return client_name;
        }
        let key: String = format!("{}#Client", name.value());
        let path: String = self
            .generator
            .module_import_path(self.project, self.mod_path, mod_path);
        self.import_symbol(key.as_str(), path, mod_path, client_name, true, true)
    }

    /// Imports the `exported` name from `path`, recording whether its value and type are used.
    fn import_symbol(
        &mut self,
        key: &str,
        path: String,
        mod_path: ModPathRef<'_>,
        exported: String,
        is_value: bool,
        is_type: bool,
    ) -> String {
        if let Some(imported) = self.import_names.get(key) {
            if let Some(import) = self
                .imports
                .get_mut(path.as_str())
                .and_then(|names| names.get_mut(exported.as_str()))
            {
                import.is_value |= is_value;
                import.is_type |= is_type;
            }
            return imported.clone();
        }
        let alias: String = self.import_alias(mod_path, exported.as_str());
        let import: Import = Import {
            alias: alias.clone(),
            is_value,
            is_type,
        };
        self.imports
            .entry(path)
            .or_default()
            .insert(exported, import);
        self.import_names.insert(key.to_string(), alias.clone());
        alias
    }

    /// Gets the name of the imported type with the `type_name` from the module with the `mod_path`.
    ///
    /// # Note
    /// - The name is the type name, or the mod path and the type name in Pascal case if it's taken.
    fn import_alias(&mut self, mod_path: ModPathRef<'_>, type_name: &str) -> String {
        let mut alias: String = type_name.to_string();
        if self.names.contains(alias.as_str()) {
            alias = format!(
                "{}{type_name}",
                pascal_case(&mod_path.value().replace('.', "_"))
            );
        }
        let base: String = alias.clone();
        let mut index: usize = 2;
        while self.names.contains(alias.as_str()) {
            alias = format!("{base}{index}");
            index += 1;
        }
        self.names.insert(alias.clone());
        alias
    }
}
