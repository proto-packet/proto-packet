use crate::java::JavaGenerator;
use crate::jvm::{CodecConstants, JvmCodecs, JvmFile, JvmGenerator, JvmNames, JvmTypes};
use crate::{Docs, GenError, upper_snake_case};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Class, Constructor, Field, Function, Interface, JavaType, Modifier, Signature,
    SignatureDec, SwitchCase, SwitchStatement, Var, WithAccess, WithAnnotations, WithComments,
    WithConstructors, WithFields, WithFunctions, WithImplements, WithModifiers, WithResult,
    WithVarParams,
};
use proto_packet_tree::{
    ModPath, QualifiedName, Service, ServiceCall, SubService, TypeDec, WithCallName,
    WithDeprecated, WithTypeName,
};

impl JavaGenerator {
    //! Service

    /// Generates the interface of the `service`, with a function for each call.
    ///
    /// # Note
    /// - A function takes the context and the request.
    /// - It gives the response, or throws a `ServiceException`.
    /// - The type of the context is the type parameter of the interface.
    pub(crate) fn gen_service(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        service: &Service,
    ) -> Result<Interface, GenError> {
        let names: Vec<String> = self.call_names(mod_path, service)?;
        let context: String = file.local("context");
        let request: String = file.local("request");
        let mut interface: Interface =
            Interface::from(format!("{}<{}>", file.type_name(), Self::CONTEXT))
                .with_access(Access::Public);
        for (call, name) in service.calls().iter().zip(&names) {
            let exception: String = file.rt("service.ServiceException");
            let request_type: String = self.value_type(file, call.request());
            let signature: Signature = Signature::from(name.as_str())
                .with_result(self.value_type(file, call.response()))
                .with_param(Var::from((context.as_str(), Self::CONTEXT)))
                .with_param(Var::from((request.as_str(), request_type.as_str())))
                .with_throws(exception.as_str());
            let mut call_dec: SignatureDec = SignatureDec::from(signature);
            let docs: Docs = Docs::of_member(call);
            let fallback: String = format!("The <code>{}</code> call.", call.call_name());
            self.add_comments_or(&mut call_dec, docs.comments(), fallback.as_str());
            call_dec.add_comment("");
            call_dec.add_comment(format!(" @param {context} the context of the call"));
            call_dec.add_comment(format!(" @param {request} the request"));
            call_dec.add_comment(" @return the response");
            call_dec.add_comment(format!(" @throws {exception} if the call fails"));
            if docs.is_deprecated() {
                self.add_deprecated(&mut call_dec);
            }
            interface.add_signature_dec(call_dec);
        }
        self.add_type_docs(file, &mut interface, type_dec, &[self.context_tag()]);
        Ok(interface)
    }

    /// Gets the doc tag of the type parameter of the context of a service.
    fn context_tag(&self) -> String {
        format!(
            "@param <{}> the type of the context of a call, which the transport gives it",
            Self::CONTEXT
        )
    }
}

impl JavaGenerator {
    //! Service Class

