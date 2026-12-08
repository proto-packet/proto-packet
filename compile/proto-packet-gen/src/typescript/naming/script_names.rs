use crate::typescript::ScriptGenerator;
use crate::{camel_case, escape};
use proto_packet_tree::{WithCaseName, WithConfig, WithFieldName, WithTypeName};

impl ScriptGenerator {
    //! Constants

    /// The names of global types the generated code uses, which a type can't shadow.
    const RESERVED_TYPE_NAMES: [&'static str; 3] = ["Map", "Set", "Uint8Array"];

    /// The names of the members every object has, which a field can't hide.
    const RESERVED_FIELD_NAMES: [&'static str; 7] = [
        "constructor",
        "hasOwnProperty",
        "isPrototypeOf",
        "propertyIsEnumerable",
        "toLocaleString",
        "toString",
        "valueOf",
    ];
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
}
