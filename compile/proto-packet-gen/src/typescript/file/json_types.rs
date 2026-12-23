use crate::is_byte;
use crate::typescript::FileContext;
use proto_packet_tree::{FloatType, GeneralType, QualifiedName, TypeDec, TypeTag};

/// The type of the JSON of a float, which is a number or the name of a value that isn't finite.
const JSON_FLOAT: &str = "number | 'NaN' | 'Infinity' | '-Infinity'";

impl FileContext<'_> {
    //! JSON Types

    /// Gets the type of the JSON of a value of the `type_tag`, as `JSON.parse` gets it.
    ///
    /// # Note
    /// - A number that a parser could round is text: an integer that is a `bigint` natively, a
    ///   `bigint`, a `fixed<P, S>` & an `f128`.
    /// - A `date` & a `timeofday` are ISO 8601 text, & every other time the text of its integer.
    /// - A list or an array of `u8` is base-64 text, but a set of `u8` is an array of numbers.
    /// - A map is an object when its keys are text, & else an array of its entries.
    /// - A map of an enum has the names of its cases as its keys, so any of them can be absent.
    /// - An optional value of an optional type is an array of zero or one values.
    pub(crate) fn json_type(&mut self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(general) => Self::json_general_type(*general).to_string(),
            TypeTag::Integer(integer) => match Self::integer_type(*integer) {
                "bigint" => "string".to_string(),
                native => native.to_string(),
            },
            TypeTag::Float(FloatType::Float128) => "string".to_string(),
            TypeTag::Float(_) => JSON_FLOAT.to_string(),
            TypeTag::Probability(_) => "number".to_string(),
            TypeTag::Fixed(_) | TypeTag::Time(_) => "string".to_string(),
            TypeTag::Named(name) => self.named_type(name.to_ref()),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                if is_byte(base) {
                    "string".to_string()
                } else {
                    self.json_array_type(base)
                }
            }
            TypeTag::Set { base } => self.json_array_type(base),
            TypeTag::Map { key, value } => {
                let value: String = self.json_type(value);
                match key.as_ref() {
                    TypeTag::Named(name) if self.is_enum(name) => {
                        format!("{{ [key in {}]?: {value} }}", self.json_type(key))
                    }
                    key if Self::is_text_key(key) => format!("{{ [key: string]: {value} }}"),
                    key => format!("[{}, {value}][]", self.json_type(key)),
                }
            }
            TypeTag::Option { base } if matches!(**base, TypeTag::Option { .. }) => {
                format!("[] | [{}]", self.json_type(base))
            }
            TypeTag::Option { base } => format!("{} | null", self.json_type(base)),
        }
    }

    /// Gets the type of the JSON of an array of the `element`, in parentheses when it is a union.
    fn json_array_type(&mut self, element: &TypeTag) -> String {
        let json: String = self.json_type(element);
        let is_union: bool = match element {
            TypeTag::Float(float) => !matches!(float, FloatType::Float128),
            TypeTag::Option { .. } => true,
            _ => false,
        };
        if is_union {
            format!("({json})[]")
        } else {
            format!("{json}[]")
        }
    }

    /// Gets the type of the JSON of the `general` type.
    const fn json_general_type(general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "boolean",
            GeneralType::Uuid
            | GeneralType::Character
            | GeneralType::String
            | GeneralType::BigInt => "string",
            GeneralType::Bitset => "boolean[]",
        }
    }

    /// Checks if a value of the `type_tag`, which isn't an enum, is text as the key of a map.
    ///
    /// # Note
    /// - A `bool`, a float & a probability aren't, though each is one value.
    const fn is_text_key(type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(general) => {
                !matches!(general, GeneralType::Boolean | GeneralType::Bitset)
            }
            TypeTag::Integer(_) | TypeTag::Fixed(_) | TypeTag::Time(_) => true,
            TypeTag::Float(_)
            | TypeTag::Probability(_)
            | TypeTag::Named(_)
            | TypeTag::List { .. }
            | TypeTag::Array { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => false,
        }
    }

    /// Checks if the type with the `name` is an enum.
    fn is_enum(&self, name: &QualifiedName) -> bool {
        matches!(
            self.project.type_dec_with_name(name.to_ref()),
            Some(TypeDec::Enum(_))
        )
    }
}
