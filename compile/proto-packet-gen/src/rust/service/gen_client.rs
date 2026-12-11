use crate::rust::{ProjectContext, RustGenerator};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithComments, WithFunctions, WithGenerics,
    WithReceiver, WithResult, WithStructFields, WithVarParams,
};
use proto_packet_tree::{QualifiedNameRef, Service, ServiceCall, WithCallName, WithDeprecated};

impl RustGenerator {
    //! Client

    /// Generates the client of the `service` with the `name`, & its impl blocks.
    ///
    /// # Note
    /// - The client makes each call through a transport of the runtime, in the binary format.
    pub(crate) fn gen_service_client(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
    ) -> (RustStruct, ImplBlock, ImplBlock) {
        (
            self.gen_client_dec(service),
            self.gen_client_construction(service),
            self.gen_client_calls(project_context, name, service),
        )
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

    /// Generates the function of the client that makes the `call` of the service with the `name`.
    ///
    /// # Note
    /// - A request that can't be encoded is an `InvalidRequest` error.
    /// - A response that can't be decoded is an `InvalidResponse` error.
    fn gen_client_call(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        call: &ServiceCall,
    ) -> Function {
        let signature: Signature = Signature::from(self.call_ident(call))
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from((
                "request",
                self.rust_type(project_context, call.request()),
            )))
            .with_result(format!(
                "Result<{}, {}::ClientError>",
                self.rust_type(project_context, call.response()),
                Self::SERVICE
            ));
        let function: Function = Function::from(signature)
            .with_comment(format!(" Makes the `{}` call.", call.call_name()))
            .with_access(Access::Public)
            .with_async(true)
            .with_semi(format!(
                "let request: Vec<u8> = {}::encode_client_request(&request)?",
                Self::SUPPORT
            ))
            .with_semi(format!(
                "let response: Vec<u8> = self.transport.call(\"{name}\", \"{}\", request).await?",
                call.call_name()
            ))
            .with_literal(format!(
                "{}::decode_client_response(&response)",
                Self::SUPPORT
            ));
        self.with_deprecated(function, call.is_deprecated())
    }
}
