use crate::is_byte;
use crate::typescript::FileContext;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

impl FileContext<'_> {
    //! Native Types

    /// Gets the native type of the `type_tag`.
    ///
    /// # Note
    /// - An integer of 64 bits or more is a `bigint`, and so are a `bigint` and a `fixed<P, S>`.
    /// - A `fixed<P, S>` is its scaled integer, the decimal times `10^S`.
    /// - An `f128` is a `pp.Float128`, and any other number is a `number`. (ex: a `p8` from 0 to 1)
    /// - A `char` is a string of one code point, and a `uuid` is a string in lowercase with
    ///   hyphens.
    /// - A `date` is a number of days, and a `timeofday` a number of nanoseconds.
    /// - Every other time is a `bigint`, of the unit of its type.
    /// - A list or an array of `u8` is a `Uint8Array`, and a `bitset` a `boolean[]`.
    /// - An optional value is the value or `null`, and an option of an option is in an array.
    pub(crate) fn native_type(&mut self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(general) => Self::general_type(*general).to_string(),
            TypeTag::Integer(integer) => Self::integer_type(*integer).to_string(),
            TypeTag::Float(FloatType::Float128) => "pp.Float128".to_string(),
            TypeTag::Float(_) | TypeTag::Probability(_) => "number".to_string(),
            TypeTag::Fixed(_) => "bigint".to_string(),
            TypeTag::Time(TimeType::Date | TimeType::TimeOfDay) => "number".to_string(),
            TypeTag::Time(_) => "bigint".to_string(),
            TypeTag::Named(name) => self.named(name.to_ref()),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                if is_byte(base) {
                    "Uint8Array".to_string()
                } else {
                    format!("{}[]", self.element_type(base))
                }
            }
            TypeTag::Set { base } => format!("Set<{}>", self.native_type(base)),
            TypeTag::Map { key, value } => {
                format!(
                    "Map<{}, {}>",
                    self.native_type(key),
                    self.native_type(value)
                )
            }
            TypeTag::Option { base } if matches!(**base, TypeTag::Option { .. }) => {
                format!("[{}] | null", self.native_type(base))
            }
            TypeTag::Option { base } => format!("{} | null", self.native_type(base)),
        }
    }

    /// Gets the native type of an element of a list or an array, in parentheses when a union.
    fn element_type(&mut self, type_tag: &TypeTag) -> String {
        let native: String = self.native_type(type_tag);
        if matches!(type_tag, TypeTag::Option { .. }) {
            format!("({native})")
        } else {
            native
        }
    }

    /// Gets the native type of the `general` type.
    const fn general_type(general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "boolean",
            GeneralType::Uuid | GeneralType::Character | GeneralType::String => "string",
            GeneralType::Bitset => "boolean[]",
            GeneralType::BigInt => "bigint",
        }
    }

    /// Gets the native type of the `integer` type.
    pub(super) const fn integer_type(integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt64
            | IntegerType::UnsignedInt128
            | IntegerType::SignedInt64
            | IntegerType::SignedInt128 => "bigint",
            _ => "number",
        }
    }
}
