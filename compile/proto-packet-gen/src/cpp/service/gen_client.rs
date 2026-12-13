use crate::cpp::{CppGenerator, FunctionDef, Indented, ProjectContext};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{QualifiedNameRef, Service, ServiceCall, WithCallName, WithDeprecated};

impl CppGenerator {
    //! Constants

    /// The member of a client with its transport.
    ///
    /// # Note
    /// - A call can't be named like it: a call name can't end with an underscore, & `transport` isn't reserved.
    const TRANSPORT: &str = "transport_";
}

impl CppGenerator {
    //! Client

    /// Gets the client of the `service` with the linked `name`.
    ///
    /// # Note
    /// - It holds a reference to a transport of the runtime, & makes each call in the format of the transport.
    /// - It isn't a template, since a call through a transport has no context.
    pub(crate) fn client_class(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> Block {
        let cpp_name: &str = cx.type_cpp_name(name);
        let client: String = self.client_name(cpp_name);
        let constructor: Block = Block::default()
            .with_literal(format!(
                "/// Creates a new `{client}` of the `transport`, which outlives it."
            ))
            .with_literal(format!(
                "explicit {client}(const proto_packet::Transport& transport) noexcept"
            ))
            .with_literal(format!("    : {}(transport) {{}}", Self::TRANSPORT));
        let mut public: Vec<Box<dyn Statement>> = vec![Box::new(constructor)];
        for call in service.calls() {
            public.push(Box::new(self.client_call(cx, name, call)));
        }
        let mut block: Block = Block::default().with_literal(format!(
            "/// A client of `{cpp_name}`, which makes its calls through a transport."
        ));
        if service.is_deprecated() {
            block.add_literal("///");
            block.add_literal("/// @deprecated");
        }
        block
            .with_literal(format!(
                "class {}{client} {{",
                self.deprecated(service.is_deprecated())
            ))
            .with_literal("public:")
            .with_statement(Indented(self.spaced(public)))
            .with_empty_line()
            .with_literal("private:")
            .with_statement(Indented(Block::default().with_semi(format!(
                "const proto_packet::Transport& {}",
                Self::TRANSPORT
            ))))
            .with_literal("};")
    }

    /// Gets the function of the client that makes the `call` of the service with the linked `name`.
    ///
    /// # Note
    /// - The request is taken by reference, since it is only encoded.
    fn client_call(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        call: &ServiceCall,
    ) -> Block {
        let mut block: Block =
            Block::default().with_literal(format!("/// Makes the `{}` call.", call.call_name()));
        if call.is_deprecated() {
            block.add_literal("///");
            block.add_literal("/// @deprecated");
        }
        let body: Block = Block::default().with_semi(format!(
            "return proto_packet::make_call<{}, {}>({}, \"{name}\", \"{}\", request)",
            self.scoped_codec(cx, call.request(), Self::CODEC_SCOPE),
            self.scoped_codec(cx, call.response(), Self::CODEC_SCOPE),
            Self::TRANSPORT,
            call.call_name()
        ));
        let head: String = format!(
            "{}proto_packet::ClientResult<{}> {}",
            self.deprecated(call.is_deprecated()),
            self.native_type(cx, call.response()),
            self.call_ident(call)
        );
        block.with_statement(
            FunctionDef::new(head)
                .with_param(
                    format!("const {}&", self.native_type(cx, call.request())),
                    "request",
                )
                .with_tail(" const")
                .with_body(body),
        )
    }
}
