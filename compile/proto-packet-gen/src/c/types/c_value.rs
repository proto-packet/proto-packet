use crate::c::{CContext, CGenerator, CType};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag};

/// A value that a codec measures, writes and reads, with the C expression of its place.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct CValue {
    place: String,
    c_type: CType,
    is_boxed: bool,
    is_nullable: bool,
}

/// How a codec measures, writes and reads a value of a C type.
#[must_use]
#[derive(Clone, Debug)]
enum CCodec {
    /// A scalar, with the suffix of its runtime helpers, its check and whether its read checks it.
    Scalar {
        kind: &'static str,
        check: Option<&'static str>,
        is_loaded: bool,
    },

    /// An enum, which is its `uint16_t` tag number.
    Enum,

    /// A struct, a message or a variant, with its C name.
    Named(String),

    /// Any other C type, with the name of its `pp_type`, which the runtime measures and writes.
    Runtime(String),
}

impl CValue {
    //! Construction

    /// Creates the value at the `place` of a member of the `c_type`, in a box when it is boxed.
    ///
    /// # Note
    /// - The pointer of a box is checked, since it is `NULL` when it is missing.
    pub(crate) fn of_member(place: String, c_type: &CType) -> Self {
        match c_type {
            CType::Boxed(base) => Self {
                place,
                c_type: base.as_ref().clone(),
                is_boxed: true,
                is_nullable: true,
            },
            _ => Self {
                place,
                c_type: c_type.clone(),
                is_boxed: false,
                is_nullable: false,
            },
        }
    }

    /// Creates the value of the `base` type in the box at the `place`.
    ///
    /// # Note
    /// - The pointer of the box isn't checked, since its presence is checked first.
    pub(crate) fn of_present_box(place: String, base: &CType) -> Self {
        Self {
            place,
            c_type: base.clone(),
            is_boxed: true,
            is_nullable: false,
        }
    }
}

impl CValue {
    //! Properties

    /// Gets the length of every encoded value, or `None` for variable lengths.
    pub(crate) fn fixed_size(&self, context: &CContext<'_>) -> Option<usize> {
        context.fixed_size(&self.c_type)
    }

    /// Gets the C expression of the address of the value.
    fn address(&self) -> String {
        if self.is_boxed {
            self.place.clone()
        } else {
            format!("&{}", self.place)
        }
    }

    /// Gets the C expression of the address of the value, as a `void` pointer that `is_const`.
    ///
    /// # Note
    /// - The address of a pointer is cast, since it doesn't turn into a `void` pointer silently.
    fn void_address(&self, is_const: bool) -> String {
        let is_pointer: bool = matches!(self.c_type, CType::OptionBox(_) | CType::Boxed(_));
        if self.is_boxed || !is_pointer {
            self.address()
        } else if is_const {
            format!("(const void *){}", self.address())
        } else {
            format!("(void *){}", self.address())
        }
    }

    /// Gets the C expression of the value itself.
    pub(crate) fn itself(&self) -> String {
        if self.is_boxed {
            format!("*{}", self.place)
        } else {
            self.place.clone()
        }
    }

    /// Gets how the value is measured, written and read.
    ///
    /// # Note
    /// - A scalar or an enum in a box is read by the runtime, since its box is `NULL` with no arena.
    /// - So is a type without a codec.
    fn codec(&self, context: &CContext<'_>) -> CCodec {
        let runtime: CCodec = CCodec::Runtime(context.descriptor(&self.c_type));
        match &self.c_type {
            CType::Scalar(_) if self.is_boxed => runtime,
            CType::Scalar(type_tag) => Self::scalar_codec(type_tag),
            CType::Named(name) if context.is_enum(name) && self.is_boxed => runtime,
            CType::Named(name) if context.is_enum(name) => CCodec::Enum,
            CType::Named(name) => {
                let has_codec: bool = context
                    .type_dec_index(name)
                    .is_some_and(|index: usize| CGenerator::has_codec(&context.type_decs()[index]));
                if has_codec {
                    CCodec::Named(context.type_name(name.value()).to_string())
                } else {
                    runtime
                }
            }
            _ => runtime,
        }
    }

