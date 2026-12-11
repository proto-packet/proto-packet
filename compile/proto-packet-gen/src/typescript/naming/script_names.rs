use crate::typescript::ScriptGenerator;
use crate::{camel_case, escape};
use proto_packet_tree::{
    Service, TypeDec, WithCallName, WithCaseName, WithConfig, WithFieldName, WithTypeName,
};

impl ScriptGenerator {
    //! Constants

    /// The names of global types the generated code uses, which a type can't shadow.
    const RESERVED_TYPE_NAMES: [&'static str; 4] = ["Map", "Promise", "Set", "Uint8Array"];

    /// The names of the members every object has, which a field or a call can't hide.
    const RESERVED_FIELD_NAMES: [&'static str; 7] = [
        "constructor",
        "hasOwnProperty",
        "isPrototypeOf",
        "propertyIsEnumerable",
        "toLocaleString",
        "toString",
        "valueOf",
    ];

    /// The name of a method of an interface that would declare a constructor, which a call can't have.
    const CONSTRUCTOR_SIGNATURE: &'static str = "new";
}

impl ScriptGenerator {
    //! Names

    /// Gets the name in the code of the type declaration `type_dec`.
    ///
    /// # Note
    /// - The name is the name in the schema, or its rename.
    /// - A name of a global type the code uses gets a trailing `_`. (ex: `Map_`)
    pub(crate) fn type_name<T>(&self, type_dec: &T) -> String
    where
        T: WithConfig + WithTypeName,
    {
        let name: &str = self.language().type_name(type_dec);
        escape(name, Self::RESERVED_TYPE_NAMES.contains(&name))
    }

    /// Gets the names the `type_dec` declares in its module.
    ///
    /// # Note
    /// - A struct, a message, an enum or a variant is a type & a codec with its name.
    /// - A struct, a message or a variant has its forms too. (ex: `PointRef`)
    /// - A service is an interface with its name, the class that dispatches its calls & its client.
    /// - The name of the client is taken even when a service without calls has none.
    pub(crate) fn type_dec_names(&self, type_dec: &TypeDec) -> Vec<String> {
        match type_dec {
            TypeDec::Service(service) => vec![
                self.type_name(service),
                self.service_class_name(service),
                self.service_client_name(service),
            ],
            _ => std::iter::once(self.type_name(type_dec))
                .chain(
                    Self::form_suffixes(type_dec)
                        .iter()
                        .map(|suffix: &&str| self.form_name(type_dec, suffix)),
                )
                .collect(),
        }
    }

    /// Gets the suffixes of the names of the forms of the `type_dec`.
    ///
    /// # Note
    /// - A struct, a message or a variant has a view, a ref & a buf, & a struct a mut too.
    pub(crate) const fn form_suffixes(type_dec: &TypeDec) -> &'static [&'static str] {
        match type_dec {
            TypeDec::Struct(_) => &["View", "Ref", "Mut", "Buf"],
            TypeDec::Message(_) | TypeDec::Variant(_) => &["View", "Ref", "Buf"],
            TypeDec::Enum(_) | TypeDec::Service(_) => &[],
        }
    }

    /// Gets the name in the code of the form with the `suffix` of the `type_dec`.
    ///
    /// # Note
    /// - The name is the name of the type, or its rename, with the suffix. (ex: `PointRef`)
    pub(crate) fn form_name<T>(&self, type_dec: &T, suffix: &str) -> String
    where
        T: WithConfig + WithTypeName,
    {
        format!("{}{suffix}", self.language().type_name(type_dec))
    }

    /// Gets the name in the code of the class that dispatches the calls of the `service`.
    ///
    /// # Note
    /// - The name is the name of the service, or its rename, with `Service`. (ex: `GreeterService`)
    pub(crate) fn service_class_name(&self, service: &Service) -> String {
        format!("{}Service", self.language().type_name(service))
    }

    /// Gets the name in the code of the client of the `service`.
    ///
    /// # Note
    /// - The name is the name of the service, or its rename, with `Client`. (ex: `GreeterClient`)
    pub(crate) fn service_client_name(&self, service: &Service) -> String {
        format!("{}Client", self.language().type_name(service))
    }

    /// Gets the name in the code of the `field`.
    ///
    /// # Note
    /// - The name is the camel case of the name in the schema, or of its rename.
    /// - A name of a member every object has gets a trailing `_`. (ex: `toString_`)
    pub(crate) fn field_name<F>(&self, field: &F) -> String
    where
        F: WithConfig + WithFieldName,
    {
        let name: String = camel_case(self.language().field_name(field));
        escape(
            name.as_str(),
            Self::RESERVED_FIELD_NAMES.contains(&name.as_str()),
        )
    }

    /// Gets the name in the code of the `case`, which is the name in the schema or its rename.
    pub(crate) fn case_name<'a, C>(&self, case: &'a C) -> &'a str
    where
        C: WithConfig + WithCaseName,
    {
        self.language().case_name(case)
    }

    /// Gets the name in the code of the `call`, which is a method of the interface of its service.
    ///
    /// # Note
    /// - The name is the camel case of the name in the schema, or of its rename.
    /// - A name of a member every object has gets a trailing `_`, like a field. (ex: `toString_`)
    /// - So does `new`, which would declare a constructor in an interface. (`new_`)
    pub(crate) fn call_name<C>(&self, call: &C) -> String
    where
        C: WithConfig + WithCallName,
    {
        let name: String = camel_case(self.language().call_name(call));
        let is_reserved: bool = name == Self::CONSTRUCTOR_SIGNATURE
            || Self::RESERVED_FIELD_NAMES.contains(&name.as_str());
        escape(name.as_str(), is_reserved)
    }
}
