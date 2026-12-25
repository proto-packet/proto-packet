use crate::go::var::receiver;
use crate::go::{GoCode, GoFile, GoKind, Slot};
use crate::is_byte;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

impl GoFile<'_> {
    //! JSON Read

    /// Writes the JSON reading of a value of the `type_tag` into the `dst` place.
    ///
    /// # Note
    /// - The `dst` is a place that holds the zero value.
    pub(crate) fn read_json(&self, code: &mut GoCode, type_tag: &TypeTag, dst: &str) {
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
                code.line(format!("{dst} = r.{method}()").as_str());
            }
            TypeTag::Integer(integer) => {
                let value: &str = match integer {
                    IntegerType::UnsignedInt8 => "uint8(r.Uint(8))",
                    IntegerType::UnsignedInt16 => "uint16(r.Uint(16))",
                    IntegerType::UnsignedInt32 => "uint32(r.Uint(32))",
                    IntegerType::UnsignedInt64 => "r.Uint64()",
                    IntegerType::UnsignedInt128 => "r.Uint128()",
                    IntegerType::SignedInt8 => "int8(r.Int(8))",
                    IntegerType::SignedInt16 => "int16(r.Int(16))",
                    IntegerType::SignedInt32 => "int32(r.Int(32))",
                    IntegerType::SignedInt64 => "r.Int64()",
                    IntegerType::SignedInt128 => "r.Int128()",
                };
                code.line(format!("{dst} = {value}").as_str());
            }
            TypeTag::Float(float) => {
                let method: &str = match float {
                    FloatType::Float16 => "Float16",
                    FloatType::Float32 => "Float32",
                    FloatType::Float64 => "Float64",
                    FloatType::Float128 => "Float128",
                };
                code.line(format!("{dst} = r.{method}()").as_str());
            }
            TypeTag::Fixed(fixed) => {
                let width: u8 = if fixed.is_i64() { 64 } else { 128 };
                code.line(format!("protopacket.DecodeFixed{width}JSON(r, &{dst})").as_str());
            }
            TypeTag::Probability(_) => {
                let go_type: String = self.go_type(type_tag);
                code.line(format!("{dst} = {go_type}Of(r.Probability())").as_str());
            }
            TypeTag::Time(time) => {
                let value: String = match time {
                    TimeType::Date => "r.Date()".to_string(),
                    TimeType::TimeOfDay => "r.TimeOfDay()".to_string(),
                    _ => format!("{}(r.Int64())", self.go_type(type_tag)),
                };
                code.line(format!("{dst} = {value}").as_str());
            }
            TypeTag::Named(name) => match self.kind(type_tag) {
                Some(GoKind::Variant) => {
                    let decode: String = self.variant_fn(name.to_ref(), "Decode", "JSON");
                    code.line(format!("{decode}(r, &{dst})").as_str());
                }
                _ => code.line(format!("{}.DecodeJSON(r)", receiver(dst)).as_str()),
            },
            TypeTag::List { base } if is_byte(base) => {
                code.line(format!("{dst} = r.Bytes()").as_str());
            }
            TypeTag::Array { base, .. } if is_byte(base) => {
                code.line(format!("r.ByteArray({dst}[:])").as_str());
            }
            TypeTag::List { base } if **base == TypeTag::General(GeneralType::Boolean) => {
                code.line(format!("{dst} = r.Bools()").as_str());
            }
            TypeTag::List { base } | TypeTag::Set { base } => {
                let n: usize = code.temp();
                code.open("if r.ArrayStart() {");
                code.open("for r.Next() {");
                code.line(format!("x{n} := protopacket.Grow(&{dst})").as_str());
                self.read_json(code, base, format!("(*x{n})").as_str());
                code.close();
                code.close();
                if matches!(type_tag, TypeTag::Set { .. }) {
                    let compare: String = self.compare_fn(base, 0);
                    code.open(format!("if !protopacket.SortUnique({dst}, {compare}) {{").as_str());
                    code.line("r.Fail(\"a repeated element\")");
                    code.close();
                }
            }
            TypeTag::Array { len, base } => {
                if **base == TypeTag::General(GeneralType::Boolean) {
                    code.line(format!("r.BoolArray({dst}[:])").as_str());
                    return;
                }
                let n: usize = code.temp();
                code.line(format!("i{n} := 0").as_str());
                code.open("if r.ArrayStart() {");
                code.open(format!("for r.Next() && r.Below(i{n}, {len}) {{").as_str());
                self.read_json(code, base, format!("{dst}[i{n}]").as_str());
                code.line(format!("i{n}++").as_str());
                code.close();
                code.close();
                code.line(format!("r.Len(i{n}, {len})").as_str());
            }
            TypeTag::Map { key, value } => self.read_json_map(code, key, value, dst),
            TypeTag::Option { base } => {
                self.read_json_option(code, base, &Slot::Option(dst.to_string()))
            }
        }
    }

    /// Writes the JSON reading of an optional value of the `base` type into its `slot`.
    ///
    /// # Note
    /// - An optional value of an optional type is a list of no value or of its value.
    pub(crate) fn read_json_option(&self, code: &mut GoCode, base: &TypeTag, slot: &Slot) {
        let go_type: String = self.go_type(base);
        if matches!(base, TypeTag::Option { .. }) {
            code.open("if r.ArrayStart() && r.Next() {");
            self.read_json_present(code, base, slot, go_type.as_str());
            code.open("if r.Next() {");
            code.line("r.Fail(\"expected no value or one value\")");
            code.close();
            code.close();
        } else {
            code.open("if !r.Null() {");
            self.read_json_present(code, base, slot, go_type.as_str());
            code.close();
        }
    }

    /// Writes the JSON reading of the present value of the `base` type into its `slot`.
    pub(crate) fn read_json_present(
        &self,
        code: &mut GoCode,
        base: &TypeTag,
        slot: &Slot,
        go_type: &str,
    ) {
        if let Some(before) = slot.before_set(go_type) {
            code.line(before.as_str());
        }
        self.read_json(code, base, slot.value().as_str());
        if let Some(after) = slot.after_set() {
            code.line(after.as_str());
        }
    }

    /// Writes the JSON reading of a map, which is an object when its keys are text, or a list of
    /// pairs.
    fn read_json_map(&self, code: &mut GoCode, key: &TypeTag, value: &TypeTag, dst: &str) {
        let n: usize = code.temp();
        let is_map: bool = self.context().is_comparable(key);
        let key_type: String = self.go_type(key);
        let value_type: String = self.go_type(value);
        if is_map {
            code.line(format!("{dst} = make(map[{key_type}]{value_type})").as_str());
        }
        let (start, next): (&str, &str) = if self.is_json_key(key) {
            ("r.ObjectStart()", "r.More()")
        } else {
            ("r.ArrayStart()", "r.Next()")
        };
        code.open(format!("if {start} {{").as_str());
        code.open(format!("for {next} {{").as_str());
        let entry: String = format!("protopacket.Entry[{key_type}, {value_type}]");
        code.line(format!("var x{n} {entry}").as_str());
        if self.is_json_key(key) {
            self.read_json_key(code, key, format!("x{n}.Key").as_str());
            self.read_json(code, value, format!("x{n}.Value").as_str());
        } else {
            code.open("if r.PairKey() {");
            self.read_json(code, key, format!("x{n}.Key").as_str());
            code.line("r.PairValue()");
            self.read_json(code, value, format!("x{n}.Value").as_str());
            code.line("r.PairEnd()");
            code.close();
        }
        if is_map {
            code.open(format!("if _, ok{n} := {dst}[x{n}.Key]; ok{n} {{").as_str());
            code.line("r.Fail(\"a repeated key\")");
            code.close();
            code.line(format!("{dst}[x{n}.Key] = x{n}.Value").as_str());
        } else {
            code.line(format!("{dst} = append({dst}, x{n})").as_str());
        }
        code.close();
        code.close();
        if !is_map {
            let compare: String = self.compare_fn(key, 0);
            code.open(format!("if !protopacket.SortUniqueKeys({dst}, {compare}) {{").as_str());
            code.line("r.Fail(\"a repeated key\")");
            code.close();
        } else if self.context().has_nan(key) {
            let compare: String = self.compare_fn(key, 0);
            let entries: String = format!("protopacket.SortedEntries({dst}, {compare})");
            code.open(format!("if _, ok{n} := {entries}; !ok{n} {{").as_str());
            code.line("r.Fail(\"a repeated key\")");
            code.close();
        }
    }

    /// Writes the JSON reading of the key of an entry of an object, as a key of the `type_tag`.
    fn read_json_key(&self, code: &mut GoCode, type_tag: &TypeTag, dst: &str) {
        let value: String = match type_tag {
            TypeTag::Integer(integer) => match integer {
                IntegerType::UnsignedInt8 => "uint8(r.KeyUint(8))".to_string(),
                IntegerType::UnsignedInt16 => "uint16(r.KeyUint(16))".to_string(),
                IntegerType::UnsignedInt32 => "uint32(r.KeyUint(32))".to_string(),
                IntegerType::UnsignedInt64 => "r.KeyUint64()".to_string(),
                IntegerType::UnsignedInt128 => "r.KeyUint128()".to_string(),
                IntegerType::SignedInt8 => "int8(r.KeyInt(8))".to_string(),
                IntegerType::SignedInt16 => "int16(r.KeyInt(16))".to_string(),
                IntegerType::SignedInt32 => "int32(r.KeyInt(32))".to_string(),
                IntegerType::SignedInt64 => "r.KeyInt64()".to_string(),
                IntegerType::SignedInt128 => "r.KeyInt128()".to_string(),
            },
            TypeTag::General(GeneralType::Character) => "r.KeyChar()".to_string(),
            TypeTag::General(GeneralType::Uuid) => "r.KeyUUID()".to_string(),
            TypeTag::General(GeneralType::BigInt) => "r.KeyBigInt()".to_string(),
            TypeTag::Fixed(fixed) => {
                let width: u8 = if fixed.is_i64() { 64 } else { 128 };
                format!(
                    "protopacket.KeyFixed{width}[{}](r)",
                    Self::fixed_digits(*fixed)
                )
            }
            TypeTag::Time(TimeType::Date) => "r.KeyDate()".to_string(),
            TypeTag::Time(TimeType::TimeOfDay) => "r.KeyTimeOfDay()".to_string(),
            TypeTag::Time(_) => format!("{}(r.KeyInt64())", self.go_type(type_tag)),
            TypeTag::Named(name) => {
                let parse: String = self.variant_fn(name.to_ref(), "Parse", "");
                format!("protopacket.KeyEnum(r, {parse})")
            }
            _ => "r.KeyString()".to_string(),
        };
        code.line(format!("{dst} = {value}").as_str());
    }
}
