use crate::go::{Dec, GoCode, GoFile, Slot};
use proto_packet_tree::TypeTag;

impl GoFile<'_> {
    //! Members

    /// Gets the slot of a boxed optional member at the `place`, which is a pointer.
    fn boxed_option<'a>(
        &self,
        is_boxed: bool,
        type_tag: &'a TypeTag,
        place: &str,
    ) -> Option<(&'a TypeTag, Slot)> {
        match type_tag {
            TypeTag::Option { base } if self.context().is_pointer(is_boxed, type_tag) => {
                Some((base, Slot::Pointer(place.to_string())))
            }
            _ => None,
        }
    }

    /// Checks if a member of the `type_tag` is a pointer to a value that is always there.
    fn is_boxed_value(&self, is_boxed: bool, type_tag: &TypeTag) -> bool {
        self.context().is_pointer(is_boxed, type_tag) && !matches!(type_tag, TypeTag::Option { .. })
    }

    /// Writes the encoding of the member at the `place`.
    ///
    /// # Note
    /// - A nil pointer to a value that is always there is the zero value.
    pub(crate) fn encode_member(
        &self,
        code: &mut GoCode,
        is_boxed: bool,
        type_tag: &TypeTag,
        place: &str,
    ) {
        if let Some((base, slot)) = self.boxed_option(is_boxed, type_tag, place) {
            self.encode_option(code, base, &slot);
        } else if self.is_boxed_value(is_boxed, type_tag) {
            self.encode(
                code,
                type_tag,
                format!("(*protopacket.OrZero({place}))").as_str(),
            );
        } else {
            self.encode(code, type_tag, place);
        }
    }

    /// Writes the decoding of the exact `src` bytes of the member into the `place`.
    pub(crate) fn decode_member(
        &self,
        code: &mut GoCode,
        is_boxed: bool,
        type_tag: &TypeTag,
        src: &str,
        place: &str,
        dec: Dec<'_>,
    ) {
        if let Some((base, slot)) = self.boxed_option(is_boxed, type_tag, place) {
            self.decode_option(code, base, src, &slot, dec, false);
        } else if self.is_boxed_value(is_boxed, type_tag) {
            code.line(format!("{place} = new({})", self.go_type(type_tag)).as_str());
            self.decode(
                code,
                type_tag,
                src,
                format!("(*{place})").as_str(),
                dec,
                false,
            );
        } else {
            self.decode(code, type_tag, src, place, dec, false);
        }
    }

    /// Writes the JSON writing of the member at the `place`.
    pub(crate) fn write_json_member(
        &self,
        code: &mut GoCode,
        is_boxed: bool,
        type_tag: &TypeTag,
        place: &str,
    ) {
        if let Some((base, slot)) = self.boxed_option(is_boxed, type_tag, place) {
            self.write_json_option(code, base, &slot);
        } else if self.is_boxed_value(is_boxed, type_tag) {
            self.write_json(
                code,
                type_tag,
                format!("(*protopacket.OrZero({place}))").as_str(),
            );
        } else {
            self.write_json(code, type_tag, place);
        }
    }

    /// Writes the JSON reading of the member into the `place`.
    pub(crate) fn read_json_member(
        &self,
        code: &mut GoCode,
        is_boxed: bool,
        type_tag: &TypeTag,
        place: &str,
    ) {
        if let Some((base, slot)) = self.boxed_option(is_boxed, type_tag, place) {
            self.read_json_option(code, base, &slot);
        } else if self.is_boxed_value(is_boxed, type_tag) {
            code.line(format!("{place} = new({})", self.go_type(type_tag)).as_str());
            self.read_json(code, type_tag, format!("(*{place})").as_str());
        } else {
            self.read_json(code, type_tag, place);
        }
    }

    /// Gets an expression that compares the members at the places `a` and `b`.
    pub(crate) fn compare_member(
        &self,
        is_boxed: bool,
        type_tag: &TypeTag,
        a: &str,
        b: &str,
    ) -> String {
        if !self.context().is_pointer(is_boxed, type_tag) {
            return self.compare_expr(type_tag, a, b, 0);
        }
        let (compare, base): (&str, &TypeTag) = match type_tag {
            TypeTag::Option { base } => ("CompareOptionalPointers", base),
            _ => ("ComparePointers", type_tag),
        };
        let go_type: String = self.go_type(base);
        let inner: String = self.compare_expr(base, "(*a0)", "(*b0)", 1);
        let closure: String =
            Self::closure(format!("func(a0, b0 *{go_type}) int").as_str(), &inner);
        format!("protopacket.{compare}({a}, {b}, {closure})")
    }
}
