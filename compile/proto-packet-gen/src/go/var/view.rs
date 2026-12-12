use crate::go::{Dec, GoCode, GoFile, GoKind, GoNames};
use crate::{TypeLayout, is_byte};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag};

impl GoFile<'_> {
    //! Views

    /// Gets the Go type of the view of a value of the `type_tag`, which a ref reads.
    ///
    /// # Note
    /// - A struct, a message or a variant is its ref, & bytes are a slice of the encoded bytes.
    /// - A list, an array, a set or a map is a view that reads an element when it is got.
    /// - An element of a set & a key of a map are read as Go values, to compare with others.
    pub(crate) fn view_type(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Named(name) if self.kind(type_tag) != Some(GoKind::Enum) => {
                let go_name: &str = self.context().named(name.to_ref()).name.as_str();
                self.qualify(name.to_ref(), GoNames.ref_name(go_name).as_str())
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                "[]byte".to_string()
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!("protopacket.ListRef[{}]", self.view_type(base))
            }
            TypeTag::Set { base } => format!("protopacket.SetRef[{}]", self.go_type(base)),
            TypeTag::Map { key, value } => format!(
                "protopacket.MapRef[{}, {}]",
                self.go_type(key),
                self.view_type(value)
            ),
            TypeTag::Option { base } => format!("protopacket.Option[{}]", self.view_type(base)),
            _ => self.go_type(type_tag),
        }
    }

    /// Gets an expression of the view of the checked `src` bytes of a value of the `type_tag`.
    ///
    /// # Note
    /// - The `depth` makes the names of the parameters of a func literal unique.
    pub(crate) fn view_expr(&self, type_tag: &TypeTag, src: &str, depth: usize) -> String {
        if let Some(reader) = self.view_reader(type_tag) {
            return format!("{reader}({src})");
        }
        let next: usize = depth + 1;
        match type_tag {
            TypeTag::List { base } => format!(
                "protopacket.NewListRef({src}, {}, {})",
                self.element_size(base),
                self.view_fn(base, next)
            ),
            TypeTag::Array { len, base } => format!(
                "protopacket.NewArrayRef({src}, {len}, {}, {})",
                self.element_size(base),
                self.view_fn(base, next)
            ),
            TypeTag::Set { base } => format!(
                "protopacket.NewSetRef({src}, {}, {}, {})",
                self.element_size(base),
                self.native_fn(base, next),
                self.compare_fn(base, next)
            ),
            TypeTag::Map { key, value } => format!(
                "protopacket.NewMapRef({src}, {}, {}, {}, {}, {})",
                self.element_size(key),
                self.element_size(value),
                self.native_fn(key, next),
                self.view_fn(value, next),
                self.compare_fn(key, next)
            ),
            TypeTag::Option { base } => match self.kind(base) {
                Some(GoKind::Enum) => {
                    format!("protopacket.ReadEnumOption[{}]({src})", self.go_type(base))
                }
                Some(GoKind::Variant) => {
                    format!(
                        "protopacket.ReadVariantOption[{}]({src})",
                        self.view_type(base)
                    )
                }
                _ => format!(
                    "protopacket.ReadOption({src}, {})",
                    self.view_fn(base, next)
                ),
            },
            _ => unreachable!("a value of the type has a reader"),
        }
    }

    /// Gets a func that reads the view of a value of the `type_tag` from its bytes.
    pub(crate) fn view_fn(&self, type_tag: &TypeTag, depth: usize) -> String {
        if let Some(reader) = self.view_reader(type_tag) {
            return reader;
        }
        let b: String = format!("b{depth}");
        let signature: String = format!("func({b} []byte) {}", self.view_type(type_tag));
        Self::closure(
            signature.as_str(),
            self.view_expr(type_tag, b.as_str(), depth).as_str(),
        )
    }

    /// Gets the fn of the runtime that reads the view of a value of the `type_tag`, if it has one.
    fn view_reader(&self, type_tag: &TypeTag) -> Option<String> {
        let reader: &str = match type_tag {
            TypeTag::General(general) => match general {
                GeneralType::Boolean => "ReadBool",
                GeneralType::Uuid => "DecodeUUID",
                GeneralType::Character => "ReadChar",
                GeneralType::String => "ReadString",
                GeneralType::Bitset => "ReadBitset",
                GeneralType::BigInt => "ReadBigInt",
            },
            TypeTag::Integer(integer) => match integer {
                IntegerType::UnsignedInt8 => "ReadUint8",
                IntegerType::UnsignedInt16 => "DecodeUint16",
                IntegerType::UnsignedInt32 => "DecodeUint32",
                IntegerType::UnsignedInt64 => "DecodeUint64",
                IntegerType::UnsignedInt128 => "DecodeUint128",
                IntegerType::SignedInt8 => "ReadInt8",
                IntegerType::SignedInt16 => "DecodeInt16",
                IntegerType::SignedInt32 => "DecodeInt32",
                IntegerType::SignedInt64 => "DecodeInt64",
                IntegerType::SignedInt128 => "DecodeInt128",
            },
            TypeTag::Float(float) => match float {
                FloatType::Float16 => "ReadFloat16",
                FloatType::Float32 => "ReadFloat32",
                FloatType::Float64 => "ReadFloat64",
                FloatType::Float128 => "ReadFloat128",
            },
            TypeTag::Fixed(fixed) => {
                let width: u8 = if fixed.is_i64() { 64 } else { 128 };
                let digits: String = Self::fixed_digits(*fixed);
                return Some(format!("protopacket.ReadFixed{width}[{digits}]"));
            }
            TypeTag::Probability(probability) => match probability {
                ProbabilityType::Probability8 => "ReadProbability8",
                ProbabilityType::Probability16 => "ReadProbability16",
                ProbabilityType::Probability32 => "ReadProbability32",
            },
            TypeTag::Time(time) => match time {
                TimeType::Date => "ReadDate",
                TimeType::Nanotime => "ReadNanotime",
                TimeType::Microtime => "ReadMicrotime",
                TimeType::Millitime => "ReadMillitime",
                TimeType::Duration => "ReadDuration",
                TimeType::TimeOfDay => "ReadTimeOfDay",
            },
            TypeTag::Named(_) => {
                return Some(match self.kind(type_tag) {
                    Some(GoKind::Enum) => {
                        format!("protopacket.ReadEnum[{}]", self.go_type(type_tag))
                    }
                    _ => format!("protopacket.ReadRef[{}]", self.view_type(type_tag)),
                });
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => "ReadBytes",
            _ => return None,
        };
        Some(format!("protopacket.{reader}"))
    }

    /// Gets the size of an element of the `type_tag` in a list, a set or a map, for the runtime.
    pub(crate) fn element_size(&self, type_tag: &TypeTag) -> String {
        match self.type_layout(type_tag) {
            TypeLayout::Bit => "protopacket.SizeBit".to_string(),
            TypeLayout::Bytes { size } => size.to_string(),
            TypeLayout::Tail => "protopacket.SizeVariable".to_string(),
        }
    }

    /// Gets a func that reads the Go value of a value of the `type_tag` from its checked bytes.
    ///
    /// # Note
    /// - A struct, a message or a variant is read by its ref, & a collection by its decoding.
    pub(crate) fn native_fn(&self, type_tag: &TypeTag, depth: usize) -> String {
        let b: String = format!("b{depth}");
        let go_type: String = self.go_type(type_tag);
        match type_tag {
            TypeTag::List { base } if is_byte(base) => "protopacket.DecodeBytes".to_string(),
            TypeTag::Named(_) if self.kind(type_tag) != Some(GoKind::Enum) => {
                let decode: String = format!("{}({b}).Decode()", self.view_type(type_tag));
                Self::closure(format!("func({b} []byte) {go_type}").as_str(), &decode)
            }
            TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Array { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => {
                let v: String = format!("v{depth}");
                let fail: String = format!("return {v}, ");
                let dec: Dec<'_> = Dec {
                    fail: fail.as_str(),
                    levels: "protopacket.MaxLevels",
                };
                let mut body: GoCode = GoCode::new();
                body.line(format!("var {v} {go_type}").as_str());
                self.decode(&mut body, type_tag, b.as_str(), v.as_str(), dec, false);
                body.line(format!("return {v}, nil").as_str());
                format!(
                    "protopacket.Checked(func({b} []byte) ({go_type}, error) {{\n{}\n}})",
                    GoCode::indented(body)
                )
            }
            _ => self.view_fn(type_tag, depth),
        }
    }
}
