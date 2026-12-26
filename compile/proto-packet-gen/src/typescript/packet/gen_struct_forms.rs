use crate::typescript::packet::gen_element_setters::ElementField;
use crate::typescript::packet::gen_forms::{ClassMode, FormMethod, FormProperty};
use crate::typescript::packet::gen_struct::Member;
use crate::typescript::{FileContext, Form, FormsCode, ScriptCode, ScriptExpr};
use crate::{Docs, FieldLayout, FieldPresence, StructLayout};
use proto_packet_tree::{Struct, TypeTag, WithDeprecated};

/// The names of the forms of a struct.
struct StructForms {
    /// The name of the struct. (ex: `Point`)
    name: String,

    /// The type of the codec. (ex: `pp.Struct<Point, PointRef>`)
    codec_type: String,

    /// The view. (ex: `PointView`)
    view: String,

    /// The mutable view. (ex: `PointViewMut`)
    view_mut: String,

    /// The ref. (ex: `PointRef`)
    reference: String,

    /// The mut. (ex: `PointMut`)
    mutable: String,

    /// The buf. (ex: `PointBuf`)
    buf: String,
}

/// The element setters of the forms of a struct.
#[derive(Default)]
struct StructMethods {
    /// The setters of the elements of the fixed-size arrays, which the mut has and the buf
    /// inherits.
    mutable: Vec<FormMethod>,

    /// The setters of the elements of the lists, the arrays, the sets and the maps of the tail.
    buf: Vec<FormMethod>,
}

