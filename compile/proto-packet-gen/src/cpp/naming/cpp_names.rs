use crate::cpp::CppGenerator;
use crate::{escape, is_c_family_reserved, is_listed, snake_case};
use proto_packet_tree::{
    ModNameRef, ModPathRef, TypeTag, WithCallName, WithCaseName, WithConfig, WithFieldName,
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

    /// The name of the function of a buf that removes a field of a message by its tag number.
    pub(crate) const ERASE_FIELD: &str = "erase_field";

    /// The name of the function of a buf that removes the fields the type doesn't know.
    pub(crate) const CLEAR_UNKNOWN_FIELDS: &str = "clear_unknown_fields";

    /// The template parameter of a service and its dispatcher, with the type of the context of a
    /// call.
    pub(crate) const CONTEXT: &str = "Context";
}

impl CppGenerator {
    //! Identifiers

    /// Gets the C++ identifier of the `name`.
    ///
    /// # Note
    /// - A reserved name gets a trailing underscore. (ex: `new_`)
    pub(crate) fn ident(&self, name: &str) -> String {
        escape(name, Self::is_reserved(name))
    }

    /// Checks if the `name` is reserved in C++ code, so its identifier is escaped.
    pub(crate) fn is_reserved(name: &str) -> bool {
        is_c_family_reserved(name) || is_listed(Self::RESERVED, name)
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

    /// Gets the C++ identifier of the function of the `call` or the sub-service of a service.
    pub(crate) fn call_ident<C>(&self, call: &C) -> String
    where
        C: WithCallName + WithConfig,
    {
        self.ident(Self::LANGUAGE.call_name(call))
    }

    /// Gets the C++ name of the dispatcher of the service with the C++ `name`. (ex: `GreeterService`)
    pub(crate) fn dispatcher_name(&self, name: &str) -> String {
        format!("{name}Service")
    }

    /// Gets the C++ name of the client of the service with the C++ `name`. (ex: `GreeterClient`)
    pub(crate) fn client_name(&self, name: &str) -> String {
        format!("{name}Client")
    }
}

impl CppGenerator {
    //! Form Identifiers

    /// The functions of a ref, which the getter of a field can't be named.
    const REF_FUNCTIONS: [&str; 4] = ["from_bytes", "bytes", "decode", "to_buf"];

    /// Gets the C++ identifier of the getter of the field with the C++ `ident`, in a ref.
    ///
    /// # Note
    /// - A field named like a function of the ref gets a trailing underscore. (ex: `decode_`)
    pub(crate) fn getter_ident(&self, ident: &str) -> String {
        escape(ident, Self::REF_FUNCTIONS.contains(&ident))
    }

    /// Gets the name of the function of a field or a case with the `prefix`. (ex: `set_name`)
    ///
    /// # Note
    /// - The name is the field name or the snake case of the case name, which isn't reserved.
    pub(crate) fn prefixed_ident(&self, prefix: &str, name: &str) -> String {
        format!("{prefix}_{}", snake_case(name))
    }

    /// Gets the name of the function that clears the field of a message with the `name`.
    ///
    /// # Note
    /// - A field named like the unknown fields gets a trailing underscore, since a buf clears those
    ///   with a function too. (ex: `clear_unknown_fields_`)
    pub(crate) fn message_clearer_ident(&self, name: &str) -> String {
        let ident: String = self.prefixed_ident("clear", name);
        escape(ident.as_str(), ident == Self::CLEAR_UNKNOWN_FIELDS)
    }

    /// Gets the names of the functions that set the elements of a field with the `name`.
    ///
    /// # Note
    /// - A list or an array of the `type_tag` has an element setter, and a set or a map has a
    ///   remover.
    pub(crate) fn element_function_idents(&self, name: &str, type_tag: &TypeTag) -> Vec<String> {
        match type_tag {
            TypeTag::List { .. } | TypeTag::Array { .. } => {
                vec![self.element_setter_ident(name, type_tag)]
            }
            TypeTag::Set { .. } | TypeTag::Map { .. } => vec![
                self.element_setter_ident(name, type_tag),
                self.element_remover_ident(name, type_tag),
            ],
            _ => Vec::default(),
        }
    }

    /// Gets the name of the element setter of a field with the `name` and the `type_tag`.
    ///
    /// # Note
    /// - The element setter of a list named `names` is `set_names_at`.
    /// - The entry setter of a map named `names` is `set_names_entry`.
    /// - The element adder of a set named `names` is `add_names_element`.
    pub(crate) fn element_setter_ident(&self, name: &str, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Set { .. } => format!("{}_element", self.prefixed_ident("add", name)),
            TypeTag::Map { .. } => format!("{}_entry", self.prefixed_ident("set", name)),
            _ => format!("{}_at", self.prefixed_ident("set", name)),
        }
    }

    /// Gets the name of the remover of an element of the set or an entry of the map with the `name`.
    pub(crate) fn element_remover_ident(&self, name: &str, type_tag: &TypeTag) -> String {
        let suffix: &str = match type_tag {
            TypeTag::Map { .. } => "entry",
            _ => "element",
        };
        format!("{}_{suffix}", self.prefixed_ident("remove", name))
    }
}

impl CppGenerator {
    //! Namespaces

    /// Gets the namespace of the module with the `mod_path`. (ex: `app::model::shapes`)
    ///
    /// # Note
    /// - The package is the root namespace.
    pub(crate) fn namespace(&self, mod_path: ModPathRef<'_>) -> String {
        self.namespace_of_mods(self.package(), mod_path.mod_names())
    }

    /// Gets the namespace of the `mod_names`, under the `root` namespace if there is one.
    pub(crate) fn namespace_of_mods<'a, I>(&self, root: Option<&str>, mod_names: I) -> String
    where
        I: Iterator<Item = ModNameRef<'a>>,
    {
        let mods: Vec<String> = mod_names
            .map(|mod_name: ModNameRef<'_>| self.ident(mod_name.value()))
            .collect();
        match root {
            Some(package) => format!("{package}::{}", mods.join("::")),
            None => mods.join("::"),
        }
    }

    /// Gets the namespace of the `mod_path` in the `cx`, resolving direct dependencies.
    pub(crate) fn namespace_of(
        &self,
        cx: &crate::cpp::ProjectContext,
        mod_path: ModPathRef<'_>,
    ) -> String {
        if let Some(dep_package) = cx.dependency_package(mod_path) {
            let (_, rest) = mod_path.split_first();
            self.namespace_of_mods(
                Some(dep_package),
                rest.into_iter().flat_map(|r| r.mod_names()),
            )
        } else {
            self.namespace(mod_path)
        }
    }
}

impl CppGenerator {
    //! Files

    /// Gets the folder of the module with the `mod_path`, within the target folder.
    ///
    /// # Note
    /// - When a package is set, its `::`-separated segments prefix the folder.
    pub(crate) fn mod_folder(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        self.folder_of_mods(self.package(), mod_path.mod_names())
    }

    /// Gets the folder of the `mod_names`, under the `root` namespace if there is one.
    pub(crate) fn folder_of_mods<'a, I>(&self, root: Option<&str>, mod_names: I) -> PathBuf
    where
        I: Iterator<Item = ModNameRef<'a>>,
    {
        let mut path: PathBuf = PathBuf::default();
        if let Some(package) = root {
            for segment in package.split("::") {
                path.push(segment);
            }
        }
        for mod_name in mod_names {
            path.push(mod_name.value());
        }
        path
    }
}
