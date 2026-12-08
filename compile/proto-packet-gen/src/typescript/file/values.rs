use crate::TypeLayout;
use crate::typescript::{FileContext, ScriptCode, ScriptExpr};
use proto_packet_tree::{GeneralType, TimeType, TypeTag};

impl FileContext<'_> {
    //! Values

    /// Writes the statement that writes the `value` of the `type_tag` with the writer `w`.
    ///
    /// # Note
    /// - A scalar is written by its method of the writer, & any other value by its codec.
    /// - A value in a struct, a message or a variant is a level below it.
    pub(crate) fn write_value(&mut self, code: &mut ScriptCode, type_tag: &TypeTag, value: &str) {
        let write: ScriptExpr = match Self::scalar_method(type_tag) {
            Some(method) => ScriptExpr::call(format!("w.{method}"), &[value]),
            None => {
                let callee: String = format!("{}.write", self.codec(type_tag));
                ScriptExpr::call(callee, &["w", value, "levels - 1"])
            }
        };
        code.expr("", &write, ";");
    }

    /// Gets the expression that reads a value of the `type_tag` with the reader `r`.
    ///
    /// # Note
    /// - The value is from the `start` to the `end`, & a fixed-size value is checked to fit.
    /// - A scalar is read by its method of the reader, & any other value by its codec.
    pub(crate) fn read_value(&mut self, type_tag: &TypeTag, start: &str, end: &str) -> ScriptExpr {
        match Self::scalar_method(type_tag) {
            Some("string") => ScriptExpr::call("r.string", &[start, end]),
            Some(method) => ScriptExpr::call(format!("r.{method}"), &[start]),
            None => {
                let callee: String = format!("{}.read", self.codec(type_tag));
                ScriptExpr::call(callee, &["r", start, end, "levels - 1"])
            }
        }
    }

    /// Gets the size of a value of the `type_tag`, when it is fixed-size.
    pub(crate) fn fixed_size(&self, type_tag: &TypeTag) -> Option<usize> {
        TypeLayout::new(self.layout, type_tag).value_size()
    }

    /// Gets the method of the writer & of the reader of the scalar `type_tag`. (ex: `u8`)
    ///
    /// # Note
    /// - A time of 64 bits but a `timeofday` is an `i64`.
    fn scalar_method(type_tag: &TypeTag) -> Option<&'static str> {
        match type_tag {
            TypeTag::General(GeneralType::Bitset) => None,
            TypeTag::Time(TimeType::Date) => Some("date"),
            TypeTag::Time(TimeType::TimeOfDay) => Some("timeOfDay"),
            TypeTag::Time(_) => Some("i64"),
            _ => Self::scalar_codec(type_tag),
        }
    }
}
