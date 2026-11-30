use crate::SchemaWriter;
use crate::rust::{Form, RustGenerator};
use code_gen::rust::{
    Access, ConstInit, Function, ImplBlock, MatchCase, MatchStatement, Receiver, RustType,
    Signature, SignatureDec, Struct as RustStruct, StructField as RustField, Trait, Var,
    WithAccess, WithAttributes, WithComments, WithDerives, WithFunctions, WithGenerics,
    WithReceiver, WithResult, WithStructFields, WithTraitFunctions, WithVarParams,
};
use code_gen::{Block, Literal, WithStatements};
use proto_packet_tree::{QualifiedNameRef, Service, ServiceCall, WithCallName, WithTypeName};

impl RustGenerator {
    //! Constants

    /// The path of the `service` module of the runtime.
    const SERVICE: &str = "proto_packet::service";
}

impl RustGenerator {
    //! Services

    /// Generates the code of the `service` with the `name`, which has only its native form.
    ///
    /// # Note
    /// - The service is a trait with an async function for each call, which a program implements.
    /// - A wrapper of an implementation is a service of the runtime, so a transport can serve it.
    pub(crate) fn gen_service(
        &self,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> Vec<(Form, Block)> {
        let mut block: Block = self.gen_service_lints(service);
        block.add_statement(self.gen_service_trait(service));
        block.add_empty_line();
        block.add_statement(self.gen_service_wrapper_dec(service));
        block.add_empty_line();
        block.add_statement(self.gen_service_wrapper_construction(service));
        block.add_empty_line();
        block.add_statement(self.gen_service_wrapper_properties(service));
        block.add_empty_line();
        block.add_statement(self.gen_service_runtime_impl(name, service));
        vec![(Form::Native, block)]
    }

    /// Gets the Rust identifier of the trait of the `service`.
    fn service_ident(&self, service: &Service) -> String {
        self.ident(self.rust_name(service, service.type_name().value()))
    }

    /// Gets the Rust identifier of the wrapper of the `service`. (ex: `GreeterService`)
    fn service_wrapper_ident(&self, service: &Service) -> String {
        self.service_wrapper_type_ident(self.rust_name(service, service.type_name().value()))
    }

    /// Gets the Rust identifier of the wrapper of the service with the `type_name`.
    pub(crate) fn service_wrapper_type_ident(&self, type_name: &str) -> String {
        self.ident(format!("{type_name}Service").as_str())
    }

    /// Gets the Rust identifier of the function of the `call`.
    ///
    /// # Note
    /// - A call named `new` gets a trailing `_`, since clippy lints a `new` that takes `self`.
    fn call_ident(&self, call: &ServiceCall) -> String {
        let name: &str = self.rust_name(call, call.call_name().value());
        if name == Self::CONSTRUCTOR {
            format!("{name}_")
        } else {
            self.ident(name)
        }
    }
}

impl RustGenerator {
    //! Trait

    /// Generates the start of the file of the `service`, which allows the lints its names break.
    fn gen_service_lints(&self, service: &Service) -> Block {
        let mut lints: Vec<&str> = Vec::default();
        if !self.is_camel_case(self.rust_name(service, service.type_name().value())) {
            lints.push("non_camel_case_types");
        }
        if service.calls().iter().any(|call: &ServiceCall| {
            self.rust_name(call, call.call_name().value())
                .bytes()
                .any(|c: u8| c.is_ascii_uppercase())
        }) {
            lints.push("non_snake_case");
        }
        let mut block: Block = Block::default();
        if !lints.is_empty() {
            block.add_literal(format!("#![allow({})]", lints.join(", ")));
            block.add_empty_line();
        }
        block
    }

    /// Generates the trait, with a function for each call.
    ///
    /// # Note
    /// - A function returns a `Send` future, so a call can be served on any thread.
    /// - An implementation can be an `async fn`.
    fn gen_service_trait(&self, service: &Service) -> Trait {
        let mut result: Trait = Trait::from(self.service_ident(service))
            .with_supertrait("Send")
            .with_supertrait("Sync");
        self.add_schema_docs(&mut result, SchemaWriter.service_text(service).as_str());
        result.set_access(Access::Public);
        for call in service.calls() {
            let signature: Signature = Signature::from(self.call_ident(call))
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("request", self.rust_type(call.request()))))
                .with_result(self.call_future_type(call));
            result.add_signature_dec(
                SignatureDec::from(signature)
                    .with_comment(format!(" The `{}` call.", call.call_name())),
            );
        }
        result
    }

    /// Gets the type of the future of the `call`.
    fn call_future_type(&self, call: &ServiceCall) -> RustType {
        RustType::from(format!(
            "impl std::future::Future<Output = Result<{}, {}::ServiceError>> + Send",
            self.rust_type(call.response()),
            Self::SERVICE
        ))
    }
}

impl RustGenerator {
    //! Wrapper

