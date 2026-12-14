use crate::go::packet::gen_message::GoMessageField;
use crate::go::packet::gen_struct::GoStructField;
use crate::go::packet::gen_variant::GoCase;
use crate::go::{
    GO_MESSAGE_REF_METHODS, GO_STRUCT_REF_METHODS, GO_VARIANT_REF_METHODS, GoCode, GoFile, GoNames,
};
use proto_packet_tree::{TypeTag, WithCaseName, WithFieldName, WithTypeTag};

impl GoFile<'_> {
    //! Struct Views

    /// Writes the shared view interface and adapters of the struct with `type_name`.
    pub(super) fn gen_struct_view(
        &self,
        code: &mut GoCode,
        type_name: &str,
        (fields, names): (&[GoStructField<'_>], &[String]),
    ) {
        let view_name: String = GoNames.view_name(type_name);
        let view_of: String = GoNames.view_of_name(type_name);
        let native_name: String = GoNames.native_view_name(type_name);
        let ref_name: String = GoNames.ref_name(type_name);
        let ref_view: String = GoNames.ref_view_name(type_name);
        let ref_exact: bool = fields
            .iter()
            .all(|field: &GoStructField<'_>| self.is_ref_exact_view(field.field.type_tag()));

        code.blank();
        code.line(
            format!(
                "// {view_name} is a shared read-only view of a [{type_name}], its ref, its buf \
                 or its mut."
            )
            .as_str(),
        );
        code.open(format!("type {view_name} interface {{").as_str());
        for (index, (field, name)) in fields.iter().zip(names).enumerate() {
            if index > 0 {
                code.blank();
            }
            let getter: String = GoNames.getter_name(name, GO_STRUCT_REF_METHODS);
            let field_name: &str = field.field.field_name().value();
            let ret: String = self.shared_view_type(field.field.type_tag());
            code.line(format!("// {getter} gets the field `{field_name}`.").as_str());
            code.line(format!("{getter}() {ret}").as_str());
        }
        if !fields.is_empty() {
            code.blank();
        }
        code.line("// Decode decodes or copies the struct.");
        code.line(format!("Decode() {type_name}").as_str());
        code.close();

        code.blank();
        code.line(format!("// {view_of} gets a shared view of the struct.").as_str());
        code.open(format!("func {view_of}(v *{type_name}) {view_name} {{").as_str());
        code.line(format!("return {native_name}{{v: protopacket.OrZero(v)}}").as_str());
        code.close();

        code.blank();
        code.line(
            format!("// {native_name} views a native [{type_name}] as a [{view_name}].").as_str(),
        );
        code.open(format!("type {native_name} struct {{").as_str());
        code.line(format!("v *{type_name}").as_str());
        code.close();
        for (field, name) in fields.iter().zip(names) {
            let getter: String = GoNames.getter_name(name, GO_STRUCT_REF_METHODS);
            let field_name: &str = field.field.field_name().value();
            let ret: String = self.shared_view_type(field.field.type_tag());
            let expr: String = self.native_member_view_expr(
                field.field.is_boxed(),
                field.field.type_tag(),
                format!("n.v.{name}").as_str(),
                0,
            );
            code.start_fn();
            code.blank();
            code.line(format!("// {getter} gets the field `{field_name}`.").as_str());
            code.open(format!("func (n {native_name}) {getter}() {ret} {{").as_str());
            code.line(format!("return {expr}").as_str());
            code.close();
        }
        code.blank();
        code.line("// Decode returns a copy of the struct.");
        code.open(format!("func (n {native_name}) Decode() {type_name} {{").as_str());
        code.line("return *n.v");
        code.close();

        code.blank();
        code.line("// View gets a shared view of the struct.");
        code.open(format!("func (r {ref_name}) View() {view_name} {{").as_str());
        if ref_exact {
            code.line("return r");
        } else {
            code.line(format!("return {ref_view}{{r: r}}").as_str());
        }
        code.close();

        if !ref_exact {
            code.blank();
            code.line(format!("// {ref_view} adapts [{ref_name}] to [{view_name}].").as_str());
            code.open(format!("type {ref_view} struct {{").as_str());
            code.line(format!("r {ref_name}").as_str());
            code.close();
            for (field, name) in fields.iter().zip(names) {
                let getter: String = GoNames.getter_name(name, GO_STRUCT_REF_METHODS);
                let field_name: &str = field.field.field_name().value();
                let ret: String = self.shared_view_type(field.field.type_tag());
                let expr: String = self.ref_view_expr(
                    field.field.type_tag(),
                    format!("r.r.{getter}()").as_str(),
                    0,
                );
                code.start_fn();
                code.blank();
                code.line(format!("// {getter} gets the field `{field_name}`.").as_str());
                code.open(format!("func (r {ref_view}) {getter}() {ret} {{").as_str());
                code.line(format!("return {expr}").as_str());
                code.close();
            }
            code.blank();
            code.line("// Decode decodes the struct.");
            code.open(format!("func (r {ref_view}) Decode() {type_name} {{").as_str());
            code.line("return r.r.Decode()");
            code.close();
        }
    }
}

impl GoFile<'_> {
    //! Message Views

    /// Writes the shared view interface and adapters of the message with `type_name`.
    pub(super) fn gen_message_view(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        let view_name: String = GoNames.view_name(type_name);
        let view_of: String = GoNames.view_of_name(type_name);
        let native_name: String = GoNames.native_view_name(type_name);
        let ref_name: String = GoNames.ref_name(type_name);
        let ref_view: String = GoNames.ref_view_name(type_name);
        let ref_exact: bool = fields
            .iter()
            .all(|field: &GoMessageField<'_>| self.is_ref_exact_view(field.field.type_tag()));

        code.blank();
        code.line(
            format!(
                "// {view_name} is a shared read-only view of a [{type_name}], its ref or its buf."
            )
            .as_str(),
        );
        code.open(format!("type {view_name} interface {{").as_str());
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                code.blank();
            }
            let getter: String = GoNames.getter_name(field.name, GO_MESSAGE_REF_METHODS);
            let field_name: &str = field.field.field_name().value();
            let ret: String = self.shared_view_type(field.field.type_tag());
            code.line(
                format!("// {getter} gets the field `{field_name}`, if it is present.").as_str(),
            );
            code.line(format!("{getter}() protopacket.Option[{ret}]").as_str());
        }
        if !fields.is_empty() {
            code.blank();
        }
        code.line("// UnknownFields gets the fields of tags the schema doesn't have.");
        code.line("UnknownFields() protopacket.UnknownFields");
        code.blank();
        code.line("// Decode decodes or copies the message.");
        code.line(format!("Decode() {type_name}").as_str());
        code.close();

        code.blank();
        code.line(format!("// {view_of} gets a shared view of the message.").as_str());
        code.open(format!("func {view_of}(v *{type_name}) {view_name} {{").as_str());
        code.line(format!("return {native_name}{{v: protopacket.OrZero(v)}}").as_str());
        code.close();

        code.blank();
        code.line(
            format!("// {native_name} views a native [{type_name}] as a [{view_name}].").as_str(),
        );
        code.open(format!("type {native_name} struct {{").as_str());
        code.line(format!("v *{type_name}").as_str());
        code.close();
        for field in fields {
            let getter: String = GoNames.getter_name(field.name, GO_MESSAGE_REF_METHODS);
            let field_name: &str = field.field.field_name().value();
            let type_tag: &TypeTag = field.field.type_tag();
            let ret: String = self.shared_view_type(type_tag);
            let place: String = format!("n.v.{}", field.name);
            let expr: String = if field.is_pointer(self) {
                if self.is_native_exact_view(type_tag) {
                    format!("protopacket.OptionFromPointer({place})")
                } else {
                    format!(
                        "protopacket.MapOptionPointer({place}, {})",
                        self.native_view_fn(type_tag, 0)
                    )
                }
            } else if self.context().is_pointer(field.field.is_boxed(), type_tag) {
                let member_type: String = self.member_type(field.field.is_boxed(), type_tag);
                let inner: String =
                    self.native_member_view_expr(field.field.is_boxed(), type_tag, "v0", 1);
                let closure: String = Self::closure(
                    format!("func(v0 {member_type}) {ret}").as_str(),
                    inner.as_str(),
                );
                format!("protopacket.MapOption({place}, {closure})")
            } else if self.is_native_exact_view(type_tag) {
                place
            } else {
                format!(
                    "protopacket.MapOption({place}, {})",
                    self.native_view_fn(type_tag, 0)
                )
            };
            code.start_fn();
            code.blank();
            code.line(
                format!("// {getter} gets the field `{field_name}`, if it is present.").as_str(),
            );
            code.open(
                format!("func (n {native_name}) {getter}() protopacket.Option[{ret}] {{").as_str(),
            );
            code.line(format!("return {expr}").as_str());
            code.close();
        }
        code.blank();
        code.line("// UnknownFields gets the fields of tags the schema doesn't have.");
        code.open(
            format!("func (n {native_name}) UnknownFields() protopacket.UnknownFields {{").as_str(),
        );
        code.line("return n.v.UnknownFields");
        code.close();
        code.blank();
        code.line("// Decode returns a copy of the message.");
        code.open(format!("func (n {native_name}) Decode() {type_name} {{").as_str());
        code.line("return *n.v");
        code.close();

        code.blank();
        code.line("// View gets a shared view of the message.");
        code.open(format!("func (r {ref_name}) View() {view_name} {{").as_str());
        if ref_exact {
            code.line("return r");
        } else {
            code.line(format!("return {ref_view}{{r: r}}").as_str());
        }
        code.close();

        if !ref_exact {
            code.blank();
            code.line(format!("// {ref_view} adapts [{ref_name}] to [{view_name}].").as_str());
            code.open(format!("type {ref_view} struct {{").as_str());
            code.line(format!("r {ref_name}").as_str());
            code.close();
            for field in fields {
                let getter: String = GoNames.getter_name(field.name, GO_MESSAGE_REF_METHODS);
                let field_name: &str = field.field.field_name().value();
                let type_tag: &TypeTag = field.field.type_tag();
                let ret: String = self.shared_view_type(type_tag);
                let call: String = format!("r.r.{getter}()");
                let expr: String = if self.is_ref_exact_view(type_tag) {
                    call
                } else {
                    format!(
                        "protopacket.MapOption({call}, {})",
                        self.ref_view_fn(type_tag, 0)
                    )
                };
                code.start_fn();
                code.blank();
                code.line(
                    format!("// {getter} gets the field `{field_name}`, if it is present.")
                        .as_str(),
                );
                code.open(
                    format!("func (r {ref_view}) {getter}() protopacket.Option[{ret}] {{").as_str(),
                );
                code.line(format!("return {expr}").as_str());
                code.close();
            }
            code.blank();
            code.line("// UnknownFields gets the fields of tags the schema doesn't have.");
            code.open(
                format!("func (r {ref_view}) UnknownFields() protopacket.UnknownFields {{")
                    .as_str(),
            );
            code.line("return r.r.UnknownFields()");
            code.close();
            code.blank();
            code.line("// Decode decodes the message.");
            code.open(format!("func (r {ref_view}) Decode() {type_name} {{").as_str());
            code.line("return r.r.Decode()");
            code.close();
        }
    }
}

