use crate::FieldLayout;
use crate::go::packet::gen_struct::GoStructField;
use crate::go::{GoCode, GoFile, GoNames, Slot};
use proto_packet_tree::{TypeTag, WithFieldName, WithTypeTag};

impl GoFile<'_> {
    //! View Muts

    /// Writes the view mut of the struct with the `type_name`, and the view mut of its value.
    ///
    /// # Note
    /// - The view mut is an interface of the setters of the fields in the header.
    /// - A field in the tail has no setter, since a mut can't change its size.
    /// - The mut and the buf have the setters, and a value gets them from a wrapper of a pointer.
    /// - The wrapper isn't the struct, since a method of the struct could clash with a field.
    pub(super) fn gen_struct_view_mut(
        &self,
        code: &mut GoCode,
        type_name: &str,
        (fields, names): (&[GoStructField<'_>], &[String]),
    ) {
        let view_name: String = GoNames.view_name(type_name);
        let view_of: String = GoNames.view_of_name(type_name);
        let view_mut: String = GoNames.view_mut_name(type_name);
        let native: String = GoNames.native_view_mut_name(type_name);
        let header: Vec<(&GoStructField<'_>, &String)> = fields
            .iter()
            .zip(names)
            .filter(|(field, _)| !matches!(field.layout, FieldLayout::Tail { .. }))
            .collect();
        code.blank();
        code.line(
            format!(
                "// {view_mut} sets the fixed-size fields of a [{type_name}], of its buf or of \
                 its mut."
            )
            .as_str(),
        );
        code.open(format!("type {view_mut} interface {{").as_str());
        code.line("// View gets a shared read-only view.");
        code.line(format!("View() {view_name}").as_str());
        for (field, name) in &header {
            code.blank();
            self.gen_view_mut_methods(code, field, name);
        }
        code.close();
        code.blank();
        code.line(
            format!(
                "// {} gets the view mut of the struct, which sets its fields.",
                GoNames.view_mut_of_name(type_name)
            )
            .as_str(),
        );
        code.open(
            format!(
                "func {}(v *{type_name}) {view_mut} {{",
                GoNames.view_mut_of_name(type_name)
            )
            .as_str(),
        );
        code.line(format!("return {native}{{v: v}}").as_str());
        code.close();
        code.blank();
        code.line(
            format!("// {native} sets the fields of a [{type_name}], as a [{view_mut}].").as_str(),
        );
        code.open(format!("type {native} struct {{").as_str());
        code.line(format!("v *{type_name}").as_str());
        code.close();
        code.blank();
        code.line("// View gets a shared read-only view.");
        code.open(format!("func (n {native}) View() {view_name} {{").as_str());
        code.line(format!("return {view_of}(n.v)").as_str());
        code.close();
        for (field, name) in header {
            self.gen_native_setter(code, native.as_str(), field, name);
            if let TypeTag::Array { len, base } = field.field.base_type_tag() {
                self.gen_native_element_setter(
                    code,
                    native.as_str(),
                    field,
                    name,
                    (len.get(), base),
                );
            }
        }
    }

    /// Writes the methods of the view mut of the `field` in the header, with the Go `name`.
    ///
    /// # Note
    /// - A fixed-size array has an element setter too.
    fn gen_view_mut_methods(&self, code: &mut GoCode, field: &GoStructField<'_>, name: &str) {
        let field_name: &str = field.field.field_name().value();
        let param: String = self.member_type(field.field.is_boxed(), field.field.type_tag());
        code.line(format!("// Set{name} sets the field `{field_name}`.").as_str());
        code.line(format!("Set{name}(v {param}) error").as_str());
        if let TypeTag::Array { base, .. } = field.field.base_type_tag() {
            let setter: String = GoNames.element_setter_name(name);
            code.blank();
            code.line(
                format!("// {setter} sets the element at the index of the field `{field_name}`.")
                    .as_str(),
            );
            code.line(format!("{setter}(i int, v {}) error", self.element_type(base)).as_str());
        }
    }

    /// Writes the setter of the `field` with the Go `name`, of the `native` view mut.
    fn gen_native_setter(
        &self,
        code: &mut GoCode,
        native: &str,
        field: &GoStructField<'_>,
        name: &str,
    ) {
        let field_name: &str = field.field.field_name().value();
        let param: String = self.member_type(field.field.is_boxed(), field.field.type_tag());
        code.blank();
        code.line(format!("// Set{name} sets the field `{field_name}`.").as_str());
        code.open(format!("func (n {native}) Set{name}(v {param}) error {{").as_str());
        code.line(format!("n.v.{name} = v").as_str());
        code.line("return nil");
        code.close();
    }

    /// Writes the setter of an element of the array `field` with the Go `name`, of the `native`
    /// view mut, which has the `len` of elements of the `base` type.
    ///
    /// # Note
    /// - An absent array has no elements to set, and a nil boxed array is set to zeros first.
    fn gen_native_element_setter(
        &self,
        code: &mut GoCode,
        native: &str,
        field: &GoStructField<'_>,
        name: &str,
        (len, base): (u32, &TypeTag),
    ) {
        let setter: String = GoNames.element_setter_name(name);
        let field_name: &str = field.field.field_name().value();
        let place: String = format!("n.v.{name}");
        let (slot, _): (Option<Slot>, String) = self.struct_value(field, place.as_str());
        code.blank();
        code.line(
            format!("// {setter} sets the element at the index of the field `{field_name}`.")
                .as_str(),
        );
        let param: String = self.element_type(base);
        code.open(format!("func (n {native}) {setter}(i int, v {param}) error {{").as_str());
        let bounds: String = format!("i < 0 || i >= {len}");
        match &slot {
            Some(slot) => code.open(format!("if {} || {bounds} {{", slot.absent()).as_str()),
            None => code.open(format!("if {bounds} {{").as_str()),
        }
        code.line("return protopacket.ErrIndexOutOfRange");
        code.close();
        let array: String = match slot {
            Some(Slot::Option(_)) => format!("{place}.Value"),
            Some(Slot::Pointer(_)) => place,
            None if field.pointer => {
                code.line(format!("{place} = protopacket.OrZero({place})").as_str());
                place
            }
            None => place,
        };
        code.line(format!("{array}[i] = v").as_str());
        code.line("return nil");
        code.close();
    }
}