    /// Generates the declaration of the wrapper, which holds an implementation of the trait.
    fn gen_service_wrapper_dec(&self, service: &Service) -> RustStruct {
        let ident: String = self.service_ident(service);
        let mut dec: RustStruct =
            RustStruct::from(format!("{}<S>", self.service_wrapper_ident(service)))
                .with_comment(format!(
                    " An implementation of [{ident}] as a runtime service."
                ))
                .with_field(RustField::from(("service", "S")));
        dec.add_attribute("must_use");
        for derive in ["Clone", "Debug", "Default"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec
    }

    /// Generates the impl block with the constructor of the wrapper.
    fn gen_service_wrapper_construction(&self, service: &Service) -> ImplBlock {
        let wrapper: String = self.service_wrapper_ident(service);
        let constructor: Function = Function::from(
            Signature::from(Self::CONSTRUCTOR)
                .with_param(Var::from(("service", "S")))
                .with_result("Self"),
        )
        .with_comment(format!(" Creates a new [{wrapper}]."))
        .with_access(Access::Public)
        .with_const(true)
        .with_literal("Self { service }");
        ImplBlock::from(format!("{wrapper}<S>"))
            .with_generic("S")
            .with_comment(" Construction")
            .with_function(constructor)
    }

    /// Generates the impl block with the getter of the implementation the wrapper holds.
    fn gen_service_wrapper_properties(&self, service: &Service) -> ImplBlock {
        let getter: Function = Function::from(
            Signature::from("service")
                .with_receiver(Receiver::Borrowed)
                .with_result("&S"),
        )
        .with_comment(" Gets the implementation of the service.")
        .with_attribute("must_use")
        .with_access(Access::Public)
        .with_const(true)
        .with_literal("&self.service");
        ImplBlock::from(format!("{}<S>", self.service_wrapper_ident(service)))
            .with_generic("S")
            .with_comment(" Properties")
            .with_function(getter)
    }
}

impl RustGenerator {
    //! Runtime Service

    /// Generates the impl of the `Service` trait of the runtime for the wrapper.
    ///
    /// # Note
    /// - The trait is named from `self`, since a service named `S` is hidden by the type parameter.
    fn gen_service_runtime_impl(&self, name: QualifiedNameRef<'_>, service: &Service) -> ImplBlock {
        let trait_path: String = format!("self::{}", self.service_ident(service));
        let calls: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| format!("\"{}\"", call.call_name()))
            .collect();
        ImplBlock::from(format!("{}<S>", self.service_wrapper_ident(service)))
            .with_generic(Var::from(("S", trait_path.as_str())))
            .with_for_trait(format!("{}::Service", Self::SERVICE).as_str())
            .with_constant(ConstInit::from((
                Var::from(("NAME", "&'static str")),
                Literal::from(format!("\"{name}\"")),
            )))
            .with_constant(ConstInit::from((
                Var::from(("CALLS", "&'static [&'static str]")),
                Literal::from(format!("&[{}]", calls.join(", "))),
            )))
            .with_function(self.gen_service_handle(service, trait_path.as_str()))
    }

    /// Generates the function of the wrapper that handles a call of the `service`.
    ///
    /// # Note
    /// - A call that the service doesn't have is `NotFound`.
    fn gen_service_handle(&self, service: &Service, trait_path: &str) -> Function {
        let mut handle: Function =
            Function::from(self.service_handle_signature(service)).with_async(true);
        let not_found: String = format!(
            "Err({}::ServiceErrorReason::NotFound.into())",
            Self::SERVICE
        );
        if service.calls().is_empty() {
            handle.add_literal(not_found);
        } else {
            let mut calls: MatchStatement = MatchStatement::from("call");
            for call in service.calls() {
                calls.add_match_case(self.gen_call_case(call, trait_path));
            }
            calls.add_match_case(MatchCase::from("_").with_literal(not_found));
            handle.add_statement(calls);
        }
        handle
    }

    /// Gets the signature of the function of the wrapper that handles a call of the `service`.
    ///
    /// # Note
    /// - A service without calls doesn't use the parameters.
    fn service_handle_signature(&self, service: &Service) -> Signature {
        let unused: &str = if service.calls().is_empty() { "_" } else { "" };
        let format: String = format!("{}::Format", Self::SERVICE);
        Signature::from("handle")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from((format!("{unused}call"), "&str")))
            .with_param(Var::from((format!("{unused}format"), format)))
            .with_param(Var::from((format!("{unused}request"), "&[u8]")))
            .with_result(format!("Result<Vec<u8>, {}::ServiceError>", Self::SERVICE))
    }

    /// Generates the match case that handles the `call`, whose trait has the `trait_path`.
    ///
    /// # Note
    /// - The call goes through the `trait_path`, since a method of the wrapper is found first.
    /// - A request that isn't valid is a `BadRequest`.
    /// - With serde, a call takes any format through the serde forms of its types.
    /// - Without serde, a format other than binary is `UnsupportedMediaType`.
    fn gen_call_case(&self, call: &ServiceCall, trait_path: &str) -> MatchCase {
        let (decode, encode): (&str, &str) = if self.is_serde() {
            ("decode_serial_request", "encode_serial_response")
        } else {
            ("decode_request", "encode_response")
        };
        MatchCase::from(format!("\"{}\"", call.call_name()))
            .with_semi(format!(
                "let request: {} = {}::{decode}(format, request)?",
                self.rust_type(call.request()),
                Self::SERVICE
            ))
            .with_semi(format!(
                "let response: {} = <S as {trait_path}>::{}(&self.service, request).await?",
                self.rust_type(call.response()),
                self.call_ident(call)
            ))
            .with_literal(format!("{}::{encode}(format, &response)", Self::SERVICE))
    }
}
