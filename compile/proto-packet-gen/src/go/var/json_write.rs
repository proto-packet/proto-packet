use crate::go::var::{receiver, unparen};
use crate::go::{GoCode, GoFile, GoKind, Slot};
use crate::is_byte;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

impl GoFile<'_> {
    //! JSON Write

    /// Writes the JSON writing of the `value` of the `type_tag`.
    pub(crate) fn write_json(&self, code: &mut GoCode, type_tag: &TypeTag, value: &str) {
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
                code.line(format!("w.{method}({value})").as_str());
            }
            TypeTag::Integer(integer) => {
                let call: String = match integer {
                    IntegerType::UnsignedInt8
                    | IntegerType::UnsignedInt16
                    | IntegerType::UnsignedInt32 => format!("w.Uint(uint64({value}))"),
                    IntegerType::SignedInt8
                    | IntegerType::SignedInt16
                    | IntegerType::SignedInt32 => {
                        format!("w.Int(int64({value}))")
                    }
                    IntegerType::UnsignedInt64 => format!("w.UintText({value})"),
                    IntegerType::SignedInt64 => format!("w.IntText({value})"),
                    IntegerType::UnsignedInt128 => format!("w.Uint128({value})"),
                    IntegerType::SignedInt128 => format!("w.Int128({value})"),
                };
                code.line(call.as_str());
            }
            TypeTag::Float(float) => {
                let method: &str = match float {
                    FloatType::Float16 => "Float16",
                    FloatType::Float32 => "Float32",
                    FloatType::Float64 => "Float64",
                    FloatType::Float128 => "Float128",
                };
                code.line(format!("w.{method}({value})").as_str());
            }
            TypeTag::Fixed(_) => code.line(format!("w.Text({value}.String())").as_str()),
            TypeTag::Probability(_) => code.line(format!("w.Float64({value}.Float64())").as_str()),
            TypeTag::Time(time) => {
                let call: String = match time {
                    TimeType::Date => format!("w.Date({value})"),
                    TimeType::TimeOfDay => format!("w.TimeOfDay({value})"),
                    _ => format!("w.IntText(int64({value}))"),
                };
                code.line(call.as_str());
            }
            TypeTag::Named(_) => match self.kind(type_tag) {
                Some(GoKind::Variant) => code.line(format!("w.Variant({value})").as_str()),
                _ => code.line(format!("{}.EncodeJSON(w)", receiver(value)).as_str()),
            },
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                let slice: &str = if matches!(type_tag, TypeTag::Array { .. }) {
                    "[:]"
                } else {
                    ""
                };
                code.line(format!("w.Bytes({value}{slice})").as_str());
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                let n: usize = code.temp();
                code.line("w.ArrayStart()");
                code.open(format!("for i{n} := range {} {{", unparen(value)).as_str());
                self.write_json(code, base, format!("{value}[i{n}]").as_str());
                code.close();
                code.line("w.ArrayEnd()");
            }
            TypeTag::Set { base } => {
                let n: usize = code.temp();
                let compare: String = self.compare_expr(
                    base,
                    format!("{value}[i]").as_str(),
                    format!("{value}[j]").as_str(),
                    0,
                );
                code.open(
                    format!(
                        "order{n}, ok{n} := protopacket.Order(len({value}), func(i, j int) int {{"
                    )
                    .as_str(),
                );
                code.line(format!("return {compare}").as_str());
                code.close_with("})");
                code.open(format!("if !ok{n} {{").as_str());
                code.line("w.Fail(protopacket.ErrInvalidSet)");
                code.close();
                code.line("w.ArrayStart()");
                code.open(format!("for i{n} := range {} {{", unparen(value)).as_str());
                let element: String = format!("{value}[protopacket.At(order{n}, i{n})]");
                self.write_json(code, base, element.as_str());
                code.close();
                code.line("w.ArrayEnd()");
            }
            TypeTag::Map {
                key,
                value: map_value,
            } => self.write_json_map(code, key, map_value, value),
            TypeTag::Option { base } => {
                self.write_json_option(code, base, &Slot::Option(value.to_string()))
            }
        }
    }

    /// Writes the JSON writing of an optional value of the `base` type, in its `slot`.
    ///
    /// # Note
    /// - An optional value of an optional type is a list of no value or of its value.
    pub(crate) fn write_json_option(&self, code: &mut GoCode, base: &TypeTag, slot: &Slot) {
        let present: String = slot.present();
        let value: String = slot.value();
        if matches!(base, TypeTag::Option { .. }) {
            code.line("w.ArrayStart()");
            code.open(format!("if {present} {{").as_str());
            self.write_json(code, base, value.as_str());
            code.close();
            code.line("w.ArrayEnd()");
        } else {
            code.open(format!("if {present} {{").as_str());
            self.write_json(code, base, value.as_str());
            code.reopen("} else {");
            code.line("w.Null()");
            code.close();
        }
    }

    /// Writes the JSON writing of a map, which is an object when its keys are text, or a list of
    /// pairs.
    fn write_json_map(&self, code: &mut GoCode, key: &TypeTag, value: &TypeTag, map: &str) {
        let n: usize = code.temp();
        let compare: String = self.compare_fn(key, 0);
        let sort: &str = if self.context().is_comparable(key) {
            "SortedEntries"
        } else {
            "SortEntries"
        };
        code.line(format!("ents{n}, ok{n} := protopacket.{sort}({map}, {compare})").as_str());
        code.open(format!("if !ok{n} {{").as_str());
        code.line("w.Fail(protopacket.ErrInvalidMap)");
        code.close();
        let entry_key: String = format!("ents{n}[i{n}].Key");
        let entry_value: String = format!("ents{n}[i{n}].Value");
        match self.json_key(key, entry_key.as_str()) {
            Some(write_key) => {
                code.line("w.ObjectStart()");
                code.open(format!("for i{n} := range ents{n} {{").as_str());
                code.line(write_key.as_str());
                self.write_json(code, value, entry_value.as_str());
                code.close();
                code.line("w.ObjectEnd()");
            }
            None => {
                code.line("w.ArrayStart()");
                code.open(format!("for i{n} := range ents{n} {{").as_str());
                code.line("w.ArrayStart()");
                self.write_json(code, key, entry_key.as_str());
                self.write_json(code, value, entry_value.as_str());
                code.line("w.ArrayEnd()");
                code.close();
                code.line("w.ArrayEnd()");
            }
        }
    }

    /// Gets the statement that writes the `key` of a map as the key of an object, if it is text.
    ///
    /// # Note
    /// - An integer, a `bigint`, a decimal, a char, a string, a uuid, a time or an enum is text.
    fn json_key(&self, type_tag: &TypeTag, key: &str) -> Option<String> {
        let call: String = match type_tag {
            TypeTag::Integer(integer) => match integer {
                IntegerType::UnsignedInt8
                | IntegerType::UnsignedInt16
                | IntegerType::UnsignedInt32
                | IntegerType::UnsignedInt64 => format!("w.KeyUint(uint64({key}))"),
                IntegerType::SignedInt8
                | IntegerType::SignedInt16
                | IntegerType::SignedInt32
                | IntegerType::SignedInt64 => format!("w.KeyInt(int64({key}))"),
                IntegerType::UnsignedInt128 | IntegerType::SignedInt128 => {
                    format!("w.Key({key}.String())")
                }
            },
            TypeTag::General(GeneralType::Character) => format!("w.KeyChar({key})"),
            TypeTag::General(GeneralType::String) => format!("w.KeyString({key})"),
            TypeTag::General(GeneralType::Uuid) => format!("w.Key({key}.String())"),
            TypeTag::General(GeneralType::BigInt) => format!("w.KeyBigInt({key})"),
            TypeTag::Fixed(_) => format!("w.Key({key}.String())"),
            TypeTag::Time(TimeType::Date) => format!("w.Key({key}.String())"),
            TypeTag::Time(TimeType::TimeOfDay) => format!("w.KeyTimeOfDay({key})"),
            TypeTag::Time(_) => format!("w.KeyInt(int64({key}))"),
            TypeTag::Named(_) if self.kind(type_tag) == Some(GoKind::Enum) => {
                format!("w.Key({key}.String())")
            }
            _ => return None,
        };
        Some(call)
    }

    /// Checks if a map with keys of the `type_tag` is a JSON object.
    pub(crate) fn is_json_key(&self, type_tag: &TypeTag) -> bool {
        self.json_key(type_tag, "k").is_some()
    }
}
