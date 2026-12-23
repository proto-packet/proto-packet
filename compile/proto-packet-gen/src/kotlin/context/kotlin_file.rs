use crate::escape;
use crate::jvm::{Form, JvmContext, NamedType};
use crate::kotlin::KotlinGenerator;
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
pub(crate) struct KotlinFile<'a> {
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
}

impl<'a> KotlinFile<'a> {
    //! Construction

    /// Creates the file of the type with the `type_name` in the `package`.
    pub(crate) fn new(context: &'a JvmContext, package: String, type_name: String) -> Self {
        Self {
            context,
            package,
            type_name,
            nested: BTreeSet::default(),
            simple_names: RefCell::default(),
            uses_deprecated: Cell::default(),
        }
    }

    /// Adds the `name` of a nested type.
    pub(crate) fn add_nested(&mut self, name: &str) {
        self.nested.insert(name.to_string());
    }
}

impl KotlinFile<'_> {
    //! Constants

    /// The packages Kotlin imports in every file.
    const DEFAULT_PACKAGES: &'static [&'static str] = &[
        "java.lang",
        "kotlin",
        "kotlin.collections",
        "kotlin.jvm",
        "kotlin.text",
    ];
}

impl KotlinFile<'_> {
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

    /// Gets the full names of the imported types, in order.
    pub(crate) fn imports(&self) -> Vec<String> {
        let mut imports: Vec<String> = self
            .simple_names
            .borrow()
            .values()
            .filter(|full: &&String| !Self::DEFAULT_PACKAGES.contains(&Self::package_of(full)))
            .cloned()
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

impl KotlinFile<'_> {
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
        if self.context.has_package_type(self.package.as_str(), simple) {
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

    /// Gets the name of the runtime type with the `path` from the runtime package.
    pub(crate) fn rt(&self, path: &str) -> String {
        self.name(format!("{}.{path}", KotlinGenerator::RUNTIME).as_str())
    }

    /// Gets the name of the Kotlin type with the `name` in the `kotlin` package. (ex: `Int`)
    pub(crate) fn kt(&self, name: &str) -> String {
        self.name(format!("kotlin.{name}").as_str())
    }

    /// Gets the name of the type with the `name` in `java.util`.
    pub(crate) fn util(&self, name: &str) -> String {
        self.name(format!("java.util.{name}").as_str())
    }

    /// Gets the name of a local, a parameter or a property, which mustn't hide a package.
    pub(crate) fn local(&self, name: &str) -> String {
        escape(name, self.context.is_package_root(name))
    }
}
