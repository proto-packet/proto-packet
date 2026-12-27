#[cfg(feature = "c")]
use crate::c::CGenerator;
#[cfg(feature = "cpp")]
use crate::cpp::CppGenerator;
#[cfg(feature = "csharp")]
use crate::csharp::CSharpGenerator;
#[cfg(feature = "go")]
use crate::go::GoGenerator;
#[cfg(feature = "java")]
use crate::java::JavaGenerator;
#[cfg(feature = "javascript")]
use crate::javascript::JavaScriptGenerator;
#[cfg(feature = "kotlin")]
use crate::kotlin::KotlinGenerator;
#[cfg(feature = "python")]
use crate::python::PythonGenerator;
#[cfg(feature = "typescript")]
use crate::typescript::TypeScriptGenerator;
use proto_packet_tree::{
    ConfigValue, WithCallName, WithCaseName, WithConfig, WithFieldName, WithTypeName,
};
use std::fmt::{Display, Formatter};

/// A language of generated code.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub enum Language {
    /// C.
    C,

    /// C++.
    Cpp,

    /// C#.
    CSharp,

    /// Go.
    Go,

    /// Java.
    Java,

    /// JavaScript.
    JavaScript,

    /// Kotlin.
    Kotlin,

    /// Python.
    Python,

    /// Rust.
    Rust,

    /// TypeScript.
    TypeScript,
}

impl Language {
    //! Constants

    /// Every language, in the order of their config mods.
    pub const ALL: [Self; 10] = [
        Self::C,
        Self::Cpp,
        Self::CSharp,
        Self::Go,
        Self::Java,
        Self::JavaScript,
        Self::Kotlin,
        Self::Python,
        Self::Rust,
        Self::TypeScript,
    ];
}

impl Language {
    //! Properties

    /// Gets the name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cpp => "C++",
            Self::CSharp => "C#",
            Self::Go => "Go",
            Self::Java => "Java",
            Self::JavaScript => "JavaScript",
            Self::Kotlin => "Kotlin",
            Self::Python => "Python",
            Self::Rust => "Rust",
            Self::TypeScript => "TypeScript",
        }
    }

    /// Gets the mod of the config names of the language, which is also its name in the CLI.
    ///
    /// # Note
    /// - A config of the mod is read by the generator of the language. (ex: `java.name`)
    pub const fn config_mod(self) -> &'static str {
        match self {
            Self::C => "c",
            Self::Cpp => "cpp",
            Self::CSharp => "csharp",
            Self::Go => "go",
            Self::Java => "java",
            Self::JavaScript => "javascript",
            Self::Kotlin => "kotlin",
            Self::Python => "python",
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
        }
    }

    /// Gets the config mods of every language.
    pub fn config_mods() -> Vec<&'static str> {
        Self::ALL
            .iter()
            .map(|language: &Self| language.config_mod())
            .collect()
    }

    /// Gets the config name that renames an element in the code of the language.
    ///
    /// # Note
    /// - The config value is the new name, with the rules of the name it replaces.
    pub const fn name_config(self) -> &'static str {
        match self {
            Self::C => "c.name",
            Self::Cpp => "cpp.name",
            Self::CSharp => "csharp.name",
            Self::Go => "go.name",
            Self::Java => "java.name",
            Self::JavaScript => "javascript.name",
            Self::Kotlin => "kotlin.name",
            Self::Python => "python.name",
            Self::Rust => "rust.name",
            Self::TypeScript => "typescript.name",
        }
    }
}

impl Language {
    //! Packages

    /// Checks if the generated code has a package.
    ///
    /// # Note
    /// - It is the root package in Java and Kotlin, and the root namespace in C# and C++.
    /// - It is the prefix of the names in C.
    /// - It is the import path of the target folder in Go and Python, and its npm package in
    ///   JavaScript and TypeScript.
    #[must_use]
    pub const fn has_package(self) -> bool {
        !matches!(self, Self::Rust)
    }

