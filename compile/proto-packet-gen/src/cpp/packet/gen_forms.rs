use crate::cpp::{CppGenerator, FormClass, FormFunction, Indented, ProjectContext, VariantStruct};
use code_gen::cpp::{Access, Class, Field, WithAccess, WithComments};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{QualifiedNameRef, TypeTag, VariantCase};

/// The code of the forms of a type.
#[derive(Default)]
pub(crate) struct FormsCode {
    /// The classes, in the declaration header.
    pub(crate) classes: Vec<Box<dyn Statement>>,

    /// The definitions of the functions, in the public header.
    pub(crate) definitions: Vec<Box<dyn Statement>>,
}

impl FormsCode {
    //! Builder

    /// Adds the `class` and the definitions of its functions.
    pub(crate) fn add_class(&mut self, mut class: FormClass) {
        for definition in class.take_definitions() {
            self.definitions.push(Box::new(definition));
        }
        self.classes.push(Box::new(class));
    }

    /// Adds the `statement`, which has no functions to define. (ex: a builder)
    pub(crate) fn add_statement<S>(&mut self, statement: S)
    where
        S: 'static + Statement,
    {
        self.classes.push(Box::new(statement));
    }
}

/// A type with forms, as the code of its forms names it.
pub(super) struct FormType {
    /// The C++ name. (ex: `Point`)
    pub(super) name: String,

    /// The codec, in the namespace of the type. (ex: `proto_packet::codec::Type<::shapes::Point>`)
    pub(super) codec: String,

    /// Checks if the type is deprecated, so its forms are too.
    pub(super) is_deprecated: bool,
}

impl FormType {
    //! Properties

    /// Gets the name of the form with the `suffix`. (ex: `PointRef`)
    pub(super) fn form(&self, suffix: &str) -> String {
        format!("{}{suffix}", self.name)
    }

    /// Gets the name of the form with the `suffix` in its class, after the attribute if deprecated.
    pub(super) fn class_name(&self, suffix: &str) -> String {
        let deprecated: &str = if self.is_deprecated {
            "[[deprecated]] "
        } else {
            ""
        };
        format!("{deprecated}{}", self.form(suffix))
    }
}

impl CppGenerator {
    //! Form Types

    /// Gets the type with the linked `name`, as the code of its forms names it.
    pub(super) fn form_type(&self, cx: &ProjectContext, name: QualifiedNameRef<'_>) -> FormType {
        FormType {
            name: cx.type_cpp_name(name).to_string(),
            codec: format!(
                "{}Type<{}>",
                Self::CODEC_SCOPE,
                self.qualified_name(cx, name)
            ),
            is_deprecated: cx.is_deprecated(name),
        }
    }
}

impl CppGenerator {
    //! Refs

