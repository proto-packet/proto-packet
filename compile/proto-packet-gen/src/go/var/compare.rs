use crate::go::{GoFile, GoKind};
use crate::is_byte;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TypeTag};

impl GoFile<'_> {
    //! Compare

    /// Gets a func that compares two values of the `type_tag`, in the order of the format.
    ///
    /// # Note
    /// - The `depth` makes the names of the parameters of a func literal unique.
    pub(crate) fn compare_fn(&self, type_tag: &TypeTag, depth: usize) -> String {
        if let Some(name) = self.compare_name(type_tag) {
            return name;
        }
        let go_type: String = self.go_type(type_tag);
        let (a, b): (String, String) = (format!("a{depth}"), format!("b{depth}"));
        let compare: String = self.compare_expr(type_tag, a.as_str(), b.as_str(), depth + 1);
        Self::closure(
            format!("func({a}, {b} {go_type}) int").as_str(),
            compare.as_str(),
        )
    }

    /// Gets a func literal with the `signature` that returns the `result`, on lines of its own.
    ///
    /// # Note
    /// - `gofmt` keeps a func literal on the lines it has, so it never depends on the length.
    pub(crate) fn closure(signature: &str, result: &str) -> String {
        format!(
            "{signature} {{\n\treturn {}\n}}",
            result.replace('\n', "\n\t")
        )
    }

    /// Gets the name of a func that compares two values of the `type_tag`, if there is one.
    fn compare_name(&self, type_tag: &TypeTag) -> Option<String> {
        let name: &str = match type_tag {
            TypeTag::General(GeneralType::Boolean) => "protopacket.CompareBool",
            TypeTag::General(GeneralType::Uuid) => "protopacket.CompareUUID",
            TypeTag::General(GeneralType::Bitset) => "protopacket.Bitset.Compare",
            TypeTag::General(GeneralType::BigInt) => "protopacket.CompareBigInt",
            TypeTag::Integer(IntegerType::UnsignedInt128) => "protopacket.Uint128.Compare",
            TypeTag::Integer(IntegerType::SignedInt128) => "protopacket.Int128.Compare",
            TypeTag::Float(FloatType::Float16) => "protopacket.Float16.Compare",
            TypeTag::Float(FloatType::Float32) => "protopacket.CompareFloat[float32]",
            TypeTag::Float(FloatType::Float64) => "protopacket.CompareFloat[float64]",
            TypeTag::Float(FloatType::Float128) => "protopacket.Float128.Compare",
            TypeTag::Fixed(_) => return Some(format!("{}.Compare", self.go_type(type_tag))),
            TypeTag::List { base } if is_byte(base) => "protopacket.CompareBytes",
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => {
                return Some(format!("protopacket.Compare[{}]", self.go_type(type_tag)));
            }
            TypeTag::Named(_) if self.kind(type_tag) == Some(GoKind::Enum) => {
                return Some(format!("protopacket.Compare[{}]", self.go_type(type_tag)));
            }
            _ => return None,
        };
        Some(name.to_string())
    }

    /// Gets an expression that compares the places `a` and `b` of the `type_tag`.
    pub(crate) fn compare_expr(
        &self,
        type_tag: &TypeTag,
        a: &str,
        b: &str,
        depth: usize,
    ) -> String {
        match type_tag {
            TypeTag::Integer(IntegerType::UnsignedInt128 | IntegerType::SignedInt128)
            | TypeTag::General(GeneralType::Bitset)
            | TypeTag::Float(FloatType::Float16 | FloatType::Float128)
            | TypeTag::Fixed(_) => format!("{a}.Compare({b})"),
            TypeTag::General(GeneralType::BigInt) => format!("protopacket.CompareBigInt({a}, {b})"),
            TypeTag::List { base } | TypeTag::Set { base } => {
                if is_byte(base) {
                    format!("protopacket.CompareBytes({a}, {b})")
                } else {
                    let compare: String = self.compare_fn(base, depth);
                    format!("protopacket.CompareSlices({a}, {b}, {compare})")
                }
            }
            TypeTag::Array { base, .. } => {
                if is_byte(base) {
                    format!("protopacket.CompareBytes({a}[:], {b}[:])")
                } else {
                    let compare: String = self.compare_fn(base, depth);
                    format!("protopacket.CompareSlices({a}[:], {b}[:], {compare})")
                }
            }
            TypeTag::Map { key, value } => {
                let maps: &str = if self.context().is_comparable(key) {
                    "CompareMaps"
                } else {
                    "CompareEntries"
                };
                let key: String = self.compare_fn(key, depth);
                let value: String = self.compare_fn(value, depth + 1);
                format!("protopacket.{maps}({a}, {b}, {key}, {value})")
            }
            TypeTag::Option { base } => {
                let compare: String = self.compare_fn(base, depth);
                format!("protopacket.CompareOptions({a}, {b}, {compare})")
            }
            TypeTag::Named(_) => match self.kind(type_tag) {
                Some(GoKind::Struct) => format!("{a}.Compare(&{b})"),
                Some(GoKind::Message) => format!("protopacket.CompareEncoded(&{a}, &{b})"),
                Some(GoKind::Variant) => format!("protopacket.CompareEncoded({a}, {b})"),
                _ => format!("protopacket.Compare({a}, {b})"),
            },
            TypeTag::General(GeneralType::Boolean) => format!("protopacket.CompareBool({a}, {b})"),
            TypeTag::General(GeneralType::Uuid) => format!("protopacket.CompareUUID({a}, {b})"),
            TypeTag::Float(_) => format!("protopacket.CompareFloat({a}, {b})"),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => format!("protopacket.Compare({a}, {b})"),
        }
    }
}
