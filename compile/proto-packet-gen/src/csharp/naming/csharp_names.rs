use crate::csharp::CSharpGenerator;
use crate::{escape, pascal_case};
use proto_packet_tree::{
    ServiceCall, TypeDec, WithCaseName, WithConfig, WithFieldName, WithTypeName,
};

impl CSharpGenerator {
    //! Constants

    /// The members of every generated class, which no property or case class can have the name of.
    const CLASS_MEMBERS: [&str; 12] = [
        "CompareTo",
        "Decode",
        "Encode",
        "Equals",
        "Finalize",
        "FromJson",
        "GetHashCode",
        "GetType",
        "MemberwiseClone",
        "ReferenceEquals",
        "ToJson",
        "ToString",
    ];

    /// The members of a message, beside the members of every generated class.
    const MESSAGE_MEMBERS: [&str; 1] = ["UnknownFields"];

    /// The names in a variant, beside the members of every generated class.
    ///
    /// # Note
    /// - `Unrecognized` is the case of an unknown tag, with the `TagNumber` & `Value` properties.
    /// - A case with a value has the `Value` property, which would hide a case class.
    const VARIANT_MEMBERS: [&str; 3] = ["TagNumber", "Unrecognized", "Value"];
}

impl CSharpGenerator {
    //! Names

    /// Gets the C# identifier of the type declaration `type_dec`.
    ///
    /// # Note
    /// - The `csharp.name` config replaces the name.
    pub(crate) fn type_ident<'a, T>(&self, type_dec: &'a T) -> &'a str
    where
        T: WithConfig + WithTypeName,
    {
        Self::LANGUAGE.type_name(type_dec)
    }

    /// Gets the C# identifier of the codec of the type with the C# `type_ident`.
    pub(crate) fn codec_ident(&self, type_ident: &str) -> String {
        format!("{type_ident}Codec")
    }

    /// Gets the C# identifier of the interface of the service with the C# `type_ident`.
    pub(crate) fn interface_ident(&self, type_ident: &str) -> String {
        format!("I{type_ident}")
    }

    /// Gets the C# identifier of the dispatcher of the service with the C# `type_ident`.
    pub(crate) fn dispatcher_ident(&self, type_ident: &str) -> String {
        format!("{type_ident}Service")
    }

    /// Gets the C# identifiers of the two types of the `type_dec`.
    ///
    /// # Note
    /// - A service has an interface & a dispatcher. (ex: `IGreeter` & `GreeterService`)
    /// - Any other type has a class or an enum, & a codec. (ex: `Point` & `PointCodec`)
    pub(crate) fn type_dec_idents(&self, type_dec: &TypeDec) -> [String; 2] {
        let type_ident: &str = self.type_ident(type_dec);
        match type_dec {
            TypeDec::Service(_) => [
                self.interface_ident(type_ident),
                self.dispatcher_ident(type_ident),
            ],
            _ => [type_ident.to_string(), self.codec_ident(type_ident)],
        }
    }

    /// Gets the C# property of the `field`.
    ///
    /// # Note
    /// - The `csharp.name` config replaces the name, which is then in pascal case.
    /// - The property of a struct or a message has the C# `type_ident`.
    /// - A property with the name of its type or of a generated member gets a trailing `_`.
    pub(crate) fn field_ident<F>(&self, field: &F, type_ident: &str, is_message: bool) -> String
    where
        F: WithConfig + WithFieldName,
    {
        let ident: String = pascal_case(Self::LANGUAGE.field_name(field));
        let members: &[&str] = if is_message {
            &Self::MESSAGE_MEMBERS
        } else {
            &[]
        };
        self.escape(ident.as_str(), type_ident, members)
    }

    /// Gets the C# class of the variant `case`.
    ///
    /// # Note
    /// - The `csharp.name` config replaces the name.
    /// - The case class is in the variant with the C# `type_ident`.
    /// - A case class with the name of its variant or of a member gets a trailing `_`.
    pub(crate) fn case_class_ident<C>(&self, case: &C, type_ident: &str) -> String
    where
        C: WithConfig + WithCaseName,
    {
        self.escape(
            Self::LANGUAGE.case_name(case),
            type_ident,
            &Self::VARIANT_MEMBERS,
        )
    }

    /// Gets the C# enum case of the enum `case`.
    ///
    /// # Note
    /// - The `csharp.name` config replaces the name.
    pub(crate) fn enum_case_ident<'a, C>(&self, case: &'a C) -> &'a str
    where
        C: WithConfig + WithCaseName,
    {
        Self::LANGUAGE.case_name(case)
    }

    /// Gets the C# method of the service `call`.
    ///
    /// # Note
    /// - The `csharp.name` config replaces the name, which is then in pascal case with `Async`.
    /// - The method is in the interface with the C# `interface_ident`.
    /// - A method with the name of its interface gets a trailing `_`.
    pub(crate) fn call_ident(&self, call: &ServiceCall, interface_ident: &str) -> String {
        let ident: String = format!("{}Async", pascal_case(Self::LANGUAGE.call_name(call)));
        self.escape(ident.as_str(), interface_ident, &[])
    }

    /// Checks if the class of the `type_dec` would be named like one of its members.
    ///
    /// # Note
    /// - An enum has no members.
    /// - A service escapes its methods, & no member of its dispatcher `XService` is `XService`.
    pub(crate) fn is_reserved_type_ident(&self, type_dec: &TypeDec) -> bool {
        let ident: &str = self.type_ident(type_dec);
        let members: &[&str] = match type_dec {
            TypeDec::Struct(_) => &[],
            TypeDec::Message(_) => &Self::MESSAGE_MEMBERS,
            TypeDec::Variant(_) => &["Unrecognized"],
            TypeDec::Enum(_) | TypeDec::Service(_) => return false,
        };
        Self::CLASS_MEMBERS.contains(&ident) || members.contains(&ident)
    }

    /// Adds a trailing `_` to the `ident` of a member if it is the `type_ident` or a member name.
    ///
    /// # Note
    /// - The member names are those of every generated class & the `members`.
    fn escape(&self, ident: &str, type_ident: &str, members: &[&str]) -> String {
        let is_reserved: bool =
            ident == type_ident || Self::CLASS_MEMBERS.contains(&ident) || members.contains(&ident);
        escape(ident, is_reserved)
    }
}