    /// Gets how a value of the `c_type` is read in place.
    ///
    /// # Note
    /// - It is the suffix of its `pp_read_` function and the C expression of its zero.
    /// - It is `None` for a type that the runtime reads, which isn't a number, a `bool` or an enum.
    pub(crate) fn in_place(
        context: &CContext<'_>,
        c_type: &CType,
    ) -> Option<(&'static str, &'static str)> {
        let type_tag: &TypeTag = match c_type {
            CType::Scalar(type_tag) => type_tag,
            CType::Named(name) if context.is_enum(name) => return Some(("u16", "0")),
            _ => return None,
        };
        let CCodec::Scalar { kind, .. } = Self::scalar_codec(type_tag) else {
            return None;
        };
        match kind {
            "u128" | "i128" | "uuid" | "string" | "bitset" | "bigint" | "f16" | "f128" | "p8"
            | "p16" | "p32" => None,
            "bool" => Some(("bool", "false")),
            "char" => Some(("u32", "0")),
            "timeofday" => Some(("u64", "0")),
            "f32" => Some(("f32", "0.0F")),
            "f64" => Some(("f64", "0.0")),
            kind => Some((kind, "0")),
        }
    }

    /// Gets the kind of the scalar `type_tag`, which is the suffix of its functions in the runtime.
    pub(crate) fn scalar_kind(type_tag: &TypeTag) -> Option<&'static str> {
        match Self::scalar_codec(type_tag) {
            CCodec::Scalar { kind, .. } => Some(kind),
            _ => None,
        }
    }

    /// Gets the codec of the scalar `type_tag`.
    fn scalar_codec(type_tag: &TypeTag) -> CCodec {
        let (kind, check, is_loaded): (&str, Option<&str>, bool) = match type_tag {
            TypeTag::General(GeneralType::Boolean) => ("bool", None, true),
            TypeTag::General(GeneralType::Character) => ("char", Some("pp_check_char"), true),
            TypeTag::General(GeneralType::Uuid) => ("uuid", None, false),
            TypeTag::General(GeneralType::String) => ("string", Some("pp_check_string"), true),
            TypeTag::General(GeneralType::Bitset) => ("bitset", Some("pp_check_bitset"), true),
            TypeTag::General(GeneralType::BigInt) => ("bigint", Some("pp_check_bigint"), true),
            TypeTag::Integer(integer) => (Self::integer_kind(*integer), None, false),
            TypeTag::Float(FloatType::Float16) => ("f16", None, true),
            TypeTag::Float(FloatType::Float32) => ("f32", None, true),
            TypeTag::Float(FloatType::Float64) => ("f64", None, true),
            TypeTag::Float(FloatType::Float128) => ("f128", None, true),
            TypeTag::Probability(ProbabilityType::Probability8) => ("p8", None, false),
            TypeTag::Probability(ProbabilityType::Probability16) => ("p16", None, false),
            TypeTag::Probability(ProbabilityType::Probability32) => ("p32", None, false),
            TypeTag::Time(TimeType::Date) => ("i32", None, false),
            TypeTag::Time(TimeType::TimeOfDay) => ("timeofday", Some("pp_check_timeofday"), true),
            _ => ("i64", None, false),
        };
        CCodec::Scalar {
            kind,
            check,
            is_loaded,
        }
    }

    /// Gets the suffix of the runtime helpers of the `integer` type.
    const fn integer_kind(integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt8 => "u8",
            IntegerType::UnsignedInt16 => "u16",
            IntegerType::UnsignedInt32 => "u32",
            IntegerType::UnsignedInt64 => "u64",
            IntegerType::UnsignedInt128 => "u128",
            IntegerType::SignedInt8 => "i8",
            IntegerType::SignedInt16 => "i16",
            IntegerType::SignedInt32 => "i32",
            IntegerType::SignedInt64 => "i64",
            IntegerType::SignedInt128 => "i128",
        }
    }
}

impl CValue {
    //! Codec

