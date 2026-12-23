use crate::python::PythonGenerator;
use crate::{escape, snake_case, upper_snake_case};
use proto_packet_tree::{
    ModNameRef, ModPathRef, Service, ServiceCall, SubService, TypeTag, Variant, VariantCase,
    WithCaseName, WithConfig, WithFieldName, WithTypeName,
};

impl PythonGenerator {
    //! Python Names

    /// Gets the class name of the `type_dec`.
    ///
    /// # Note
    /// - A type named like a keyword gets a trailing `_`. (ex: `None_`)
    pub(crate) fn class_name<T>(&self, type_dec: &T) -> String
    where
        T: WithConfig + WithTypeName,
    {
        self.ident(Self::LANGUAGE.type_name(type_dec))
    }

    /// Gets the attribute name of the `field`, of a message with `is_message`.
    pub(crate) fn field_attr<F>(&self, field: &F, is_message: bool) -> String
    where
        F: WithConfig + WithFieldName,
    {
        self.field_ident(Self::LANGUAGE.field_name(field), is_message)
    }

    /// Gets the names of the element setters of the `field` with the `type_tag`.
    ///
    /// # Note
    /// - A list and an array have `set_<f>_at`, and a set has `add_<f>_element` and
    ///   `remove_<f>_element`.
    /// - A map has `set_<f>_entry` and `remove_<f>_entry`, and any other type has none.
    pub(crate) fn element_setter_names<F>(&self, field: &F, type_tag: &TypeTag) -> Vec<String>
    where
        F: WithConfig + WithFieldName,
    {
        let name: String = snake_case(Self::LANGUAGE.field_name(field));
        match type_tag {
            TypeTag::List { .. } | TypeTag::Array { .. } => vec![format!("set_{name}_at")],
            TypeTag::Set { .. } => vec![
                format!("add_{name}_element"),
                format!("remove_{name}_element"),
            ],
            TypeTag::Map { .. } => {
                vec![format!("set_{name}_entry"), format!("remove_{name}_entry")]
            }
            _ => Vec::default(),
        }
    }

    /// Gets the name of the member of the enum for the `case`. (ex: `DARK_RED`)
    pub(crate) fn enum_member_name<C>(&self, case: &C) -> String
    where
        C: WithConfig + WithCaseName,
    {
        upper_snake_case(Self::LANGUAGE.case_name(case))
    }

    /// Gets the class name of the `case` of the `variant`. (ex: `ShapeCircle`)
    ///
    /// # Note
    /// - A case named like the unrecognized case or a form gets a trailing `_`. (ex: `ShapeRef_`)
    pub(crate) fn case_class_name(&self, variant: &Variant, case: &VariantCase) -> String {
        let name: &str = Self::LANGUAGE.case_name(case);
        let class_name: String = format!("{}{name}", self.class_name(variant));
        escape(
            class_name.as_str(),
            name == Self::UNRECOGNIZED || Self::FORMS.contains(&name),
        )
    }

    /// Gets the name of a method of the `case` with the `prefix`. (ex: `as_circle`)
    pub(crate) fn case_method(&self, case: &VariantCase, prefix: &str) -> String {
        format!("{prefix}{}", snake_case(Self::LANGUAGE.case_name(case)))
    }

    /// Gets the class name of the unrecognized case of the `variant`.
    pub(crate) fn unrecognized_class_name(&self, variant: &Variant) -> String {
        format!("{}{}", self.class_name(variant), Self::UNRECOGNIZED)
    }

    /// Gets the class name of the wrapper of the `service`. (ex: `GreeterService`)
    pub(crate) fn service_wrapper_name(&self, service: &Service) -> String {
        self.ident(format!("{}Service", Self::LANGUAGE.type_name(service)).as_str())
    }

    /// Gets the class name of the client of the `service`. (ex: `GreeterClient`)
    pub(crate) fn service_client_name<S>(&self, service: &S) -> String
    where
        S: WithConfig + WithTypeName,
    {
        self.ident(format!("{}Client", Self::LANGUAGE.type_name(service)).as_str())
    }

    /// Gets the name of the method of the `call`. (ex: `get_point`)
    pub(crate) fn call_method(&self, call: &ServiceCall) -> String {
        self.call_ident(Self::LANGUAGE.call_name(call))
    }

    /// Gets the name of the property of the `sub_service` in the client. (ex: `carts`)
    pub(crate) fn sub_service_property(&self, sub_service: &SubService) -> String {
        self.sub_service_ident(Self::LANGUAGE.call_name(sub_service))
    }

    /// Gets the name of the file or the folder of the module with the `mod_name`.
    ///
    /// # Note
    /// - A module named like a keyword gets a trailing `_`, since it couldn't be imported.
    pub(crate) fn mod_file_name(&self, mod_name: ModNameRef<'_>) -> String {
        self.ident(mod_name.value())
    }

    /// Gets the names of the files or the folders of the module with the `mod_path`.
    pub(crate) fn mod_file_names(&self, mod_path: ModPathRef<'_>) -> Vec<String> {
        mod_path
            .mod_names()
            .map(|mod_name: ModNameRef<'_>| self.mod_file_name(mod_name))
            .collect()
    }
}
