use crate::rust::RustGenerator;
use code_gen::Block;
use proto_packet_tree::{Enum, EnumCase, WithCaseName};

impl RustGenerator {
    //! Enum Serde

    /// Adds the serde impls of the `enumeration` to the `block`.
    ///
    /// # Note
    /// - In a text format, a case is its name, or its tag number if it is unrecognized.
    /// - In a binary format, a case is its tag number.
    /// - A case is the key of a map in a text format, since it is text or an integer.
    pub(crate) fn add_enum_serde(&self, enumeration: &Enum, block: &mut Block) {
        let type_ident: String = self.enum_ident(enumeration);
        let serialize: String = self.enum_serialize(enumeration);
        let deserialize: String = self.enum_deserialize(enumeration);
        self.add_serde_impls(block, &type_ident, &serialize, &deserialize, true);
    }

    /// Gets the body of the `serialize` function of the `enumeration`.
    fn enum_serialize(&self, enumeration: &Enum) -> String {
        if enumeration.cases().is_empty() {
            return format!("{}::serialize_enum(*self, None, serializer)", Self::SUPPORT);
        }
        let mut arms: Vec<String> = vec![format!("Self::{}(_) => None,", Self::UNRECOGNIZED)];
        for case in enumeration.cases() {
            arms.push(format!(
                "Self::{} => Some(\"{}\"),",
                self.case_ident(case),
                case.case_name()
            ));
        }
        format!(
            "let name: Option<&'static str> = match self {{ {} }};\n{}::serialize_enum(*self, name, serializer)",
            arms.join(" "),
            Self::SUPPORT
        )
    }

    /// Gets the body of the `deserialize` function of the `enumeration`.
    fn enum_deserialize(&self, enumeration: &Enum) -> String {
        let cases: Vec<String> = enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| {
                format!(
                    "(\"{}\", Self::{})",
                    case.case_name(),
                    self.case_ident(case)
                )
            })
            .collect();
        format!(
            "{}::deserialize_enum(deserializer, &[{}])",
            Self::SUPPORT,
            cases.join(", ")
        )
    }
}
