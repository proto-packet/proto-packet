use crate::csharp::CSharpGenerator;
use crate::{escape, pascal_case};
use proto_packet_tree::{
    ServiceCall, SubService, TypeDec, WithCaseName, WithConfig, WithFieldName, WithTypeName,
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
    const MESSAGE_MEMBERS: [&str; 4] = [
        "GetField",
        "RemoveField",
        "RemoveUnknownFields",
        "UnknownFields",
    ];

    /// The names in a variant, beside the members of every generated class.
    ///
    /// # Note
    /// - `Unrecognized` is the case of an unknown tag, with the `TagNumber` and `Value` properties.
    /// - A case with a value has the `Value` property, which would hide a case class.
    const VARIANT_MEMBERS: [&str; 3] = ["TagNumber", "Unrecognized", "Value"];

    /// The members of a ref, beside the members of every generated class.
    const REF_MEMBERS: [&str; 2] = ["Bytes", "Create"];

    /// The members of a builder, beside the members of every generated class.
    const BUILDER_MEMBERS: [&str; 1] = ["From"];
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

    /// Gets the C# identifier of the client of the service with the C# `type_ident`.
    pub(crate) fn client_ident(&self, type_ident: &str) -> String {
        format!("{type_ident}Client")
    }

    /// Gets the C# identifier of the ref of the type with the C# `type_ident`.
    pub(crate) fn ref_ident(&self, type_ident: &str) -> String {
        format!("{type_ident}Ref")
    }

    /// Gets the C# identifier of the buffer of the type with the C# `type_ident`.
    pub(crate) fn buf_ident(&self, type_ident: &str) -> String {
        format!("{type_ident}Buf")
    }

    /// Gets the C# identifier of the mutable ref of the struct with the C# `type_ident`.
    pub(crate) fn mut_ident(&self, type_ident: &str) -> String {
        format!("{type_ident}Mut")
    }

    /// Gets the C# identifier of the builder of the type with the C# `type_ident`.
    pub(crate) fn builder_ident(&self, type_ident: &str) -> String {
        format!("{type_ident}Builder")
    }

    /// Gets the C# identifier of the view of the type with the C# `type_ident`.
    pub(crate) fn view_ident(&self, type_ident: &str) -> String {
        format!("I{type_ident}View")
    }

    /// Gets the C# identifier of the mutable view of the struct with the C# `type_ident`.
    pub(crate) fn view_mut_ident(&self, type_ident: &str) -> String {
        format!("I{type_ident}ViewMut")
    }

    /// Gets the C# identifiers of the types of the `type_dec`.
    ///
    /// # Note
    /// - A service has an interface, a dispatcher and a client. (ex: `IGreeter` and
    ///   `GreeterClient`)
    /// - An enum has an enum and a codec. (ex: `Color` and `ColorCodec`)
    /// - A struct, a message or a variant also has its forms. (ex: `PointRef` and `IPointView`)
    /// - Only a struct has a mutable ref and a mutable view.
    pub(crate) fn type_dec_idents(&self, type_dec: &TypeDec) -> Vec<String> {
        let type_ident: &str = self.type_ident(type_dec);
        let mut idents: Vec<String> = match type_dec {
            TypeDec::Service(_) => {
                return vec![
                    self.interface_ident(type_ident),
                    self.dispatcher_ident(type_ident),
                    self.client_ident(type_ident),
                ];
            }
            _ => vec![type_ident.to_string(), self.codec_ident(type_ident)],
        };
        if !matches!(type_dec, TypeDec::Enum(_)) {
            idents.push(self.ref_ident(type_ident));
            idents.push(self.buf_ident(type_ident));
            idents.push(self.builder_ident(type_ident));
            idents.push(self.view_ident(type_ident));
        }
        if matches!(type_dec, TypeDec::Struct(_)) {
            idents.push(self.mut_ident(type_ident));
            idents.push(self.view_mut_ident(type_ident));
        }
        idents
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

    /// Gets the C# property of the forms of a field with the C# property `ident`.
    ///
    /// # Note
    /// - The field is in the type with the C# `type_ident`.
    /// - A property with the name of a form or of a member of a form gets a trailing `_`.
    pub(crate) fn form_field_ident(&self, ident: &str, type_ident: &str) -> String {
        let is_reserved: bool = Self::REF_MEMBERS.contains(&ident)
            || Self::BUILDER_MEMBERS.contains(&ident)
            || ident == self.ref_ident(type_ident)
            || ident == self.builder_ident(type_ident)
            || ident == self.view_ident(type_ident);
        escape(ident, is_reserved)
    }

    /// Gets the C# class of the builder of a case with the C# `case_ident`.
    ///
    /// # Note
    /// - The case is in the variant with the C# `type_ident`.
    /// - A class with the name of the builder or of a member of it gets a trailing `_`.
    pub(crate) fn builder_case_ident(&self, case_ident: &str, type_ident: &str) -> String {
        let is_reserved: bool = Self::BUILDER_MEMBERS.contains(&case_ident)
            || case_ident == self.builder_ident(type_ident);
        escape(case_ident, is_reserved)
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

    /// Gets the C# property of the `sub_service` in the client of its service.
    ///
    /// # Note
    /// - The `csharp.name` config replaces the name, which is then in pascal case.
    /// - The property is in the client with the C# `client_ident`.
    /// - A property with the name of its client or of the transport gets a trailing `_`.
    pub(crate) fn sub_service_ident(&self, sub_service: &SubService, client_ident: &str) -> String {
        let ident: String = pascal_case(Self::LANGUAGE.call_name(sub_service));
        self.escape(ident.as_str(), client_ident, &[Self::TRANSPORT])
    }

    /// Checks if the class of the `type_dec` would be named like one of its members.
    ///
    /// # Note
    /// - An enum has no members.
    /// - A service escapes its methods, and no member of `XService` or `XClient` is named like
    ///   them.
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
    /// - The member names are those of every generated class and the `members`.
    fn escape(&self, ident: &str, type_ident: &str, members: &[&str]) -> String {
        let is_reserved: bool =
            ident == type_ident || Self::CLASS_MEMBERS.contains(&ident) || members.contains(&ident);
        escape(ident, is_reserved)
    }
}
