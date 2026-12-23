use crate::rust::{ProjectContext, RustGenerator};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithFunctions,
    WithGenerics, WithReceiver, WithResult, WithStructFields, WithVarParams,
};
use proto_packet_tree::{
    GeneralType, QualifiedNameRef, Service, ServiceCall, SubService, TypeTag, WithCallName,
    WithDeprecated,
};

impl RustGenerator {
    //! Client

    /// Generates the client of the `service` with the `name`, and its impl blocks.
    ///
    /// # Note
    /// - The client makes each call through a transport of the runtime, in the format of the transport.
    pub(crate) fn gen_service_client(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> (RustStruct, Vec<ImplBlock>) {
        let mut impl_blocks: Vec<ImplBlock> = vec![
            self.gen_client_construction(service),
            self.gen_client_properties(service),
        ];
        let sub_services: Vec<&SubService> = project_context.clients().sub_services(service);
        if !sub_services.is_empty() {
            impl_blocks.push(self.gen_client_sub_services(project_context, service, &sub_services));
        }
        if !service.calls().is_empty() {
            impl_blocks.push(self.gen_client_calls(project_context, name, service));
        }
        (self.gen_client_dec(service), impl_blocks)
    }

    /// Gets the Rust identifier of the client of the `service`. (ex: `GreeterClient`)
    fn service_client_ident(&self, service: &Service) -> String {
        self.service_client_type_ident(Self::LANGUAGE.type_name(service))
    }

    /// Gets the Rust identifier of the client of the service with the `type_name`.
    pub(crate) fn service_client_type_ident(&self, type_name: &str) -> String {
        self.ident(format!("{type_name}Client").as_str())
    }

    /// Generates the declaration of the client.
    fn gen_client_dec(&self, service: &Service) -> RustStruct {
        let ident: String = self.ident(Self::LANGUAGE.type_name(service));
        let mut dec: RustStruct =
            RustStruct::from(format!("{}<T>", self.service_client_ident(service)))
                .with_comment(format!(
                    " A client of [{ident}], which makes its calls through a transport."
                ))
                .with_field(RustField::from(("transport", "T")));
        self.add_type_attributes(&mut dec, service.is_deprecated(), &["Clone", "Debug"]);
        dec
    }

    /// Generates the impl block with the constructor of the client.
    fn gen_client_construction(&self, service: &Service) -> ImplBlock {
        let client: String = self.service_client_ident(service);
        let constructor: Function = Function::from(
            Signature::from(Self::CONSTRUCTOR)
                .with_param(Var::from(("transport", "T")))
                .with_result("Self"),
        )
        .with_comment(format!(" Creates a new [{client}]."))
        .with_access(Access::Public)
        .with_const(true)
        .with_literal("Self { transport }");
        ImplBlock::from(format!("{client}<T>"))
            .with_generic("T")
            .with_comment(" Construction")
            .with_function(constructor)
    }

    /// Generates the impl block with the transport getters of the client.
    fn gen_client_properties(&self, service: &Service) -> ImplBlock {
        let transport: Function = Function::from(
            Signature::from("transport")
                .with_receiver(Receiver::Borrowed)
                .with_result("&T"),
        )
        .with_comment(" Gets the transport.")
        .with_attribute("must_use")
        .with_attribute("inline")
        .with_access(Access::Public)
        .with_const(true)
        .with_literal("&self.transport");
        let into_transport: Function = Function::from(
            Signature::from("into_transport")
                .with_receiver(Receiver::Owned)
                .with_result("T"),
        )
        .with_comment(" Converts the client into its transport.")
        .with_attribute("must_use")
        .with_attribute("inline")
        .with_access(Access::Public)
        .with_literal("self.transport");
        ImplBlock::from(format!("{}<T>", self.service_client_ident(service)))
            .with_generic("T")
            .with_comment(" Properties")
            .with_function(transport)
            .with_function(into_transport)
    }

    /// Generates the impl block with a function for each of the `sub_services` of the `service`.
    fn gen_client_sub_services(
        &self,
        project_context: &ProjectContext,
        service: &Service,
        sub_services: &[&SubService],
    ) -> ImplBlock {
        let mut block: ImplBlock =
            ImplBlock::from(format!("{}<T>", self.service_client_ident(service)))
                .with_generic("T")
                .with_comment(" Sub-Services");
        for sub_service in sub_services {
            block.add_function(self.gen_client_sub_service(project_context, sub_service));
        }
        block
    }

    /// Generates the function of the client that gets the client of the `sub_service`.
    ///
    /// # Note
    /// - The client of the sub-service borrows the transport.
    /// - The function isn't `must_use`, since the client is.
    fn gen_client_sub_service(
        &self,
        project_context: &ProjectContext,
        sub_service: &SubService,
    ) -> Function {
        let name: QualifiedNameRef<'_> = sub_service.service_name().to_ref();
        let client: String = self.service_client_type_ident(project_context.type_rust_name(name));
        let path: String = self.rust_type_path(project_context, name, client.as_str());
        let function: Function = Function::from(
            Signature::from(self.call_ident(sub_service))
                .with_receiver(Receiver::Borrowed)
                .with_result(format!("{path}<&T>")),
        )
        .with_comment(format!(
            " Gets the client of the `{}` sub-service.",
            sub_service.call_name()
        ))
        .with_attribute("inline")
        .with_access(Access::Public)
        .with_const(true)
        .with_literal(format!("{path}::{}(&self.transport)", Self::CONSTRUCTOR));
        self.with_deprecated(function, sub_service.is_deprecated())
    }

    /// Generates the impl block with a function for each call of the `service` with the `name`.
    fn gen_client_calls(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> ImplBlock {
        let transport: String = format!("{}::Transport", Self::SERVICE);
        let mut block: ImplBlock =
            ImplBlock::from(format!("{}<T>", self.service_client_ident(service)))
                .with_generic(Var::from(("T", transport.as_str())))
                .with_comment(" Calls");
        for call in service.calls() {
            block.add_function(self.gen_client_call(project_context, name, call));
        }
        block
    }

    /// Gets the parameter type and request argument expression for a client call.
    fn client_request_param(
        &self,
        project_context: &ProjectContext,
        type_tag: &TypeTag,
    ) -> (String, &'static str) {
        match type_tag {
            TypeTag::General(GeneralType::Boolean | GeneralType::Uuid)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => (
                self.rust_type(project_context, type_tag).to_string(),
                "&request",
            ),
            TypeTag::Named(_) if project_context.layout().is_enum(type_tag) => (
                self.rust_type(project_context, type_tag).to_string(),
                "&request",
            ),
            TypeTag::General(GeneralType::String) => ("&str".to_string(), "request"),
            TypeTag::List { base } => (
                format!("&[{}]", self.rust_type(project_context, base)),
                "request",
            ),
            _ => (
                format!("&{}", self.rust_type(project_context, type_tag)),
                "request",
            ),
        }
    }

    /// Generates the function of the client that makes the `call` of the service with the `name`.
    ///
    /// # Note
    /// - The request and the response are in the format of the transport.
    /// - A request that can't be encoded is an `InvalidRequest` error.
    /// - A response that can't be decoded is an `InvalidResponse` error.
    fn gen_client_call(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        call: &ServiceCall,
    ) -> Function {
        let (param_type, request_arg): (String, &str) =
            self.client_request_param(project_context, call.request());
        let signature: Signature = Signature::from(self.call_ident(call))
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("request", param_type)))
            .with_result(format!(
                "Result<{}, {}::ClientError>",
                self.rust_type(project_context, call.response()),
                Self::SERVICE
            ));
        let mut function: Function = Function::from(signature)
            .with_comment(format!(" Makes the `{}` call.", call.call_name()))
            .with_access(Access::Public)
            .with_async(true)
            .with_semi(format!(
                "let format: {}::Format = self.transport.format()",
                Self::SERVICE
            ));
        if let Some(feature) = self.serde_feature() {
            function.add_literal(format!(
                "#[cfg(feature = \"{feature}\")]\nlet request: Vec<u8> = {}::encode_serial_client_request(format, {request_arg})?;",
                Self::SUPPORT
            ));
            function.add_literal(format!(
                "#[cfg(not(feature = \"{feature}\"))]\nlet request: Vec<u8> = {}::encode_client_request(format, {request_arg})?;",
                Self::SUPPORT
            ));
            function.add_semi(format!(
                "let response: Vec<u8> = self.transport.call(\"{name}\", \"{}\", request).await?",
                call.call_name()
            ));
            function.add_literal(format!(
                "#[cfg(feature = \"{feature}\")]\n{{ {}::decode_serial_client_response(format, &response) }}",
                Self::SUPPORT
            ));
            function.add_literal(format!(
                "#[cfg(not(feature = \"{feature}\"))]\n{{ {}::decode_client_response(format, &response) }}",
                Self::SUPPORT
            ));
        } else {
            let (encode, decode): (&str, &str) = if self.is_serde() {
                (
                    "encode_serial_client_request",
                    "decode_serial_client_response",
                )
            } else {
                ("encode_client_request", "decode_client_response")
            };
            function.add_semi(format!(
                "let request: Vec<u8> = {}::{encode}(format, {request_arg})?",
                Self::SUPPORT
            ));
            function.add_semi(format!(
                "let response: Vec<u8> = self.transport.call(\"{name}\", \"{}\", request).await?",
                call.call_name()
            ));
            function.add_literal(format!("{}::{decode}(format, &response)", Self::SUPPORT));
        }
        self.with_deprecated(function, call.is_deprecated())
    }
}
