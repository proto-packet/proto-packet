use crate::jvm::{Form, JvmContext, JvmGenerator, NamedType, UsedNames};
use crate::{escape, is_listed};
use proto_packet_tree::QualifiedName;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

/// The generated file of a type, which imports the types its code names.
///
/// # Note
/// - A type is named by its simple name when the name is free in the file, and imported if needed.
/// - A name is free unless a nested type, a type of the package or another named type has it.
/// - A type of a default package, like `kotlin.collections`, is named without an import.
/// - Any other type is named by its full name.
pub(crate) struct JvmFile<'a> {
    /// The context of the project.
    context: &'a JvmContext,

    /// The package.
    package: String,

    /// The name of the type of the file.
    type_name: String,

    /// The names of the nested types, which hide the types with the same names.
    nested: BTreeSet<String>,

    /// The full names of the types of other packages named by their simple names.
    simple_names: RefCell<BTreeMap<String, String>>,

    /// Whether the code of the file names a deprecated type of another file.
    uses_deprecated: Cell<bool>,

    /// The packages whose types are named without an import.
    default_packages: &'static [&'static str],

    /// The types of the default packages the code names in every file, one on each line.
    default_types: &'static str,

    /// The starts of a reference in a doc comment.
    doc_references: &'static [&'static str],
}

impl<'a> JvmFile<'a> {
    //! Construction

    /// Creates the [JvmFile].
    pub(crate) fn new<G>(context: &'a JvmContext, package: String, type_name: String) -> Self
    where
        G: JvmGenerator,
    {
        Self {
            context,
            package,
            type_name,
            nested: BTreeSet::default(),
            simple_names: RefCell::default(),
            uses_deprecated: Cell::default(),
            default_packages: G::DEFAULT_PACKAGES,
            default_types: G::DEFAULT_TYPES,
            doc_references: G::DOC_REFERENCES,
        }
    }

    /// Adds the `name` of a nested type.
    pub(crate) fn add_nested(&mut self, name: &str) {
        self.nested.insert(name.to_string());
    }
}

impl JvmFile<'_> {
    //! Constants

    /// The runtime package.
    const RUNTIME: &'static str = "io.github.protopacket";
}

impl JvmFile<'_> {
    //! Properties

    /// Gets the context of the project.
    pub(crate) const fn context(&self) -> &JvmContext {
        self.context
    }

    /// Gets the package.
    pub(crate) fn package(&self) -> &str {
        self.package.as_str()
    }

    /// Gets the name of the type of the file.
    pub(crate) fn type_name(&self) -> &str {
        self.type_name.as_str()
    }

    /// Gets the full names of the types the `code` imports, in order.
    pub(crate) fn imports(&self, code: &str) -> Vec<String> {
        let used: UsedNames = UsedNames::new(code, self.doc_references);
        let mut imports: Vec<String> = self
            .simple_names
            .borrow()
            .iter()
            .filter(|(simple, full): &(&String, &String)| {
                used.contains(simple) && !self.default_packages.contains(&Self::package_of(full))
            })
            .map(|(_, full): (&String, &String)| full.clone())
            .collect();
        imports.sort();
        imports
    }

    /// Checks if the code of the file names a deprecated type of another file.
    pub(crate) fn uses_deprecated(&self) -> bool {
        self.uses_deprecated.get()
    }

    /// Gets the package of the type with the `full` name.
    fn package_of(full: &str) -> &str {
        full.rsplit_once('.').map_or("", |(package, _)| package)
    }
}

impl JvmFile<'_> {
    //! Names

    /// Gets the name the code of the file uses for the type with the `full` name.
    pub(crate) fn name(&self, full: &str) -> String {
        let (package, simple): (&str, &str) = full.rsplit_once('.').unwrap_or(("", full));
        if self.nested.contains(simple) {
            return full.to_string();
        }
        if simple == self.type_name {
            return if package == self.package {
                simple.to_string()
            } else {
                full.to_string()
            };
        }
        if package == self.package {
            return simple.to_string();
        }
        let mut simple_names: std::cell::RefMut<'_, BTreeMap<String, String>> =
            self.simple_names.borrow_mut();
        if let Some(named) = simple_names.get(simple) {
            return if named == full {
                simple.to_string()
            } else {
                full.to_string()
            };
        }
        let is_hidden: bool = self.context.has_package_type(self.package.as_str(), simple)
            || (is_listed(self.default_types, simple) && !self.default_packages.contains(&package));
        if is_hidden {
            full.to_string()
        } else {
            simple_names.insert(simple.to_string(), full.to_string());
            simple.to_string()
        }
    }

    /// Gets the name the code of the file uses for the project type with the `name`.
    pub(crate) fn named(&self, name: &QualifiedName) -> String {
        let named: &NamedType = self.context.named(name);
        let is_other: bool = named.package != self.package || named.name != self.type_name;
        if named.is_deprecated && is_other {
            self.uses_deprecated.set(true);
        }
        self.name(named.full_name().as_str())
    }

    /// Gets the name the code of the file uses for the `form` of the project type with the `name`.
    pub(crate) fn form(&self, name: &QualifiedName, form: Form) -> String {
        let named: &NamedType = self.context.named(name);
        if named.is_deprecated {
            self.uses_deprecated.set(true);
        }
        self.name(format!("{}.{}", named.package, form.name(named.name.as_str())).as_str())
    }

    /// Gets the name the code of the file uses for the client of the service with the `name`.
    ///
    /// # Panics
    /// Panics if the type with the `name` isn't a service.
    pub(crate) fn client(&self, name: &QualifiedName) -> String {
        let named: &NamedType = self.context.named(name);
        if named.is_deprecated {
            self.uses_deprecated.set(true);
        }
        let client_name: &str = named
            .client_name
            .as_deref()
            .expect("a sub-service of a linked project is a service");
        self.name(format!("{}.{client_name}", named.package).as_str())
    }

    /// Gets the name of the runtime type with the `path` from the runtime package.
    pub(crate) fn rt(&self, path: &str) -> String {
        self.name(format!("{}.{path}", Self::RUNTIME).as_str())
    }

    /// Gets the name of the type with the `name` in the `kotlin` package. (ex: `Int`)
    pub(crate) fn kt(&self, name: &str) -> String {
        self.name(format!("kotlin.{name}").as_str())
    }

    /// Gets the name of the type with the `name` in `java.util`.
    pub(crate) fn util(&self, name: &str) -> String {
        self.name(format!("java.util.{name}").as_str())
    }

    /// Gets the name of a local, a parameter or a member, which mustn't hide a package.
    pub(crate) fn local(&self, name: &str) -> String {
        escape(name, self.context.is_package_root(name))
    }
}
