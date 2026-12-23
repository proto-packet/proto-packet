use crate::SchemaWriter;
use crate::rust::{Form, ProjectContext, RustGenerator};
use code_gen::rust::{
    Access, AssociatedType, ConstInit, Function, ImplBlock, MatchCase, MatchStatement, Receiver,
    RustType, Signature, SignatureDec, Struct as RustStruct, StructField as RustField, Trait,
    TypeDec, Var, WithAccess, WithAttributes, WithComments, WithFunctions, WithGenerics,
    WithReceiver, WithResult, WithStructFields, WithTraitFunctions, WithTypeDecs, WithVarParams,
};
use code_gen::{Block, Literal, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Service, ServiceCall, SubService, WithCallName, WithDeprecated,
};

impl RustGenerator {
    //! Services

    /// Generates the code of the `service` with the `name`.
    ///
    /// # Note
    /// - The service is a trait with an async function for each call, and the type of their
    ///   context.
    /// - A wrapper of an implementation is a service of the runtime, so a transport can serve it.
    /// - A client makes the calls through a transport of the runtime.
    /// - A service without calls has no client, unless one of its sub-services has one.
    pub(crate) fn gen_service(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> Vec<(Form, Block)> {
        let mut block: Block = self.gen_service_lints(service);
        block.add_statement(self.gen_service_trait(project_context, service));
        block.add_empty_line();
        block.add_statement(self.gen_service_wrapper_dec(service));
        block.add_empty_line();
        block.add_statement(self.gen_service_wrapper_construction(service));
        block.add_empty_line();
        block.add_statement(self.gen_service_wrapper_properties(service));
        block.add_empty_line();
        block.add_statement(self.gen_service_runtime_impl(project_context, name, service));
        if project_context.clients().has_client(service) {
            let (client, impl_blocks): (RustStruct, Vec<ImplBlock>) =
                self.gen_service_client(project_context, name, service);
            block.add_empty_line();
            block.add_statement(client);
            for impl_block in impl_blocks {
                block.add_empty_line();
                block.add_statement(impl_block);
            }
        }
        vec![(Form::Native, block)]
    }

    /// Gets the Rust identifier of the trait of the `service`.
    fn service_ident(&self, service: &Service) -> String {
        self.ident(Self::LANGUAGE.type_name(service))
    }

    /// Gets the Rust identifier of the wrapper of the `service`. (ex: `GreeterService`)
    fn service_wrapper_ident(&self, service: &Service) -> String {
        self.service_wrapper_type_ident(Self::LANGUAGE.type_name(service))
    }

    /// Gets the Rust identifier of the wrapper of the service with the `type_name`.
    pub(crate) fn service_wrapper_type_ident(&self, type_name: &str) -> String {
        self.ident(format!("{type_name}Service").as_str())
    }
}

impl RustGenerator {
    //! Trait

    /// Generates the start of the file of the `service`.
    ///
    /// # Note
    /// - The calls and the sub-services are linted as snake case, since they are functions.
    fn gen_service_lints(&self, service: &Service) -> Block {
        let calls: Vec<&str> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| Self::LANGUAGE.call_name(call))
            .chain(
                service
                    .sub_services()
                    .iter()
                    .map(|sub_service: &SubService| Self::LANGUAGE.call_name(sub_service)),
            )
            .collect();
        self.gen_lints(&[Self::LANGUAGE.type_name(service)], &calls)
    }

    /// Generates the trait, with the type of the context and a function for each call.
    ///
    /// # Note
    /// - A function returns a `Send` future, so a call can be served on any thread.
    /// - An implementation can be an `async fn`.
    fn gen_service_trait(&self, project_context: &ProjectContext, service: &Service) -> Trait {
        let context: AssociatedType = AssociatedType::from("Context")
            .with_comment(
                " The context of a call, which the transport gives it. (ex: the user who made it)",
            )
            .with_bound("Send")
            .with_bound("Sync");
        let mut result: Trait = Trait::from(self.service_ident(service))
            .with_supertrait("Send")
            .with_supertrait("Sync")
            .with_associated_type(context);
        self.add_schema_docs(&mut result, SchemaWriter.service_text(service).as_str());
        self.add_deprecated(&mut result, service.is_deprecated());
        result.set_access(Access::Public);
        for call in service.calls() {
            let signature: Signature = Signature::from(self.call_ident(call))
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("context", "&Self::Context")))
                .with_param(Var::from((
                    "request",
                    self.rust_type(project_context, call.request()),
                )))
                .with_result(self.call_future_type(project_context, call));
            let call_dec: SignatureDec = SignatureDec::from(signature)
                .with_comment(format!(" The `{}` call.", call.call_name()));
            result.add_signature_dec(self.with_deprecated(call_dec, call.is_deprecated()));
        }
        result
    }

    /// Gets the type of the future of the `call`.
    fn call_future_type(&self, project_context: &ProjectContext, call: &ServiceCall) -> RustType {
        RustType::from(format!(
            "impl std::future::Future<Output = Result<{}, {}::ServiceError>> + Send",
            self.rust_type(project_context, call.response()),
            Self::SERVICE
        ))
    }
}

impl RustGenerator {
    //! Wrapper

