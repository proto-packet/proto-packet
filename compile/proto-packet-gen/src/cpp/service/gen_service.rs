use crate::cpp::{CppGenerator, FunctionDef, Indented, ProjectContext};
use code_gen::cpp::{
    Access, Class, Constructor, Generic, Modifier, Signature, SignatureDec, Var, WithAccess,
    WithAttributes, WithComments, WithGenerics, WithModifiers, WithVarParams,
};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Service, ServiceCall, TypeDec, WithCallName, WithDeprecated,
};

impl CppGenerator {
    //! Services

    /// Generates the code of the `service` with the linked `name`.
    ///
    /// # Note
    /// - The service is an abstract class with a pure virtual function for each call.
    /// - Its dispatcher holds an implementation as a service of the runtime, which a transport serves.
    /// - Both are templates of the type of the context of a call, which is `std::monostate` by default.
    /// - Its client makes the calls through a transport of the runtime.
    /// - A service without calls has no client, unless one of its sub-services has one.
    /// - The calls return a task of the runtime when they are coroutines.
    pub(crate) fn gen_service(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        service: &Service,
    ) -> Block {
        let mut block: Block = Block::default()
            .with_statement(self.service_class(cx, type_dec, service))
            .with_empty_line()
            .with_statement(self.dispatcher_class(cx, name, service));
        if cx.clients().has_client(service) {
            block.add_empty_line();
            block.add_statement(self.client_class(cx, name, service));
        }
        block
    }

    /// Gets the abstract class of the `service`.
    ///
    /// # Note
    /// - A call takes its context by reference and its request by value, so an implementation can
    ///   move from it.
    /// - The destructor is written like a constructor, since the name of the class can have an attribute.
    fn service_class(&self, cx: &ProjectContext, type_dec: &TypeDec, service: &Service) -> Class {
        let type_name: &str = Self::LANGUAGE.type_name(type_dec);
        let destructor: Constructor = Constructor::from(format!("~{type_name}"))
            .with_access(Access::Public)
            .with_modifier(Modifier::Virtual)
            .with_modifier(Modifier::Default);
        let mut class: Class = Class::from(self.deprecated_name(type_name, type_dec))
            .with_generic(Generic::from(Self::CONTEXT).with_default("std::monostate"))
            .with_constructor(destructor);
        for comment in self.type_docs(type_dec) {
            class.add_comment(comment);
        }
        let context: String = format!("const {}&", Self::CONTEXT);
        for call in service.calls() {
            let signature: Signature = Signature::from(self.call_ident(call))
                .with_result(self.call_result(cx, call))
                .with_param(Var::from(("context", context.as_str())))
                .with_param(Var::from(("request", self.native_type(cx, call.request()))))
                .with_modifier(Modifier::Virtual)
                .with_modifier(Modifier::PureVirtual);
            let mut dec: SignatureDec = SignatureDec::from(signature).with_access(Access::Public);
            if call.is_deprecated() {
                dec.add_attribute("deprecated");
            }
            for comment in self.member_docs(call) {
                dec.add_comment(comment);
            }
            class.add_signature_dec(dec);
        }
        class
    }

    /// Gets the C++ type of the result of the `call`.
    fn call_result(&self, cx: &ProjectContext, call: &ServiceCall) -> String {
        let response: String = self.native_type(cx, call.response());
        self.returned(format!("proto_packet::ServiceResult<{response}>").as_str())
    }
}

impl CppGenerator {
    //! Dispatcher

