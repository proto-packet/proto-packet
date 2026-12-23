use crate::rust::{ProjectContext, RustGenerator, ValueCheck};
use code_gen::rust::{RustPrimitive, RustType};
use proto_packet_tree::{
    FixedType, FloatType, GeneralType, IntegerType, ProbabilityType, QualifiedName, TimeType,
    TypeTag,
};
use std::collections::BTreeSet;

impl RustGenerator {
    //! Rust Types

    /// Gets the Rust type of the `type_tag`.
    pub(crate) fn rust_type(
        &self,
        project_context: &ProjectContext,
        type_tag: &TypeTag,
    ) -> RustType {
        match type_tag {
            TypeTag::General(general) => self.rust_general(*general),
            TypeTag::Integer(integer) => self.rust_integer(*integer),
            TypeTag::Float(float) => self.rust_float(*float),
            TypeTag::Fixed(fixed) => self.rust_fixed(*fixed),
            TypeTag::Probability(probability) => self.rust_probability(*probability),
            TypeTag::Time(time) => self.rust_time(*time),
            TypeTag::Named(name) => {
                RustType::from(self.rust_named_path(project_context, name.to_ref()))
            }
            TypeTag::List { base } => self.rust_type(project_context, base).to_vec(),
            TypeTag::Array { len, base } => RustType::from(format!(
                "[{}; {len}]",
                self.rust_type(project_context, base)
            )),
            TypeTag::Set { base } => RustType::from(format!(
                "std::collections::BTreeSet<{}>",
                self.rust_type(project_context, base)
            )),
            TypeTag::Map { key, value } => RustType::from(format!(
                "std::collections::BTreeMap<{}, {}>",
                self.rust_type(project_context, key),
                self.rust_type(project_context, value)
            )),
            TypeTag::Option { base } => self.rust_type(project_context, base).to_option(),
        }
    }

    /// Gets the Rust type of the value type of the `check`.
    pub(crate) fn value_check_type(&self, check: ValueCheck) -> RustType {
        match check {
            ValueCheck::Float16 => self.rust_float(FloatType::Float16),
            ValueCheck::Float32 => self.rust_float(FloatType::Float32),
            ValueCheck::Float64 => self.rust_float(FloatType::Float64),
            ValueCheck::Float128 => self.rust_float(FloatType::Float128),
            ValueCheck::Fixed(fixed) => self.rust_fixed(fixed),
            ValueCheck::Char => self.rust_general(GeneralType::Character),
            ValueCheck::TimeOfDay => self.rust_time(TimeType::TimeOfDay),
        }
    }

    /// Gets the function of the runtime's `support` module that does the `check`.
    ///
    /// # Note
    /// - The function takes the bytes and the offset of the value. (ex: `check_f32`)
    pub(crate) fn value_check_function(&self, check: ValueCheck) -> String {
        match check.name() {
            Some(name) => name.to_string(),
            None => format!("check_value::<{}>", self.value_check_type(check)),
        }
    }

    /// Gets the Rust type of the `time` type, from the runtime.
    fn rust_time(&self, time: TimeType) -> RustType {
        let name: &str = match time {
            TimeType::Nanotime => "Nanotime",
            TimeType::Microtime => "Microtime",
            TimeType::Millitime => "Millitime",
            TimeType::Date => "Date",
            TimeType::Duration => "Duration",
            TimeType::TimeOfDay => "TimeOfDay",
        };
        RustType::from(format!("{}::{name}", Self::TYPES))
    }

    /// Gets the Rust type of the `general` type.
    fn rust_general(&self, general: GeneralType) -> RustType {
        match general {
            GeneralType::Boolean => RustPrimitive::Boolean.into(),
            GeneralType::Uuid => RustType::from(format!("{}::Uuid", Self::TYPES)),
            GeneralType::Character => RustPrimitive::Character.into(),
            GeneralType::String => RustType::from("String"),
            GeneralType::Bitset => RustType::from(format!("{}::Bitset", Self::TYPES)),
            GeneralType::BigInt => RustType::from(format!("{}::BigInt", Self::TYPES)),
        }
    }