    /// Generates the declaration of the wrapper of an implementation of the trait.
    fn gen_service_wrapper_dec(&self, service: &Service) -> RustStruct {
        let ident: String = self.service_ident(service);
        let mut dec: RustStruct =
            RustStruct::from(format!("{}<S>", self.service_wrapper_ident(service)))
                .with_comment(format!(
                    " An implementation of [{ident}] as a runtime service."
                ))
                .with_field(RustField::from(("service", "S")));
        self.add_type_attributes(
            &mut dec,
            service.is_deprecated(),
            &["Clone", "Debug", "Default"],
        );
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

    /// Generates the impl block with the getters of the implementation the wrapper holds.
    fn gen_service_wrapper_properties(&self, service: &Service) -> ImplBlock {
        let getter: Function = Function::from(
            Signature::from("service")
                .with_receiver(Receiver::Borrowed)
                .with_result("&S"),
        )
        .with_comment(" Gets the implementation of the service.")
        .with_attribute("must_use")
        .with_attribute("inline")
        .with_access(Access::Public)
        .with_const(true)
        .with_literal("&self.service");
        let into_service: Function = Function::from(
            Signature::from("into_service")
                .with_receiver(Receiver::Owned)
                .with_result("S"),
        )
        .with_comment(" Converts the wrapper into its service implementation.")
        .with_attribute("must_use")
        .with_attribute("inline")
        .with_access(Access::Public)
        .with_literal("self.service");
        ImplBlock::from(format!("{}<S>", self.service_wrapper_ident(service)))
            .with_generic("S")
            .with_comment(" Properties")
            .with_function(getter)
            .with_function(into_service)
    }
}

impl RustGenerator {
    //! Runtime Service

    /// Generates the impl of the `Service` trait of the runtime for the wrapper.
    ///
    /// # Note
    /// - The trait is named from `self`, since a service named `S` is hidden by the type parameter.
    fn gen_service_runtime_impl(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> ImplBlock {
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
            .with_type_dec(TypeDec::from((
                "Context",
                format!("<S as {trait_path}>::Context").as_str(),
            )))
            .with_function(self.gen_service_supports_format())
            .with_function(self.gen_service_handle(project_context, service, trait_path.as_str()))
    }

    /// Generates the `supports_format` method of the runtime service wrapper.
    fn gen_service_supports_format(&self) -> Function {
        let format: String = format!("{}::Format", Self::SERVICE);
        let function: Function = Function::from(
            Signature::from("supports_format")
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("format", format)))
                .with_result("bool"),
        );
        if let Some(feature) = self.serde_feature() {
            function
                .with_literal(format!(
                    "#[cfg(feature = \"{feature}\")]\n{{ {}::supports_serial_format(format) }}",
                    Self::SUPPORT
                ))
                .with_literal(format!(
                    "#[cfg(not(feature = \"{feature}\"))]\n{{ {}::supports_format(format) }}",
                    Self::SUPPORT
                ))
        } else {
            let helper: &str = if self.is_serde() {
                "supports_serial_format"
            } else {
                "supports_format"
            };
            function.with_literal(format!("{}::{helper}(format)", Self::SUPPORT))
        }
    }

    /// Generates the function of the wrapper that handles a call of the `service`.
    ///
    /// # Note
    /// - A call that the service doesn't have is `NotFound`.
    fn gen_service_handle(
        &self,
        project_context: &ProjectContext,
        service: &Service,
        trait_path: &str,
    ) -> Function {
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
                calls.add_match_case(self.gen_call_case(project_context, call, trait_path));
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
            .with_param(Var::from((format!("{unused}context"), "&Self::Context")))
            .with_param(Var::from((format!("{unused}call"), "&str")))
            .with_param(Var::from((format!("{unused}format"), format)))
            .with_param(Var::from((format!("{unused}request"), "&[u8]")))
            .with_result(format!("Result<Vec<u8>, {}::ServiceError>", Self::SERVICE))
    }

    /// Generates the match case that handles the `call` through the trait at the `trait_path`.
    ///
    /// # Note
    /// - The call goes through the `trait_path`, since a method of the wrapper is found first.
    /// - A request that isn't valid is a `BadRequest`.
    /// - With serde, a call takes any format through the serde forms of its types.
    /// - Without serde, a format other than binary is `UnsupportedMediaType`.
    fn gen_call_case(
        &self,
        project_context: &ProjectContext,
        call: &ServiceCall,
        trait_path: &str,
    ) -> MatchCase {
        let req_type: RustType = self.rust_type(project_context, call.request());
        let res_type: RustType = self.rust_type(project_context, call.response());
        let call_stmt: String = format!(
            "let response: {res_type} = <S as {trait_path}>::{}(&self.service, context, request).await?",
            self.call_ident(call)
        );
        if let Some(feature) = self.serde_feature() {
            MatchCase::from(format!("\"{}\"", call.call_name()))
                .with_literal(format!(
                    "#[cfg(feature = \"{feature}\")]\nlet request: {req_type} = {}::decode_serial_request(format, request)?;",
                    Self::SUPPORT
                ))
                .with_literal(format!(
                    "#[cfg(not(feature = \"{feature}\"))]\nlet request: {req_type} = {}::decode_request(format, request)?;",
                    Self::SUPPORT
                ))
                .with_semi(call_stmt)
                .with_literal(format!(
                    "#[cfg(feature = \"{feature}\")]\n{{ {}::encode_serial_response(format, &response) }}",
                    Self::SUPPORT
                ))
                .with_literal(format!(
                    "#[cfg(not(feature = \"{feature}\"))]\n{{ {}::encode_response(format, &response) }}",
                    Self::SUPPORT
                ))
        } else {
            let (decode, encode): (&str, &str) = if self.is_serde() {
                ("decode_serial_request", "encode_serial_response")
            } else {
                ("decode_request", "encode_response")
            };
            MatchCase::from(format!("\"{}\"", call.call_name()))
                .with_semi(format!(
                    "let request: {req_type} = {}::{decode}(format, request)?",
                    Self::SUPPORT
                ))
                .with_semi(call_stmt)
                .with_literal(format!("{}::{encode}(format, &response)", Self::SUPPORT))
        }
    }
}
