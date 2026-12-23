use crate::rust::{
    FieldKind, Rewrite, RustGenerator, StructContext, StructFieldContext, TypeDecContext,
    TypedField,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, Receiver, Signature, Var, WithAccess, WithComments, WithReceiver, WithResult,
    WithVarParams,
};

/// A fixed-size array of the header of a struct.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct HeaderArray<'a> {
    field: &'a StructFieldContext,
    base: &'a str,
    len: u32,
    offset: usize,
}

impl RustGenerator {
    //! Struct Element Setters

    /// Generates the setters of the elements of the fixed-size arrays of a struct mut.
    ///
    /// # Note
    /// - The setters set an element in place.
    /// - An absent optional array has no elements to set.
    /// - An element of a fixed-size array of the header can't be too deep.
    /// - The compiler rejects a struct whose fixed-size fields can be too deep.
    pub(crate) fn gen_mut_element_setters(&self, context: &StructContext) -> Vec<Function> {
        self.header_arrays(context)
            .into_iter()
            .map(|array: HeaderArray<'_>| {
                let (base, len, offset): (&str, u32, usize) = (array.base, array.len, array.offset);
                let set: String = format!(
                    "{}::set_array_element_unchecked::<{base}, {len}>(self.bytes, {offset}, index, value)",
                    Self::SUPPORT
                );
                let body: String = match array.field.presence() {
                    FieldPresence::Bit { offset: bit_offset, bit } => format!(
                        "if !{} {{ return Err({}::IndexOutOfRange); }} {set}",
                        self.bit_read(Self::SUPPORT, "self.bytes", bit_offset, bit),
                        Self::ERROR
                    ),
                    FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => set,
                };
                self.array_element_setter(array)
                    .with_literal(format!("unsafe {{ {body} }}"))
            })
            .collect()
    }

    /// Generates the setters of the elements of the fixed-size arrays of a struct view mut.
    pub(crate) fn gen_view_mut_element_setters(&self, context: &StructContext) -> Vec<Function> {
        self.header_arrays(context)
            .into_iter()
            .map(|array: HeaderArray<'_>| {
                let setter: String = self.element_setter_ident(array.field);
                self.array_element_setter(array).with_literal(format!(
                    "match self {{ Self::{}(native) => native.{setter}(index, value).map(drop).ok_or({}::IndexOutOfRange), Self::{}(encoded) => encoded.{setter}(index, value), }}",
                    Self::VIEW_NATIVE,
                    Self::ERROR,
                    Self::VIEW_ENCODED,
                ))
            })
            .collect()
    }

    /// Generates the element setters of the lists, the arrays, the sets and the maps of a struct
    /// buf.
    ///
    /// # Note
    /// - An element of a fixed-size array of the header is set in place, through the mut.
    /// - An element of a tail field is set by writing the field again, with its other elements.
    /// - A buf is a struct that nothing holds, so the element is a level below the first.
    /// - An absent field has no elements, and a set or a map that is absent gets its first one.
    pub(crate) fn gen_buf_element_setters(&self, context: &StructContext) -> Vec<Function> {
        let mut setters: Vec<Function> = self
            .header_arrays(context)
            .into_iter()
            .map(|array: HeaderArray<'_>| {
                let setter: String = self.element_setter_ident(array.field);
                self.array_element_setter(array)
                    .with_literal(format!("self.as_mut().{setter}(index, value)"))
            })
            .collect();
        for field in context.tail_fields() {
            if let Some((bytes, set)) = self.tail_rewrite(field) {
                let rewrite: Rewrite<'_> = Rewrite::new(context.noun(), &bytes, &set);
                setters.extend(self.rewritten_element_setters(field, &rewrite));
            }
        }
        setters
    }

    /// Gets how the element setters of the tail `field` get its encoding and set it again.
    ///
    /// # Note
    /// - A field that isn't a list, an array, a set or a map has no element setters.
    /// - An optional field sets its presence bit with its entry.
    fn tail_rewrite(&self, field: &StructFieldContext) -> Option<(String, String)> {
        let FieldLayout::Tail { ends, count, index } = field.layout() else {
            return None;
        };
        if !field.is_collection() {
            return None;
        }
        let support: &str = Self::SUPPORT;
        match field.presence() {
            FieldPresence::Bit { offset, bit } => Some((
                self.optional_field_bytes(field),
                format!(
                    "{support}::set_present_tail_unchecked(&mut self.bytes, {ends}, {count}, {index}, {offset}, {bit}, &encoded)"
                ),
            )),
            FieldPresence::Required => Some((
                format!("self.as_ref().{}().as_bytes()", self.getter_ident(field)),
                format!(
                    "{support}::set_tail_unchecked(&mut self.bytes, {ends}, {count}, {index}, &encoded)"
                ),
            )),
            FieldPresence::Zero | FieldPresence::Empty => None,
        }
    }

    /// Gets the fixed-size arrays of the header of the struct.
    fn header_arrays<'a>(&self, context: &'a StructContext) -> Vec<HeaderArray<'a>> {
        context
            .header_fields()
            .filter_map(
                |field: &StructFieldContext| match (field.layout(), field.kind()) {
                    (FieldLayout::Bytes { offset, .. }, FieldKind::Array { base, len, .. }) => {
                        Some(HeaderArray {
                            field,
                            base: base.as_str(),
                            len: *len,
                            offset,
                        })
                    }
                    _ => None,
                },
            )
            .collect()
    }

    /// Generates the start of the setter of an element of the header `array`.
    ///
    /// # Note
    /// - The setter takes the element by value, as the base Rust type.
    /// - An absent optional array has no elements to set.
    fn array_element_setter(&self, array: HeaderArray<'_>) -> Function {
        let mut setter: Function = Function::from(
            Signature::from(self.element_setter_ident(array.field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("index", "usize")))
                .with_param(Var::from(("value", array.base)))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_comment(format!(
            " Sets the element at the `index` of the `{}` field, in place.",
            array.field.name()
        ))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `index` is past the last element.")
        .with_access(Access::Public);
        if array.field.is_optional() {
            setter.add_comment(" Returns an error if the field is absent.");
        }
        self.with_deprecated(setter, array.field.is_deprecated())
    }
}