    /// Generates the class of the `service` that is a runtime service.
    ///
    /// # Note
    /// - It calls an implementation of the interface of the service.
    /// - Its name and its calls are the names in the schema, which a transport serves.
    /// - The type of the context is its type parameter, like the interface's.
    pub(crate) fn gen_service_class(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        service: &Service,
    ) -> Result<Class, GenError> {
        let name: QualifiedName =
            QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
        let interface_name: String = file.named(&name);
        let interface: String = format!("{interface_name}<{}>", Self::CONTEXT);
        let implementation: String = file.local("service");
        let constants: CodecConstants = CodecConstants::default();
        let handle: Function =
            self.gen_service_handle(file, &constants, mod_path, service, &implementation)?;

        let class_name: &str = file.type_name();
        let list: String = file.util("List");
        let mut class: Class = Class::from(format!("{class_name}<{}>", Self::CONTEXT))
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(JavaType::from(file.rt("service.Service")).with_generic(Self::CONTEXT))
            .with_comment(format!(
                " An implementation of {{@link {interface_name}}} as a runtime service."
            ))
            .with_comment("")
            .with_comment(format!(" {}", self.context_tag()));
        class.add_field(
            self.gen_service_constant("NAME", "String", self.string_literal(name.value()))
                .with_comment(" The name of the service, which is its mod path and its type name."),
        );
        let calls: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| self.string_literal(call.call_name().value()))
            .collect();
        class.add_field(
            self.gen_service_constant(
                "CALLS",
                format!("{list}<String>").as_str(),
                format!("{list}.of({})", calls.join(", ")),
            )
            .with_comment(" The names of the calls."),
        );
        for field in self.gen_codec_constants(&constants) {
            class.add_field(field);
        }
        class.add_field(
            Field::from((implementation.as_str(), interface.as_str()))
                .with_access(Access::Private)
                .with_modifier(Modifier::Final),
        );
        class.add_constructor(
            Constructor::from(class_name)
                .with_access(Access::Public)
                .with_comment(format!(" Creates a new {{@link {class_name}}}."))
                .with_comment("")
                .with_comment(format!(" @param {implementation} the implementation"))
                .with_param(Var::from((implementation.as_str(), interface.as_str())))
                .with_semi(format!(
                    "this.{implementation} = {}.requireNonNull({implementation})",
                    file.util("Objects")
                )),
        );
        class.add_function(
            self.gen_public_function("service", interface.as_str())
                .with_comment(" Gets the implementation.")
                .with_comment("")
                .with_comment(" @return the implementation")
                .with_semi(format!("return this.{implementation}")),
        );
        class.add_function(
            self.gen_public_function("name", "String")
                .with_annotation("Override")
                .with_semi("return NAME"),
        );
        class.add_function(
            self.gen_public_function("calls", format!("{list}<String>"))
                .with_annotation("Override")
                .with_semi("return CALLS"),
        );
        class.add_function(handle);
        if service.is_deprecated() {
            self.add_deprecated(&mut class);
        } else if file.uses_deprecated() || service.calls().iter().any(ServiceCall::is_deprecated) {
            self.add_suppress_deprecation(&mut class);
        }
        Ok(class)
    }

    /// Generates the public constant with the `name`, the `java_type` and the `init`.
    fn gen_service_constant(&self, name: &str, java_type: &str, init: String) -> Field {
        Field::from((name, java_type))
            .with_access(Access::Public)
            .with_modifier(Modifier::Static)
            .with_modifier(Modifier::Final)
            .with_initializer(init)
    }

    /// Generates the `handle` function, which calls the `implementation` field.
    ///
    /// # Note
    /// - A call the service doesn't have is `NOT_FOUND`.
    /// - A request that isn't valid is `BAD_REQUEST`, which the runtime throws.
    fn gen_service_handle(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        mod_path: &ModPath,
        service: &Service,
        implementation: &str,
    ) -> Result<Function, GenError> {
        let context: String = file.local("context");
        let call: String = file.local("call");
        let format: String = file.local("format");
        let request: String = file.local("request");
        let response: String = file.local("response");
        let exception: String = file.rt("service.ServiceException");
        let handle: Function = Function::from(
            Signature::from("handle")
                .with_result("byte[]")
                .with_param(Var::from((context.as_str(), Self::CONTEXT)))
                .with_param(Var::from((call.as_str(), "String")))
                .with_param(Var::from((
                    format.as_str(),
                    file.rt("service.Format").as_str(),
                )))
                .with_param(Var::from((request.as_str(), "byte[]")))
                .with_throws(exception.as_str()),
        )
        .with_access(Access::Public)
        .with_annotation("Override");
        let not_found: String = format!(
            "throw new {exception}({}.NOT_FOUND)",
            file.rt("service.ServiceErrorReason")
        );
        if service.calls().is_empty() {
            return Ok(handle.with_semi(not_found));
        }
        let payloads: String = file.rt("codec.Payloads");
        let names: Vec<String> = self.call_names(mod_path, service)?;
        let mut calls: SwitchStatement = SwitchStatement::from(call.as_str()).with_return(true);
        for (schema_call, name) in service.calls().iter().zip(&names) {
            let hint: String = upper_snake_case(schema_call.call_name().value());
            let request_codec: String = self.value_codec(
                file,
                constants,
                format!("{hint}_REQUEST").as_str(),
                schema_call.request(),
            );
            let response_codec: String = self.value_codec(
                file,
                constants,
                format!("{hint}_RESPONSE").as_str(),
                schema_call.response(),
            );
            calls.add_switch_case(
                SwitchCase::from(self.string_literal(schema_call.call_name().value()))
                    .with_semi(format!(
                        "{} {response} = this.{implementation}.{name}({context}, \
                         {payloads}.decodeRequest({request_codec}, {format}, {request}))",
                        self.value_type(file, schema_call.response())
                    ))
                    .with_expression(format!(
                        "{payloads}.encodeResponse({response_codec}, {format}, {response})"
                    )),
            );
        }
        calls.add_switch_case(SwitchCase::default().with_expression(not_found));
        Ok(handle.with_statement(calls))
    }
}