    /// Gets the class of the ref of the type `ty`, without its getters.
    pub(super) fn ref_class(&self, ty: &FormType) -> FormClass {
        let form: String = ty.form("Ref");
        let mut class: FormClass = FormClass::new(form.as_str())
            .with_deprecated(ty.is_deprecated)
            .with_comment(format!(
                " A view of an encoded `{}`, whose bytes were checked like decoding.",
                ty.name
            ));
        class.add_function(
            FormFunction::new(format!("proto_packet::Result<{form}>"), "from_bytes")
                .with_comments([
                    " Creates a ref of the `bytes`, after checking them like decoding.",
                ])
                .with_static()
                .with_param("proto_packet::Bytes", "bytes")
                .with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::checked_view<{}, {form}>(bytes)",
                    ty.codec
                ))),
        );
        class.add_public(self.trusted_constructor(&form, "proto_packet::Bytes", "bytes"));
        class.add_public(self.bytes_getter());
        class.add_function(
            FormFunction::new(ty.name.as_str(), "decode")
                .with_comments([format!(" Decodes the `{}`.", ty.name)])
                .with_tail(" const")
                .with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::decode_checked<{}>(encoded_)",
                    ty.codec
                ))),
        );
        class.add_function(
            FormFunction::new(ty.form("Buf"), "to_buf")
                .with_comments([" Copies the bytes to a buf."])
                .with_tail(" const")
                .with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::copied_buf<{}>(encoded_)",
                    ty.form("Buf")
                ))),
        );
        class.add_private(Block::default().with_semi(format!("friend class {}", ty.form("View"))));
        self.add_private_members(&mut class, &form, "proto_packet::Bytes", "view of no bytes");
        class
    }

    /// Gets the class of the shared view of the type `ty`, without its field or case getters.
    pub(super) fn view_class(&self, ty: &FormType, has_mut: bool) -> FormClass {
        let form: String = ty.form("View");
        let ref_form: String = ty.form("Ref");
        let summary: String = if has_mut {
            format!(" A view of a `{}`, its ref, its buf or its mut.", ty.name)
        } else {
            format!(" A view of a `{}`, its ref or its buf.", ty.name)
        };
        let mut class: FormClass = FormClass::new(form.as_str())
            .with_deprecated(ty.is_deprecated)
            .with_comment(summary)
            .with_comment(" It refers to the value or the bytes, which outlive it.");
        class.add_public(self.view_constructor(
            &form,
            (
                "Creates a view of the `value`.",
                &format!("const {}& value", ty.name),
            ),
            "native_(&value)",
        ));
        class.add_public(self.view_constructor(
            &form,
            (
                "Creates a view of the bytes of the `encoded` ref.",
                &format!("{ref_form} encoded"),
            ),
            "encoded_(encoded)",
        ));
        class.add_public(self.view_constructor(
            &form,
            (
                "Creates a view of the bytes of the `buf`.",
                &format!("const {}& buf", ty.form("Buf")),
            ),
            "encoded_(buf.as_ref())",
        ));
        if has_mut {
            class.add_public(self.view_constructor(
                &form,
                (
                    "Creates a view of the bytes of the `encoded` mut.",
                    &format!("{} encoded", ty.form("Mut")),
                ),
                "encoded_(encoded.as_ref())",
            ));
        }
        class.add_function(
            FormFunction::new(ty.name.as_str(), "decode")
                .with_comments([format!(" Decodes the `{}`.", ty.name)])
                .with_tail(" const")
                .with_body(
                    Block::default()
                        .with_literal("if (native_ != nullptr) {")
                        .with_semi("    return *native_")
                        .with_literal("}")
                        .with_semi("return encoded_.decode()"),
                ),
        );
        class.add_private(
            Block::default().with_semi("friend struct proto_packet::codec::ViewAccess"),
        );
        class.add_private(
            Block::default()
                .with_semi(format!("const {}* native_ = nullptr", ty.name))
                .with_semi(format!("{ref_form} encoded_")),
        );
        class
    }

    /// Gets a constructor of a view `form` with the `param`, which sets the `member`.
    fn view_constructor(&self, form: &str, param: (&str, &str), member: &str) -> Block {
        let (comment, param): (&str, &str) = param;
        Block::default()
            .with_literal(format!("/// {comment}"))
            .with_literal(format!("{form}({param}) noexcept"))
            .with_statement(Indented::new(
                Block::default().with_literal(format!(": {member} {{}}")),
            ))
    }
}

impl CppGenerator {
    //! Bufs

    /// Gets the class of the buf of the type `ty`, without its setters.
    ///
    /// # Note
    /// - The buf of a struct gives its mut too.
    pub(super) fn buf_class(&self, ty: &FormType, has_mut: bool) -> FormClass {
        let form: String = ty.form("Buf");
        let mut class: FormClass = FormClass::new(form.as_str())
            .with_deprecated(ty.is_deprecated)
            .with_comment(format!(
                " An encoded `{}` that owns its bytes, which were checked like decoding.",
                ty.name
            ));
        class.add_function(
            FormFunction::new(format!("proto_packet::Result<{form}>"), "from_bytes")
                .with_comments([
                    " Creates a buf of the `bytes`, after checking them like decoding.",
                ])
                .with_static()
                .with_param("std::vector<std::uint8_t>", "bytes")
                .with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::checked_buf<{}, {form}>(std::move(bytes))",
                    ty.codec
                ))),
        );
        class.add_function(
            FormFunction::new(format!("proto_packet::Result<{form}>"), "from")
                .with_comments([
                    " Creates a buf of the encoded `source`.".to_string(),
                    format!(" (ex: a `{}`, its builder, its ref or a buf)", ty.name),
                ])
                .with_static()
                .with_template()
                .with_param("const S&", "source")
                .with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::encoded_buf<{}, {form}>(source)",
                    ty.codec
                ))),
        );
        class.add_public(self.trusted_constructor(
            &form,
            "std::vector<std::uint8_t>",
            "std::move(bytes)",
        ));
        class.add_public(self.bytes_getter());
        class.add_public(
            Block::default()
                .with_literal("/// Takes the encoded bytes.")
                .with_literal("std::vector<std::uint8_t> into_bytes() && noexcept {")
                .with_statement(Indented::new(
                    Block::default().with_semi("return std::move(encoded_)"),
                ))
                .with_literal("}"),
        );
        class.add_public(self.form_getter(&ty.form("Ref"), "as_ref", " const"));
        if has_mut {
            class.add_public(self.form_getter(&ty.form("Mut"), "as_mut", ""));
        }
        class.add_function(self.decode_from_ref(ty));
        self.add_private_members(
            &mut class,
            &form,
            "std::vector<std::uint8_t>",
            "buf of no bytes",
        );
        class
    }

    /// Gets the `decode` function of a buf or a mut, which decodes its ref.
    fn decode_from_ref(&self, ty: &FormType) -> FormFunction {
        FormFunction::new(ty.name.as_str(), "decode")
            .with_comments([format!(" Decodes the `{}`.", ty.name)])
            .with_tail(" const")
            .with_body(Block::default().with_semi("return as_ref().decode()"))
    }
}

