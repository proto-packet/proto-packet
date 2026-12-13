use crate::Docs;
use crate::typescript::packet::gen_element_setters::ElementField;
use crate::typescript::packet::gen_forms::{ClassMode, FormMethod, FormProperty};
use crate::typescript::packet::gen_message::Member;
use crate::typescript::{FileContext, Form, FormsCode, ScriptCode, ScriptExpr};
use proto_packet_tree::{Message, TypeTag, WithDeprecated, WithTypeTag};

/// The names of the forms of a message.
struct MessageForms {
    /// The name of the message. (ex: `Entry`)
    name: String,

    /// The type of the codec. (ex: `pp.Message<Entry, EntryRef>`)
    codec_type: String,

    /// The view. (ex: `EntryView`)
    view: String,

    /// The ref. (ex: `EntryRef`)
    reference: String,

    /// The buf. (ex: `EntryBuf`)
    buf: String,
}

impl FileContext<'_> {
    //! Message Forms

    /// Generates the forms of the `message` with the `name`: its view, its ref & its buf.
    ///
    /// # Note
    /// - The view is an interface of read-only fields, which the native value & the ref have.
    /// - The ref finds each field by its tag in the header when it is got.
    /// - The buf owns its bytes, & sets each field: in place when its size can't change.
    pub(crate) fn gen_message_forms(&mut self, name: &str, message: &Message) -> FormsCode {
        let members: Vec<Member<'_>> = self.message_members(message);
        let form = |suffix: &str| -> String { self.generator().form_name(message, suffix) };
        let forms: MessageForms = MessageForms {
            name: name.to_string(),
            codec_type: format!("pp.Message<{name}, {}>", form("Ref")),
            view: form("View"),
            reference: form("Ref"),
            buf: form("Buf"),
        };
        let types: String = self.gen_message_view(&forms, members.as_slice());
        let properties: Vec<FormProperty> = members
            .iter()
            .map(|member: &Member| self.message_property(member))
            .collect();
        let methods: Vec<FormMethod> = members
            .iter()
            .flat_map(|member: &Member| self.message_element_setters(member))
            .collect();
        self.gen_forms_code(types, |code: &mut ScriptCode, mode: ClassMode| {
            Self::gen_message_classes(code, mode, &forms, properties.as_slice(), &methods);
        })
    }

    /// Gets the element setters of the field of the `member`, which write the field anew.
    ///
    /// # Note
    /// - An absent field has no elements, & a set or a map that is absent gets its first one.
    fn message_element_setters(&mut self, member: &Member) -> Vec<FormMethod> {
        let field: ElementField<'_> = ElementField {
            name: member.name.as_str(),
            type_tag: member.field.type_tag(),
            is_optional: true,
            is_deprecated: member.field.is_deprecated(),
        };
        let tag: String = member.tag.to_string();
        self.edited_element_setters(&field, |edit: ScriptExpr| -> ScriptExpr {
            ScriptExpr::Call(
                "this.$edit".to_string(),
                vec![ScriptExpr::text(tag.as_str()), edit],
            )
        })
    }

    /// Generates the view of a message with the `forms` & the `members`.
    fn gen_message_view(&mut self, forms: &MessageForms, members: &[Member]) -> String {
        let mut code: ScriptCode = ScriptCode::default();
        code.doc(&Self::view_doc(forms.name.as_str(), "fields"));
        code.open(format!("export interface {} {{", forms.view));
        for (index, member) in members.iter().enumerate() {
            let form_type: String = self.form_type(member.field.type_tag(), Form::View);
            let prefix: String = format!("readonly {}?: ", member.name);
            let doc: Vec<String> = ScriptCode::doc_lines(&Docs::of_member(member.field));
            Self::gen_member_doc(&mut code, index, doc.as_slice());
            code.annotated(
                prefix.as_str(),
                format!("{form_type} | undefined").as_str(),
                ";",
            );
        }
        let doc: [String; 1] = [
            "The fields with tag numbers no field of the type has, in the order of their tags."
                .to_string(),
        ];
        let line: &str = "readonly $unknown?: readonly pp.UnknownField[] | undefined;";
        Self::gen_member(&mut code, members.len(), &doc, line);
        code.close("}");
        code.into()
    }

    /// Writes the ref & the buf of a message with the `forms`, the `properties` & the `methods` in the `mode`.
    fn gen_message_classes(
        code: &mut ScriptCode,
        mode: ClassMode,
        forms: &MessageForms,
        properties: &[FormProperty],
        methods: &[FormMethod],
    ) {
        let MessageForms { name, .. } = forms;
        code.doc(&[format!(
            "A ref of an encoded {{@link {name}}}, which finds each field when it is got."
        )]);
        let base: String = format!("pp.MessageRef<{name}>");
        let extends: (&str, &str) = (base.as_str(), "pp.MessageRef");
        let (reference, view): (&str, &str) = (forms.reference.as_str(), forms.view.as_str());
        Self::open_form_class(code, mode, reference, extends, Some(view), false);
        Self::gen_type_getter(code, mode, name, forms.codec_type.as_str());
        for property in properties {
            code.blank();
            Self::gen_form_getter(code, mode, property);
        }
        code.close("}");
        code.blank();
        code.doc(&[format!(
            "A buf of an encoded {{@link {name}}}, which owns its bytes & sets each field."
        )]);
        let extends: (&str, &str) = (reference, reference);
        Self::open_form_class(code, mode, forms.buf.as_str(), extends, None, false);
        Self::gen_copy_constructor(code, mode);
        for property in properties {
            code.blank();
            Self::gen_form_setter(code, mode, property);
        }
        for method in methods {
            code.blank();
            Self::gen_form_method(code, mode, method);
        }
        code.close("}");
    }

    /// Gets the property of the field of the `member` of a message.
    ///
    /// # Note
    /// - An absent field is `undefined`, & setting a field to `undefined` removes it.
    fn message_property(&mut self, member: &Member) -> FormProperty {
        let type_tag: &TypeTag = member.field.type_tag();
        let codec: String = self.codec(type_tag);
        let tag: String = member.tag.to_string();
        let value: ScriptExpr = ScriptExpr::call("this.$get", &[tag.as_str(), codec.as_str()]);
        let setter: ScriptExpr =
            ScriptExpr::call("this.$set", &[tag.as_str(), codec.as_str(), "value"]);
        FormProperty {
            doc: ScriptCode::doc_lines(&Docs::of_member(member.field)),
            name: member.name.clone(),
            get_type: format!("{} | undefined", self.form_type(type_tag, Form::Ref)),
            locals: Vec::default(),
            value,
            setter: Some((format!("{} | undefined", self.build_type(type_tag)), setter)),
        }
    }
}
