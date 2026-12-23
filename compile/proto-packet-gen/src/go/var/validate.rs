use crate::go::{Dec, GoCode, GoFile, GoKind};
use crate::{TypeLayout, is_byte};
use proto_packet_tree::{FloatType, GeneralType, TimeType, TypeTag};

impl GoFile<'_> {
    //! Validate

    /// Writes the check of the exact `src` bytes of a value of the `type_tag`, like its decoding.
    ///
    /// # Note
    /// - The length of a fixed-size value is checked unless it is `checked` already.
    /// - A set and the keys of a map are decoded, to check their order like the decoding does.
    pub(crate) fn validate(
        &self,
        code: &mut GoCode,
        type_tag: &TypeTag,
        src: &str,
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
        let check: &str = match type_tag {
            TypeTag::General(general) => match general {
                GeneralType::Boolean => "CheckBool",
                GeneralType::Character => "CheckChar",
                GeneralType::String => "CheckString",
                GeneralType::Bitset => "CheckBits",
                GeneralType::Uuid => return,
                GeneralType::BigInt => "CheckBigInt",
            },
            TypeTag::Float(FloatType::Float16) => "CheckFloat16",
            TypeTag::Float(FloatType::Float32) => "CheckFloat32",
            TypeTag::Float(FloatType::Float64) => "CheckFloat64",
            TypeTag::Float(FloatType::Float128) => "CheckFloat128",
            TypeTag::Fixed(fixed) => {
                let width: u8 = if fixed.is_i64() { 64 } else { 128 };
                let precision: u8 = fixed.precision();
                let call: String = format!("protopacket.CheckFixed{width}({src}, {precision})");
                code.check(call.as_str(), dec.fail);
                return;
            }
            TypeTag::Time(TimeType::TimeOfDay) => "CheckTimeOfDay",
            TypeTag::Integer(_) | TypeTag::Probability(_) | TypeTag::Time(_) => return,
            TypeTag::Named(_) => {
                if self.kind(type_tag) == Some(GoKind::Enum) {
                    "CheckEnum"
                } else {
                    // gofmt spaces a binary expression that is the only argument
                    let levels: String = dec.levels.replace('-', " - ");
                    let ref_type: String = self.view_type(type_tag);
                    let call: String = format!("{ref_type}({src}).Validate({levels})");
                    code.check(call.as_str(), dec.fail);
                    return;
                }
            }
            TypeTag::List { base } => return self.validate_list(code, base, src, dec),
            TypeTag::Set { .. } => {
                let n: usize = code.temp();
                let set: String = format!("set{n}");
                code.line(format!("var {set} {}", self.go_type(type_tag)).as_str());
                self.decode(code, type_tag, src, set.as_str(), dec, checked);
                return;
            }
            TypeTag::Array { len, base } => {
                return self.validate_array(code, base, len.get(), src, dec);
            }
            TypeTag::Map { key, value } => return self.validate_map(code, key, value, src, dec),
            TypeTag::Option { base } => {
                return self.validate_option(code, base, src, dec, checked);
            }
        };
        code.check(format!("protopacket.{check}({src})").as_str(), dec.fail);
    }

    /// Writes the check of the exact `src` bytes of an optional value of the `base` type.
    pub(crate) fn validate_option(
        &self,
        code: &mut GoCode,
        base: &TypeTag,
        src: &str,
        dec: Dec<'_>,
        checked: bool,
    ) {
        match self.kind(base) {
            Some(GoKind::Enum) => {
                if !checked {
                    code.check(format!("protopacket.CheckLen({src}, 2)").as_str(), dec.fail);
                }
            }
            Some(GoKind::Variant) => {
                code.open(format!("if len({src}) > 0 {{").as_str());
                self.validate(code, base, src, dec, checked);
                code.close();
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
                let n: usize = code.temp();
                let mut value: GoCode = code.sub();
                self.validate(&mut value, base, format!("s{n}").as_str(), dec, true);
                if value.is_empty() {
                    let call: String = format!("protopacket.Optional({src}, {size})");
                    code.open(format!("if _, _, err := {call}; err != nil {{").as_str());
                    code.line(format!("{}err", dec.fail).as_str());
                    code.close();
                } else {
                    code.open(
                        format!(
                            "if s{n}, ok{n}, err := protopacket.Optional({src}, {size}); \
                             err != nil {{"
                        )
                        .as_str(),
                    );
                    code.line(format!("{}err", dec.fail).as_str());
                    code.reopen(format!("}} else if ok{n} {{").as_str());
                    code.join(value);
                    code.close();
                }
            }
        }
    }

    /// Writes the check of the exact `src` bytes of a list of the `base` type.
    fn validate_list(&self, code: &mut GoCode, base: &TypeTag, src: &str, dec: Dec<'_>) {
        let n: usize = code.temp();
        let (count, element, checked): (String, String, bool) = match self.type_layout(base) {
            TypeLayout::Bit => {
                code.check(format!("protopacket.CheckBits({src})").as_str(), dec.fail);
                return;
            }
            TypeLayout::Bytes { .. } if is_byte(base) => return,
            TypeLayout::Bytes { size } if size > 0 => (
                format!("protopacket.PackedCount(s{n}, {size})"),
                format!("protopacket.Slot(s{n}, {size}, i{n})"),
                true,
            ),
            _ => (
                format!("protopacket.ListCount(s{n})"),
                format!("protopacket.Element(s{n}[4:], count{n}, i{n})"),
                false,
            ),
        };
        code.open(format!("if s{n} := {src}; len(s{n}) > 0 {{").as_str());
        let mut value: GoCode = code.sub();
        self.validate(&mut value, base, element.as_str(), dec, checked);
        if value.is_empty() {
            code.open(format!("if _, err := {count}; err != nil {{").as_str());
            code.line(format!("{}err", dec.fail).as_str());
            code.close();
        } else {
            code.line(format!("count{n}, err := {count}").as_str());
            code.open("if err != nil {");
            code.line(format!("{}err", dec.fail).as_str());
            code.close();
            code.open(format!("for i{n} := range count{n} {{").as_str());
            code.join(value);
            code.close();
        }
        code.close();
    }

    /// Writes the check of the exact `src` bytes of an array of the `len` of the `base` type.
    fn validate_array(&self, code: &mut GoCode, base: &TypeTag, len: u32, src: &str, dec: Dec<'_>) {
        let n: usize = code.temp();
        let (element, checked): (String, bool) = match self.type_layout(base) {
            TypeLayout::Bit => {
                let check: String = format!("protopacket.CheckBitArray({src}, {len})");
                code.check(check.as_str(), dec.fail);
                return;
            }
            TypeLayout::Bytes { .. } if is_byte(base) => return,
            TypeLayout::Bytes { size } if size > 0 => {
                (format!("protopacket.Slot({src}, {size}, i{n})"), true)
            }
            TypeLayout::Bytes { .. } => {
                // the elements have the same bytes, so a check of one checks them all
                return self.validate(code, base, src, dec, true);
            }
            TypeLayout::Tail => {
                code.line(format!("s{n} := {src}").as_str());
                let check: String = format!("protopacket.CheckEnds(s{n}, {len})");
                code.check(check.as_str(), dec.fail);
                (format!("protopacket.Element(s{n}, {len}, i{n})"), false)
            }
        };
        let mut value: GoCode = code.sub();
        self.validate(&mut value, base, element.as_str(), dec, checked);
        if !value.is_empty() {
            code.open(format!("for i{n} := range {len} {{").as_str());
            code.join(value);
            code.close();
        }
    }

    /// Writes the check of the exact `src` bytes of a map of the `key` and `value` types.
    ///
    /// # Note
    /// - The keys are a list, which is decoded to check its order.
    fn validate_map(
        &self,
        code: &mut GoCode,
        key: &TypeTag,
        value: &TypeTag,
        src: &str,
        dec: Dec<'_>,
    ) {
        let n: usize = code.temp();
        code.open(format!("if s{n} := {src}; len(s{n}) > 0 {{").as_str());
        code.line(format!("keys{n}, values{n}, err := protopacket.MapKeys(s{n})").as_str());
        code.open("if err != nil {");
        code.line(format!("{}err", dec.fail).as_str());
        code.close();
        let keys: TypeTag = TypeTag::List {
            base: Box::new(key.clone()),
        };
        code.line(format!("var key{n} {}", self.go_type(&keys)).as_str());
        let (keys_src, key_place): (String, String) = (format!("keys{n}"), format!("key{n}"));
        self.decode(
            code,
            &keys,
            keys_src.as_str(),
            key_place.as_str(),
            dec,
            true,
        );
        code.line(format!("count{n} := len(key{n})").as_str());
        let (element, checked): (String, bool) = match self.type_layout(value) {
            TypeLayout::Bit => {
                let len: String = format!("protopacket.CheckLen(values{n}, (count{n}+7)/8)");
                code.check(len.as_str(), dec.fail);
                let bits: String = format!("protopacket.CheckBitArray(values{n}, count{n})");
                code.check(bits.as_str(), dec.fail);
                (String::default(), true)
            }
            TypeLayout::Bytes { size } => {
                let len: String = format!("protopacket.CheckLen(values{n}, count{n}*{size})");
                code.check(len.as_str(), dec.fail);
                (format!("protopacket.Slot(values{n}, {size}, i{n})"), true)
            }
            TypeLayout::Tail => {
                let ends: String = format!("protopacket.CheckEnds(values{n}, count{n})");
                code.check(ends.as_str(), dec.fail);
                (
                    format!("protopacket.Element(values{n}, count{n}, i{n})"),
                    false,
                )
            }
        };
        let mut values: GoCode = code.sub();
        if !element.is_empty() {
            self.validate(&mut values, value, element.as_str(), dec, checked);
        }
        if !values.is_empty() {
            code.open(format!("for i{n} := range count{n} {{").as_str());
            code.join(values);
            code.close();
        }
        let compare: String = self.compare_fn(key, 0);
        code.open(format!("if !protopacket.StrictlyIncreasing(key{n}, {compare}) {{").as_str());
        code.line(format!("{}protopacket.ErrInvalidMap", dec.fail).as_str());
        code.close();
        code.close();
    }
}
