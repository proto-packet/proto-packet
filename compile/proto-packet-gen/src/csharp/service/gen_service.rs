use crate::Docs;
use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::csharp::{
    Access, Class, Constructor, Field, Function, Interface, Modifier, Property, Signature,
    SignatureDec, SwitchCase, SwitchStatement, WithAccess, WithBaseTypes, WithComments,
    WithConstructors, WithFields, WithFunctions, WithModifiers, WithProperties, WithSignatureDecs,
    WithVarParams,
};
use code_gen::{Statement, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Service, ServiceCall, TypeDec, TypeTag, WithCallName, WithDeprecated,
};

impl CSharpGenerator {
    //! Constants

    /// The namespace of the services of the runtime.
    pub(crate) const SERVICES: &str = "global::ProtoPacket.Services";

    /// The type of the token that cancels a call.
    pub(crate) const CANCELLATION_TOKEN: &str = "global::System.Threading.CancellationToken";

    /// The type of the names of the calls of a service.
    const CALL_NAMES: &str = "global::System.Collections.Generic.IReadOnlyList<string>";

    /// The type parameter of the context of a call.
    ///
    /// # Note
    /// - A schema type is always qualified with `global::`, so no type of the schema hides it.
    /// - A method of a call ends with `Async`, so no member of a service is named like it.
    pub(crate) const CONTEXT: &str = "TContext";
}

impl CSharpGenerator {
    //! Service

    /// Generates the interface, the dispatcher and the client of the `service` with the linked
    /// `name`.
    ///
    /// # Note
    /// - The interface has an async method for each call. (ex: `IGreeter<TContext>`)
    /// - The dispatcher is a service of the runtime that calls an implementation of the interface.
    /// - Both are generic over the context of a call, which the transport gives it.
    /// - The client makes the calls through a transport of the runtime. (ex: `GreeterClient`)
    /// - A service without calls has no client, unless one of its sub-services has one.
    pub(crate) fn gen_service(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        service: &Service,
    ) -> Vec<String> {
        let is_deprecated: bool = service.is_deprecated();
        let interface_ident: String = self.interface_ident(self.type_ident(service));
        let interface: Interface =
            self.gen_service_interface(context, type_dec, service, interface_ident.as_str());
        let dispatcher: Class =
            self.gen_service_dispatcher(context, name, service, interface_ident.as_str());
        let mut types: Vec<String> = vec![
            self.with_obsolete(interface, is_deprecated).to_code(),
            self.with_obsolete(dispatcher, is_deprecated).to_code(),
        ];
        if context.clients().has_client(service) {
            let client: Class =
                self.gen_service_client(context, name, service, interface_ident.as_str());
            types.push(self.with_obsolete(client, is_deprecated).to_code());
        }
        types
    }
}

impl CSharpGenerator {
    //! Interface

    /// Generates the interface with the C# `interface_ident` of the `service`.
    ///
    /// # Note
    /// - A method takes the context, the request and a token that cancels the call.
    /// - It gives a task of the response.
    fn gen_service_interface(
        &self,
        context: &CSharpContext,
        type_dec: &TypeDec,
        service: &Service,
        interface_ident: &str,
    ) -> Interface {
        let mut interface: Interface =
            Interface::from(format!("{interface_ident}<{}>", Self::CONTEXT))
                .with_access(Access::Public);
        self.add_docs(&mut interface, &Docs::of_type(type_dec), None);
        for call in service.calls() {
            let result: String = format!(
                "global::System.Threading.Tasks.Task<{}>",
                context.type_of(call.response())
            );
            let signature: Signature = Signature::from(self.call_ident(call, interface_ident))
                .with_param(("context", Self::CONTEXT))
                .with_param(("request", context.type_of(call.request())))
                .with_param(("cancellationToken", Self::CANCELLATION_TOKEN))
                .with_result(self.obsolete_line(result.as_str(), call.is_deprecated()));
            let mut dec: SignatureDec = SignatureDec::from(signature);
            let fallback: String = format!("The <c>{}</c> call.", call.call_name());
            self.add_docs(&mut dec, &Docs::of_member(call), Some(fallback.as_str()));
            interface.add_signature_dec(dec);
        }
        interface
    }
}

impl CSharpGenerator {
    //! Dispatcher

