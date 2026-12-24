use crate::jvm::{CodecConstants, JvmCodecs, JvmFile, JvmGenerator, JvmNames, JvmTypes};
use crate::kotlin::KotlinGenerator;
use crate::{Docs, GenError, upper_snake_case};
use code_gen::WithStatements;
use code_gen::kotlin::{
    Access, Class, Function, Interface, KotlinType, Modifier, Object, Property, Signature,
    SignatureDec, Var, VarInit, WhenCase, WhenStatement, WithAccess, WithAnnotations, WithComments,
    WithCompanion, WithExpression, WithFunctions, WithGenerics, WithModifiers, WithProperties,
    WithResult, WithSupertypes, WithVarParams,
};
use proto_packet_tree::{
    ModPath, QualifiedName, Service, ServiceCall, SubService, TypeDec, WithCallName,
    WithDeprecated, WithTypeName,
};

impl KotlinGenerator {
    //! Service

    /// Generates the interface of the `service`, with a function for each call.
    ///
    /// # Note
    /// - A function takes the context and the request.
    /// - It gives the response, or throws a `ServiceException`.
    /// - It is `suspend` with the coroutines of the generator.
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
            Interface::from(file.type_name()).with_generic(Self::CONTEXT);
        for (call, name) in service.calls().iter().zip(&names) {
            let request_type: String = self.ref_type(file, call.request());
            let signature: Signature = Signature::from(name.as_str())
                .with_result(self.ref_type(file, call.response()))
                .with_param(Var::from((context.as_str(), Self::CONTEXT)))
                .with_param(Var::from((request.as_str(), request_type.as_str())));
            let mut call_dec: SignatureDec = SignatureDec::from(signature);
            if self.is_coroutines() {
                call_dec.add_modifier(Modifier::Suspend);
            }
            let docs: Docs = Docs::of_member(call);
            let fallback: String = format!("The `{}` call.", call.call_name());
            self.add_member_docs(file, &mut call_dec, &docs, fallback.as_str());
            call_dec.add_comment("");
            call_dec.add_comment(format!(
                " @throws {} if the call fails",
                file.rt("service.ServiceException")
            ));
            if !self.is_coroutines() {
                call_dec.add_annotation(self.throws(file, "service.ServiceException"));
            }
            interface.add_signature_dec(call_dec);
        }
        self.add_type_docs(file, &mut interface, type_dec, false);
        if !interface.comments().is_empty() {
            interface.add_comment("");
        }
        interface.add_comment(format!(" {}", self.context_tag()));
        Ok(interface)
    }

    /// Gets the doc tag of the type parameter of the context of a service.
    fn context_tag(&self) -> String {
        format!(
            "@param {} the type of the context of a call, which the transport gives it",
            Self::CONTEXT
        )
    }
}

impl KotlinGenerator {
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

        let list: String = format!("{}<{}>", self.collection(file, "List"), file.kt("String"));
        let string: String = file.kt("String");
        let mut companion: Object = Object::default();
        companion.add_property(
            Property::from(Var::from(("NAME", string.as_str())))
                .with_comment(" The name of the service, which is its mod path and its type name.")
                .with_modifier(Modifier::Const)
                .with_initializer(self.string_literal(name.value())),
        );
        let calls: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| self.string_literal(call.call_name().value()))
            .collect();
        companion.add_property(
            Property::from(Var::from(("CALLS", list.as_str())))
                .with_comment(" The names of the calls.")
                .with_annotation(file.name("kotlin.jvm.JvmField"))
                .with_initializer(format!(
                    "{}({})",
                    file.name("kotlin.collections.listOf"),
                    calls.join(", ")
                )),
        );
        for property in self.gen_codec_constants(&constants) {
            companion.add_property(property);
        }

        let mut class: Class = Class::from(file.type_name())
            .with_generic(Self::CONTEXT)
            .with_comment(format!(
                " An implementation of [{interface_name}] as a runtime service."
            ))
            .with_comment("")
            .with_comment(format!(" {}", self.context_tag()))
            .with_param(
                Property::from(Var::from((implementation.as_str(), interface.as_str())))
                    .with_comment(" The implementation."),
            )
            .with_supertype(
                KotlinType::from(file.rt(if self.is_coroutines() {
                    "coroutines.SuspendService"
                } else {
                    "service.Service"
                }))
                .with_generic(Self::CONTEXT),
            )
            .with_function(
                self.gen_override("name", Vec::default(), string)
                    .with_expression("NAME"),
            )
            .with_function(
                self.gen_override("calls", Vec::default(), list)
                    .with_expression("CALLS"),
            )
            .with_function(handle)
            .with_companion(companion);
        let is_deprecated: bool = service.is_deprecated();
        if is_deprecated {
            self.add_deprecated(file, &mut class);
        }
        if is_deprecated
            || file.uses_deprecated()
            || service.calls().iter().any(ServiceCall::is_deprecated)
        {
            class.add_annotation(format!("{}(\"DEPRECATION\")", file.kt("Suppress")));
        }
        Ok(class)
    }

    /// Generates the `handle` function, which calls the `implementation` property.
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
        let bytes: String = file.kt("ByteArray");
        let mut handle: Function = self.gen_override(
            "handle",
            vec![
                Var::from((context.as_str(), Self::CONTEXT)),
                Var::from((call.as_str(), file.kt("String").as_str())),
                Var::from((format.as_str(), file.rt("service.Format").as_str())),
                Var::from((request.as_str(), bytes.as_str())),
            ],
            bytes,
        );
        if self.is_coroutines() {
            handle.add_modifier(Modifier::Suspend);
        } else {
            handle.add_annotation(self.throws(file, "service.ServiceException"));
        }
        let not_found: String = format!(
            "throw {}({}.NOT_FOUND)",
            file.rt("service.ServiceException"),
            file.rt("service.ServiceErrorReason")
        );
        if service.calls().is_empty() {
            return Ok(handle.with_expression(not_found));
        }
        let payloads: String = file.rt("codec.Payloads");
        let names: Vec<String> = self.call_names(mod_path, service)?;
        let mut calls: WhenStatement = WhenStatement::from(call.as_str()).with_return();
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
            let response_type: String = self.ref_type(file, schema_call.response());
            calls.add_when_case(
                WhenCase::from(self.string_literal(schema_call.call_name().value()))
                    .with_statement(VarInit::from((
                        Var::from((response.as_str(), response_type.as_str())),
                        format!(
                            "this.{implementation}.{name}({context}, \
                             {payloads}.decodeRequest({request_codec}, {format}, {request}))"
                        ),
                    )))
                    .with_literal(format!(
                        "{payloads}.encodeResponse({response_codec}, {format}, {response})"
                    )),
            );
        }
        calls.add_when_case(WhenCase::from("else").with_expression(not_found));
        Ok(handle.with_statement(calls))
    }
}

