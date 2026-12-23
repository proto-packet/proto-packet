use crate::csharp::packet::forms::FormNames;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use crate::{FieldLayout, FieldPresence, StructLayout};
use code_gen::WithStatements;
use code_gen::csharp::{
    Access, Function, Interface, Signature, SignatureDec, WithAccess, WithComments,
    WithSignatureDecs, WithVarParams,
};
use proto_packet_tree::TypeTag;

impl CSharpGenerator {
    //! Struct View Muts

    /// Generates the mutable view of a struct with the `names`, the `fields` and the `layout`.
    ///
    /// # Note
    /// - The view has a setter of each field of the header, and of each element of an array there.
    /// - The view has no read access, since a field `set_x` would make a property it hides.
    pub(super) fn gen_struct_view_mut(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Interface {
        let type_ident: &str = names.type_ident();
        let mut view: Interface = Interface::from(names.view_mut_ident())
            .with_comment(format!(
                " The fields of a <see cref=\"{type_ident}\"/> that are set in place, which its \
                 native value, its mutable ref and its buffer have."
            ))
            .with_access(Access::Public)
            .with_signature_dec(
                SignatureDec::from(Signature::from("AsView").with_result(names.view_path()))
                    .with_comment(" Gets the read-only view."),
            );
        for field in self.in_place_fields(fields, layout) {
            let mut signature: Signature = self.setter_signature(context, field);
            if field.docs().is_deprecated() {
                signature = signature.with_result(self.obsolete_line("void", true));
            }
            view.add_signature_dec(
                SignatureDec::from(signature).with_comment(self.setter_comment(field)),
            );
        }
        for (field, base) in self.header_arrays(fields, layout) {
            let mut signature: Signature = self.element_setter_signature(context, field, base);
            if field.docs().is_deprecated() {
                signature = signature.with_result(self.obsolete_line("void", true));
            }
            view.add_signature_dec(
                SignatureDec::from(signature).with_comment(self.element_setter_comment(field)),
            );
        }
        view
    }

    /// Creates the functions of the mutable view of a native struct.
    ///
    /// # Note
    /// - The struct has the `names`, the `fields` and the `layout`.
    pub(super) fn native_view_mut(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Vec<Function> {
        let view_mut: &str = names.view_mut_path();
        let mut functions: Vec<Function> = vec![
            Function::from(
                Signature::from(format!("{view_mut}.AsView")).with_result(names.view_path()),
            )
            .with_semi("return this"),
        ];
        for field in self.in_place_fields(fields, layout) {
            let signature: Signature = Signature::from(format!("{view_mut}.Set{}", field.ident()))
                .with_param(("value", field.property_type(context)));
            functions
                .push(Function::from(signature).with_semi(format!("{} = value", field.ident())));
        }
        for (field, base) in self.header_arrays(fields, layout) {
            let signature: Signature =
                Signature::from(format!("{view_mut}.Set{}At", field.ident()))
                    .with_param(("index", "int"))
                    .with_param(("value", context.type_of(base)));
            functions.push(Function::from(signature).with_semi(format!(
                "{}.SetElement({}, index, value)",
                Self::ELEMENT_SETTERS,
                field.ident()
            )));
        }
        functions
    }

    /// Gets the `fields` of the `layout` that are set in place.
    ///
    /// # Note
    /// - These are the fields that a mutable ref sets.
    fn in_place_fields<'a, 'b>(
        &self,
        fields: &'a [CSharpField<'b>],
        layout: &StructLayout,
    ) -> Vec<&'a CSharpField<'b>> {
        fields
            .iter()
            .zip(layout.fields())
            .zip(layout.presences())
            .filter(|((_, field_layout), presence)| {
                self.is_set_in_place(**field_layout, **presence)
            })
            .map(|((field, _), _)| field)
            .collect()
    }

    /// Gets the arrays of the header of the `layout` of the `fields`, with their base types.
    pub(super) fn header_arrays<'a, 'b>(
        &self,
        fields: &'a [CSharpField<'b>],
        layout: &StructLayout,
    ) -> Vec<(&'a CSharpField<'b>, &'b TypeTag)> {
        fields
            .iter()
            .zip(layout.fields())
            .filter_map(
                |(field, field_layout)| match (field_layout, field.value_tag()) {
                    (FieldLayout::Bytes { .. }, TypeTag::Array { base, .. }) => {
                        Some((field, base.as_ref()))
                    }
                    _ => None,
                },
            )
            .collect()
    }

    /// Checks if a field with the `field_layout` and the `presence` is set in place.
    ///
    /// # Note
    /// - A field in the tail changes the size of the struct.
    /// - A `bool` is a bit, which is absent only with a presence bit of its own.
    pub(super) fn is_set_in_place(
        &self,
        field_layout: FieldLayout,
        presence: FieldPresence,
    ) -> bool {
        match field_layout {
            FieldLayout::Bytes { .. } => true,
            FieldLayout::Bit { .. } => {
                matches!(
                    presence,
                    FieldPresence::Required | FieldPresence::Bit { .. }
                )
            }
            FieldLayout::Tail { .. } => false,
        }
    }
}
