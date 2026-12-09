use crate::cpp::CppGenerator;
use crate::{escape, is_c_family_reserved, is_listed, mod_folder};
use proto_packet_tree::{
    ModNameRef, ModPathRef, ServiceCall, WithCaseName, WithConfig, WithFieldName,
};
use std::path::PathBuf;

impl CppGenerator {
    //! Constants

    /// The names only C++ code can't have, beside the names neither C nor C++ code can have.
    ///
    /// # Note
    /// - They are the identifiers with a special meaning in some places. (ex: `override`)
    /// - They are the namespaces the generated code uses. (ex: `std`)
    const RESERVED: &str = include_str!("reserved.txt");

    /// The name of the member of a message with its unknown fields.
    pub(crate) const UNKNOWN_FIELDS: &str = "unknown_fields";
}

impl CppGenerator {
    //! Identifiers

    /// Gets the C++ identifier of the `name`.
    ///
    /// # Note
    /// - A reserved name gets a trailing underscore. (ex: `new_`)
    pub(crate) fn ident(&self, name: &str) -> String {
        escape(
            name,
            is_c_family_reserved(name) || is_listed(Self::RESERVED, name),
        )
    }

    /// Gets the C++ identifier of the field of a struct.
    pub(crate) fn field_ident<F>(&self, field: &F) -> String
    where
        F: WithConfig + WithFieldName,
    {
        self.ident(Self::LANGUAGE.field_name(field))
    }

    /// Gets the C++ identifier of the field of a message.
    ///
    /// # Note
    /// - A field named like the member with the unknown fields gets a trailing underscore.
    pub(crate) fn message_field_ident<F>(&self, field: &F) -> String
    where
        F: WithConfig + WithFieldName,
    {
        let ident: String = self.field_ident(field);
        escape(ident.as_str(), ident == Self::UNKNOWN_FIELDS)
    }

    /// Gets the C++ identifier of the case of an enum or a variant.
    pub(crate) fn case_ident<C>(&self, case: &C) -> String
    where
        C: WithConfig + WithCaseName,
    {
        self.ident(Self::LANGUAGE.case_name(case))
    }

    /// Gets the C++ identifier of the function of the `call` of a service.
    pub(crate) fn call_ident(&self, call: &ServiceCall) -> String {
        self.ident(Self::LANGUAGE.call_name(call))
    }

    /// Gets the C++ name of the dispatcher of the service with the C++ `name`. (ex: `GreeterService`)
    pub(crate) fn dispatcher_name(&self, name: &str) -> String {
        format!("{name}Service")
    }
}

impl CppGenerator {
    //! Namespaces

    /// Gets the namespace of the module with the `mod_path`. (ex: `app::model::shapes`)
    ///
    /// # Note
    /// - The package is the root namespace.
    pub(crate) fn namespace(&self, mod_path: ModPathRef<'_>) -> String {
        let mods: Vec<String> = mod_path
            .mod_names()
            .map(|mod_name: ModNameRef<'_>| self.ident(mod_name.value()))
            .collect();
        match self.package() {
            Some(package) => format!("{package}::{}", mods.join("::")),
            None => mods.join("::"),
        }
    }
}

impl CppGenerator {
    //! Files

    /// Gets the folder of the module with the `mod_path`, within the target folder.
    pub(crate) fn mod_folder(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        mod_folder(mod_path, |mod_name: ModNameRef<'_>| mod_name.value())
    }
}
