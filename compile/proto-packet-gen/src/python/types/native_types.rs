use crate::python::{ModuleContext, PyExpr, PyType, PythonGenerator};
use crate::{TypeLevels, is_byte};
use proto_packet_tree::{
    FloatType, GeneralType, IntegerType, ProbabilityType, QualifiedName, TimeType, TypeTag,
};

impl PythonGenerator {
    //! Native Types

    /// Gets the Python type of a value of the `type_tag`.
    ///
    /// # Note
    /// - An enum is its class or an `int`, since a tag number it doesn't know stays an `int`.
    /// - A list or an array of `u8` is `bytes`, and any other is a tuple.
    /// - An optional value of an optional type is in a `pp.Some`, so an absent one is `None`.
    /// - An `f128` and a probability are runtime types, since Python has none.
    pub(crate) fn native_type(&self, context: &ModuleContext<'_>, type_tag: &TypeTag) -> PyType {
        match type_tag {
            TypeTag::General(general) => self.general_native_type(*general),
            TypeTag::Integer(_) => PyType::name("int"),
            TypeTag::Float(FloatType::Float128) => PyType::name("pp.Float128"),
            TypeTag::Float(_) => PyType::name("float"),
            TypeTag::Fixed(_) => PyType::name("decimal.Decimal"),
            TypeTag::Probability(probability) => PyType::name(self.probability_class(*probability)),
            TypeTag::Time(time) => PyType::name(self.time_class(*time)),
            TypeTag::Named(name) => {
                let class: PyType = PyType::name(context.class_ref(name));
                if context.is_enum(type_tag) {
                    class.or(PyType::name("int"))
                } else {
                    class
                }
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                if is_byte(base) {
                    PyType::name("bytes")
                } else {
                    self.tuple_type(self.native_type(context, base))
                }
            }
            TypeTag::Set { base } => {
                PyType::subscript("frozenset", vec![self.native_type(context, base)])
            }
            TypeTag::Map { key, value } => PyType::subscript(
                "pp.FrozenMap",
                vec![
                    self.native_type(context, key),
                    self.native_type(context, value),
                ],
            ),
            TypeTag::Option { base } => self.optional_native_type(context, base),
        }
    }

    /// Gets the Python type of an optional value of the `base` type.
    pub(crate) fn optional_native_type(
        &self,
        context: &ModuleContext<'_>,
        base: &TypeTag,
    ) -> PyType {
        let base_type: PyType = self.native_type(context, base);
        if matches!(base, TypeTag::Option { .. }) {
            PyType::subscript("pp.Some", vec![base_type]).optional()
        } else {
            base_type.optional()
        }
    }

    /// Gets the Python type of a value of the `general` type.
    fn general_native_type(&self, general: GeneralType) -> PyType {
        match general {
            GeneralType::Boolean => PyType::name("bool"),
            GeneralType::Uuid => PyType::name("uuid.UUID"),
            GeneralType::Character | GeneralType::String => PyType::name("str"),
            GeneralType::Bitset => self.tuple_type(PyType::name("bool")),
            GeneralType::BigInt => PyType::name("int"),
        }
    }

    /// Gets the class of a value of the `probability` type.
    fn probability_class(&self, probability: ProbabilityType) -> &'static str {
        match probability {
            ProbabilityType::Probability8 => "pp.Probability8",
            ProbabilityType::Probability16 => "pp.Probability16",
            ProbabilityType::Probability32 => "pp.Probability32",
        }
    }

    /// Gets the class of a value of the `time` type.
    fn time_class(&self, time: TimeType) -> &'static str {
        match time {
            TimeType::Nanotime => "pp.Nanotime",
            TimeType::Microtime => "pp.Microtime",
            TimeType::Millitime => "pp.Millitime",
            TimeType::Date => "pp.Date",
            TimeType::Duration => "pp.Duration",
            TimeType::TimeOfDay => "pp.TimeOfDay",
        }
    }

    /// Gets the type of a tuple of any number of values of the `element` type.
    fn tuple_type(&self, element: PyType) -> PyType {
        PyType::subscript("tuple", vec![element, PyType::name("...")])
    }
}

impl PythonGenerator {
    //! Codecs