impl KotlinGenerator {
    //! Service Client

    /// Generates the client of the `service`, with a function for each call.
    ///
    /// # Note
    /// - It makes each call through a transport of the runtime, in the format of the transport.
    /// - A function takes the request and gives the response, or throws a `ClientException`.
    /// - A function is `suspend` with the coroutines of the generator.
    /// - A function can be named like its transport, which is a property.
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
        let constants: CodecConstants = CodecConstants::default();
        let names: Vec<String> = self.call_names(mod_path, service)?;
        let calls: Vec<Function> = service
            .calls()
            .iter()
            .zip(&names)
            .map(|(call, call_name): (&ServiceCall, &String)| {
                self.gen_client_call(file, &constants, &name, call, call_name, &transport)
            })
            .collect();

        let mut class: Class = Class::from(file.type_name())
            .with_comment(format!(
                " A client of [{interface_name}], which makes its calls through a transport."
            ))
            .with_param(
                Property::from(Var::from((
                    transport.as_str(),
                    file.rt("service.Transport").as_str(),
                )))
                .with_comment(" The transport of the calls.")
                .with_access(Access::Private),
            );
        for sub_service in file.context().clients().sub_services(service) {
            class.add_function(self.gen_client_sub_service(file, sub_service, &transport));
        }
        for call in calls {
            class.add_function(call);
        }
        let properties: Vec<Property> = self.gen_codec_constants(&constants);
        if !properties.is_empty() {
            let mut companion: Object = Object::default();
            for property in properties {
                companion.add_property(property);
            }
            class.set_companion(companion);
        }
        let is_deprecated: bool = service.is_deprecated();
        if is_deprecated {
            self.add_deprecated(file, &mut class);
        }
        if is_deprecated || file.uses_deprecated() {
            class.add_annotation(format!("{}(\"DEPRECATION\")", file.kt("Suppress")));
        }
        Ok(class)
    }

    /// Generates the function of the client that gets the client of the `sub_service`.
    ///
    /// # Note
    /// - The client of the sub-service has the same transport.
    /// - It is a function, since a property named like a package would hide the package.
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
        .with_comment(format!(
            " Gets the client of the `{}` sub-service.",
            sub_service.call_name()
        ))
        .with_literal(format!("return {client}(this.{transport})"));
        if sub_service.is_deprecated() {
            self.add_deprecated(file, &mut function);
        }
        function
    }

    /// Generates the function of the client that makes the `call` of the service with the `name`.
    ///
    /// # Note
    /// - The request and the response are in the format of the transport.
    /// - A request that can't be encoded is an `INVALID_REQUEST` error.
    /// - A response that can't be decoded is an `INVALID_RESPONSE` error.
    fn gen_client_call(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        name: &QualifiedName,
        call: &ServiceCall,
        function_name: &str,
        transport: &str,
    ) -> Function {
        let format: String = file.local("format");
        let request: String = file.local("request");
        let response: String = file.local("response");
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
        let request_type: String = self.ref_type(file, call.request());
        let bytes: String = file.kt("ByteArray");
        let start: String = if self.is_coroutines() {
            let calls: String = file.rt("coroutines.SuspendCalls");
            format!("{calls}.call(this.{transport}, ")
        } else {
            format!("this.{transport}.call(")
        };
        let mut function: Function = Function::from(
            Signature::from(function_name)
                .with_result(self.ref_type(file, call.response()))
                .with_param(Var::from((request.as_str(), request_type.as_str()))),
        )
        .with_comment(format!(" Makes the `{}` call.", call.call_name()))
        .with_comment("")
        .with_comment(format!(
            " @throws {} if the call fails",
            file.rt("service.ClientException")
        ))
        .with_statement(VarInit::from((
            Var::from((format.as_str(), file.rt("service.Format").as_str())),
            format!("this.{transport}.format()"),
        )))
        .with_statement(VarInit::from((
            Var::from((response.as_str(), bytes.as_str())),
            format!(
                "{start}{}, {}, \
                 {payloads}.encodeClientRequest({request_codec}, {format}, {request}))",
                self.string_literal(name.value()),
                self.string_literal(call.call_name().value())
            ),
        )))
        .with_literal(format!(
            "return {payloads}.decodeClientResponse({response_codec}, {format}, {response})"
        ));
        if self.is_coroutines() {
            function.add_modifier(Modifier::Suspend);
        } else {
            function.add_annotation(self.throws(file, "service.ClientException"));
        }
        if call.is_deprecated() {
            self.add_deprecated(file, &mut function);
        }
        function
    }
}
