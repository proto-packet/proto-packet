use crate::cpp::{CppGenerator, ProjectContext};
use proto_packet_tree::{
    FloatType, GeneralType, IntegerType, ProbabilityType, QualifiedNameRef, TimeType, TypeTag,
};

impl CppGenerator {
    //! Native Types

    /// Gets the C++ type of the `type_tag`.
    pub(crate) fn native_type(&self, cx: &ProjectContext, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(general) => self.native_general(*general).to_string(),
            TypeTag::Integer(integer) => self.native_integer(*integer).to_string(),
            TypeTag::Float(float) => self.native_float(*float).to_string(),
            TypeTag::Fixed(fixed) => format!(
                "proto_packet::Fixed<{}, {}>",
                fixed.precision(),
                fixed.scale()
            ),
            TypeTag::Probability(probability) => {
                format!("proto_packet::{}", self.probability_name(*probability))
            }
            TypeTag::Time(time) => format!("proto_packet::{}", self.time_name(*time)),
            TypeTag::Named(name) => self.qualified_name(cx, name.to_ref()),
            TypeTag::List { base } => format!("std::vector<{}>", self.native_type(cx, base)),
            TypeTag::Array { len, base } => {
                format!("std::array<{}, {len}>", self.native_type(cx, base))
            }
            TypeTag::Set { base } => format!("proto_packet::Set<{}>", self.native_type(cx, base)),
            TypeTag::Map { key, value } => format!(
                "proto_packet::Map<{}, {}>",
                self.native_type(cx, key),
                self.native_type(cx, value)
            ),
            TypeTag::Option { base } => format!("std::optional<{}>", self.native_type(cx, base)),
        }
    }

    /// Gets the C++ type of a field or a case of the `type_tag`, which the schema `is_boxed`.
    ///
    /// # Note
    /// - An optional value is boxed as its base type, so an absent one has no box.
    pub(crate) fn member_type(
        &self,
        cx: &ProjectContext,
        type_tag: &TypeTag,
        is_boxed: bool,
    ) -> String {
        if !cx.layout().is_held_boxed(is_boxed, type_tag) {
            return self.native_type(cx, type_tag);
        }
        match type_tag {
            TypeTag::Option { base } => {
                format!(
                    "std::optional<proto_packet::Box<{}>>",
                    self.native_type(cx, base)
                )
            }
            _ => format!("proto_packet::Box<{}>", self.native_type(cx, type_tag)),
        }
    }

    /// Gets the fully qualified C++ name of the type with the linked `name`.
    ///
    /// (ex: `::app::shapes::Point`)
    pub(crate) fn qualified_name(&self, cx: &ProjectContext, name: QualifiedNameRef<'_>) -> String {
        let type_name: &str = cx.type_cpp_name(name);
        match name.mod_path() {
            Some(mod_path) => format!("::{}::{type_name}", self.namespace_of(cx, mod_path)),
            None => format!("::{type_name}"),
        }
    }

    /// Gets the C++ type of the `general` type.
    fn native_general(&self, general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "bool",
            GeneralType::Uuid => "proto_packet::Uuid",
            GeneralType::Character => "char32_t",
            GeneralType::String => "std::string",
            GeneralType::Bitset => "proto_packet::Bitset",
            GeneralType::BigInt => "proto_packet::BigInt",
        }
    }

    /// Gets the C++ type of the `float` type.
    ///
    /// # Note
    /// - An `f16` and an `f128` are their bits, since C++20 has no such types.
    fn native_float(&self, float: FloatType) -> &'static str {
        match float {
            FloatType::Float16 => "proto_packet::Float16",
            FloatType::Float32 => "float",
            FloatType::Float64 => "double",
            FloatType::Float128 => "proto_packet::Float128",
        }
    }

    /// Gets the name of the `probability` type in the runtime.
    fn probability_name(&self, probability: ProbabilityType) -> &'static str {
        match probability {
            ProbabilityType::Probability8 => "Probability8",
            ProbabilityType::Probability16 => "Probability16",
            ProbabilityType::Probability32 => "Probability32",
        }
    }

    /// Gets the C++ type of the `integer` type.
    fn native_integer(&self, integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt8 => "std::uint8_t",
            IntegerType::UnsignedInt16 => "std::uint16_t",
            IntegerType::UnsignedInt32 => "std::uint32_t",
            IntegerType::UnsignedInt64 => "std::uint64_t",
            IntegerType::UnsignedInt128 => "proto_packet::u128",
            IntegerType::SignedInt8 => "std::int8_t",
            IntegerType::SignedInt16 => "std::int16_t",
            IntegerType::SignedInt32 => "std::int32_t",
            IntegerType::SignedInt64 => "std::int64_t",
            IntegerType::SignedInt128 => "proto_packet::i128",
        }
    }

    /// Gets the name of the `time` type in the runtime.
    fn time_name(&self, time: TimeType) -> &'static str {
        match time {
            TimeType::Nanotime => "Nanotime",
            TimeType::Microtime => "Microtime",
            TimeType::Millitime => "Millitime",
            TimeType::Date => "Date",
            TimeType::Duration => "Duration",
            TimeType::TimeOfDay => "TimeOfDay",
        }
    }
}

impl CppGenerator {
    //! Default Values

    /// Gets the default value of a field or a case of the `type_tag`, which the schema `is_boxed`.
    ///
    /// Returns `None` when its type has a default constructor that sets its value.
    ///
    /// # Note
    /// - An enum is its first case, which is a value it can encode.
    /// - An array is its elements' defaults. (ex: an array of enums is filled with the first case)
    /// - An array of values of a class type has the defaults of its constructor.
    /// - A time point has a default constructor that sets it to 1970-01-01.
    /// - A `u128`, an `i128`, an `f16`, an `f128`, a decimal and a probability are 0 by their
    ///   default constructor.
    /// - Any other value is zeros. (ex: a number or a duration)
    /// - A box holds the default of its value, and a box of zeros is its default constructor.
    pub(crate) fn default_value(
        &self,
        cx: &ProjectContext,
        type_tag: &TypeTag,
        is_boxed: bool,
    ) -> Option<String> {
        if cx.layout().is_held_boxed(is_boxed, type_tag) {
            return match type_tag {
                TypeTag::Option { .. } => None,
                _ => self
                    .default_value(cx, type_tag, false)
                    .filter(|value: &String| value != "{}"),
            };
        }
        match type_tag {
            TypeTag::Integer(IntegerType::UnsignedInt128 | IntegerType::SignedInt128) => None,
            TypeTag::General(GeneralType::Boolean | GeneralType::Character)
            | TypeTag::Integer(_)
            | TypeTag::Float(FloatType::Float32 | FloatType::Float64)
            | TypeTag::Time(TimeType::Duration | TimeType::TimeOfDay) => Some("{}".to_string()),
            TypeTag::Array { base, len } => {
                self.default_value(cx, base, false)
                    .map(|value: String| match value.as_str() {
                        "{}" => value,
                        _ => format!("proto_packet::filled<{len}>({value})"),
                    })
            }
            TypeTag::Named(name) if cx.layout().is_enum(type_tag) => {
                Some(match cx.first_case(name.to_ref()) {
                    Some(case) => format!("{}::{case}", self.qualified_name(cx, name.to_ref())),
                    None => "{}".to_string(),
                })
            }
            TypeTag::Time(_)
            | TypeTag::General(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Named(_)
            | TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => None,
        }
    }
}
