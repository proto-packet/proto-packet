use crate::go::var::{receiver, unparen};
use crate::go::{GoCode, GoFile, GoKind, Slot};
use crate::{TypeLayout, is_byte};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag};

impl GoFile<'_> {
    //! Encode

    /// Writes the encoding of the `value` of the `type_tag`.
    ///
    /// # Note
    /// - The `value` is a place, so a method with a pointer receiver can be called on it.
    pub(crate) fn encode(&self, code: &mut GoCode, type_tag: &TypeTag, value: &str) {
        match type_tag {
            TypeTag::General(general) => {
                let method: &str = match general {
                    GeneralType::Boolean => "Bool",
                    GeneralType::Uuid => "UUID",
                    GeneralType::Character => "Char",
                    GeneralType::String => "String",
                    GeneralType::Bitset => "Bitset",
                    GeneralType::BigInt => "BigInt",
                };
                code.line(format!("e.{method}({value})").as_str());
            }
            TypeTag::Integer(integer) => {
                let method: &str = match integer {
                    IntegerType::UnsignedInt8 => "Uint8",
                    IntegerType::UnsignedInt16 => "Uint16",
                    IntegerType::UnsignedInt32 => "Uint32",
                    IntegerType::UnsignedInt64 => "Uint64",
                    IntegerType::UnsignedInt128 => "Uint128",
                    IntegerType::SignedInt8 => "Int8",
                    IntegerType::SignedInt16 => "Int16",
                    IntegerType::SignedInt32 => "Int32",
                    IntegerType::SignedInt64 => "Int64",
                    IntegerType::SignedInt128 => "Int128",
                };
                code.line(format!("e.{method}({value})").as_str());
            }
            TypeTag::Float(float) => {
                let method: &str = match float {
                    FloatType::Float16 => "Float16",
                    FloatType::Float32 => "Float32",
                    FloatType::Float64 => "Float64",
                    FloatType::Float128 => "Float128",
                };
                code.line(format!("e.{method}({value})").as_str());
            }
            TypeTag::Fixed(fixed) => {
                let method: &str = if fixed.is_i64() { "Int64" } else { "Int128" };
                code.line(format!("e.{method}({value}.Scaled())").as_str());
            }
            TypeTag::Probability(probability) => {
                let call: String = match probability {
                    ProbabilityType::Probability8 => format!("e.Uint8(uint8({value}))"),
                    ProbabilityType::Probability16 => format!("e.Uint16(uint16({value}))"),
                    ProbabilityType::Probability32 => format!("e.Uint32(uint32({value}))"),
                };
                code.line(call.as_str());
            }
            TypeTag::Time(time) => code.line(Self::encode_time(*time, value).as_str()),
            TypeTag::Named(_) => match self.kind(type_tag) {
                Some(GoKind::Enum) => code.line(format!("e.Enum(uint16({value}))").as_str()),
                Some(GoKind::Variant) => code.line(format!("e.Variant({value})").as_str()),
                _ => code.line(format!("{}.EncodePacket(e)", receiver(value)).as_str()),
            },
            TypeTag::List { base } => self.encode_list(code, base, value, false),
            TypeTag::Set { base } => self.encode_list(code, base, value, true),
            TypeTag::Array { len, base } => self.encode_array(code, base, len.get(), value),
            TypeTag::Map {
                key,
                value: map_value,
            } => self.encode_map(code, key, map_value, value),
            TypeTag::Option { base } => {
                self.encode_option(code, base, &Slot::Option(value.to_string()))
            }
        }
    }

    /// Gets the statement that encodes the `value` of the `time` type.
    fn encode_time(time: TimeType, value: &str) -> String {
        match time {
            TimeType::Date => format!("e.Int32(int32({value}))"),
            TimeType::TimeOfDay => format!("e.TimeOfDay({value})"),
            TimeType::Nanotime | TimeType::Microtime | TimeType::Millitime | TimeType::Duration => {
                format!("e.Int64(int64({value}))")
            }
        }
    }

    /// Writes the encoding of an optional value of the `base` type, in its `slot`.
    ///
    /// # Note
    /// - An enum is its tag or 0, and a variant is itself or no bytes.
    /// - Any other value has a presence byte before it, and an absent value is zeros or no bytes.
    pub(crate) fn encode_option(&self, code: &mut GoCode, base: &TypeTag, slot: &Slot) {
        let present: String = slot.present();
        let value: String = slot.value();
        match self.kind(base) {
            Some(GoKind::Enum) => {
                code.open(format!("if {present} {{").as_str());
                self.encode(code, base, value.as_str());
                code.reopen("} else {");
                code.line("e.Uint16(0)");
                code.close();
            }
            Some(GoKind::Variant) => {
                code.open(format!("if {present} {{").as_str());
                self.encode(code, base, value.as_str());
                code.close();
            }
            _ => {
                code.open(format!("if {present} {{").as_str());
                code.line("e.Uint8(1)");
                self.encode(code, base, value.as_str());
                code.reopen("} else {");
                match TypeLayout::option(self.layout(), base) {
                    TypeLayout::Bytes { size } if size > 1 => {
                        code.line(format!("e.Zeros({size})").as_str());
                    }
                    _ => code.line("e.Uint8(0)"),
                }
                code.close();
            }
        }
    }

    /// Writes the encoding of a list or a set of the `base` type.
    ///
    /// # Note
    /// - A set is written in its order, and fails with equal elements.
    fn encode_list(&self, code: &mut GoCode, base: &TypeTag, value: &str, is_set: bool) {
        if !is_set {
            let element = |index: &str| format!("{value}[{index}]");
            self.encode_elements(
                code,
                base,
                format!("len({value})").as_str(),
                Some(value),
                &element,
            );
            return;
        }
        let n: usize = code.temp();
        let compare: String = self.compare_expr(
            base,
            format!("{value}[i]").as_str(),
            format!("{value}[j]").as_str(),
            0,
        );
        code.open(
            format!("order{n}, ok{n} := protopacket.Order(len({value}), func(i, j int) int {{")
                .as_str(),
        );
        code.line(format!("return {compare}").as_str());
        code.close_with("})");
        code.open(format!("if !ok{n} {{").as_str());
        code.line("e.Fail(protopacket.ErrInvalidSet)");
        code.close();
        let element = |index: &str| format!("{value}[protopacket.At(order{n}, {index})]");
        self.encode_elements(code, base, format!("len({value})").as_str(), None, &element);
    }

    /// Writes the encoding of the `count` of elements of the `base` type, as a list.
    ///
    /// # Note
    /// - A list of `bool` values is a bitset, and a list of fixed-size values is the values.
    /// - Any other list is its count, the end list and the values, which an empty list doesn't
    ///   have.
    /// - The `slice` is the slice of the elements, when they are in order.
    fn encode_elements(
        &self,
        code: &mut GoCode,
        base: &TypeTag,
        count: &str,
        slice: Option<&str>,
        element: &dyn Fn(&str) -> String,
    ) {
        let n: usize = code.temp();
        let index: String = format!("i{n}");
        let value: String = element(index.as_str());
        match (self.type_layout(base), slice) {
            (TypeLayout::Bit, Some(slice)) => code.line(format!("e.BitList({slice})").as_str()),
            (TypeLayout::Bit, None) => {
                code.line(format!("bits{n} := make([]bool, {count})").as_str());
                code.open(format!("for {index} := range bits{n} {{").as_str());
                code.line(format!("bits{n}[{index}] = {value}").as_str());
                code.close();
                code.line(format!("e.BitList(bits{n})").as_str());
            }
            (TypeLayout::Bytes { size }, _) if size > 0 => match slice {
                Some(slice) if is_byte(base) => {
                    code.line(format!("e.Bytes({slice})").as_str());
                }
                _ => {
                    let range: &str = slice.unwrap_or(count);
                    code.open(format!("for {index} := range {} {{", unparen(range)).as_str());
                    self.encode(code, base, value.as_str());
                    code.close();
                }
            },
            _ => {
                code.open(format!("if count{n} := {count}; count{n} > 0 {{").as_str());
                code.line(format!("start{n} := e.Len()").as_str());
                code.line(format!("e.Count(count{n})").as_str());
                code.line(format!("ends{n} := e.Reserve(4 * (count{n} - 1))").as_str());
                code.open(format!("for {index} := range count{n} {{").as_str());
                code.open(format!("if {index} > 0 {{").as_str());
                code.line(format!("e.End(ends{n}, {index}-1)").as_str());
                code.close();
                self.encode(code, base, value.as_str());
                code.close();
                code.line(format!("e.Limit(start{n})").as_str());
                code.close();
            }
        }
    }

    /// Writes the encoding of an array of the `len` of the `base` type.
    ///
    /// # Note
    /// - An array of `bool` values is 8 to a byte, and an array of fixed-size values is the values.
    /// - Any other array is the end list and the values.
    fn encode_array(&self, code: &mut GoCode, base: &TypeTag, len: u32, value: &str) {
        let n: usize = code.temp();
        let element: String = format!("{value}[i{n}]");
        match self.type_layout(base) {
            TypeLayout::Bit => code.line(format!("e.BitArray({value}[:])").as_str()),
            TypeLayout::Bytes { .. } => {
                if is_byte(base) {
                    code.line(format!("e.Bytes({value}[:])").as_str());
                } else {
                    code.open(format!("for i{n} := range {} {{", unparen(value)).as_str());
                    self.encode(code, base, element.as_str());
                    code.close();
                }
            }
            TypeLayout::Tail => {
                code.line(format!("ends{n} := e.Reserve({})", 4 * (u64::from(len) - 1)).as_str());
                code.open(format!("for i{n} := range {} {{", unparen(value)).as_str());
                code.open(format!("if i{n} > 0 {{").as_str());
                code.line(format!("e.End(ends{n}, i{n}-1)").as_str());
                code.close();
                self.encode(code, base, element.as_str());
                code.close();
                code.line(format!("e.Limit(ends{n})").as_str());
            }
        }
    }

    /// Writes the encoding of a map of the `key` and `value` types.
    ///
    /// # Note
    /// - A map is the end of its keys, its keys as a list and its values as an array.
    /// - The entries are written in key order, and fail with equal keys.
    fn encode_map(&self, code: &mut GoCode, key: &TypeTag, value: &TypeTag, map: &str) {
        let n: usize = code.temp();
        let compare: String = self.compare_fn(key, 0);
        let sort: &str = if self.context().is_comparable(key) {
            "SortedEntries"
        } else {
            "SortEntries"
        };
        code.line(format!("ents{n}, ok{n} := protopacket.{sort}({map}, {compare})").as_str());
        code.open(format!("if !ok{n} {{").as_str());
        code.line("e.Fail(protopacket.ErrInvalidMap)");
        code.close();
        code.open(format!("if count{n} := len(ents{n}); count{n} > 0 {{").as_str());
        code.line(format!("start{n} := e.Reserve(4)").as_str());
        let key_element = |index: &str| format!("ents{n}[{index}].Key");
        self.encode_elements(code, key, format!("count{n}").as_str(), None, &key_element);
        code.line(format!("e.End(start{n}, 0)").as_str());
        let element: String = format!("ents{n}[i{n}].Value");
        match self.type_layout(value) {
            TypeLayout::Bit => {
                code.line(format!("bits{n} := make([]bool, count{n})").as_str());
                code.open(format!("for i{n} := range ents{n} {{").as_str());
                code.line(format!("bits{n}[i{n}] = {element}").as_str());
                code.close();
                code.line(format!("e.BitArray(bits{n})").as_str());
            }
            TypeLayout::Bytes { .. } => {
                code.open(format!("for i{n} := range ents{n} {{").as_str());
                self.encode(code, value, element.as_str());
                code.close();
            }
            TypeLayout::Tail => {
                code.line(format!("ends{n} := e.Reserve(4 * (count{n} - 1))").as_str());
                code.open(format!("for i{n} := range ents{n} {{").as_str());
                code.open(format!("if i{n} > 0 {{").as_str());
                code.line(format!("e.End(ends{n}, i{n}-1)").as_str());
                code.close();
                self.encode(code, value, element.as_str());
                code.close();
            }
        }
        code.line(format!("e.Limit(start{n})").as_str());
        code.close();
    }
}