impl CppGenerator {
    //! Muts

    /// Gets the class of the mut of the struct `ty`, without its setters.
    ///
    /// # Note
    /// - The view mut of the struct holds a default mut when it views a native struct.
    pub(super) fn mut_class(&self, ty: &FormType) -> FormClass {
        let form: String = ty.form("Mut");
        let mut class: FormClass = FormClass::new(form.as_str())
            .with_deprecated(ty.is_deprecated)
            .with_comment(format!(
                " A view of an encoded `{}` that sets its fixed-size fields in place.",
                ty.name
            ))
            .with_comment(" Its bytes were checked like decoding.");
        class.add_function(
            FormFunction::new(format!("proto_packet::Result<{form}>"), "from_bytes")
                .with_comments([
                    " Creates a mut of the `bytes`, after checking them like decoding.",
                ])
                .with_static()
                .with_param("std::span<std::uint8_t>", "bytes")
                .with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::checked_view<{}, {form}>(bytes)",
                    ty.codec
                ))),
        );
        class.add_public(self.trusted_constructor(&form, "std::span<std::uint8_t>", "bytes"));
        class.add_public(self.bytes_getter());
        class.add_public(self.form_getter(&ty.form("Ref"), "as_ref", " const"));
        class.add_function(self.decode_from_ref(ty));
        class.add_private(
            Block::default().with_semi(format!("friend class {}", ty.form("ViewMut"))),
        );
        self.add_private_members(
            &mut class,
            &form,
            "std::span<std::uint8_t>",
            "view of no bytes",
        );
        class
    }
}

impl CppGenerator {
    //! Form Members

    /// Gets the constructor of the `form` of the checked bytes of the `bytes_type`.
    ///
    /// # Note
    /// - The `init` is the expression the bytes are kept from. (ex: `std::move(bytes)`)
    fn trusted_constructor(&self, form: &str, bytes_type: &str, init: &str) -> Block {
        Block::default()
            .with_literal("/// Creates the form of the `bytes`, which were checked like decoding.")
            .with_literal(format!(
                "{form}(proto_packet::detail::Trusted, {bytes_type} bytes) noexcept"
            ))
            .with_statement(Indented::new(
                Block::default().with_literal(format!(": encoded_({init}) {{}}")),
            ))
    }

    /// Gets the function that gets the encoded bytes of a form.
    fn bytes_getter(&self) -> Block {
        Block::default()
            .with_literal("/// Gets the encoded bytes.")
            .with_literal("proto_packet::Bytes bytes() const noexcept {")
            .with_statement(Indented::new(Block::default().with_semi("return encoded_")))
            .with_literal("}")
    }

    /// Gets the function with the `name` that gets the `form` of the bytes of a form.
    fn form_getter(&self, form: &str, name: &str, tail: &str) -> Block {
        let noun: &str = if name == "as_ref" { "ref" } else { "mut" };
        Block::default()
            .with_literal(format!("/// Gets the {noun} of the bytes."))
            .with_literal(format!("{form} {name}(){tail} noexcept {{"))
            .with_statement(Indented::new(
                Block::default().with_semi("return {proto_packet::detail::trusted, encoded_}"),
            ))
            .with_literal("}")
    }