    /// Gets the code of the codec of a value of the `type_tag`. (ex: `pps.ListCodec(pps.U8)`)
    ///
    /// # Note
    /// - The value is in a type that counts its levels when `counted`.
    pub(crate) fn codec(
        &self,
        context: &ModuleContext<'_>,
        type_tag: &TypeTag,
        counted: bool,
    ) -> PyExpr {
        match type_tag {
            TypeTag::General(general) => PyExpr::atom(self.general_codec(*general)),
            TypeTag::Integer(integer) => PyExpr::atom(self.integer_codec(*integer)),
            TypeTag::Float(float) => PyExpr::atom(self.float_codec(*float)),
            TypeTag::Fixed(fixed) => PyExpr::call(
                "pps.FixedCodec",
                vec![
                    PyExpr::atom(fixed.precision().to_string()),
                    PyExpr::atom(fixed.scale().to_string()),
                ],
            ),
            TypeTag::Probability(probability) => PyExpr::atom(self.probability_codec(*probability)),
            TypeTag::Time(time) => PyExpr::atom(self.time_codec(*time)),
            TypeTag::Named(name) => self.named_codec(context, type_tag, name, counted),
            TypeTag::List { base } => {
                if is_byte(base) {
                    PyExpr::atom("pps.BYTES")
                } else {
                    PyExpr::call("pps.ListCodec", vec![self.codec(context, base, counted)])
                }
            }
            TypeTag::Array { len, base } => {
                let len: PyExpr = PyExpr::atom(len.to_string());
                if is_byte(base) {
                    PyExpr::call("pps.FixedBytesCodec", vec![len])
                } else {
                    let base: PyExpr = self.codec(context, base, counted);
                    PyExpr::call("pps.ArrayCodec", vec![base, len])
                }
            }
            TypeTag::Set { base } => {
                PyExpr::call("pps.SetCodec", vec![self.codec(context, base, counted)])
            }
            TypeTag::Map { key, value } => PyExpr::call(
                "pps.MapCodec",
                vec![
                    self.codec(context, key, counted),
                    self.codec(context, value, counted),
                ],
            ),
            TypeTag::Option { base } => {
                PyExpr::call("pps.OptionCodec", vec![self.codec(context, base, counted)])
            }
        }
    }

    /// Gets the code of the codec of a value of the named `type_tag` with the `name`.
    ///
    /// # Note
    /// - The value is in a type that counts its levels when `counted`.
    /// - In it, a type that can nest but doesn't count its levels has its most levels checked.
    fn named_codec(
        &self,
        context: &ModuleContext<'_>,
        type_tag: &TypeTag,
        name: &QualifiedName,
        counted: bool,
    ) -> PyExpr {
        let codec: PyExpr = PyExpr::atom(context.codec_ref(name));
        let levels: TypeLevels = context.type_levels(type_tag);
        match levels.most() {
            Some(most) if counted && levels.is_nesting() && !levels.is_counted() => {
                PyExpr::call("pps.Uncounted", vec![codec, PyExpr::atom(most.to_string())])
            }
            _ => codec,
        }
    }

    /// Gets the codec of a value of the `general` type.
    fn general_codec(&self, general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "pps.BOOL",
            GeneralType::Uuid => "pps.UUID",
            GeneralType::Character => "pps.CHAR",
            GeneralType::String => "pps.STRING",
            GeneralType::Bitset => "pps.BITSET",
            GeneralType::BigInt => "pps.BIGINT",
        }
    }

    /// Gets the codec of a value of the `float` type.
    fn float_codec(&self, float: FloatType) -> &'static str {
        match float {
            FloatType::Float16 => "pps.F16",
            FloatType::Float32 => "pps.F32",
            FloatType::Float64 => "pps.F64",
            FloatType::Float128 => "pps.F128",
        }
    }

    /// Gets the codec of a value of the `probability` type.
    fn probability_codec(&self, probability: ProbabilityType) -> &'static str {
        match probability {
            ProbabilityType::Probability8 => "pps.P8",
            ProbabilityType::Probability16 => "pps.P16",
            ProbabilityType::Probability32 => "pps.P32",
        }
    }

    /// Gets the codec of a value of the `integer` type.
    pub(crate) fn integer_codec(&self, integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt8 => "pps.U8",
            IntegerType::UnsignedInt16 => "pps.U16",
            IntegerType::UnsignedInt32 => "pps.U32",
            IntegerType::UnsignedInt64 => "pps.U64",
            IntegerType::UnsignedInt128 => "pps.U128",
            IntegerType::SignedInt8 => "pps.I8",
            IntegerType::SignedInt16 => "pps.I16",
            IntegerType::SignedInt32 => "pps.I32",
            IntegerType::SignedInt64 => "pps.I64",
            IntegerType::SignedInt128 => "pps.I128",
        }
    }

    /// Gets the codec of a value of the `time` type.
    pub(crate) fn time_codec(&self, time: TimeType) -> &'static str {
        match time {
            TimeType::Nanotime => "pps.NANOTIME",
            TimeType::Microtime => "pps.MICROTIME",
            TimeType::Millitime => "pps.MILLITIME",
            TimeType::Date => "pps.DATE",
            TimeType::Duration => "pps.DURATION",
            TimeType::TimeOfDay => "pps.TIME_OF_DAY",
        }
    }
}
