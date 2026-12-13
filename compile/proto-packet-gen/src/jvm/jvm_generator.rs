use proto_packet_tree::{ModNameRef, ModPathRef, Service, TypeDec};
use std::path::PathBuf;

/// A form of a struct, a message or a variant, which is a type of its own.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum Form {
    /// The read-only view of the checked bytes of a value.
    Ref,

    /// The owned bytes of a value, with setters that rewrite them.
    Buf,

    /// The view of the bytes of a struct, with setters of its fixed-size fields.
    Mut,

    /// The fields of a value, which it encodes without creating the value.
    Builder,

    /// The interface of the getters, which the value, its ref & its buf share.
    View,

    /// The interface of the setters of the fixed-size fields of a struct, which its forms share.
    ViewMut,
}

impl Form {
    //! Forms

    /// Gets the forms of the `type_dec`.
    pub(crate) fn of(type_dec: &TypeDec) -> &'static [Self] {
        match type_dec {
            TypeDec::Struct(_) => &[
                Self::Ref,
                Self::Buf,
                Self::Mut,
                Self::Builder,
                Self::View,
                Self::ViewMut,
            ],
            TypeDec::Message(_) | TypeDec::Variant(_) => {
                &[Self::Ref, Self::Buf, Self::Builder, Self::View]
            }
            TypeDec::Enum(_) | TypeDec::Service(_) => &[],
        }
    }

    /// Gets the name of the form of the type with the `type_name`. (ex: `PointRef`)
    pub(crate) fn name(self, type_name: &str) -> String {
        let suffix: &str = match self {
            Self::Ref => "Ref",
            Self::Buf => "Buf",
            Self::Mut => "Mut",
            Self::Builder => "Builder",
            Self::View => "View",
            Self::ViewMut => "ViewMut",
        };
        format!("{type_name}{suffix}")
    }
}

/// A generator of a JVM language, which names packages & types the same way as the others.
pub(crate) trait JvmGenerator {
    /// The first names of the packages the generated code names in full. (ex: `java`)
    const PACKAGE_ROOTS: &'static [&'static str];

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

    /// Gets the names of the types the `type_dec` makes in its package.
    ///
    /// # Note
    /// - A service makes its interface, its class that is a runtime service & its client.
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
        let mut names: Vec<String> = Vec::default();
        if let Some(package) = self.root_package() {
            names.push(package.to_string());
        }
        for mod_name in mod_path.mod_names() {
            names.push(self.escape_keyword(mod_name.value()));
        }
        names.join(".")
    }

    /// Gets the folder of the package of the schema file with the `mod_path`.
    fn package_folder(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        self.package_name(mod_path).split('.').collect()
    }

    /// Gets the first name of the package of the schema file with the `mod_path`.
    ///
    /// # Note
    /// - A local or a member with this name would hide the package from a full type name.
    fn package_root(&self, mod_path: ModPathRef<'_>) -> String {
        match self.root_package() {
            Some(package) => package.split('.').next().unwrap_or(package).to_string(),
            None => {
                let first: Option<ModNameRef<'_>> = mod_path.mod_names().next();
                first.map_or_else(String::default, |first: ModNameRef<'_>| {
                    self.escape_keyword(first.value())
                })
            }
        }
    }
}