    /// Gets the dispatcher of the `service` with the linked `name`, a service of the runtime.
    ///
    /// # Note
    /// - It holds a reference to an implementation of the abstract class of the service.
    /// - The abstract class is qualified, like every schema type.
    /// - Both have the same context.
    fn dispatcher_class(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> Block {
        let cpp_name: &str = cx.type_cpp_name(name);
        let dispatcher: String = self.dispatcher_name(cpp_name);
        let interface: String = format!("{}<{}>", self.qualified_name(cx, name), Self::CONTEXT);
        let base: &str = if self.is_coroutines() {
            "AsyncService"
        } else {
            "Service"
        };
        let constructor: Block = Block::default()
            .with_literal(format!(
                "/// Creates a new `{dispatcher}` of the `service`, which outlives it."
            ))
            .with_literal(format!(
                "explicit {dispatcher}({interface}& service) noexcept"
            ))
            .with_literal("    : service_(service) {}");
        let getter: Block = Block::default()
            .with_literal("/// Gets the implementation of the service.")
            .with_statement(
                FunctionDef::new(format!("{interface}& service"))
                    .with_tail(" const noexcept")
                    .with_body(Block::default().with_semi("return service_")),
            );
        let public: Vec<Box<dyn Statement>> = vec![
            Box::new(constructor),
            Box::new(getter),
            Box::new(self.dispatcher_name_function(name)),
            Box::new(self.dispatcher_calls_function(service)),
            Box::new(self.dispatcher_handle_function(cx, service, interface.as_str())),
        ];
        Block::default()
            .with_literal(format!(
                "/// An implementation of `{cpp_name}` as a runtime service."
            ))
            .with_literal(format!(
                "template <typename {} = std::monostate>",
                Self::CONTEXT
            ))
            .with_literal(format!(
                "class {}{dispatcher} : public proto_packet::{base}<{}> {{",
                self.deprecated(cx.is_deprecated(name)),
                Self::CONTEXT
            ))
            .with_literal("public:")
            .with_statement(Indented::new(self.spaced(public)))
            .with_empty_line()
            .with_literal("private:")
            .with_statement(Indented::new(
                Block::default().with_semi(format!("{interface}& service_")),
            ))
            .with_literal("};")
    }

    /// Gets the function of the dispatcher that gets the name of the service with the `name`.
    ///
    /// # Note
    /// - The name is the name in the schema, not the C++ name. (ex: `services.Greeter`)
    fn dispatcher_name_function(&self, name: QualifiedNameRef<'_>) -> FunctionDef {
        FunctionDef::new("std::string_view name")
            .with_tail(" const noexcept override")
            .with_body(Block::default().with_semi(format!("return \"{name}\"")))
    }

    /// Gets the function of the dispatcher that gets the names of the calls of the `service`.
    fn dispatcher_calls_function(&self, service: &Service) -> FunctionDef {
        let calls: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| format!("\"{}\"", call.call_name()))
            .collect();
        let body: Block = if calls.is_empty() {
            Block::default().with_semi("return {}")
        } else {
            Block::default()
                .with_semi(format!(
                    "static constexpr std::array<std::string_view, {}> names = {{{}}}",
                    calls.len(),
                    calls.join(", ")
                ))
                .with_semi("return names")
        };
        FunctionDef::new("std::span<const std::string_view> calls")
            .with_tail(" const noexcept override")
            .with_body(body)
    }

    /// Gets the function of the dispatcher that handles a call of the `service`.
    ///
    /// # Note
    /// - The call goes through the abstract class at the `interface`.
    /// - A call that the service doesn't have is `NotFound`.
    /// - A service without calls doesn't use the parameters, so they have no names.
    fn dispatcher_handle_function(
        &self,
        cx: &ProjectContext,
        service: &Service,
        interface: &str,
    ) -> FunctionDef {
        let (handle, unknown): (&str, &str) = if self.is_coroutines() {
            ("handle_call_async", "unknown_call_async()")
        } else {
            ("handle_call", "ServiceErrorReason::NotFound")
        };
        let mut body: Block = Block::default();
        for call in service.calls() {
            body.add_literal(format!("if (call == \"{}\") {{", call.call_name()));
            body.add_semi(format!(
                "    return proto_packet::{handle}<{}, {}>(context, format, request, service_, &{interface}::{})",
                self.scoped_codec(cx, call.request(), Self::CODEC_SCOPE),
                self.scoped_codec(cx, call.response(), Self::CODEC_SCOPE),
                self.call_ident(call)
            ));
            body.add_literal("}");
        }
        body.add_semi(format!("return proto_packet::{unknown}"));
        let result: String =
            self.returned("proto_packet::ServiceResult<std::vector<std::uint8_t>>");
        FunctionDef::new(format!("{result} handle"))
            .with_param(format!("const {}&", Self::CONTEXT), "context")
            .with_param("std::string_view", "call")
            .with_param("proto_packet::Format", "format")
            .with_param("proto_packet::Bytes", "request")
            .with_tail(" const override")
            .with_body(body)
    }
}