impl GoFile<'_> {
    //! Variant Views

    /// Writes the shared view interface and adapters of the variant with `type_name`.
    pub(super) fn gen_variant_view(
        &self,
        code: &mut GoCode,
        type_name: &str,
        cases: &[GoCase<'_>],
    ) {
        let view_name: String = GoNames.view_name(type_name);
        let view_of: String = GoNames.view_of_name(type_name);
        let native_name: String = GoNames.native_view_name(type_name);
        let ref_name: String = GoNames.ref_name(type_name);
        let ref_view: String = GoNames.ref_view_name(type_name);
        let unrecognized: String = format!("{type_name}{}", GoNames::UNRECOGNIZED);
        let ref_exact: bool = cases.iter().all(|case: &GoCase<'_>| {
            case.case
                .type_tag()
                .is_none_or(|type_tag: &TypeTag| self.is_ref_exact_view(type_tag))
        });

        code.blank();
        code.line(
            format!(
                "// {view_name} is a shared read-only view of a [{type_name}], its ref or its buf."
            )
            .as_str(),
        );
        code.open(format!("type {view_name} interface {{").as_str());
        code.line("// Tag gets the tag number of the case.");
        code.line("Tag() uint16");
        for case in cases {
            let suffix: String = Self::case_suffix(type_name, case);
            let getter: String = GoNames.getter_name(suffix.as_str(), GO_VARIANT_REF_METHODS);
            let case_name: &str = case.case.case_name().value();
            code.blank();
            match case.case.type_tag() {
                Some(type_tag) => {
                    let ret: String = self.shared_view_type(type_tag);
                    code.line(
                        format!(
                            "// {getter} gets the value of the case `{case_name}`, if it is the \
                             case."
                        )
                        .as_str(),
                    );
                    code.line(format!("{getter}() ({ret}, bool)").as_str());
                }
                None => {
                    code.line(
                        format!("// {getter} checks if it is the case `{case_name}`.").as_str(),
                    );
                    code.line(format!("{getter}() bool").as_str());
                }
            }
        }
        code.blank();
        code.line("// Decode decodes or returns the variant.");
        code.line(format!("Decode() {type_name}").as_str());
        code.close();

        code.blank();
        code.line(format!("// {view_of} gets a shared view of the variant.").as_str());
        code.open(format!("func {view_of}(v {type_name}) {view_name} {{").as_str());
        code.line(format!("return {native_name}{{v: v}}").as_str());
        code.close();

        code.blank();
        code.line(
            format!("// {native_name} views a native [{type_name}] as a [{view_name}].").as_str(),
        );
        code.open(format!("type {native_name} struct {{").as_str());
        code.line(format!("v {type_name}").as_str());
        code.close();
        code.blank();
        code.line("// Tag gets the tag number of the case.");
        code.open(format!("func (n {native_name}) Tag() uint16 {{").as_str());
        if cases.is_empty() {
            code.open(format!("if v, ok := n.v.(*{unrecognized}); ok {{").as_str());
            code.line("return v.Tag");
            code.close();
            code.line("return 0");
        } else {
            code.line("switch v := n.v.(type) {");
            for case in cases {
                code.open(format!("case *{}:", case.type_name).as_str());
                code.line(format!("return {}", case.tag()).as_str());
                code.end_case();
            }
            code.open(format!("case *{unrecognized}:").as_str());
            code.line("return v.Tag");
            code.end_case();
            code.open("default:");
            code.line("return 0");
            code.end_case();
            code.line("}");
        }
        code.close();
        for case in cases {
            let suffix: String = Self::case_suffix(type_name, case);
            let getter: String = GoNames.getter_name(suffix.as_str(), GO_VARIANT_REF_METHODS);
            let case_name: &str = case.case.case_name().value();
            let case_type: &str = case.type_name.as_str();
            code.start_fn();
            code.blank();
            match case.case.type_tag() {
                Some(type_tag) => {
                    let ret: String = self.shared_view_type(type_tag);
                    let expr: String =
                        self.native_member_view_expr(case.case.is_boxed(), type_tag, "c.Value", 0);
                    code.line(
                        format!(
                            "// {getter} gets the value of the case `{case_name}`, if it is the \
                             case."
                        )
                        .as_str(),
                    );
                    code.open(
                        format!("func (n {native_name}) {getter}() (value {ret}, ok bool) {{")
                            .as_str(),
                    );
                    code.open(format!("if c, ok := n.v.(*{case_type}); ok {{").as_str());
                    code.line(format!("return {expr}, true").as_str());
                    code.close();
                    code.line("return value, false");
                }
                None => {
                    code.line(
                        format!("// {getter} checks if it is the case `{case_name}`.").as_str(),
                    );
                    code.open(format!("func (n {native_name}) {getter}() bool {{").as_str());
                    code.line(format!("_, ok := n.v.(*{case_type})").as_str());
                    code.line("return ok");
                }
            }
            code.close();
        }
        code.blank();
        code.line("// Decode returns the variant.");
        code.open(format!("func (n {native_name}) Decode() {type_name} {{").as_str());
        code.line("return n.v");
        code.close();

        code.blank();
        code.line("// View gets a shared view of the variant.");
        code.open(format!("func (r {ref_name}) View() {view_name} {{").as_str());
        if ref_exact {
            code.line("return r");
        } else {
            code.line(format!("return {ref_view}{{r: r}}").as_str());
        }
        code.close();

        if !ref_exact {
            code.blank();
            code.line(format!("// {ref_view} adapts [{ref_name}] to [{view_name}].").as_str());
            code.open(format!("type {ref_view} struct {{").as_str());
            code.line(format!("r {ref_name}").as_str());
            code.close();
            code.blank();
            code.line("// Tag gets the tag number of the case.");
            code.open(format!("func (r {ref_view}) Tag() uint16 {{").as_str());
            code.line("return r.r.Tag()");
            code.close();
            for case in cases {
                let suffix: String = Self::case_suffix(type_name, case);
                let getter: String = GoNames.getter_name(suffix.as_str(), GO_VARIANT_REF_METHODS);
                let case_name: &str = case.case.case_name().value();
                code.start_fn();
                code.blank();
                match case.case.type_tag() {
                    Some(type_tag) => {
                        let ret: String = self.shared_view_type(type_tag);
                        code.line(
                            format!(
                                "// {getter} gets the value of the case `{case_name}`, if it is \
                                 the case."
                            )
                            .as_str(),
                        );
                        code.open(
                            format!("func (r {ref_view}) {getter}() (value {ret}, ok bool) {{")
                                .as_str(),
                        );
                        if self.is_ref_exact_view(type_tag) {
                            code.line(format!("return r.r.{getter}()").as_str());
                        } else {
                            let expr: String = self.ref_view_expr(type_tag, "v", 0);
                            code.open(format!("if v, ok := r.r.{getter}(); ok {{").as_str());
                            code.line(format!("return {expr}, true").as_str());
                            code.close();
                            code.line("return value, false");
                        }
                    }
                    None => {
                        code.line(
                            format!("// {getter} checks if it is the case `{case_name}`.").as_str(),
                        );
                        code.open(format!("func (r {ref_view}) {getter}() bool {{").as_str());
                        code.line(format!("return r.r.{getter}()").as_str());
                    }
                }
                code.close();
            }
            code.blank();
            code.line("// Decode decodes the variant.");
            code.open(format!("func (r {ref_view}) Decode() {type_name} {{").as_str());
            code.line("return r.r.Decode()");
            code.close();
        }
    }
}