    /// Gets the Rust type of the `integer` type.
    fn rust_integer(&self, integer: IntegerType) -> RustType {
        match integer {
            IntegerType::UnsignedInt8 => RustPrimitive::UnsignedInt8.into(),
            IntegerType::UnsignedInt16 => RustPrimitive::UnsignedInt16.into(),
            IntegerType::UnsignedInt32 => RustPrimitive::UnsignedInt32.into(),
            IntegerType::UnsignedInt64 => RustPrimitive::UnsignedInt64.into(),
            IntegerType::UnsignedInt128 => RustPrimitive::UnsignedInt128.into(),
            IntegerType::SignedInt8 => RustPrimitive::SignedInt8.into(),
            IntegerType::SignedInt16 => RustPrimitive::SignedInt16.into(),
            IntegerType::SignedInt32 => RustPrimitive::SignedInt32.into(),
            IntegerType::SignedInt64 => RustPrimitive::SignedInt64.into(),
            IntegerType::SignedInt128 => RustPrimitive::SignedInt128.into(),
        }
    }

    /// Gets the Rust type of the `float` type, from the runtime.
    ///
    /// # Note
    /// - A float of the runtime is normalized, so it has one NaN and one zero.
    fn rust_float(&self, float: FloatType) -> RustType {
        let name: &str = match float {
            FloatType::Float16 => "Float16",
            FloatType::Float32 => "Float32",
            FloatType::Float64 => "Float64",
            FloatType::Float128 => "Float128",
        };
        RustType::from(format!("{}::{name}", Self::TYPES))
    }

    /// Gets the Rust type of the `fixed` type, from the runtime.
    ///
    /// # Note
    /// - The precision and the scale are const generics, so the type checks its own digits.
    fn rust_fixed(&self, fixed: FixedType) -> RustType {
        let name: &str = if fixed.is_i64() {
            "Fixed64"
        } else {
            "Fixed128"
        };
        RustType::from(format!(
            "{}::{name}<{}, {}>",
            Self::TYPES,
            fixed.precision(),
            fixed.scale()
        ))
    }

    /// Gets the Rust type of the `probability` type, from the runtime.
    fn rust_probability(&self, probability: ProbabilityType) -> RustType {
        let name: &str = match probability {
            ProbabilityType::Probability8 => "Probability8",
            ProbabilityType::Probability16 => "Probability16",
            ProbabilityType::Probability32 => "Probability32",
        };
        RustType::from(format!("{}::{name}", Self::TYPES))
    }

    /// Checks if the native type holds a field or a case of the `type_tag` in a `Box`.
    ///
    /// # Note
    /// - `is_boxed` is if the schema boxes the field or the case.
    /// - The rule is the one of the layout. (see [crate::ProjectLayout::is_held_boxed])
    pub(crate) fn is_field_boxed(
        &self,
        project_context: &ProjectContext,
        is_boxed: bool,
        type_tag: &TypeTag,
    ) -> bool {
        project_context.layout().is_held_boxed(is_boxed, type_tag)
    }

    /// Checks if the Rust type of the `type_tag` is `Copy`.
    ///
    /// # Note
    /// - The `copy_types` are the names of the structs and the enums that are `Copy`.
    pub(crate) fn is_type_copy(
        &self,
        copy_types: &BTreeSet<QualifiedName>,
        type_tag: &TypeTag,
    ) -> bool {
        match type_tag {
            TypeTag::General(GeneralType::Boolean | GeneralType::Uuid | GeneralType::Character) => {
                true
            }
            TypeTag::General(GeneralType::String | GeneralType::Bitset | GeneralType::BigInt) => {
                false
            }
            TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => true,
            TypeTag::Named(name) => copy_types.contains(name.value()),
            TypeTag::List { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => false,
            TypeTag::Array { base, .. } | TypeTag::Option { base } => {
                self.is_type_copy(copy_types, base)
            }
        }
    }
}