    /// Generates the dispatcher of the `service` with the linked `name`.
    ///
    /// # Note
    /// - The dispatcher holds an implementation of the interface with the C# `interface_ident`.
    fn gen_service_dispatcher(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
        interface_ident: &str,
    ) -> Class {
        let dispatcher_ident: String = self.dispatcher_ident(self.type_ident(service));
        let interface_path: String = format!(
            "{}<{}>",
            context.path_beside(name, interface_ident),
            Self::CONTEXT
        );
        let calls: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| format!("\"{}\"", call.call_name()))
            .collect();
        Class::from(format!("{dispatcher_ident}<{}>", Self::CONTEXT))
            .with_comment(format!(
                " An implementation of <see cref=\"{interface_ident}{{{}}}\"/> as a runtime service.",
                Self::CONTEXT
            ))
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_base_type(format!("{}.IService<{}>", Self::SERVICES, Self::CONTEXT))
            .with_field(
                Field::from(("CallNames", Self::CALL_NAMES))
                    .with_comment(" The names of the calls.")
                    .with_access(Access::Private)
                    .with_modifier(Modifier::Static)
                    .with_modifier(Modifier::Readonly)
                    .with_initializer(format!("[{}]", calls.join(", "))),
            )
            .with_constructor(
                Constructor::from(dispatcher_ident.as_str())
                    .with_comment(format!(
                        " Creates a new <see cref=\"{dispatcher_ident}{{{}}}\"/> of the \
                         <paramref name=\"service\"/>.",
                        Self::CONTEXT
                    ))
                    .with_access(Access::Public)
                    .with_param(("service", interface_path.as_str()))
                    .with_semi("global::System.ArgumentNullException.ThrowIfNull(service)")
                    .with_semi("Service = service"),
            )
            .with_property(
                Property::from(("Service", interface_path.as_str()))
                    .with_comment(" Gets the implementation of the service.")
                    .with_access(Access::Public),
            )
            .with_property(
                Property::from(("Name", "string"))
                    .with_comment(" Gets the name of the service: its mod path and its type name.")
                    .with_access(Access::Public)
                    .with_expression(format!("\"{name}\"")),
            )
            .with_property(
                Property::from(("Calls", Self::CALL_NAMES))
                    .with_comment(" Gets the names of the calls.")
                    .with_access(Access::Public)
                    .with_expression("CallNames"),
            )
            .with_function(self.gen_service_handle(context, service, interface_ident))
    }

    /// Generates the function of the dispatcher that handles a call of the `service`.
    ///
    /// # Note
    /// - A call that the service doesn't have is `NotFound`.
    fn gen_service_handle(
        &self,
        context: &CSharpContext,
        service: &Service,
        interface_ident: &str,
    ) -> Function {
        let signature: Signature = Signature::from("HandleAsync")
            .with_param(("context", Self::CONTEXT))
            .with_param(("call", "string"))
            .with_param(("format", format!("{}.Format", Self::SERVICES)))
            .with_param(("request", "global::System.ReadOnlyMemory<byte>"))
            .with_param(("cancellationToken", Self::CANCELLATION_TOKEN))
            .with_result("global::System.Threading.Tasks.Task<byte[]>");
        let function: Function = Function::from(signature)
            .with_comment(
                " Handles the <paramref name=\"call\"/> with its <paramref name=\"context\"/> and \
                 the <paramref name=\"request\"/> in the <paramref name=\"format\"/>.",
            )
            .with_access(Access::Public);
        let not_found: String = format!("return {}.ServiceCalls.NotFoundAsync()", Self::SERVICES);
        if service.calls().is_empty() {
            return function.with_semi(not_found);
        }
        let mut calls: SwitchStatement = SwitchStatement::from("call");
        for call in service.calls() {
            calls.add_switch_case(self.gen_call_case(context, call, interface_ident));
        }
        calls.add_switch_case(SwitchCase::default().with_semi(not_found).with_break(false));
        function.with_statement(calls)
    }

    /// Generates the case of the dispatcher that handles the `call`.
    ///
    /// # Note
    /// - The case decodes the request, calls the implementation and encodes the response.
    /// - The method of the call is in the interface with the C# `interface_ident`.
    fn gen_call_case(
        &self,
        context: &CSharpContext,
        call: &ServiceCall,
        interface_ident: &str,
    ) -> SwitchCase {
        let (request, response): (&TypeTag, &TypeTag) = (call.request(), call.response());
        let types: [String; 5] = [
            Self::CONTEXT.to_string(),
            context.type_of(request),
            context.codec_of(request),
            context.type_of(response),
            context.codec_of(response),
        ];
        SwitchCase::from(format!("\"{}\"", call.call_name()))
            .with_semi(format!(
                "return {}.ServiceCalls.CallAsync<{}>(Service.{}, context, format, request, \
                 cancellationToken)",
                Self::SERVICES,
                types.join(", "),
                self.call_ident(call, interface_ident)
            ))
            .with_break(false)
    }
}
