use crate::python::{ProjectContext, PyExpr, PythonGenerator};
use crate::{Language, ProjectLayout, ServiceClients, TypeLevels, import_aliases};
use proto_packet_tree::{
    LinkedProject, ModNameRef, ModPath, ModPathRef, QualifiedName, SchemaFile, TypeDec, TypeTag,
    WithTypeName,
};
use std::collections::BTreeMap;

/// A Python module imported by a generated module.
#[derive(Clone, Debug)]
pub(crate) struct PyImport {
    /// The root package of a dependency module, or `None` for a module of this project.
    pub(crate) package: Option<String>,

    /// The file/folder names of the module (without the dependency mount mod).
    pub(crate) names: Vec<String>,

    /// The local alias in this module. (ex: `_money`)
    pub(crate) alias: String,
}

/// The context of the module of a schema file.
#[derive(Debug)]
pub(crate) struct ModuleContext<'a> {
    generator: &'a PythonGenerator,
    context: &'a ProjectContext<'a>,
    mod_path: &'a ModPath,
    aliases: BTreeMap<String, String>,
    imports: Vec<PyImport>,
}

impl<'a> ModuleContext<'a> {
    //! Construction

    /// Creates the context of the module of the schema file with the `mod_path`.
    ///
    /// # Note
    /// - The `imported` mod paths are of the other modules whose types or clients the module uses.
    /// - An imported module is named by its last name, or by its whole path when two share it.
    pub(crate) fn new(
        generator: &'a PythonGenerator,
        context: &'a ProjectContext<'a>,
        mod_path: &'a ModPath,
        imported: &[ModPathRef<'_>],
    ) -> Self {
        let project: &LinkedProject = context.project();
        let file_names: Vec<Vec<String>> = imported
            .iter()
            .map(|mod_path: &ModPathRef<'_>| generator.mod_file_names(*mod_path))
            .collect();
        let mut aliases: BTreeMap<String, String> = BTreeMap::default();
        let mut imports: Vec<PyImport> = Vec::with_capacity(imported.len());
        let named = imported
            .iter()
            .zip(&file_names)
            .zip(import_aliases(&file_names));
        for ((mod_path, names), alias) in named {
            let alias: String = format!("_{alias}");
            aliases.insert(mod_path.value().to_string(), alias.clone());
            let (package, import_names): (Option<String>, Vec<String>) = if project
                .dependency_file_with_mod_path(mod_path.value())
                .is_some()
            {
                let mut mod_names = mod_path.mod_names();
                let mount: ModNameRef<'_> = mod_names
                    .next()
                    .expect("the schema file of a dependency is in the mod it is mounted on");
                let root: &str = project
                    .mount_package(mount, Language::Python.config_mod())
                    .expect("checked in check_names");
                let stripped: Vec<String> = mod_names
                    .map(|name: ModNameRef<'_>| generator.mod_file_name(name))
                    .collect();
                (Some(root.to_string()), stripped)
            } else {
                (None, names.clone())
            };
            imports.push(PyImport {
                package,
                names: import_names,
                alias,
            });
        }
        Self {
            generator,
            context,
            mod_path,
            aliases,
            imports,
        }
    }
}

impl<'a> ModuleContext<'a> {
    //! Properties

    /// Gets the layout of the project.
    pub(crate) fn layout(&self) -> &'a ProjectLayout {
        self.context.layout()
    }

    /// Gets the services with a client.
    pub(crate) fn clients(&self) -> &'a ServiceClients {
        self.context.clients()
    }

    /// Gets the mod path of the module.
    pub(crate) fn mod_path(&self) -> &'a ModPath {
        self.mod_path
    }

