use crate::go::var::{receiver, unparen};
use crate::go::{GoCode, GoFile, GoKind, Slot};
use crate::{TypeLayout, is_byte};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag};

/// How the decoding of a value fails and how many levels its values have.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct Dec<'a> {
    /// The start of the statement that returns an error. (ex: `return false, `)
    pub(crate) fail: &'a str,

    /// The expression of the levels left for the values. (ex: `levels-1`)
    pub(crate) levels: &'a str,
}

impl GoFile<'_> {
    //! Decode

    /// Writes the decoding of the exact `src` bytes of a value of the `type_tag` into `dst`.
    ///
    /// # Note
    /// - The length of a fixed-size value is checked unless it is `checked` already.
    /// - The `dst` is a place that holds the zero value.
    pub(crate) fn decode(
        &self,
        code: &mut GoCode,
        type_tag: &TypeTag,
        src: &str,
        dst: &str,
        dec: Dec<'_>,
        checked: bool,
    ) {
        if !checked
            && !matches!(self.kind(type_tag), Some(GoKind::Struct | GoKind::Message))
            && !matches!(type_tag, TypeTag::Option { .. })
            && let Some(size) = self.type_layout(type_tag).value_size()
        {
            code.check(
                format!("protopacket.CheckLen({src}, {size})").as_str(),
                dec.fail,
            );
        }
        let fail: &str = dec.fail;
        match type_tag {
            TypeTag::General(general) => match general {
                GeneralType::Boolean => {
                    code.check(
                        format!("protopacket.DecodeBool({src}, &{dst})").as_str(),
                        fail,
                    );
                }
                GeneralType::Uuid => {
                    code.line(format!("{dst} = protopacket.DecodeUUID({src})").as_str());
                }
                GeneralType::Character => {
                    code.check(
                        format!("protopacket.DecodeChar({src}, &{dst})").as_str(),
                        fail,
                    );
                }
                GeneralType::String => {
                    code.check(
                        format!("protopacket.DecodeString({src}, &{dst})").as_str(),
                        fail,
                    );
                }
                GeneralType::Bitset => {
                    code.check(
                        format!("protopacket.DecodeBitset({src}, &{dst})").as_str(),
                        fail,
                    );
                }
                GeneralType::BigInt => {
                    code.check(
                        format!("protopacket.DecodeBigInt({src}, &{dst})").as_str(),
                        fail,
                    );
                }
            },
            TypeTag::Integer(integer) => {
                let value: String = match integer {
                    IntegerType::UnsignedInt8 => format!("{src}[0]"),
                    IntegerType::SignedInt8 => format!("int8({src}[0])"),
                    IntegerType::UnsignedInt16 => format!("protopacket.DecodeUint16({src})"),
                    IntegerType::UnsignedInt32 => format!("protopacket.DecodeUint32({src})"),
                    IntegerType::UnsignedInt64 => format!("protopacket.DecodeUint64({src})"),
                    IntegerType::UnsignedInt128 => format!("protopacket.DecodeUint128({src})"),
                    IntegerType::SignedInt16 => format!("protopacket.DecodeInt16({src})"),
                    IntegerType::SignedInt32 => format!("protopacket.DecodeInt32({src})"),
                    IntegerType::SignedInt64 => format!("protopacket.DecodeInt64({src})"),
                    IntegerType::SignedInt128 => format!("protopacket.DecodeInt128({src})"),
                };
                code.line(format!("{dst} = {value}").as_str());
            }
            TypeTag::Float(float) => {
                let fn_name: &str = match float {
                    FloatType::Float16 => "DecodeFloat16",
                    FloatType::Float32 => "DecodeFloat32",
                    FloatType::Float64 => "DecodeFloat64",
                    FloatType::Float128 => "DecodeFloat128",
                };
                code.check(
                    format!("protopacket.{fn_name}({src}, &{dst})").as_str(),
                    fail,
                );
            }
            TypeTag::Fixed(fixed) => {
                let fn_name: &str = if fixed.is_i64() {
                    "DecodeFixed64"
                } else {
                    "DecodeFixed128"
                };
                code.check(
                    format!("protopacket.{fn_name}({src}, &{dst})").as_str(),
                    fail,
                );
            }
            TypeTag::Probability(probability) => {
                let value: String = match probability {
                    ProbabilityType::Probability8 => format!("{src}[0]"),
                    ProbabilityType::Probability16 => format!("protopacket.DecodeUint16({src})"),
                    ProbabilityType::Probability32 => format!("protopacket.DecodeUint32({src})"),
                };
                let go_type: String = self.go_type(type_tag);
                code.line(format!("{dst} = {go_type}({value})").as_str());
            }
            TypeTag::Time(time) => match time {
                TimeType::TimeOfDay => {
                    code.check(
                        format!("protopacket.DecodeTimeOfDay({src}, &{dst})").as_str(),
                        fail,
                    );
                }
                TimeType::Date => {
                    let value: String = format!("protopacket.Date(protopacket.DecodeInt32({src}))");
                    code.line(format!("{dst} = {value}").as_str());
                }
                _ => {
                    let go_type: String = self.go_type(type_tag);
                    let value: String = format!("{go_type}(protopacket.DecodeInt64({src}))");
                    code.line(format!("{dst} = {value}").as_str());
                }
            },
            TypeTag::Named(name) => match self.kind(type_tag) {
                Some(GoKind::Enum) => {
                    let call: String = format!("protopacket.DecodeEnum({src}, (*uint16)(&{dst}))");
                    code.check(call.as_str(), fail);
                }
                Some(GoKind::Variant) => {
                    let decode: String = self.variant_fn(name.to_ref(), "Decode", "Packet");
                    let call: String = format!("{decode}({src}, {}, &{dst})", dec.levels);
                    code.check(call.as_str(), fail);
                }
                _ => {
                    let call: String =
                        format!("{}.DecodePacket({src}, {})", receiver(dst), dec.levels);
                    code.check(call.as_str(), fail);
                }
            },
            TypeTag::List { base } => self.decode_list(code, base, src, dst, dec, false),
            TypeTag::Set { base } => self.decode_list(code, base, src, dst, dec, true),
            TypeTag::Array { len, base } => self.decode_array(code, base, len.get(), src, dst, dec),
            TypeTag::Map { key, value } => self.decode_map(code, key, value, src, dst, dec),
            TypeTag::Option { base } => self.decode_option(
                code,
                base,
                src,
                &Slot::Option(dst.to_string()),
                dec,
                checked,
            ),
        }
    }

    /// Writes the decoding of the exact `src` bytes of an optional value of the `base` type into
    /// its `slot`.
    pub(crate) fn decode_option(
        &self,
        code: &mut GoCode,
        base: &TypeTag,
        src: &str,
        slot: &Slot,
        dec: Dec<'_>,
        checked: bool,
    ) {
        let n: usize = code.temp();
        let go_type: String = self.go_type(base);
        let value: String = slot.value();
        match self.kind(base) {
            Some(GoKind::Enum) => {
                if !checked {
                    code.check(format!("protopacket.CheckLen({src}, 2)").as_str(), dec.fail);
                }
                code.open(
                    format!("if tag{n} := protopacket.DecodeUint16({src}); tag{n} != 0 {{")
                        .as_str(),
                );
                code.line(format!("{value} = {go_type}(tag{n})").as_str());
            }
            Some(GoKind::Variant) => {
                code.open(format!("if len({src}) > 0 {{").as_str());
                if let Some(before) = slot.before_set(go_type.as_str()) {
                    code.line(before.as_str());
                }
                self.decode(code, base, src, value.as_str(), dec, checked);
            }
            _ => {
                if !checked
                    && let TypeLayout::Bytes { size } = TypeLayout::option(self.layout(), base)
                {
                    code.check(
                        format!("protopacket.CheckLen({src}, {size})").as_str(),
                        dec.fail,
                    );
                }
                let size: String = match self.type_layout(base).value_size() {
                    Some(size) => size.to_string(),
                    None => "-1".to_string(),
                };
                code.open(
                    format!(
                        "if s{n}, ok{n}, err := protopacket.Optional({src}, {size}); err != nil {{"
                    )
                    .as_str(),
                );
                code.line(format!("{}err", dec.fail).as_str());
                code.reopen(format!("}} else if ok{n} {{").as_str());
                if let Some(before) = slot.before_set(go_type.as_str()) {
                    code.line(before.as_str());
                }
                let src: String = format!("s{n}");
                self.decode(code, base, src.as_str(), value.as_str(), dec, true);
            }
        }
        if let Some(after) = slot.after_set() {
            code.line(after.as_str());
        }
        code.close();
    }

    /// Writes the decoding of the exact `src` bytes of a list or a set of the `base` type.
    fn decode_list(
        &self,
        code: &mut GoCode,
        base: &TypeTag,
        src: &str,
        dst: &str,
        dec: Dec<'_>,
        is_set: bool,
    ) {
        let n: usize = code.temp();
        match self.type_layout(base) {
            TypeLayout::Bit => {
                code.check(
                    format!("protopacket.DecodeBitList({src}, &{dst})").as_str(),
                    dec.fail,
                );
            }
            TypeLayout::Bytes { .. } if is_byte(base) && !is_set => {
                code.line(format!("{dst} = protopacket.DecodeBytes({src})").as_str());
            }
            layout => {
                code.open(format!("if s{n} := {src}; len(s{n}) > 0 {{").as_str());
                let element: String = match layout {
                    TypeLayout::Bytes { size } if size > 0 => {
                        let count: String = format!("protopacket.PackedCount(s{n}, {size})");
                        code.line(format!("count{n}, err := {count}").as_str());
                        format!("protopacket.Slot(s{n}, {size}, i{n})")
                    }
                    _ => {
                        code.line(format!("count{n}, err := protopacket.ListCount(s{n})").as_str());
                        format!("protopacket.Element(s{n}[4:], count{n}, i{n})")
                    }
                };
                code.open("if err != nil {");
                code.line(format!("{}err", dec.fail).as_str());
                code.close();
                code.line(
                    format!("{dst} = make({}, count{n})", self.go_type_of_list(base)).as_str(),
                );
                code.open(format!("for i{n} := range {} {{", unparen(dst)).as_str());
                let checked: bool = matches!(layout, TypeLayout::Bytes { size } if size > 0);
                let place: String = format!("{dst}[i{n}]");
                self.decode(code, base, element.as_str(), place.as_str(), dec, checked);
                code.close();
                code.close();
            }
        }
        if is_set {
            let compare: String = self.compare_fn(base, 0);
            code.open(format!("if !protopacket.StrictlyIncreasing({dst}, {compare}) {{").as_str());
            code.line(format!("{}protopacket.ErrInvalidSet", dec.fail).as_str());
            code.close();
        }
    }

    /// Gets the Go type of a list of the `base` type.
    fn go_type_of_list(&self, base: &TypeTag) -> String {
        self.go_type(&TypeTag::List {
            base: Box::new(base.clone()),
        })
    }

    /// Writes the decoding of the exact `src` bytes of an array of the `len` of the `base` type.
    fn decode_array(
        &self,
        code: &mut GoCode,
        base: &TypeTag,
        len: u32,
        src: &str,
        dst: &str,
        dec: Dec<'_>,
    ) {
        let n: usize = code.temp();
        match self.type_layout(base) {
            TypeLayout::Bit => {
                code.check(
                    format!("protopacket.DecodeBitArray({src}, {dst}[:])").as_str(),
                    dec.fail,
                );
            }
            TypeLayout::Bytes { size } => {
                if is_byte(base) {
                    code.line(format!("copy({dst}[:], {src})").as_str());
                } else if size > 0 {
                    code.open(format!("for i{n} := range {} {{", unparen(dst)).as_str());
                    let element: String = format!("protopacket.Slot({src}, {size}, i{n})");
                    let place: String = format!("{dst}[i{n}]");
                    self.decode(code, base, element.as_str(), place.as_str(), dec, true);
                    code.close();
                } else {
                    code.open(format!("for i{n} := range {} {{", unparen(dst)).as_str());
                    let place: String = format!("{dst}[i{n}]");
                    self.decode(code, base, src, place.as_str(), dec, true);
                    code.close();
                }
            }
            TypeLayout::Tail => {
                code.line(format!("s{n} := {src}").as_str());
                let check: String = format!("protopacket.CheckEnds(s{n}, {len})");
                code.check(check.as_str(), dec.fail);
                code.open(format!("for i{n} := range {} {{", unparen(dst)).as_str());
                let element: String = format!("protopacket.Element(s{n}, {len}, i{n})");
                let place: String = format!("{dst}[i{n}]");
                self.decode(code, base, element.as_str(), place.as_str(), dec, false);
                code.close();
            }
        }
    }

    /// Writes the decoding of the exact `src` bytes of a map of the `key` and `value` types.
    fn decode_map(
        &self,
        code: &mut GoCode,
        key: &TypeTag,
        value: &TypeTag,
        src: &str,
        dst: &str,
        dec: Dec<'_>,
    ) {
        let n: usize = code.temp();
        code.open(format!("if s{n} := {src}; len(s{n}) > 0 {{").as_str());
        code.line(format!("keys{n}, values{n}, err := protopacket.MapKeys(s{n})").as_str());
        code.open("if err != nil {");
        code.line(format!("{}err", dec.fail).as_str());
        code.close();
        let key_layout: TypeLayout = self.type_layout(key);
        let key_src: Option<String> = match key_layout {
            TypeLayout::Bit => {
                code.line(format!("var keyBits{n} []bool").as_str());
                let call: String = format!("protopacket.DecodeBitList(keys{n}, &keyBits{n})");
                code.check(call.as_str(), dec.fail);
                code.line(format!("count{n} := len(keyBits{n})").as_str());
                None
            }
            TypeLayout::Bytes { size } if size > 0 => {
                code.line(
                    format!("count{n}, err := protopacket.PackedCount(keys{n}, {size})").as_str(),
                );
                code.open("if err != nil {");
                code.line(format!("{}err", dec.fail).as_str());
                code.close();
                Some(format!("protopacket.Slot(keys{n}, {size}, i{n})"))
            }
            _ => {
                code.line(format!("count{n}, err := protopacket.ListCount(keys{n})").as_str());
                code.open("if err != nil {");
                code.line(format!("{}err", dec.fail).as_str());
                code.close();
                Some(format!("protopacket.Element(keys{n}[4:], count{n}, i{n})"))
            }
        };
        let value_layout: TypeLayout = self.type_layout(value);
        let value_src: Option<String> = match value_layout {
            TypeLayout::Bit => {
                let len: String = format!("protopacket.CheckLen(values{n}, (count{n}+7)/8)");
                code.check(len.as_str(), dec.fail);
                code.line(format!("valueBits{n} := make([]bool, count{n})").as_str());
                let call: String = format!("protopacket.DecodeBitArray(values{n}, valueBits{n})");
                code.check(call.as_str(), dec.fail);
                None
            }
            TypeLayout::Bytes { size } => {
                let len: String = format!("protopacket.CheckLen(values{n}, count{n}*{size})");
                code.check(len.as_str(), dec.fail);
                Some(format!("protopacket.Slot(values{n}, {size}, i{n})"))
            }
            TypeLayout::Tail => {
                let ends: String = format!("protopacket.CheckEnds(values{n}, count{n})");
                code.check(ends.as_str(), dec.fail);
                Some(format!("protopacket.Element(values{n}, count{n}, i{n})"))
            }
        };
        let entry: String = format!(
            "protopacket.Entry[{}, {}]",
            self.go_type(key),
            self.go_type(value)
        );
        code.line(format!("ents{n} := make([]{entry}, count{n})").as_str());
        code.open(format!("for i{n} := range ents{n} {{").as_str());
        let key_place: String = format!("ents{n}[i{n}].Key");
        match key_src {
            Some(key_src) => {
                let checked: bool = matches!(key_layout, TypeLayout::Bytes { size } if size > 0);
                self.decode(
                    code,
                    key,
                    key_src.as_str(),
                    key_place.as_str(),
                    dec,
                    checked,
                );
            }
            None => code.line(format!("{key_place} = keyBits{n}[i{n}]").as_str()),
        }
        let value_place: String = format!("ents{n}[i{n}].Value");
        match value_src {
            Some(value_src) => {
                let checked: bool = value_layout != TypeLayout::Tail;
                self.decode(
                    code,
                    value,
                    value_src.as_str(),
                    value_place.as_str(),
                    dec,
                    checked,
                );
            }
            None => code.line(format!("{value_place} = valueBits{n}[i{n}]").as_str()),
        }
        code.close();
        let compare: String = self.compare_fn(key, 0);
        code.open(
            format!("if !protopacket.StrictlyIncreasingKeys(ents{n}, {compare}) {{").as_str(),
        );
        code.line(format!("{}protopacket.ErrInvalidMap", dec.fail).as_str());
        code.close();
        if self.context().is_comparable(key) {
            let go_type: String = self.go_type(&TypeTag::Map {
                key: Box::new(key.clone()),
                value: Box::new(value.clone()),
            });
            code.line(format!("{dst} = make({go_type}, count{n})").as_str());
            code.open(format!("for i{n} := range ents{n} {{").as_str());
            code.line(format!("{dst}[ents{n}[i{n}].Key] = ents{n}[i{n}].Value").as_str());
            code.close();
        } else {
            code.line(format!("{dst} = ents{n}").as_str());
        }
        code.close();
    }

    /// Gets a package-level fn of the variant with the `name`, as `{prefix}{Name}{suffix}`.
    pub(crate) fn variant_fn(
        &self,
        name: proto_packet_tree::QualifiedNameRef<'_>,
        prefix: &str,
        suffix: &str,
    ) -> String {
        let go_name: &str = self.context().named(name).name.as_str();
        self.qualify(name, format!("{prefix}{go_name}{suffix}").as_str())
    }
}