    /// Checks that the `package` is valid. Returns the rule it breaks otherwise.
    ///
    /// # Note
    /// - The package of a language whose feature is off only can't be empty.
    pub fn check_package(self, package: &str) -> Result<(), &'static str> {
        let (is_valid, rule): (bool, &'static str) = match self {
            #[cfg(feature = "c")]
            Self::C => (
                CGenerator::is_package(package),
                "it isn't a valid C identifier prefix",
            ),
            #[cfg(feature = "cpp")]
            Self::Cpp => (
                CppGenerator::is_namespace(package),
                "it isn't a namespace of identifiers C++ doesn't reserve",
            ),
            #[cfg(feature = "csharp")]
            Self::CSharp => (
                CSharpGenerator::is_namespace(package),
                "it isn't a valid C# namespace",
            ),
            #[cfg(feature = "go")]
            Self::Go => (
                GoGenerator::is_import_path(package),
                "it isn't a valid Go import path",
            ),
            #[cfg(feature = "java")]
            Self::Java => (
                JavaGenerator::is_package(package),
                "it isn't a valid Java package",
            ),
            #[cfg(feature = "javascript")]
            Self::JavaScript => (
                JavaScriptGenerator::is_package(package),
                "it isn't a valid npm package name",
            ),
            #[cfg(feature = "kotlin")]
            Self::Kotlin => (
                KotlinGenerator::is_package(package),
                "it isn't a valid Kotlin package",
            ),
            #[cfg(feature = "python")]
            Self::Python => (
                PythonGenerator::is_package(package),
                "it isn't a valid Python package",
            ),
            #[cfg(feature = "typescript")]
            Self::TypeScript => (
                TypeScriptGenerator::is_package(package),
                "it isn't a valid npm package name",
            ),
            Self::Rust => (false, "the language has no packages"),
            #[cfg(not(feature = "default"))]
            _ => (!package.is_empty(), "it is empty"),
        };
        if is_valid { Ok(()) } else { Err(rule) }
    }
}

impl Language {
    //! Element Names

    /// Gets the name in the code of the language of the `element` with the schema `name`.
    ///
    /// # Note
    /// - The [Self::name_config] of the `element` replaces the `name`.
    pub fn element_name<'a, E>(self, element: &'a E, name: &'a str) -> &'a str
    where
        E: WithConfig,
    {
        element
            .config()
            .value_with_name(self.name_config())
            .and_then(ConfigValue::as_str)
            .unwrap_or(name)
    }

    /// Gets the name in the code of the language of the type `type_dec`, before it is converted.
    ///
    /// # Note
    /// - It is the [Self::name_config] of the `type_dec`, or its name in the schema.
    /// - A generator makes its name from a rename the way it makes it from a name in the schema.
    pub fn type_name<T>(self, type_dec: &T) -> &str
    where
        T: WithConfig + WithTypeName,
    {
        self.element_name(type_dec, type_dec.type_name().value())
    }

    /// Gets the name in the code of the language of the `field`, before it is converted.
    ///
    /// # Note
    /// - It is the [Self::name_config] of the `field`, or its name in the schema.
    pub fn field_name<F>(self, field: &F) -> &str
    where
        F: WithConfig + WithFieldName,
    {
        self.element_name(field, field.field_name().value())
    }

    /// Gets the name in the code of the language of the `case`, before it is converted.
    ///
    /// # Note
    /// - It is the [Self::name_config] of the `case`, or its name in the schema.
    pub fn case_name<C>(self, case: &C) -> &str
    where
        C: WithConfig + WithCaseName,
    {
        self.element_name(case, case.case_name().value())
    }

    /// Gets the name in the code of the language of the `call` or the sub-service, before it is
    /// converted.
    ///
    /// # Note
    /// - It is the [Self::name_config] of the `call`, or its name in the schema.
    pub fn call_name<C>(self, call: &C) -> &str
    where
        C: WithConfig + WithCallName,
    {
        self.element_name(call, call.call_name().value())
    }
}

impl Language {
    //! Parse

    /// Gets the language with the `config_mod`. (see [Self::config_mod])
    pub fn from_config_mod(config_mod: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language: &Self| language.config_mod() == config_mod)
    }
}

impl Display for Language {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