    /// Gets the schema file of the module.
    pub(crate) fn schema_file(&self) -> &'a SchemaFile {
        self.context
            .project()
            .schema_file_with_mod_path(self.mod_path.value())
            .expect("the module must be in the project")
    }

    /// Gets the imported modules of this module.
    pub(crate) fn imports(&self) -> &[PyImport] {
        self.imports.as_slice()
    }

    /// Checks if the type with the `name` is declared by a dependency.
    #[must_use]
    pub(crate) fn is_dependency(&self, name: &QualifiedName) -> bool {
        self.context.project().type_mount(name.to_ref()).is_some()
    }

    /// Gets the levels of the named type with the `name`.
    pub(crate) fn named_levels(&self, name: &QualifiedName) -> TypeLevels {
        self.context.levels().named_levels(name.to_ref())
    }

    /// Checks if the `type_tag` is an enum.
    #[must_use]
    pub(crate) fn is_enum(&self, type_tag: &TypeTag) -> bool {
        self.layout().is_enum(type_tag)
    }
}

impl ModuleContext<'_> {
    //! Levels

    /// Gets the levels of the `type_dec` of the module.
    pub(crate) fn type_dec_levels<T>(&self, type_dec: &T) -> TypeLevels
    where
        T: WithTypeName,
    {
        let name: QualifiedName =
            QualifiedName::from_parts(self.mod_path.to_ref(), type_dec.type_name());
        self.context.levels().named_levels(name.to_ref())
    }

    /// Gets the levels of a value of the `type_tag`.
    pub(crate) fn type_levels(&self, type_tag: &TypeTag) -> TypeLevels {
        self.context.levels().type_levels(type_tag)
    }
}

impl<'a> ModuleContext<'a> {
    //! Named Types

    /// Gets the type declaration with the `name`.
    pub(crate) fn type_dec(&self, name: &QualifiedName) -> &'a TypeDec {
        self.context
            .project()
            .type_dec_with_name(name.to_ref())
            .expect("the project must be linked")
    }

    /// Gets the alias of the module of the type with the `name`, or `None` for this module.
    fn alias(&self, name: &QualifiedName) -> Option<&str> {
        let mod_path: ModPathRef<'_> = name.mod_path().expect("the project must be linked");
        if mod_path.value() == self.mod_path.value() {
            None
        } else {
            let alias: Option<&String> = self.aliases.get(mod_path.value());
            Some(alias.expect("the module must be imported").as_str())
        }
    }

    /// Gets the class of the type with the `name`. (ex: `Point` or `_types.Point`)
    pub(crate) fn class_ref(&self, name: &QualifiedName) -> String {
        let class_name: String = self.generator.class_name(self.type_dec(name));
        match self.alias(name) {
            Some(alias) => format!("{alias}.{class_name}"),
            None => class_name,
        }
    }

    /// Gets the client class of the service with the `name`. (ex: `CartsClient`)
    pub(crate) fn client_ref(&self, name: &QualifiedName) -> String {
        let client_name: String = self.generator.service_client_name(self.type_dec(name));
        match self.alias(name) {
            Some(alias) => format!("{alias}.{client_name}"),
            None => client_name,
        }
    }

    /// Gets the codec of the type with the `name`. (ex: `_Point` or `_types__Point`)
    ///
    /// # Note
    /// - The codec of a type of another module is found once it is used. (see [Self::lazy_codec])
    pub(crate) fn codec_ref(&self, name: &QualifiedName) -> String {
        let class_name: String = self.generator.class_name(self.type_dec(name));
        match self.alias(name) {
            Some(alias) => format!("{alias}__{class_name}"),
            None => format!("_{class_name}"),
        }
    }

    /// Gets the code that creates the codec of the type of another module with the `name`.
    ///
    /// # Note
    /// - The codec has the size, and tells if the type is an enum or a variant, before it is found.
    pub(crate) fn lazy_codec(&self, name: &QualifiedName) -> PyExpr {
        let class: PyExpr = PyExpr::atom(format!("lambda: {}", self.class_ref(name)));
        match self.type_dec(name) {
            TypeDec::Enum(_) => PyExpr::call("pps.LazyEnum", vec![class]),
            TypeDec::Variant(_) => PyExpr::call(
                "pps.Lazy",
                vec![class, PyExpr::atom("None"), PyExpr::atom("is_variant=True")],
            ),
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Service(_) => {
                let size: Option<usize> = self.layout().fixed_size(name.to_ref());
                let size: String = size.map_or("None".to_string(), |size| size.to_string());
                PyExpr::call("pps.Lazy", vec![class, PyExpr::atom(size)])
            }
        }
    }
}