impl FileContext<'_> {
    //! Struct Forms

    /// Generates the forms of the `structure` with the `name`.
    ///
    /// # Note
    /// - The view is an interface of read-only fields, which the native value and the ref have.
    /// - The mutable view is the view with setters of the fixed-size fields, which the native value
    ///   and the mut have.
    /// - The ref reads each field from the bytes when it is got.
    /// - The mut sets the fixed-size fields and the elements of their arrays in place, in the bytes
    ///   of the program.
    /// - The buf owns its bytes, and sets the fields of the tail and their elements too, writing
    ///   its bytes anew.
    pub(crate) fn gen_struct_forms(&mut self, name: &str, structure: &Struct) -> FormsCode {
        let layout: StructLayout = StructLayout::new(self.layout(), structure);
        let members: Vec<Member<'_>> = self.struct_members(structure, &layout);
        let form = |suffix: &str| -> String { self.generator().form_name(structure, suffix) };
        let forms: StructForms = StructForms {
            name: name.to_string(),
            codec_type: format!("pp.Struct<{name}, {}>", form("Ref")),
            view: form("View"),
            view_mut: form("ViewMut"),
            reference: form("Ref"),
            mutable: form("Mut"),
            buf: form("Buf"),
        };
        let types: String = format!(
            "{}\n{}",
            self.gen_struct_view(&forms, members.as_slice()),
            self.gen_struct_view_mut(&forms, members.as_slice())
        );
        let properties: Vec<(FormProperty, bool)> = members
            .iter()
            .map(|member: &Member| {
                let is_fixed: bool = !matches!(member.layout, FieldLayout::Tail { .. });
                (self.struct_property(member, &layout), is_fixed)
            })
            .collect();
        let methods: StructMethods = self.struct_methods(members.as_slice(), &layout);
        self.gen_forms_code(types, |code: &mut ScriptCode, mode: ClassMode| {
            Self::gen_struct_classes(code, mode, &forms, properties.as_slice(), &methods);
        })
    }

    /// Generates the mutable view of a struct with the `forms` and the `members`.
    ///
    /// # Note
    /// - It is the view, with each fixed-size field writable.
    /// - A field whose view is its native value is a property, and another field a getter of its
    ///   view and a setter.
    /// - An optional field is an optional property of its view, since an accessor can't be optional.
    fn gen_struct_view_mut(&mut self, forms: &StructForms, members: &[Member]) -> String {
        let mut code: ScriptCode = ScriptCode::default();
        code.doc(&[format!(
            "The fields of {{@link {}}}, whose fixed-size fields its native value, its mut and its buf set.",
            forms.name
        )]);
        let fixed: Vec<&Member> = members
            .iter()
            .filter(|member: &&Member| !matches!(member.layout, FieldLayout::Tail { .. }))
            .collect();
        if fixed.is_empty() {
            code.line(format!("export type {} = {};", forms.view_mut, forms.view));
            return code.into();
        }
        code.open(format!(
            "export interface {} extends {} {{",
            forms.view_mut, forms.view
        ));
        for (index, member) in fixed.iter().enumerate() {
            let doc: Vec<String> = ScriptCode::doc_lines(&Docs::of_member(member.field));
            Self::gen_member_doc(&mut code, index, doc.as_slice());
            let name: &str = member.name.as_str();
            let view: String = self.form_type(member.type_tag, Form::View);
            let native: String = self.native_type(member.type_tag);
            if member.presence.is_optional() {
                code.line(format!("{name}?: {view} | undefined;"));
            } else if view == native {
                code.line(format!("{name}: {view};"));
            } else {
                code.line(format!("get {name}(): {view};"));
                code.line(format!("set {name}(value: {native});"));
            }
        }
        code.close("}");
        code.into()
    }

    /// Gets the element setters of a struct with the `members` and the `layout`.
    ///
    /// # Note
    /// - An element of a fixed-size array is set in place by the mut, and so the buf too.
    /// - An element of a field of the tail is set by the buf, by writing the field anew.
    /// - A field of the tail that is absent when it is empty has none, since it has no presence bit.
    fn struct_methods(&mut self, members: &[Member], layout: &StructLayout) -> StructMethods {
        let mut methods: StructMethods = StructMethods::default();
        for member in members {
            let field: ElementField<'_> = ElementField {
                name: member.name.as_str(),
                type_tag: member.type_tag,
                is_optional: member.presence.is_optional(),
                is_deprecated: member.field.is_deprecated(),
            };
            let presence: Option<(usize, u8)> = match member.presence {
                FieldPresence::Bit { offset, bit } => Some((offset, bit)),
                FieldPresence::Required => None,
                FieldPresence::Zero | FieldPresence::Empty => {
                    if matches!(member.layout, FieldLayout::Tail { .. }) {
                        continue;
                    }
                    None
                }
            };
            match member.layout {
                FieldLayout::Bytes { offset, .. } => {
                    methods
                        .mutable
                        .extend(self.array_element_setter(&field, offset, presence));
                }
                FieldLayout::Bit { .. } => {}
                FieldLayout::Tail { index, .. } => {
                    let args: Vec<String> = vec![
                        layout.ends_offset().to_string(),
                        layout.ends_count().to_string(),
                        index.to_string(),
                    ];
                    let presence: Vec<String> = presence
                        .map(|(offset, bit): (usize, u8)| vec![offset.to_string(), bit.to_string()])
                        .unwrap_or_default();
                    let apply = |edit: ScriptExpr| -> ScriptExpr {
                        let mut args: Vec<ScriptExpr> =
                            args.iter().cloned().map(ScriptExpr::Text).collect();
                        args.push(edit);
                        args.extend(presence.iter().cloned().map(ScriptExpr::Text));
                        ScriptExpr::Call("this.$editTail".to_string(), args)
                    };
                    methods
                        .buf
                        .extend(self.edited_element_setters(&field, apply));
                }
            }
        }
        methods
    }

    /// Generates the view of a struct with the `forms` and the `members`.
    fn gen_struct_view(&mut self, forms: &StructForms, members: &[Member]) -> String {
        let mut code: ScriptCode = ScriptCode::default();
        code.doc(&Self::view_doc(forms.name.as_str(), "fields"));
        let view: &str = forms.view.as_str();
        if members.is_empty() {
            code.line(format!("export type {view} = object;"));
            return code.into();
        }
        code.open(format!("export interface {view} {{"));
        for (index, member) in members.iter().enumerate() {
            let form_type: String = self.form_type(member.type_tag, Form::View);
            let (prefix, annotation): (String, String) = if member.presence.is_optional() {
                (
                    format!("readonly {}?: ", member.name),
                    format!("{form_type} | undefined"),
                )
            } else {
                (format!("readonly {}: ", member.name), form_type)
            };
            let doc: Vec<String> = ScriptCode::doc_lines(&Docs::of_member(member.field));
            Self::gen_member_doc(&mut code, index, doc.as_slice());
            code.annotated(prefix.as_str(), annotation.as_str(), ";");
        }
        code.close("}");
        code.into()
    }

    /// Writes the ref, the mut and the buf of a struct with the `forms`, the `properties` and the
    /// `methods`.
    ///
    /// # Note
    /// - The classes are written in the `mode`.
    /// - Each property is paired with whether its field is fixed-size, so the mut sets it.
    fn gen_struct_classes(
        code: &mut ScriptCode,
        mode: ClassMode,
        forms: &StructForms,
        properties: &[(FormProperty, bool)],
        methods: &StructMethods,
    ) {
        let StructForms { name, .. } = forms;
        code.doc(&[format!(
            "A ref of an encoded {{@link {name}}}, which reads each field when it is got."
        )]);
        let base: String = format!("pp.PacketRef<{name}>");
        let extends: (&str, &str) = (base.as_str(), "pp.PacketRef");
        let (reference, view): (&str, &str) = (forms.reference.as_str(), forms.view.as_str());
        Self::open_form_class(code, mode, reference, extends, Some(view), false);
        Self::gen_type_getter(code, mode, name, forms.codec_type.as_str());
        for (property, _) in properties {
            code.blank();
            Self::gen_form_getter(code, mode, property);
        }
        code.close("}");
        code.blank();
        code.doc(&[format!(
            "A ref of an encoded {{@link {name}}} in the program's bytes, whose fixed-size fields are set in place."
        )]);
        let fixed: Vec<&FormProperty> = properties
            .iter()
            .filter(|(_, is_fixed): &&(FormProperty, bool)| *is_fixed)
            .map(|(property, _): &(FormProperty, bool)| property)
            .collect();
        let extends: (&str, &str) = (reference, reference);
        let mutable: &str = forms.mutable.as_str();
        let is_empty: bool = fixed.is_empty() && methods.mutable.is_empty();
        Self::open_form_class(code, mode, mutable, extends, None, is_empty);
        for (index, property) in fixed.iter().enumerate() {
            if index > 0 {
                code.blank();
            }
            Self::gen_form_setter(code, mode, property);
        }
        for method in &methods.mutable {
            code.blank();
            Self::gen_form_method(code, mode, method);
        }
        if !is_empty {
            code.close("}");
        }
        code.blank();
        code.doc(&[format!(
            "A buf of an encoded {{@link {name}}}, which owns its bytes and sets each field."
        )]);
        let extends: (&str, &str) = (mutable, mutable);
        Self::open_form_class(code, mode, forms.buf.as_str(), extends, None, false);
        Self::gen_copy_constructor(code, mode);
        for (property, is_fixed) in properties {
            if !is_fixed {
                code.blank();
                Self::gen_form_setter(code, mode, property);
            }
        }
        for method in &methods.buf {
            code.blank();
            Self::gen_form_method(code, mode, method);
        }
        code.close("}");
    }

    /// Gets the property of the field of the `member` of a struct with the `layout`.
    fn struct_property(&mut self, member: &Member, layout: &StructLayout) -> FormProperty {
        let type_tag: &TypeTag = member.type_tag;
        let is_optional: bool = member.presence.is_optional();
        let optional = |form_type: String| -> String {
            if is_optional {
                format!("{form_type} | undefined")
            } else {
                form_type
            }
        };
        let get_type: String = optional(self.form_type(type_tag, Form::Ref));
        let set_type: String = optional(self.build_type(type_tag));
        let (locals, value): (Vec<String>, ScriptExpr) = self.ref_field(member, layout);
        let setter: ScriptExpr = self.struct_setter(member, layout);
        FormProperty {
            doc: ScriptCode::doc_lines(&Docs::of_member(member.field)),
            name: member.name.clone(),
            get_type,
            locals,
            value,
            setter: Some((set_type, setter)),
        }
    }

    /// Gets the locals and the value of the getter of the field of the `member`, in a ref.
    ///
    /// # Note
    /// - An absent field is `undefined`, like in the native value.
    /// - The entry of a field that is absent when empty is in locals, since it is used twice.
    fn ref_field(&mut self, member: &Member, layout: &StructLayout) -> (Vec<String>, ScriptExpr) {
        let type_tag: &TypeTag = member.type_tag;
        let (start, end): (String, String) = match member.layout {
            FieldLayout::Bytes { offset, size } => (
                Self::offset("this.$start", offset),
                Self::offset("this.$start", offset + size),
            ),
            FieldLayout::Bit { offset, .. } => {
                let start: String = Self::offset("this.$start", offset);
                (start.clone(), start)
            }
            FieldLayout::Tail { index, .. } => Self::ref_entry(layout, index),
        };
        let view = |context: &mut Self, start: &str, end: &str| -> ScriptExpr {
            match member.layout {
                FieldLayout::Bit { bit, .. } => {
                    ScriptExpr::text(format!("this.$r.bit({start}, {bit})"))
                }
                _ => context.view_value(type_tag, "this.$r", start, end),
            }
        };
        let undefined: ScriptExpr = ScriptExpr::text("undefined");
        match member.presence {
            FieldPresence::Required => (Vec::default(), view(self, &start, &end)),
            FieldPresence::Bit { offset, bit } => {
                let test: String = format!(
                    "this.$r.bit({}, {bit})",
                    Self::offset("this.$start", offset)
                );
                let value: ScriptExpr = view(self, &start, &end);
                let value: ScriptExpr =
                    ScriptExpr::conditional(ScriptExpr::text(test), value, undefined);
                (Vec::default(), value)
            }
            FieldPresence::Zero => {
                let test: String = format!("this.$r.isZero({start}, {end})");
                let value: ScriptExpr = view(self, &start, &end);
                let value: ScriptExpr =
                    ScriptExpr::conditional(ScriptExpr::text(test), undefined, value);
                (Vec::default(), value)
            }
            FieldPresence::Empty => {
                let locals: Vec<String> = vec![
                    format!("const start = {start};"),
                    format!("const end = {end};"),
                ];
                let value: ScriptExpr = view(self, "start", "end");
                let test: ScriptExpr = ScriptExpr::text("start === end");
                (locals, ScriptExpr::conditional(test, undefined, value))
            }
        }
    }

    /// Gets the start and the end of the tail entry at the `index` of a struct with the `layout`,
    /// in a ref.
    fn ref_entry(layout: &StructLayout, index: usize) -> (String, String) {
        let ends: String = Self::offset("this.$start", layout.ends_offset());
        let start: String = match index {
            0 => Self::offset("this.$start", layout.size()),
            index => format!("this.$r.end({ends}, {})", index - 1),
        };
        let end: String = if index == layout.ends_count() {
            "this.$end".to_string()
        } else {
            format!("this.$r.end({ends}, {index})")
        };
        (start, end)
    }

    /// Gets the statement of the setter of the field of the `member` of a struct with the `layout`.
    ///
    /// # Note
    /// - A fixed-size field is written in place, with its presence bit when it has one.
    /// - A field of the tail is written with the bytes around it.
    fn struct_setter(&mut self, member: &Member, layout: &StructLayout) -> ScriptExpr {
        let presence: Vec<String> = match member.presence {
            FieldPresence::Required => Vec::default(),
            FieldPresence::Bit { offset, bit } => vec![offset.to_string(), bit.to_string()],
            FieldPresence::Zero | FieldPresence::Empty => vec!["-1".to_string()],
        };
        let (callee, mut args): (&str, Vec<String>) = match member.layout {
            FieldLayout::Bytes { offset, .. } => {
                let codec: String = self.codec(member.type_tag);
                if member.presence.is_optional() {
                    ("this.$setOption", vec![offset.to_string(), codec])
                } else {
                    ("this.$setBytes", vec![offset.to_string(), codec])
                }
            }
            FieldLayout::Bit { offset, bit } => {
                let callee: &str = if member.presence.is_optional() {
                    "this.$setOptionBit"
                } else {
                    "this.$setBit"
                };
                (callee, vec![offset.to_string(), bit.to_string()])
            }
            FieldLayout::Tail { index, .. } => (
                "this.$setTail",
                vec![
                    layout.ends_offset().to_string(),
                    layout.ends_count().to_string(),
                    index.to_string(),
                    self.codec(member.type_tag),
                ],
            ),
        };
        args.push("value".to_string());
        if let (FieldLayout::Bytes { .. }, FieldPresence::Zero) = (member.layout, member.presence) {
            args.extend(["-1".to_string(), "0".to_string()]);
        } else {
            args.extend(presence);
        }
        ScriptExpr::Call(
            callee.to_string(),
            args.into_iter().map(ScriptExpr::Text).collect(),
        )
    }
}