    /// Adds the private members of the `form` to the `class`, which are its bytes of the
    /// `bytes_type`.
    ///
    /// # Note
    /// - A failed result holds a default form, which is the `empty` form. (ex: `view of no bytes`)
    fn add_private_members(
        &self,
        class: &mut FormClass,
        form: &str,
        bytes_type: &str,
        empty: &str,
    ) {
        class.add_private(
            Block::default().with_semi(format!("friend class proto_packet::Result<{form}>")),
        );
        class.add_private(
            Block::default()
                .with_literal(format!(
                    "/// Creates a {empty}, which only a failed result holds."
                ))
                .with_semi(format!("{form}() = default")),
        );
        class.add_private(Block::default().with_semi(format!("{bytes_type} encoded_")));
    }
}

impl CppGenerator {
    //! Setters

    /// Gets the setter with the `name` of a value of the `type_tag`, without its body.
    pub(super) fn setter(
        &self,
        cx: &ProjectContext,
        name: String,
        type_tag: &TypeTag,
    ) -> FormFunction {
        let function: FormFunction = FormFunction::new("proto_packet::Error", name);
        self.with_source_param(cx, function, "value", "S", type_tag)
    }

    /// Adds the parameter with the `name` of a value of the `type_tag` to the `function`.
    ///
    /// # Note
    /// - A value a builder holds by value is taken, and any other is a source of the `template`
    ///   type.
    pub(super) fn with_source_param(
        &self,
        cx: &ProjectContext,
        function: FormFunction,
        name: &str,
        template: &'static str,
        type_tag: &TypeTag,
    ) -> FormFunction {
        match self.setter_type(cx, type_tag) {
            Some(value_type) => function.with_param(value_type, name),
            None => function
                .with_template_type(template)
                .with_param(format!("const {template}&"), name),
        }
    }
}

impl CppGenerator {
    //! Builders

    /// Gets the member of a builder with the `ident` of a value of the `type_tag`.
    ///
    /// # Note
    /// - The schema can say the value `is_boxed`, and if it `is_deprecated`.
    /// - The member of a message is optional, since each field of a message is.
    pub(super) fn builder_member(
        &self,
        cx: &ProjectContext,
        ident: String,
        type_tag: &TypeTag,
        (is_boxed, is_deprecated): (bool, bool),
        is_message: bool,
    ) -> Field {
        let member_type: String = self.member_builder_type(cx, type_tag, is_boxed);
        let deprecated: &str = self.deprecated(is_deprecated);
        if is_message {
            return Field::from((ident, format!("{deprecated}std::optional<{member_type}>")))
                .with_access(Access::Public);
        }
        let mut member: Field =
            Field::from((ident, format!("{deprecated}{member_type}"))).with_access(Access::Public);
        if let Some(value) = self.builder_default(cx, type_tag, is_boxed) {
            member.set_default_value(value);
        }
        member
    }

    /// Gets the builder of the variant `ty` with the `cases`, in the order of its alternatives.
    ///
    /// # Note
    /// - A case is a struct in the builder, as in the variant.
    /// - A builder has no case for a case the variant doesn't know, since it is written from data.
    /// - The first case is given when its value has a default, which Clang with libstdc++ needs.
    pub(super) fn variant_builder(
        &self,
        cx: &ProjectContext,
        ty: &FormType,
        cases: &[&VariantCase],
    ) -> VariantStruct {
        let classes: Vec<Class> = cases
            .iter()
            .map(|&case: &&VariantCase| {
                let mut class: Class =
                    Class::from(self.deprecated_name(&self.case_ident(case), case))
                        .with_struct(true);
                for comment in self.member_docs(case) {
                    class.add_comment(comment);
                }
                if let Some(type_tag) = case.type_tag() {
                    class.add_field(self.builder_member(
                        cx,
                        "value".to_string(),
                        type_tag,
                        (case.is_boxed(), false),
                        false,
                    ));
                }
                class
            })
            .collect();
        let idents: Vec<String> = cases
            .iter()
            .map(|&case: &&VariantCase| self.case_ident(case))
            .collect();
        let mut member: Field =
            Field::from(("value", format!("std::variant<{}>", idents.join(", "))))
                .with_access(Access::Public)
                .with_comment(" The case, with the default case first.");
        let first_has_default: bool = cases.first().is_some_and(|&case: &&VariantCase| {
            case.type_tag().is_some_and(|type_tag: &TypeTag| {
                self.builder_default(cx, type_tag, case.is_boxed())
                    .is_some()
            })
        });
        if first_has_default {
            member.set_default_value(format!("{}{{}}", idents[0]));
        }
        VariantStruct::new(ty.class_name("Builder"), classes, member).with_comments(vec![format!(
            " A case of a `{}` to encode, whose values can be borrowed.",
            ty.name
        )])
    }
}