impl JavaGenerator {
    //! Service Client

    /// Generates the client of the `service`, with two functions for each call.
    ///
    /// # Note
    /// - It makes each call through a transport of the runtime, in the format of the transport.
    /// - A function takes the request and gives the response, or throws a `ClientException`.
    /// - The other function doesn't block, and gives a future of the response. (ex: `greetAsync`)
    pub(crate) fn gen_service_client(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        service: &Service,
    ) -> Result<Class, GenError> {
        let name: QualifiedName =
            QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
        let interface_name: String = file.named(&name);
        let transport: String = file.local("transport");
        let transport_type: String = file.rt("service.Transport");
        let constants: CodecConstants = CodecConstants::default();
        let names: Vec<String> = self.call_names(mod_path, service)?;
        let calls: Vec<Function> = service
            .calls()
            .iter()
            .zip(&names)
            .flat_map(|(call, call_name): (&ServiceCall, &String)| {
                self.gen_client_calls(file, &constants, &name, call, call_name, &transport)
            })
            .collect();

        let class_name: &str = file.type_name();
        let mut class: Class = Class::from(class_name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_comment(format!(
                " A client of {{@link {interface_name}}}, which makes its calls through a transport."
            ));
        for field in self.gen_codec_constants(&constants) {
            class.add_field(field);
        }
        class.add_field(
            Field::from((transport.as_str(), transport_type.as_str()))
                .with_access(Access::Private)
                .with_modifier(Modifier::Final),
        );
        class.add_constructor(
            Constructor::from(class_name)
                .with_access(Access::Public)
                .with_comment(format!(" Creates a new {{@link {class_name}}}."))
                .with_comment("")
                .with_comment(format!(" @param {transport} the transport of the calls"))
                .with_param(Var::from((transport.as_str(), transport_type.as_str())))
                .with_semi(format!(
                    "this.{transport} = {}.requireNonNull({transport})",
                    file.util("Objects")
                )),
        );
        for sub_service in file.context().clients().sub_services(service) {
            class.add_function(self.gen_client_sub_service(file, sub_service, &transport));
        }
        for call in calls {
            class.add_function(call);
        }
        if service.is_deprecated() {
            self.add_deprecated(&mut class);
        } else if file.uses_deprecated() {
            self.add_suppress_deprecation(&mut class);
        }
        Ok(class)
    }

    /// Generates the function of the client that gets the client of the `sub_service`.
    ///
    /// # Note
    /// - The client of the sub-service has the same transport.
    fn gen_client_sub_service(
        &self,
        file: &JvmFile<'_>,
        sub_service: &SubService,
        transport: &str,
    ) -> Function {
        let client: String = file.client(sub_service.service_name());
        let mut function: Function = Function::from(
            Signature::from(self.call_name(sub_service)).with_result(client.as_str()),
        )
        .with_access(Access::Public)
        .with_comment(format!(
            " Gets the client of the <code>{}</code> sub-service.",
            sub_service.call_name()
        ))
        .with_comment("")
        .with_comment(" @return the client of the sub-service")
        .with_semi(format!("return new {client}(this.{transport})"));
        if sub_service.is_deprecated() {
            self.add_deprecated(&mut function);
        }
        function
    }

    /// Generates the functions of the client that make the `call` of the service with the `name`,
    /// first the one that blocks and then the one that gives a future.
    ///
    /// # Note
    /// - The request and the response are in the format of the transport.
    /// - A request that can't be encoded is an `INVALID_REQUEST` error.
    /// - A response that can't be decoded is an `INVALID_RESPONSE` error.
    fn gen_client_calls(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        name: &QualifiedName,
        call: &ServiceCall,
        function_name: &str,
        transport: &str,
    ) -> Vec<Function> {
        let format: String = file.local("format");
        let request: String = file.local("request");
        let response: String = file.local("response");
        let exception: String = file.rt("service.ClientException");
        let payloads: String = file.rt("codec.Payloads");
        let hint: String = upper_snake_case(call.call_name().value());
        let request_codec: String = self.value_codec(
            file,
            constants,
            format!("{hint}_REQUEST").as_str(),
            call.request(),
        );
        let response_codec: String = self.value_codec(
            file,
            constants,
            format!("{hint}_RESPONSE").as_str(),
            call.response(),
        );
        let request_type: String = self.value_type(file, call.request());
        let function: Function = Function::from(
            Signature::from(function_name)
                .with_result(self.value_type(file, call.response()))
                .with_param(Var::from((request.as_str(), request_type.as_str())))
                .with_throws(exception.as_str()),
        )
        .with_access(Access::Public)
        .with_comment(format!(
            " Makes the <code>{}</code> call.",
            call.call_name()
        ))
        .with_comment("")
        .with_comment(format!(" @param {request} the request"))
        .with_comment(" @return the response")
        .with_comment(format!(" @throws {exception} if the call fails"))
        .with_semi(format!(
            "{} {format} = this.{transport}.format()",
            file.rt("service.Format")
        ))
        .with_semi(format!(
            "byte[] {response} = this.{transport}.call({}, {}, \
             {payloads}.encodeClientRequest({request_codec}, {format}, {request}))",
            self.string_literal(name.value()),
            self.string_literal(call.call_name().value())
        ))
        .with_semi(format!(
            "return {payloads}.decodeClientResponse({response_codec}, {format}, {response})"
        ));
        let mut functions: Vec<Function> = vec![function];
        if let Some(async_name) = self.client_async_call_name(call) {
            functions.push(
                Function::from(
                    Signature::from(async_name)
                        .with_result(
                            JavaType::from(file.name("java.util.concurrent.CompletableFuture"))
                                .with_generic(self.ref_type(file, call.response())),
                        )
                        .with_param(Var::from((request.as_str(), request_type.as_str()))),
                )
                .with_access(Access::Public)
                .with_comment(format!(
                    " Makes the <code>{}</code> call without blocking the thread that makes it.",
                    call.call_name()
                ))
                .with_comment("")
                .with_comment(format!(" @param {request} the request"))
                .with_comment(format!(
                    " @return the future of the response, which fails with a {{@link {exception}}}"
                ))
                .with_semi(format!(
                    "return {payloads}.callAsync(this.{transport}, {}, {}, {request_codec}, \
                     {request}, {response_codec})",
                    self.string_literal(name.value()),
                    self.string_literal(call.call_name().value())
                )),
            );
        }
        if call.is_deprecated() {
            for function in &mut functions {
                self.add_deprecated(function);
            }
        }
        functions
    }
}