    /// Gets the statements that check the value and add its encoded length to the `len`.
    ///
    /// # Note
    /// - A value in the header of a struct has no `len`, since it is only checked.
    /// - The functions it calls add their lengths to `checked`, which isn't used.
    pub(crate) fn measure(&self, context: &CContext<'_>, len: Option<&str>) -> Vec<String> {
        let mut lines: Vec<String> = Vec::default();
        if self.is_nullable {
            lines.push(format!("PP_TRY(pp_check_box({}));", self.place));
        }
        let to: String = format!("&{}", len.unwrap_or("checked"));
        match self.codec(context) {
            CCodec::Scalar {
                check: Some(check), ..
            } if self.fixed_size(context).is_none() => {
                lines.push(format!("PP_TRY({check}({}, {to}));", self.itself()));
            }
            CCodec::Scalar { check, .. } => {
                if let Some(check) = check {
                    lines.push(format!("PP_TRY({check}({}));", self.itself()));
                }
                lines.extend(self.add_fixed_size(context, len));
            }
            CCodec::Enum => {
                lines.push(format!("PP_TRY(pp_check_enum({}));", self.itself()));
                lines.extend(self.add_fixed_size(context, len));
            }
            CCodec::Named(name) => lines.push(format!(
                "PP_TRY({name}_measure({}, levels - 1, {to}));",
                self.address()
            )),
            CCodec::Runtime(descriptor) => lines.push(format!(
                "PP_TRY(pp_measure_value(&{descriptor}, {}, levels - 1, {to}));",
                self.void_address(true)
            )),
        }
        lines
    }

    /// Gets the statement that adds the fixed size of the value to the `len`, if there is one.
    fn add_fixed_size(&self, context: &CContext<'_>, len: Option<&str>) -> Option<String> {
        let size: usize = self.fixed_size(context)?;
        Some(format!("{} += {size};", len?))
    }

    /// Gets the C expression that writes the checked value at the `to`, and gets the end.
    pub(crate) fn put(&self, context: &CContext<'_>, to: &str) -> String {
        match self.codec(context) {
            CCodec::Scalar { kind, .. } => {
                let kind: &str = match kind {
                    "char" => "u32",
                    "timeofday" => "u64",
                    kind => kind,
                };
                format!("pp_put_{kind}({to}, {})", self.itself())
            }
            CCodec::Enum => format!("pp_put_u16({to}, {})", self.itself()),
            CCodec::Named(name) => format!("{name}_write({}, {to})", self.address()),
            CCodec::Runtime(descriptor) => {
                format!(
                    "pp_put_value(&{descriptor}, {}, {to})",
                    self.void_address(true)
                )
            }
        }
    }

    /// Gets the statements that check and read the value of the `n` bytes at the `p`.
    ///
    /// # Note
    /// - The `n` of a fixed-size value that `is_exact` is its size, and is checked otherwise.
    /// - A box gets new memory first, which is `NULL` with no arena.
    pub(crate) fn load(
        &self,
        context: &CContext<'_>,
        p: &str,
        n: &str,
        is_exact: bool,
    ) -> Vec<String> {
        let mut lines: Vec<String> = Vec::default();
        let codec: CCodec = self.codec(context);
        if let Some(size) = self.fixed_size(context)
            && !is_exact
            && !matches!(codec, CCodec::Runtime(_))
        {
            lines.push(format!("PP_TRY(pp_check_len({n}, {size}));"));
        }
        if self.is_boxed {
            let base: String = context.declare(&self.c_type, "");
            lines.push(format!(
                "PP_TRY(pp_load_box(arena, sizeof({base}), _Alignof({base}), (void *)&{}));",
                self.place
            ));
        }
        lines.push(match codec {
            CCodec::Scalar {
                kind,
                is_loaded: false,
                ..
            } => format!("{} = pp_read_{kind}({p});", self.itself()),
            CCodec::Scalar { kind, .. } if self.fixed_size(context).is_some() => {
                format!("PP_TRY(pp_load_{kind}({p}, {}));", self.address())
            }
            CCodec::Scalar { kind, .. } => {
                format!(
                    "PP_TRY(pp_load_{kind}({p}, {n}, arena, {}));",
                    self.address()
                )
            }
            CCodec::Enum => format!("PP_TRY(pp_load_enum({p}, {}));", self.address()),
            CCodec::Named(name) => format!(
                "PP_TRY({name}_read({p}, {n}, arena, levels - 1, {}));",
                self.address()
            ),
            CCodec::Runtime(descriptor) => format!(
                "PP_TRY(pp_load_value(&{descriptor}, {p}, {n}, arena, levels - 1, {}));",
                self.void_address(false)
            ),
        });
        lines
    }
}
